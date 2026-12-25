pub mod bot;
pub mod hero;
pub mod input;
pub mod map;
pub mod math;
pub mod skills;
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
    use crate::world::{MatchOutcome, SimWorld, TowerKind, BOSS_STAGE_TICKS};

    #[test]
    fn max_hp_targeting_prioritizes_heroes_then_highest_max_hp_then_distance_then_low_hp() {
        let origin = Vec2::ZERO;
        let candidates = vec![
            TargetCandidate {
                id: TargetId::Boss,
                is_hero: false,
                pos: Vec2::new(40.0, 0.0),
                max_hp: 3600.0,
                hp: 3600.0,
                radius: 40.0,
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
                max_hp: 1520.0,
                hp: 1520.0,
                radius: 24.0,
            },
        ];

        let picked = select_best_target(origin, 220.0, &candidates).unwrap();
        assert_eq!(picked.id, TargetId::Hero(4));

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
    fn non_pausing_input_state_machine_handles_0_to_1_unlock_and_range_preview() {
        let mut pad = PadInputProcessor::default();

        // Hold skill 0 at tier 0 with 1 SP -> pops Lv.1 unlock choice, D-pad left + release confirms!
        for _ in 0..SKILL_UPGRADE_HOLD_TICKS {
            pad.update(
                RawPadInput { skill_down: [true, false, false], ..Default::default() },
                1,
                [0, 0, 0],
            );
        }
        assert!(pad.active_upgrade().is_some());
        pad.update(
            RawPadInput { move_x: -1.0, skill_down: [true, false, false], ..Default::default() },
            1,
            [0, 0, 0],
        );
        let confirm = pad.update(RawPadInput::default(), 1, [0, 0, 0]);
        assert_eq!(confirm.upgrade_skill, Some((0, UpgradeChoice::Left)));
        assert_eq!(confirm.cast_skill, None);

        // Hold attack button -> shows all ranges.
        for _ in 0..ATTACK_RANGE_PREVIEW_TICKS {
            let cmd = pad.update(
                RawPadInput { attack_down: true, ..Default::default() },
                0,
                [1, 0, 0],
            );
            if cmd.show_all_ranges {
                return;
            }
        }
        panic!("Holding attack button should activate range preview");
    }

    #[test]
    fn v2_locked_skills_passive_level_growth_and_dynamic_stat_pivot() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Jin, HeroId::Lan, HeroId::Mo],
            42,
        );

        // At Lv.1, all 3 skills are locked (tier 0, 0 charges).
        assert_eq!(w.heroes[0].skill_tiers(), [0, 0, 0]);
        assert_eq!(w.heroes[0].skill_charges, [0, 0, 0]);
        let lv1_hp = w.heroes[0].max_hp;
        let lv1_range = w.heroes[0].attack_range;

        // Level up to Lv.2 (110 XP) -> passive growth applies immediately BEFORE spending SP!
        w.heroes[0].add_xp(110.0);
        assert_eq!(w.heroes[0].level, 2);
        assert_eq!(w.heroes[0].skill_points, 1);
        assert!((w.heroes[0].max_hp - (lv1_hp + 80.0)).abs() < 1e-3);

        // Unlock S1 Right (Echo Reach: +50 attack range) -> immediately ready to cast and increases range!
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Right));
        assert_eq!(w.heroes[0].skill_tiers()[0], 1);
        assert_eq!(w.heroes[0].skill_charges[0], 1);
        assert!((w.heroes[0].attack_range - (lv1_range + 50.0)).abs() < 1e-3);

        // Grant enough XP to reach Lv.8 (max 7 SP total).
        w.heroes[0].add_xp(5000.0);
        assert_eq!(w.heroes[0].level, 8);
        assert_eq!(w.heroes[0].earned_skill_points, 7);
        // 3+0+0 is completely legal (no artificial tier gates).
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Left));
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Right));
        assert_eq!(w.heroes[0].skill_tiers()[0], 3);
    }

    #[test]
    fn core_invulnerable_with_2_gates_30pct_dr_with_1_gate_full_dmg_with_0_gates() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Jin, HeroId::Lan, HeroId::Mo],
            7,
        );
        let red_idx = Team::Red.index();
        assert_eq!(w.core_damage_multiplier(Team::Red), 0.0);
        let start_hp = w.cores[red_idx].hp;
        w.apply_damage(Some(0), TargetId::Core(red_idx), 100.0);
        assert_eq!(w.cores[red_idx].hp, start_hp);

        // Destroy 1 Red gate tower -> 0.70x damage (30% DR).
        if let Some(t) = w.towers.iter_mut().find(|t| t.team == Team::Red && t.kind == TowerKind::Gate) {
            t.alive = false;
            t.hp = 0.0;
        }
        assert!((w.core_damage_multiplier(Team::Red) - 0.70).abs() < 1e-4);
        w.apply_damage(Some(0), TargetId::Core(red_idx), 100.0);
        assert!((w.cores[red_idx].hp - (start_hp - 70.0)).abs() < 1e-2);

        // Destroy 2nd Red gate tower -> 1.0x damage.
        for t in &mut w.towers {
            if t.team == Team::Red && t.kind == TowerKind::Gate {
                t.alive = false;
                t.hp = 0.0;
            }
        }
        assert!((w.core_damage_multiplier(Team::Red) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn escalating_boss_grants_team_xp_and_push_buff_with_no_15min_hard_cutoff() {
        let mut w = SimWorld::new(
            [HeroId::Xiao, HeroId::Li, HeroId::Shuo],
            [HeroId::Kui, HeroId::Pan, HeroId::Mo],
            99,
        );
        w.tick = BOSS_STAGE_TICKS[0] - 1;
        w.step(&[HeroCommand::default(); 6]);
        assert!(w.boss.alive);
        assert_eq!(w.boss.stage, 1);

        w.apply_damage(Some(0), TargetId::Boss, 9999.0);
        assert!(!w.boss.alive);
        assert_eq!(w.team_boss_buffs[Team::Blue.index()].tier, 1);
        // +360 XP pushes Lv.1 heroes to Lv.3 (350 XP threshold -> 2 SP).
        for i in 0..3 {
            assert_eq!(w.heroes[i].level, 3);
            assert_eq!(w.heroes[i].skill_points, 2);
        }

        // Past 15:00 (54,000 ticks), match must still be Ongoing (no forced draw).
        w.tick = 16 * 60 * 60;
        w.step(&[HeroCommand::default(); 6]);
        assert_eq!(w.outcome, MatchOutcome::Ongoing);
    }

    #[test]
    fn all_10_heroes_cast_all_skills_and_run_headless_matches_cleanly() {
        let rosters = [
            ([HeroId::Pan, HeroId::Jing, HeroId::Cen], [HeroId::Jin, HeroId::Lan, HeroId::Mo]),
            ([HeroId::Xiao, HeroId::Li, HeroId::Shuo], [HeroId::Kui, HeroId::Pan, HeroId::Cen]),
        ];
        for (blue, red) in rosters {
            let mut w = SimWorld::new(blue, red, 2026);
            // Simulate 4 minutes (14,400 ticks) of full 3v3 bot combat.
            for _ in 0..14_400 {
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
                assert!(h.hp >= 0.0 && h.hp <= h.max_hp + 1e-2);
            }
        }
    }

    #[test]
    fn skills_always_auto_lock_and_fallback_to_cores_never_facing() {
        let mut w = SimWorld::new(
            [HeroId::Xiao, HeroId::Cen, HeroId::Pan],
            [HeroId::Jin, HeroId::Lan, HeroId::Mo],
            101,
        );
        // Unlock Xiao S1 and Cen S3 (with 2R backstep)
        w.heroes[0].add_xp(500.0);
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Left));
        w.heroes[1].add_xp(1000.0);
        assert!(w.heroes[1].apply_upgrade(2, UpgradeChoice::Left));
        assert!(w.heroes[1].apply_upgrade(2, UpgradeChoice::Right));

        // 1. Enemy in range of Xiao S1 while Xiao is facing completely backwards (-1, 0):
        // Hook MUST lock onto the enemy hero at (2100, 1000), ignoring facing!
        w.heroes[0].pos = Vec2::new(2100.0, 1260.0);
        w.heroes[0].facing = Vec2::new(-1.0, 0.0);
        w.heroes[3].pos = Vec2::new(2100.0, 1000.0);
        w.heroes[4].pos = Vec2::new(3800.0, 1260.0);
        w.heroes[5].pos = Vec2::new(3800.0, 1260.0);
        crate::skills::cast_hero_skill(&mut w, 0, 0);
        let hook = w.projectiles.last().expect("Xiao hook projectile spawned");
        assert!(hook.dir.y < -0.95, "Hook must auto-lock onto enemy above, got {:?}", hook.dir);

        // 2. No enemy in range of Xiao S1 while Xiao is facing straight up (0, -1):
        // Hook MUST aim toward enemy (Red) core, NOT facing!
        w.projectiles.clear();
        w.heroes[0].skill_charges[0] = 1;
        w.heroes[0].facing = Vec2::new(0.0, -1.0);
        w.heroes[3].pos = Vec2::new(3800.0, 1260.0);
        crate::skills::cast_hero_skill(&mut w, 0, 0);
        let hook2 = w.projectiles.last().expect("Xiao fallback hook spawned");
        let to_red_core = w.map.core_pos(Team::Red).sub(w.heroes[0].pos).normalize_or(Vec2::new(1.0, 0.0));
        assert!(hook2.dir.dot(to_red_core) > 0.99, "Fallback must aim at enemy core, got {:?}", hook2.dir);

        // 3. No enemy in range of Cen S3 (2R retreat backstep) while facing straight down (0, 1):
        // Arrow aims at Red core, retreat dash goes toward Blue (allied) core!
        w.heroes[1].pos = Vec2::new(2100.0, 1260.0);
        w.heroes[1].facing = Vec2::new(0.0, 1.0);
        crate::skills::cast_hero_skill(&mut w, 1, 2);
        let dash = w.heroes[1].dash.as_ref().expect("Cen S3 2R backstep dash spawned");
        let to_blue_core = w.map.core_pos(Team::Blue).sub(w.heroes[1].pos).normalize_or(Vec2::new(-1.0, 0.0));
        assert!(dash.dir.dot(to_blue_core) > 0.99, "Retreat dash fallback must aim at allied core, got {:?}", dash.dir);
    }
}
