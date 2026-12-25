pub mod bot;
pub mod hero;
pub mod input;
pub mod map;
pub mod math;
pub mod targeting;
pub mod world;

#[cfg(test)]
mod tests {
    use crate::bot::decide_bot_command;
    use crate::hero::HeroId;
    use crate::input::{
        HeroCommand, PadInputProcessor, RawPadInput, UpgradeChoice, ATTACK_RANGE_PREVIEW_TICKS,
        SKILL_UPGRADE_HOLD_TICKS,
    };
    use crate::map::Team;
    use crate::math::Vec2;
    use crate::targeting::{select_best_target, TargetCandidate, TargetId};
    use crate::world::{MatchOutcome, SimWorld, BOSS_SPAWN_TICKS};

    #[test]
    fn max_hp_targeting_prioritizes_heroes_then_highest_max_hp_then_distance_then_hp_ratio() {
        let origin = Vec2::ZERO;
        let candidates = vec![
            // Boss has higher max_hp than heroes, but enemy heroes ALWAYS take priority!
            TargetCandidate {
                id: TargetId::Boss,
                is_hero: false,
                pos: Vec2::new(40.0, 0.0),
                max_hp: 3400.0,
                hp: 3400.0,
                radius: 30.0,
            },
            TargetCandidate {
                id: TargetId::Hero(3),
                is_hero: true,
                pos: Vec2::new(60.0, 0.0),
                max_hp: 1000.0,
                hp: 200.0,
                radius: 20.0,
            },
            TargetCandidate {
                id: TargetId::Hero(4),
                is_hero: true,
                pos: Vec2::new(150.0, 0.0),
                max_hp: 1900.0,
                hp: 1900.0,
                radius: 24.0,
            },
        ];

        let picked = select_best_target(origin, 220.0, &candidates).unwrap();
        assert_eq!(picked.id, TargetId::Hero(4));

        // Same max_hp: closer wins; same distance: lower HP ratio wins.
        let tied = vec![
            TargetCandidate {
                id: TargetId::Hero(1),
                is_hero: true,
                pos: Vec2::new(100.0, 0.0),
                max_hp: 1200.0,
                hp: 1000.0,
                radius: 20.0,
            },
            TargetCandidate {
                id: TargetId::Hero(2),
                is_hero: true,
                pos: Vec2::new(100.0, 0.0),
                max_hp: 1200.0,
                hp: 500.0,
                radius: 20.0,
            },
        ];
        assert_eq!(select_best_target(origin, 200.0, &tied).unwrap().id, TargetId::Hero(2));
    }

    #[test]
    fn non_pausing_input_state_machine_release_cast_long_press_upgrade_and_range_preview() {
        let mut pad = PadInputProcessor::default();

        // 1. Short press + release on skill 0 -> casts skill 0 on release.
        for _ in 0..5 {
            let cmd = pad.update(
                RawPadInput { skill_down: [true, false, false], ..Default::default() },
                1,
                [0, 0, 0],
            );
            assert_eq!(cmd.cast_skill, None);
            assert_eq!(cmd.upgrade_skill, None);
        }
        let release_cmd = pad.update(RawPadInput::default(), 1, [0, 0, 0]);
        assert_eq!(release_cmd.cast_skill, Some(0));
        assert_eq!(release_cmd.upgrade_skill, None);

        // 2. Hold skill 1 past threshold -> opens upgrade box; release without D-pad cancels without casting!
        for _ in 0..SKILL_UPGRADE_HOLD_TICKS {
            pad.update(
                RawPadInput { skill_down: [false, true, false], ..Default::default() },
                1,
                [0, 0, 0],
            );
        }
        assert!(pad.active_upgrade().is_some());
        let cancel_cmd = pad.update(RawPadInput::default(), 1, [0, 0, 0]);
        assert_eq!(cancel_cmd.cast_skill, None);
        assert_eq!(cancel_cmd.upgrade_skill, None);

        // 3. Hold skill 1 + press D-pad right + release -> confirms Right branch without casting!
        for _ in 0..SKILL_UPGRADE_HOLD_TICKS {
            pad.update(
                RawPadInput { skill_down: [false, true, false], ..Default::default() },
                1,
                [0, 0, 0],
            );
        }
        pad.update(
            RawPadInput { move_x: 1.0, skill_down: [false, true, false], ..Default::default() },
            1,
            [0, 0, 0],
        );
        let confirm_cmd = pad.update(RawPadInput::default(), 1, [0, 0, 0]);
        assert_eq!(confirm_cmd.cast_skill, None);
        assert_eq!(confirm_cmd.upgrade_skill, Some((1, UpgradeChoice::Right)));

        // 4. Hold attack button -> shows all ranges (attack + 3 skills).
        for _ in 0..ATTACK_RANGE_PREVIEW_TICKS {
            let cmd = pad.update(
                RawPadInput { attack_down: true, ..Default::default() },
                0,
                [0, 0, 0],
            );
            if cmd.show_all_ranges {
                return;
            }
        }
        panic!("Holding attack button should activate color-coded range preview");
    }

    #[test]
    fn skill_upgrades_never_change_max_hp_and_respect_7_point_cap() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            42,
        );
        let base_hp = w.heroes[0].max_hp;
        for _ in 0..10 {
            w.heroes[0].grant_skill_point();
        }
        assert_eq!(w.heroes[0].earned_skill_points, 7);
        assert_eq!(w.heroes[0].skill_points, 7);

        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Left));
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Right));
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Left));
        assert_eq!(w.heroes[0].max_hp, base_hp);
    }

    #[test]
    fn core_is_invulnerable_until_both_enemy_gate_towers_fall() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            7,
        );
        let red_core_hp = w.cores[Team::Red.index()].hp;
        assert!(!w.is_core_vulnerable(Team::Red));
        w.apply_damage(Some(0), TargetId::Core(Team::Red.index()), 500.0);
        assert_eq!(w.cores[Team::Red.index()].hp, red_core_hp);

        // Destroy both Red gate towers -> core becomes vulnerable.
        for t in &mut w.towers {
            if t.team == Team::Red {
                t.alive = false;
                t.hp = 0.0;
            }
        }
        assert!(w.is_core_vulnerable(Team::Red));
        w.apply_damage(Some(0), TargetId::Core(Team::Red.index()), 500.0);
        assert!(w.cores[Team::Red.index()].hp < red_core_hp);
    }

    #[test]
    fn dash_is_continuous_multi_tick_and_boss_grants_team_skill_point() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            99,
        );
        let start = w.heroes[0].pos;
        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].cast_skill = Some(2); // Pan 破阵 dash
        w.step(&cmds);
        assert!(w.heroes[0].dash.is_some());
        w.step(&[HeroCommand::default(); 6]);
        let after_1_move_tick = w.heroes[0].pos.dist(start);
        assert!(after_1_move_tick > 0.0 && after_1_move_tick < 40.0, "Dash must move continuously, not teleport");

        // Boss kill grants +1 skill point to every Blue hero.
        w.tick = BOSS_SPAWN_TICKS[0] - 1;
        w.step(&[HeroCommand::default(); 6]);
        assert!(w.boss.alive);
        w.apply_damage(Some(0), TargetId::Boss, 9999.0);
        assert!(!w.boss.alive);
        for i in 0..3 {
            assert_eq!(w.heroes[i].skill_points, 1);
        }
    }

    #[test]
    fn headless_3v3_bot_match_runs_cleanly_without_nan_or_panic() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            2026,
        );
        // Simulate 3 minutes (10,800 ticks at 60Hz) of full 3v3 bot combat.
        for _ in 0..10_800 {
            if w.outcome != MatchOutcome::Ongoing {
                break;
            }
            let mut cmds = [HeroCommand::default(); 6];
            for i in 0..6 {
                cmds[i] = decide_bot_command(&w, i);
            }
            w.step(&cmds);
        }
        for h in &w.heroes {
            assert!(h.pos.is_finite());
            assert!(h.hp >= 0.0 && h.hp <= h.max_hp + 1e-3);
        }
    }
}
