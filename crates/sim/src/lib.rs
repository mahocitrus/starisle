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

        // Level up to Lv.2 (220 XP) -> passive growth applies immediately BEFORE spending SP!
        w.heroes[0].add_xp(220.0);
        assert_eq!(w.heroes[0].level, 2);
        assert_eq!(w.heroes[0].skill_points, 1);
        assert!((w.heroes[0].max_hp - (lv1_hp + 80.0)).abs() < 1e-3);

        // Unlock S1 Right (Echo Reach: +50 attack range) -> immediately ready to cast and increases range!
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Right));
        assert_eq!(w.heroes[0].skill_tiers()[0], 1);
        assert_eq!(w.heroes[0].skill_charges[0], 1);
        assert!((w.heroes[0].attack_range - (lv1_range + 50.0)).abs() < 1e-3);

        // Grant enough XP to reach Lv.8 (max 7 SP total).
        w.heroes[0].add_xp(7000.0);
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
        // +360 XP pushes Lv.1 heroes to Lv.2 (220 XP threshold -> 1 SP).
        for i in 0..3 {
            assert_eq!(w.heroes[i].level, 2);
            assert_eq!(w.heroes[i].skill_points, 1);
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
        w.heroes[0].add_xp(650.0);
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Left));
        w.heroes[1].add_xp(1300.0);
        assert!(w.heroes[1].apply_upgrade(2, UpgradeChoice::Left));
        assert!(w.heroes[1].apply_upgrade(2, UpgradeChoice::Right));

        // 1. Enemy in range of Xiao S1 while Xiao is facing completely backwards (-1, 0):
        // Hook MUST lock onto the enemy hero at (2100, 1000), ignoring facing!
        let cx = w.map.width * 0.5;
        let cy = w.map.height * 0.5;
        w.heroes[0].pos = Vec2::new(cx, cy);
        w.heroes[0].facing = Vec2::new(-1.0, 0.0);
        w.heroes[3].pos = Vec2::new(cx, cy - 260.0);
        w.heroes[4].pos = Vec2::new(w.map.width - 300.0, cy);
        w.heroes[5].pos = Vec2::new(w.map.width - 300.0, cy);
        crate::skills::cast_hero_skill(&mut w, 0, 0);
        let hook = w.projectiles.last().expect("Xiao hook projectile spawned");
        assert!(hook.dir.y < -0.95, "Hook must auto-lock onto enemy above, got {:?}", hook.dir);

        // 2. No enemy in range of Xiao S1 while Xiao is facing straight up (0, -1):
        // Hook MUST aim toward enemy (Red) core, NOT facing!
        w.projectiles.clear();
        w.heroes[0].skill_charges[0] = 1;
        w.heroes[0].facing = Vec2::new(0.0, -1.0);
        w.heroes[3].pos = Vec2::new(w.map.width - 300.0, cy);
        crate::skills::cast_hero_skill(&mut w, 0, 0);
        let hook2 = w.projectiles.last().expect("Xiao fallback hook spawned");
        let to_red_core = w.map.core_pos(Team::Red).sub(w.heroes[0].pos).normalize_or(Vec2::new(1.0, 0.0));
        assert!(hook2.dir.dot(to_red_core) > 0.99, "Fallback must aim at enemy core, got {:?}", hook2.dir);

        // 3. No enemy in range of Cen S3 (2R retreat backstep) while facing straight down (0, 1):
        // Arrow aims at Red core, retreat dash goes toward Blue (allied) core!
        w.heroes[1].pos = Vec2::new(cx, cy);
        w.heroes[1].facing = Vec2::new(0.0, 1.0);
        crate::skills::cast_hero_skill(&mut w, 1, 2);
        let dash = w.heroes[1].dash.as_ref().expect("Cen S3 2R backstep dash spawned");
        let to_blue_core = w.map.core_pos(Team::Blue).sub(w.heroes[1].pos).normalize_or(Vec2::new(-1.0, 0.0));
        assert!(dash.dir.dot(to_blue_core) > 0.99, "Retreat dash fallback must aim at allied core, got {:?}", dash.dir);
    }

    #[test]
    fn structures_immune_to_skill_targeting_damage_and_pierced_by_projectiles() {
        let mut w = SimWorld::new(
            [HeroId::Cen, HeroId::Jin, HeroId::Pan],
            [HeroId::Lan, HeroId::Mo, HeroId::Xiao],
            404,
        );
        // Unlock Cen S1 (projectile) and Jin S3 (telegraph AoE)
        w.heroes[0].add_xp(500.0);
        assert!(w.heroes[0].apply_upgrade(0, UpgradeChoice::Left));
        w.heroes[1].add_xp(500.0);
        assert!(w.heroes[1].apply_upgrade(2, UpgradeChoice::Left));

        // Pick a live Red tower
        let tower_idx = w
            .towers
            .iter()
            .position(|t| t.team == Team::Red && t.alive)
            .expect("live red tower");
        let tower_pos = w.towers[tower_idx].pos;
        let tower_hp_before = w.towers[tower_idx].hp;

        // Move all Red heroes far away and clear jungle camps so only the tower is nearby
        for hi in 3..6 {
            w.heroes[hi].pos = Vec2::new(w.map.width - 250.0, w.map.height * 0.5);
        }
        for c in &mut w.camps {
            c.alive = false;
        }

        // 1. Skill targeting ignores the tower even when standing right next to it (off-axis from enemy core):
        // Place Cen directly below the tower so tower is straight UP (0, -1), while enemy core is to the right.
        w.heroes[0].pos = Vec2::new(tower_pos.x, tower_pos.y + 180.0);
        w.heroes[0].facing = Vec2::new(0.0, -1.0);
        crate::skills::cast_hero_skill(&mut w, 0, 0);
        let arrow = &w.projectiles[1]; // center arrow of Cen S1 3-arrow fan
        let to_red_core = w.map.core_pos(Team::Red).sub(w.heroes[0].pos).normalize_or(Vec2::new(1.0, 0.0));
        assert!(
            arrow.dir.dot(to_red_core) > 0.99,
            "Skill must ignore nearby tower and fall back to enemy core, got {:?}",
            arrow.dir
        );

        // 2. Skill projectile passes straight through the tower without damaging it and hits an enemy hero behind it:
        w.projectiles.clear();
        w.heroes[0].skill_charges[0] = 1;
        w.heroes[0].pos = Vec2::new(tower_pos.x - 180.0, tower_pos.y);
        w.heroes[3].pos = Vec2::new(tower_pos.x + 180.0, tower_pos.y);
        let enemy_hp_before = w.heroes[3].hp;
        crate::skills::cast_hero_skill(&mut w, 0, 0);
        // Step enough ticks for arrow to traverse 360px through the tower into hero 3
        w.tick = 200; // past opening 2s muster gate
        for _ in 0..45 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert!(
            (w.towers[tower_idx].hp - tower_hp_before).abs() < 1e-3,
            "Tower must take 0 damage from skill projectile (before={}, after={})",
            tower_hp_before,
            w.towers[tower_idx].hp
        );
        assert!(
            w.heroes[3].hp < enemy_hp_before,
            "Skill projectile must pass through tower and damage enemy hero behind it"
        );

        // 3. Skill AoE telegraph placed directly on the tower deals 0 damage to it:
        let tower_hp_before_aoe = w.towers[tower_idx].hp;
        w.heroes[1].pos = Vec2::new(tower_pos.x - 120.0, tower_pos.y);
        // Place enemy hero next to tower so Jin S3 lands right on the tower
        w.heroes[3].pos = Vec2::new(tower_pos.x + 10.0, tower_pos.y);
        let enemy_hp_before_aoe = w.heroes[3].hp;
        crate::skills::cast_hero_skill(&mut w, 1, 2);
        for _ in 0..40 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert!(
            (w.towers[tower_idx].hp - tower_hp_before_aoe).abs() < 1e-3,
            "Tower must take 0 damage from skill AoE telegraph"
        );
        assert!(
            w.heroes[3].hp < enemy_hp_before_aoe,
            "Skill AoE telegraph must still damage enemy hero next to tower"
        );

        // 4. Basic attacks still target and damage the tower:
        w.heroes[3].pos = Vec2::new(w.map.width - 250.0, w.map.height * 0.5);
        w.heroes[0].pos = Vec2::new(tower_pos.x - 160.0, tower_pos.y);
        w.heroes[0].attack_cd_ticks = 0;
        let tower_hp_before_aa = w.towers[tower_idx].hp;
        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].basic_attack = true;
        w.step(&cmds);
        assert!(
            w.towers[tower_idx].hp < tower_hp_before_aa,
            "Hero basic attack must still damage the tower"
        );
    }

    #[test]
    fn stat_modifiers_and_shields_stack_additively_never_overwrite() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Lan, HeroId::Cen],
            [HeroId::Li, HeroId::Jin, HeroId::Mo],
            777,
        );
        let base_ms = w.heroes[0].base_move_speed;
        // Two distinct speed boosts (+20% and +22%) stack additively to +42%, not max(1.20, 1.22).
        w.heroes[0].apply_stat_mod(1, crate::world::StatModKind::MoveSpeedPct, 0.20, 120);
        w.heroes[0].apply_stat_mod(2, crate::world::StatModKind::MoveSpeedPct, 0.22, 120);
        let ms_boosted = w.heroes[0].effective_move_speed();
        assert!(
            (ms_boosted - base_ms * 1.42).abs() < 0.5,
            "Expected additive +42% MS ({}), got {}",
            base_ms * 1.42,
            ms_boosted
        );

        // Adding a -35% slow subtracts from the net modifier: +0.20 + 0.22 - 0.35 = +0.07 -> 1.07x base.
        w.heroes[0].apply_stat_mod(3, crate::world::StatModKind::MoveSpeedPct, -0.35, 120);
        let ms_net = w.heroes[0].effective_move_speed();
        assert!(
            (ms_net - base_ms * 1.07).abs() < 0.5,
            "Expected net +7% MS ({}), got {}",
            base_ms * 1.07,
            ms_net
        );

        // Cleanse removes only negative MS modifiers, restoring +42%.
        w.heroes[0].cleanse_slows();
        assert!((w.heroes[0].effective_move_speed() - base_ms * 1.42).abs() < 0.5);

        // Shields add instead of overwriting.
        w.heroes[0].grant_shield(200.0, 180);
        w.heroes[0].grant_shield(150.0, 180);
        assert!(
            (w.heroes[0].shield - 350.0).abs() < 0.5,
            "Expected additive shield 350.0, got {}",
            w.heroes[0].shield
        );

        // Damage reduction and vulnerability both stack additively.
        w.heroes[3].apply_stat_mod(10, crate::world::StatModKind::DamageReductionPct, 0.25, 120);
        w.heroes[3].apply_stat_mod(11, crate::world::StatModKind::DamageReductionPct, 0.30, 120);
        w.heroes[3].apply_stat_mod(12, crate::world::StatModKind::DamageTakenPct, 0.20, 120);
        w.heroes[3].apply_stat_mod(13, crate::world::StatModKind::DamageTakenPct, 0.25, 120);
        let hp_before = w.heroes[3].hp;
        // Net: raw 100 * (1 + 0.45) * (1 - 0.55) = 100 * 1.45 * 0.45 = 65.25
        let dealt = w.apply_damage(Some(0), TargetId::Hero(3), 100.0);
        assert!(
            (dealt - 65.25).abs() < 0.5 && (hp_before - w.heroes[3].hp - 65.25).abs() < 0.5,
            "Expected additive DR+Vuln damage 65.25, got {}",
            dealt
        );
    }

    #[test]
    fn basic_attack_persists_until_target_changes() {
        let mut w = SimWorld::new(
            [HeroId::Cen, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Pan, HeroId::Mo],
            909,
        );
        // Move past the 2-second opening muster gate
        w.tick = 150;
        let p = Vec2::new(2800.0, 1680.0);
        w.heroes[0].pos = p;
        // Put enemy Li (max_hp 840) inside Cen's attack range (230)
        w.heroes[3].pos = Vec2::new(p.x + 150.0, p.y);
        // Put higher max_hp enemy Pan (max_hp 960) outside range initially
        w.heroes[4].pos = Vec2::new(p.x + 600.0, p.y);
        w.heroes[5].pos = Vec2::new(p.x + 900.0, p.y);
        w.heroes[1].pos = Vec2::new(400.0, 400.0);
        w.heroes[2].pos = Vec2::new(400.0, 500.0);

        let hp0 = w.heroes[3].hp;
        // Press basic attack ONCE
        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].basic_attack = true;
        w.step(&cmds);
        let hp_after_first = w.heroes[3].hp;
        assert!(hp_after_first < hp0, "First tap should immediately deal basic attack damage");
        assert_eq!(w.heroes[0].auto_attack_target, Some(TargetId::Hero(3)));

        // Without pressing basic attack again, step through one full attack cooldown + 2 ticks
        let cd = w.heroes[0].attack_cd_ticks as usize + 2;
        for _ in 0..cd {
            w.step(&[HeroCommand::default(); 6]);
        }
        let hp_after_second = w.heroes[3].hp;
        assert!(
            hp_after_second < hp_after_first,
            "Should automatically keep attacking same target after cooldown without re-pressing Attack"
        );

        // Now higher max_hp enemy Pan enters range -> target switches from Hero(3) to Hero(4)
        w.heroes[4].pos = Vec2::new(p.x + 140.0, p.y);
        let pan_hp_before = w.heroes[4].hp;
        w.step(&[HeroCommand::default(); 6]);
        assert_eq!(
            w.heroes[0].auto_attack_target, None,
            "Continuous basic attack must stop automatically when target switches"
        );
        // Wait a full cooldown; Pan must NOT be attacked until player presses Attack again
        for _ in 0..70 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert!(
            (w.heroes[4].hp - pan_hp_before).abs() < 1e-3,
            "New target must not be auto-attacked after target switch without pressing Attack"
        );
    }

    #[test]
    fn five_minute_match_pacing_stays_below_lv7() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Jin, HeroId::Lan, HeroId::Mo],
            2026,
        );
        // Simulate exactly 5 minutes (18,000 ticks at 60 Hz)
        for _ in 0..(5 * 60 * 60) {
            if w.outcome != MatchOutcome::Ongoing {
                break;
            }
            let mut cmds = [HeroCommand::default(); 6];
            for i in 0..6 {
                cmds[i] = decide_bot_command(&w, i);
            }
            w.step(&cmds);
        }
        let max_lvl = w.heroes.iter().map(|h| h.level).max().unwrap_or(1);
        let avg_lvl = w.average_hero_level();
        eprintln!(
            "5:00 pacing check -> levels: {:?}, avg: {:.2}, max: {}",
            w.heroes.iter().map(|h| h.level).collect::<Vec<_>>(),
            avg_lvl,
            max_lvl
        );
        assert!(
            max_lvl <= 6,
            "No hero should hit Lv.7+ before 5:00 (got max Lv.{}, avg {:.2})",
            max_lvl,
            avg_lvl
        );
        assert!(
            avg_lvl >= 3.0 && avg_lvl <= 5.5,
            "5:00 average level should be in [3.0, 5.5], got {:.2}",
            avg_lvl
        );
    }

    #[test]
    fn bot_and_analog_stick_movement_strictly_quantized_to_8_directions() {
        let is_8_dir_or_zero = |v: Vec2| -> bool {
            if v.len_sq() < 1e-6 {
                return true;
            }
            let d = core::f32::consts::FRAC_1_SQRT_2;
            let dirs = [
                Vec2::new(1.0, 0.0),
                Vec2::new(d, d),
                Vec2::new(0.0, 1.0),
                Vec2::new(-d, d),
                Vec2::new(-1.0, 0.0),
                Vec2::new(-d, -d),
                Vec2::new(0.0, -1.0),
                Vec2::new(d, -d),
            ];
            dirs.iter().any(|u| u.dist(v) < 1e-4)
        };

        // 1. Analog stick inputs via InputStateMachine are snapped to exact 8 directions
        let mut sm = PadInputProcessor::default();
        for &(mx, my) in &[(0.85, 0.20), (0.60, 0.70), (-0.30, 0.90), (-0.75, -0.55), (0.15, -0.95)] {
            let raw = RawPadInput { move_x: mx, move_y: my, ..Default::default() };
            let cmd = sm.update(raw, 0, [1, 1, 1]);
            assert!(is_8_dir_or_zero(cmd.move_dir), "Analog stick ({}, {}) not 8-dir: {:?}", mx, my, cmd.move_dir);
        }

        // 2. Direct arbitrary move_dir passed into SimWorld::step still moves hero strictly in 8 directions
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Jin, HeroId::Lan, HeroId::Mo],
            555,
        );
        w.tick = 200; // past muster gate
        let start = Vec2::new(w.map.width * 0.5, w.map.height * 0.5);
        w.heroes[0].pos = start;
        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].move_dir = Vec2::new(0.92, 0.38); // arbitrary ~22.5 deg angle
        w.step(&cmds);
        let delta = w.heroes[0].pos.sub(start).normalize_or(Vec2::ZERO);
        assert!(is_8_dir_or_zero(delta), "World hero movement must be 8-dir, got {:?}", delta);

        // 3. All bots output strictly 8-dir (or zero) movement across active ticks
        for _ in 0..300 {
            let mut bcmds = [HeroCommand::default(); 6];
            for i in 0..6 {
                bcmds[i] = decide_bot_command(&w, i);
                assert!(is_8_dir_or_zero(bcmds[i].move_dir), "Bot {} emitted non-8-dir {:?}", i, bcmds[i].move_dir);
            }
            w.step(&bcmds);
        }
    }

    #[test]
    fn pierce_one_projectile_pierces_minion_when_indices_shift() {
        use crate::map::Lane;
        use crate::world::{Minion, MinionKind, Projectile};

        let make_minion = |team: Team, pos: Vec2, hp: f32| Minion {
            team,
            lane: Lane::Top,
            kind: MinionKind::Melee,
            waypoint_idx: 0,
            pos,
            max_hp: 420.0,
            hp,
            shield: 0.0,
            radius: 14.0,
            attack_range: 62.0,
            attack_damage: 0.0,
            move_speed: 0.0,
            xp_value: 35.0,
            attack_cd_ticks: 999,
            alive: true,
        };

        // Case 1: An earlier minion (index 0) dies on the same tick a pierce-1 projectile hits minion 1.
        // Without remapping projectile.hit_targets, minion 1 shifts to index 0 and gets hit twice,
        // consuming pierce_left and destroying the arrow before it can reach the target behind it.
        let mut w = SimWorld::new(
            [HeroId::Cen, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Pan, HeroId::Mo],
            707,
        );
        w.tick = 150;
        let base = Vec2::new(2200.0, 1680.0);
        w.heroes[0].pos = base;
        for hi in 1..6 {
            w.heroes[hi].pos = Vec2::new(400.0, 400.0 + hi as f32 * 50.0);
        }
        w.heroes[3].pos = Vec2::new(base.x + 120.0, base.y);
        let hero_hp0 = w.heroes[3].hp;

        // Index 0: unrelated dying minion; Index 1: surviving enemy minion in front of enemy hero
        w.minions.push(make_minion(Team::Red, Vec2::new(1000.0, 1000.0), 1.0));
        w.minions.push(make_minion(Team::Red, Vec2::new(base.x + 50.0, base.y), 420.0));

        w.projectiles.push(Projectile {
            owner: 0,
            team: Team::Blue,
            pos: Vec2::new(base.x + 25.0, base.y),
            dir: Vec2::new(1.0, 0.0),
            speed: 760.0,
            radius: 10.0,
            remaining_dist: 350.0,
            traveled_dist: 0.0,
            damage: 65.0,
            pierce_left: 1,
            wall_pierce: false,
            hero_only: false,
            slow_ticks: 0,
            slow_factor: 1.0,
            knockback: 0.0,
            wall_slam_stun_ticks: 0,
            wall_slam_bonus_dmg: 0.0,
            hook_pull_target: false,
            hook_pull_self: false,
            hook_shield_amount: 0.0,
            apply_frost_stack: false,
            shatter_pct_max_hp: 0.0,
            heal_allies_passed: 0.0,
            distance_bonus_max: 0.0,
            cen_arrow_stack: false,
            spawn_laser_trail: false,
            hit_targets: Vec::new(),
        });

        // Tick 1: arrow hits minion 1 (still inside its hitbox); also mark minion 0 dead before retain
        w.minions[0].alive = false;
        w.step(&[HeroCommand::default(); 6]);
        assert_eq!(w.minions.len(), 1, "Dead minion 0 should be removed");
        assert!((w.minions[0].hp - 355.0).abs() < 1e-2, "Minion should take 65 dmg once, got hp {}", w.minions[0].hp);

        // Step remaining ticks for arrow to clear minion and hit enemy hero behind it
        for _ in 0..12 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert!(
            (w.minions[0].hp - 355.0).abs() < 1e-2,
            "Pierced minion must NOT be hit a second time after index shift (hp {})",
            w.minions[0].hp
        );
        assert!(
            w.heroes[3].hp < hero_hp0 - 60.0,
            "Pierce-1 projectile must pierce the minion and hit the hero behind it (hero hp {} vs {})",
            w.heroes[3].hp,
            hero_hp0
        );

        // Case 2: First minion dies on hit and second minion shifts into index 0.
        // The shifted second minion must NOT be skipped.
        w.minions.clear();
        w.projectiles.clear();
        w.heroes[3].pos = Vec2::new(400.0, 550.0);
        w.minions.push(make_minion(Team::Red, Vec2::new(base.x + 40.0, base.y), 50.0));
        w.minions.push(make_minion(Team::Red, Vec2::new(base.x + 100.0, base.y), 420.0));
        w.projectiles.push(Projectile {
            owner: 0,
            team: Team::Blue,
            pos: Vec2::new(base.x + 15.0, base.y),
            dir: Vec2::new(1.0, 0.0),
            speed: 760.0,
            radius: 10.0,
            remaining_dist: 300.0,
            traveled_dist: 0.0,
            damage: 65.0,
            pierce_left: 1,
            wall_pierce: false,
            hero_only: false,
            slow_ticks: 0,
            slow_factor: 1.0,
            knockback: 0.0,
            wall_slam_stun_ticks: 0,
            wall_slam_bonus_dmg: 0.0,
            hook_pull_target: false,
            hook_pull_self: false,
            hook_shield_amount: 0.0,
            apply_frost_stack: false,
            shatter_pct_max_hp: 0.0,
            heal_allies_passed: 0.0,
            distance_bonus_max: 0.0,
            cen_arrow_stack: false,
            spawn_laser_trail: false,
            hit_targets: Vec::new(),
        });
        for _ in 0..15 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert_eq!(w.minions.len(), 1, "First minion should have died");
        assert!(
            (w.minions[0].hp - 355.0).abs() < 1e-2,
            "Second minion shifting into index 0 must still be hit (hp {})",
            w.minions[0].hp
        );
    }

    #[test]
    fn skill_upgrade_works_while_dead() {
        let mut w = SimWorld::new(
            [HeroId::Cen, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Pan, HeroId::Mo],
            808,
        );
        w.heroes[0].grant_skill_point();
        w.heroes[0].alive = false;
        w.heroes[0].hp = 0.0;
        w.heroes[0].respawn_ticks = 180;
        let sp_before = w.heroes[0].skill_points;
        assert!(sp_before >= 1, "Hero should have at least 1 skill point");
        assert_eq!(w.heroes[0].upgrades[0].tier, 0);

        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].upgrade_skill = Some((0, UpgradeChoice::Left));
        w.step(&cmds);

        assert!(!w.heroes[0].alive, "Upgrading while dead must not revive the hero");
        assert_eq!(w.heroes[0].hp, 0.0, "Dead hero HP must remain 0 after upgrade");
        assert_eq!(w.heroes[0].upgrades[0].tier, 1, "Skill upgrade must apply while dead");
        assert_eq!(w.heroes[0].skill_points, sp_before - 1);
    }

    #[test]
    fn pan_shield_no_double_scaling_and_lan_overheal_shield_additive() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Lan, HeroId::Cen],
            [HeroId::Li, HeroId::Pan, HeroId::Mo],
            919,
        );
        w.tick = 200;
        let p = Vec2::new(2200.0, 1680.0);
        w.heroes[0].pos = p;
        w.heroes[1].pos = Vec2::new(p.x + 60.0, p.y);
        // Unlock Pan S2 Lv.1 and give elevated heal_shield_power to expose any double-scaling
        w.heroes[0].grant_skill_point();
        assert!(w.heroes[0].apply_upgrade(1, UpgradeChoice::Left));
        w.heroes[0].stats.heal_shield_power = 1.5;
        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].cast_skill = Some(1);
        w.step(&cmds);
        // Base 160 * 1.5 = 240 (NOT 160 * 1.5 * 1.5 = 360)
        assert!(
            (w.heroes[0].shield - 240.0).abs() < 1.0,
            "Pan S2 shield should scale once with heal_shield_power (expected ~240, got {})",
            w.heroes[0].shield
        );

        // Lan overheal-to-shield must stack additively onto Pan's existing shield
        let shield_before = w.heroes[0].shield;
        w.heroes[0].hp = w.heroes[0].max_hp;
        w.heal_allies_in_radius(1, Team::Blue, p, 220.0, 100.0, true);
        assert!(
            w.heroes[0].shield > shield_before + 90.0,
            "Lan overheal shield must add onto existing shield (before {}, after {})",
            shield_before,
            w.heroes[0].shield
        );
    }

    #[test]
    fn kui_turret_lv3l_every_3rd_shot_pierces_in_beam_line() {
        use crate::world::{Summon, SummonKind};

        let mut w = SimWorld::new(
            [HeroId::Kui, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Cen, HeroId::Mo],
            929,
        );
        w.tick = 200;
        let base = Vec2::new(2200.0, 1680.0);
        for hi in 0..6 {
            w.heroes[hi].pos = Vec2::new(400.0, 400.0 + hi as f32 * 50.0);
        }
        // Two enemy heroes lined up in front of Kui's Lv.3L beam turret
        w.heroes[3].pos = Vec2::new(base.x + 120.0, base.y);
        w.heroes[4].pos = Vec2::new(base.x + 240.0, base.y);
        let hp3_before = w.heroes[3].hp;
        let hp4_before = w.heroes[4].hp;

        w.summons.push(Summon {
            owner: 0,
            team: Team::Blue,
            kind: SummonKind::Turret,
            pos: base,
            max_hp: 400.0,
            hp: 400.0,
            radius: 17.0,
            remaining_ticks: 600,
            attack_cd_ticks: 0,
            shot_count: 2, // Next shot is #3 -> 180% piercing beam!
            range: 360.0,
            damage: 50.0,
            move_speed: 0.0,
            beam_every_3rd: true,
            slow_on_hit: false,
            structure_mult: 1.0,
            split_on_death: false,
            oil_slick_on_death: false,
            alive: true,
        });

        w.step(&[HeroCommand::default(); 6]);
        assert!(
            w.heroes[3].hp < hp3_before - 80.0 && w.heroes[4].hp < hp4_before - 80.0,
            "Kui Lv.3L 3rd-shot beam must pierce and damage both lined-up enemies (hp3 {}->{}, hp4 {}->{})",
            hp3_before, w.heroes[3].hp, hp4_before, w.heroes[4].hp
        );
    }

    #[test]
    fn lan_s2_hot_overheal_converts_to_shield_and_kui_barrage_scales_with_summon_mult() {
        let mut w = SimWorld::new(
            [HeroId::Lan, HeroId::Kui, HeroId::Pan],
            [HeroId::Li, HeroId::Cen, HeroId::Mo],
            937,
        );
        w.tick = 200;
        let p = Vec2::new(2200.0, 1680.0);
        w.heroes[0].pos = p;
        w.heroes[2].pos = Vec2::new(p.x + 50.0, p.y);
        // Lan S2: 1L -> 2R (HoT, non-burst) -> 3L (Overheal)
        for _ in 0..3 { w.heroes[0].grant_skill_point(); }
        assert!(w.heroes[0].apply_upgrade(1, UpgradeChoice::Left));
        assert!(w.heroes[0].apply_upgrade(1, UpgradeChoice::Right));
        assert!(w.heroes[0].apply_upgrade(1, UpgradeChoice::Left));
        w.heroes[2].hp = w.heroes[2].max_hp;
        w.heroes[2].shield = 0.0;

        let mut cmds = [HeroCommand::default(); 6];
        cmds[0].cast_skill = Some(1);
        w.step(&cmds);
        let shield_after_initial = w.heroes[2].shield;
        assert!(shield_after_initial > 50.0, "Initial tick should overheal to shield");
        // Advance 30 ticks so HoT ticks at least twice and converts overheal to shield
        for _ in 0..30 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert!(
            w.heroes[2].shield > shield_after_initial + 15.0,
            "Lan S2 HoT zone with Lv.3L Overheal must convert HoT overflow to shield ({} -> {})",
            shield_after_initial,
            w.heroes[2].shield
        );

        // Kui S3 Lv.1R (+25% summon dmg) + Lv.3L (Barrage) must scale Barrage projectile damage
        let mut w2 = SimWorld::new(
            [HeroId::Kui, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Cen, HeroId::Mo],
            941,
        );
        w2.tick = 200;
        let kpos = Vec2::new(2200.0, 1480.0);
        w2.heroes[0].pos = kpos;
        w2.heroes[3].pos = Vec2::new(kpos.x + 150.0, kpos.y);
        for _ in 0..4 { w2.heroes[0].grant_skill_point(); }
        assert!(w2.heroes[0].apply_upgrade(0, UpgradeChoice::Left)); // unlock S1 turret
        assert!(w2.heroes[0].apply_upgrade(2, UpgradeChoice::Right)); // S3 1R: +25% summon dmg
        assert!(w2.heroes[0].apply_upgrade(2, UpgradeChoice::Left));  // S3 2L
        assert!(w2.heroes[0].apply_upgrade(2, UpgradeChoice::Left));  // S3 3L: Barrage
        let mut c2 = [HeroCommand::default(); 6];
        c2[0].cast_skill = Some(0);
        w2.step(&c2);
        c2[0].cast_skill = Some(2);
        w2.step(&c2);
        let max_proj_dmg = w2.projectiles.iter().map(|pr| pr.damage).fold(0.0f32, f32::max);
        // Expected: 52.0 * 1.15 * 1.25 = 74.75 (without summon_tower_mult it would be 59.8)
        assert!(
            max_proj_dmg > 70.0,
            "Kui S3 Lv.3L Barrage must include summon_tower_mult (expected ~74.75, got {})",
            max_proj_dmg
        );
    }

    #[test]
    fn pan_s3_reset_triggers_on_nearby_assist_and_death_clears_transient_buffs() {
        let mut w = SimWorld::new(
            [HeroId::Pan, HeroId::Cen, HeroId::Lan],
            [HeroId::Li, HeroId::Jin, HeroId::Mo],
            947,
        );
        w.tick = 200;
        let p = Vec2::new(2200.0, 1680.0);
        w.heroes[0].pos = p;
        w.heroes[1].pos = Vec2::new(p.x + 40.0, p.y);
        w.heroes[3].pos = Vec2::new(p.x + 120.0, p.y);

        // Give Pan S3 Lv.3R (Reset on takedown), put S3 on cooldown, and lower Pan HP
        for _ in 0..3 { w.heroes[0].grant_skill_point(); }
        assert!(w.heroes[0].apply_upgrade(2, UpgradeChoice::Left));
        assert!(w.heroes[0].apply_upgrade(2, UpgradeChoice::Left));
        assert!(w.heroes[0].apply_upgrade(2, UpgradeChoice::Right));
        w.heroes[0].skill_charges[2] = 0;
        w.heroes[0].skill_cd_ticks[2] = 300;
        w.heroes[0].hp = w.heroes[0].max_hp * 0.5;
        let hp_before = w.heroes[0].hp;

        // Give victim transient buffs/CC to verify handle_hero_death clears them
        w.heroes[3].root_ticks = 90;
        w.heroes[3].shield_cc_immune = true;
        w.heroes[3].return_dash_ticks = 120;

        // Teammate Cen (idx 1) gets the killing blow while Pan is nearby
        w.apply_damage(Some(1), TargetId::Hero(3), 9999.0);
        assert!(!w.heroes[3].alive);
        assert_eq!(w.heroes[3].root_ticks, 0, "Death must clear root_ticks");
        assert!(!w.heroes[3].shield_cc_immune, "Death must clear shield_cc_immune");
        assert_eq!(w.heroes[3].return_dash_ticks, 0, "Death must clear return_dash_ticks");
        assert_eq!(
            w.heroes[0].skill_charges[2], w.heroes[0].skill_max_charges[2],
            "Pan S3 Lv.3R must reset on nearby assist takedown"
        );
        assert_eq!(w.heroes[0].skill_cd_ticks[2], 0);
        assert!(w.heroes[0].hp > hp_before + 100.0, "Pan S3 Lv.3R must heal 15% max HP on takedown");
    }

    #[test]
    fn bot_builds_are_symmetric_between_blue_and_red_slots() {
        let team = [HeroId::Pan, HeroId::Jing, HeroId::Cen];
        let mut w = SimWorld::new(team, team, 953);
        w.tick = 200;
        for hi in 0..6 {
            w.heroes[hi].grant_skill_point();
        }
        for slot in 0..3 {
            let blue_cmd = decide_bot_command(&w, slot);
            let red_cmd = decide_bot_command(&w, slot + 3);
            assert_eq!(
                blue_cmd.upgrade_skill, red_cmd.upgrade_skill,
                "Blue slot {} and Red slot {} must pick symmetric skill upgrades",
                slot, slot
            );
        }
    }

    #[test]
    fn jin_s2_lv3r_natural_expiry_blast_matches_recast_radius() {
        let mut w = SimWorld::new(
            [HeroId::Jin, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Cen, HeroId::Mo],
            961,
        );
        w.tick = 201; // not divisible by 15
        let p = Vec2::new(2200.0, 1680.0);
        w.heroes[0].pos = p;
        // Place enemy outside aura (170 + 21 = 191) but inside blast (200 + 21 = 221)
        w.heroes[3].pos = Vec2::new(p.x + 205.0, p.y);
        w.heroes[0].furnace_ticks = 1;
        w.heroes[0].furnace_radius = 170.0;
        w.heroes[0].furnace_dps = 55.0;
        w.heroes[0].furnace_detonate = true;
        let hp_before = w.heroes[3].hp;

        w.step(&[HeroCommand::default(); 6]);
        assert!(
            w.heroes[3].hp <= hp_before - 200.0,
            "Jin S2 natural expiry blast must hit enemies in radius+30 (hp {} -> {})",
            hp_before,
            w.heroes[3].hp
        );
    }

    #[test]
    fn map_mechanics_speed_pad_healing_orb_homeguard_bounty_boss_telegraph_and_tower_momentum() {
        let mut w = SimWorld::new(
            [HeroId::Cen, HeroId::Pan, HeroId::Lan],
            [HeroId::Li, HeroId::Jin, HeroId::Mo],
            971,
        );
        w.tick = 200;

        // 1. Wind Speed Pad grants +25% MS boost and goes on personal cooldown
        let pad = w.map.speed_pads()[0];
        w.heroes[1].stat_mods.clear();
        let base_ms = w.heroes[1].effective_move_speed();
        w.heroes[1].pos = pad.pos;
        w.step(&[HeroCommand::default(); 6]);
        assert!(
            w.heroes[1].effective_move_speed() > base_ms * 1.20,
            "Stepping on Wind Speed Pad must boost move speed"
        );
        assert!(w.heroes[1].speed_pad_cd_ticks > 300);

        // 3. Contested Lane Healing Orb restores 22% max HP and cleanses slows
        w.healing_orbs[0].alive = true;
        w.healing_orbs[0].respawn_ticks = 0;
        w.heroes[2].pos = w.healing_orbs[0].pos;
        w.heroes[2].hp = w.heroes[2].max_hp * 0.5;
        w.heroes[2].apply_stat_mod(999, crate::world::StatModKind::MoveSpeedPct, -0.35, 120);
        let hp_before = w.heroes[2].hp;
        w.step(&[HeroCommand::default(); 6]);
        assert!(!w.healing_orbs[0].alive, "Picked-up Healing Orb must enter respawn");
        assert!(
            w.heroes[2].hp >= hp_before + w.heroes[2].max_hp * 0.20,
            "Healing Orb must restore ~22% max HP"
        );
        assert_eq!(w.heroes[2].slow_ticks, 0, "Healing Orb must cleanse slows");

        // 4. Fountain Homeguard grants MS boost and breaks immediately on combat
        w.heroes[0].pos = w.map.fountain_pos(Team::Blue);
        w.heroes[0].stat_mods.clear();
        let ms_no_hg = w.heroes[0].effective_move_speed();
        w.step(&[HeroCommand::default(); 6]);
        assert!(
            w.heroes[0].effective_move_speed() > ms_no_hg * 1.35,
            "Fountain Homeguard must boost move speed"
        );
        w.apply_damage(Some(0), TargetId::Hero(4), 20.0);
        assert!(
            (w.heroes[0].effective_move_speed() - ms_no_hg).abs() < 1.0,
            "Homeguard must immediately break upon dealing combat damage"
        );

        // 5. Kill-streak Shutdown Bounty awards bonus XP
        w.heroes[4].kill_streak = 4;
        w.heroes[4].level = 1;
        let xp_before = w.heroes[0].xp;
        w.apply_damage(Some(0), TargetId::Hero(4), 9999.0);
        // Base Lv.1 kill XP = 155, shutdown bonus for streak 4 = +70 -> >= 225
        assert!(
            w.heroes[0].xp >= xp_before + 220.0,
            "Shutting down a 4-kill streak must award bonus shutdown XP (xp {} -> {})",
            xp_before,
            w.heroes[0].xp
        );
        assert_eq!(w.heroes[4].kill_streak, 0, "Death must reset kill_streak");

        // 6. Central Boss spawns neutral ground telegraphs that hit BOTH teams
        w.boss.alive = true;
        w.boss.stage = 1;
        w.boss.hp = w.boss.max_hp - 100.0;
        w.boss.attack_cd_ticks = 0;
        w.boss.pattern_step = 0;
        w.heroes[0].pos = w.boss.pos.add(Vec2::new(-120.0, 0.0));
        w.heroes[3].pos = w.boss.pos.add(Vec2::new(120.0, 0.0));
        w.heroes[0].hp = w.heroes[0].max_hp;
        w.heroes[3].hp = w.heroes[3].max_hp;
        w.telegraphs.clear();
        w.step(&[HeroCommand::default(); 6]);
        assert!(
            w.telegraphs.iter().any(|t| t.is_neutral),
            "Engaged Boss must emit a neutral ground telegraph"
        );
        let b0_before = w.heroes[0].hp;
        let r0_before = w.heroes[3].hp;
        for _ in 0..60 {
            w.step(&[HeroCommand::default(); 6]);
        }
        assert!(
            w.heroes[0].hp < b0_before && w.heroes[3].hp < r0_before,
            "Neutral Boss telegraph must damage both Blue and Red heroes inside the zone"
        );

        // 7. Destroying an Outer Tower grants Siege Momentum (+22% MS & nearby rally heal)
        let red_outer_idx = w
            .towers
            .iter()
            .position(|t| t.alive && t.team == Team::Red && t.kind == crate::world::TowerKind::Outer)
            .expect("Red outer tower must exist");
        let tower_pos = w.towers[red_outer_idx].pos;
        w.heroes[1].pos = tower_pos.add(Vec2::new(-220.0, 0.0));
        w.heroes[1].hp = w.heroes[1].max_hp * 0.5;
        w.heroes[1].stat_mods.clear();
        let ms_before_tower = w.heroes[1].effective_move_speed();
        let hp_before_tower = w.heroes[1].hp;
        w.apply_damage(Some(1), TargetId::Tower(red_outer_idx), 99999.0);
        assert!(
            w.heroes[1].effective_move_speed() > ms_before_tower * 1.18,
            "Destroying an Outer Tower must grant Siege Momentum speed surge"
        );
        assert!(
            w.heroes[1].hp > hp_before_tower + w.heroes[1].max_hp * 0.10,
            "Nearby ally must receive rally heal when Outer Tower falls"
        );
    }
}
