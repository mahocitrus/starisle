use crate::hero::{effective_skill_range, hero_spec};
use crate::input::{HeroCommand, UpgradeChoice};
use crate::map::Lane;
use crate::math::Vec2;
use crate::targeting::select_best_target;
use crate::world::{SimWorld, TelegraphShape};

/// Tactical Bot AI built around Xianting's core loop:
/// 1. Actively dodges enemy telegraphs & incoming projectiles.
/// 2. Positions according to max_hp (high-HP tank steps forward to draw aggro; lower-HP kites).
/// 3. Plays macro objectives (fountain recall when low, 5:00/10:00 Boss contest, lane siege).
pub fn decide_bot_command(world: &SimWorld, hero_index: usize) -> HeroCommand {
    let h = &world.heroes[hero_index];
    if !h.alive {
        return HeroCommand::default();
    }

    let mut cmd = HeroCommand::default();
    let spec = hero_spec(h.id);

    // 1. Spend skill points cleanly (prioritize reaching Tier-3 transformations!).
    if h.skill_points > 0 {
        let priority = [0usize, 2, 1];
        for slot in priority {
            if h.upgrades[slot].tier < 3 {
                let choice = if (hero_index + h.upgrades[slot].tier as usize) % 2 == 0 {
                    UpgradeChoice::Left
                } else {
                    UpgradeChoice::Right
                };
                cmd.upgrade_skill = Some((slot, choice));
                break;
            }
        }
    }

    // 2. Telegraph & projectile dodge vector (highest micro priority).
    let dodge = compute_dodge_vector(world, hero_index);

    // 3. Macro goal selection.
    let hp_ratio = h.hp / h.max_hp;
    let fountain = world.map.fountain_pos(h.team);
    let assigned_lane = if hero_index % 3 == 0 { Lane::Top } else { Lane::Bottom };

    let macro_target = if hp_ratio < 0.28 {
        fountain
    } else if world.boss.alive && hp_ratio > 0.45 {
        world.boss.pos
    } else if world.is_core_vulnerable(h.team.enemy()) {
        world.map.core_pos(h.team.enemy())
    } else {
        world.map.gate_tower_pos(h.team.enemy(), assigned_lane)
    };

    // 4. Combat engagement & max-HP role spacing.
    let candidates = world.enemy_candidates(h.team);
    let target = select_best_target(h.pos, spec.attack_range.max(320.0), &candidates);

    let mut desired_move = macro_target.sub(h.pos).normalize_or(Vec2::ZERO);

    if hp_ratio >= 0.28 {
        if let Some(t) = target {
            let dist = h.pos.dist(t.pos);
            let to_target = t.pos.sub(h.pos).normalize_or(Vec2::ZERO);
            let is_tank = h.max_hp >= 1600.0;

            if dist <= spec.attack_range + t.radius {
                cmd.basic_attack = true;
            }

            // Tanks step into enemy front to absorb max-HP targeting; ranged/skirmishers kite.
            if is_tank {
                if dist > spec.attack_range * 0.85 {
                    desired_move = to_target;
                } else {
                    desired_move = to_target.perp().scale(0.6);
                }
            } else if spec.is_ranged {
                let ideal = spec.attack_range * 0.82;
                if dist < ideal * 0.72 {
                    desired_move = to_target.scale(-1.0);
                } else if dist > ideal {
                    desired_move = to_target;
                } else {
                    desired_move = to_target.perp().scale(0.75);
                }
            } else if dist > spec.attack_range * 0.9 {
                desired_move = to_target;
            }

            // Cast ready skills when in effective range.
            for slot in [0usize, 1, 2] {
                if h.skill_charges[slot] > 0 {
                    let s_range = effective_skill_range(h.id, slot, &h.upgrades[slot]);
                    if dist <= s_range + t.radius {
                        cmd.cast_skill = Some(slot);
                        break;
                    }
                }
            }
        }
    }

    // Blend dodge strongly over normal movement so bots actively sidestep telegraphs.
    if dodge.len_sq() > 1e-4 {
        cmd.move_dir = dodge.scale(1.6).add(desired_move.scale(0.4)).normalize_or(dodge);
    } else {
        cmd.move_dir = desired_move;
    }

    cmd
}

fn compute_dodge_vector(world: &SimWorld, hero_index: usize) -> Vec2 {
    let h = &world.heroes[hero_index];
    let mut evade = Vec2::ZERO;

    for t in &world.telegraphs {
        if t.team == h.team {
            continue;
        }
        match t.shape {
            TelegraphShape::Circle { radius } => {
                let danger = radius + h.radius + 14.0;
                let delta = h.pos.sub(t.origin);
                if delta.len_sq() < danger * danger {
                    evade = evade.add(delta.normalize_or(Vec2::new(0.0, 1.0)));
                }
            }
            TelegraphShape::Fan { dir, radius, half_angle } => {
                let delta = h.pos.sub(t.origin);
                let d_sq = delta.len_sq();
                let danger = radius + h.radius + 12.0;
                if d_sq < danger * danger && d_sq > 1e-4 {
                    let n = delta.normalize_or(dir);
                    if n.dot(dir) >= (half_angle + 0.15).cos() {
                        let side = dir.perp();
                        let sign = if delta.dot(side) >= 0.0 { 1.0 } else { -1.0 };
                        evade = evade.add(side.scale(sign));
                    }
                }
            }
        }
    }

    for p in &world.projectiles {
        if p.team == h.team {
            continue;
        }
        let rel = h.pos.sub(p.pos);
        let ahead = rel.dot(p.dir);
        if ahead > 0.0 && ahead < 260.0 {
            let perp = p.dir.perp();
            let lateral = rel.dot(perp);
            if lateral.abs() < p.radius + h.radius + 20.0 {
                let sign = if lateral >= 0.0 { 1.0 } else { -1.0 };
                evade = evade.add(perp.scale(sign));
            }
        }
    }

    evade.normalize_or(Vec2::ZERO)
}
