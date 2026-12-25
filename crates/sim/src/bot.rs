use crate::hero::{effective_skill_range, hero_spec};
use crate::input::{HeroCommand, UpgradeChoice};
use crate::map::{Lane, MapLayout, Team};
use crate::math::Vec2;
use crate::targeting::select_best_target;
use crate::world::{SimWorld, TelegraphShape, TowerKind};

/// v2.1 Tactical Bot AI for 5600x3360 twin-tower arena, 6 jungle camps, and 10 heroes.
pub fn decide_bot_command(world: &SimWorld, hero_index: usize) -> HeroCommand {
    let h = &world.heroes[hero_index];
    if !h.alive || world.tick < 120 {
        return HeroCommand::default();
    }

    let mut cmd = HeroCommand::default();
    let spec = hero_spec(h.id);

    // 1. Spend skill points: unlock all 3 skills or rush a Tier-3 depending on hero index.
    if h.skill_points > 0 {
        let priority = if hero_index % 2 == 0 {
            [0usize, 1, 2]
        } else {
            [0usize, 2, 1]
        };
        // First unlock S1 (Lv.0 -> Lv.1), then either unlock remaining or push to Lv.3
        let mut chosen_slot = None;
        for &slot in &priority {
            if h.upgrades[slot].tier == 0 {
                chosen_slot = Some(slot);
                break;
            }
        }
        if chosen_slot.is_none() {
            for &slot in &priority {
                if h.upgrades[slot].tier < 3 {
                    chosen_slot = Some(slot);
                    break;
                }
            }
        }
        if let Some(slot) = chosen_slot {
            let choice = if (hero_index + slot + h.upgrades[slot].tier as usize) % 2 == 0 {
                UpgradeChoice::Left
            } else {
                UpgradeChoice::Right
            };
            cmd.upgrade_skill = Some((slot, choice));
        }
    }

    // 2. Telegraph & projectile dodge vector.
    let dodge = compute_dodge_vector(world, hero_index);

    // 3. Macro goal selection (slot 0 Top, slot 1 Jungle/Flex, slot 2 Bottom).
    let hp_ratio = h.hp / h.max_hp.max(1.0);
    let fountain = world.map.fountain_pos(h.team);
    let slot = hero_index % 3;
    let assigned_lane = if slot == 0 { Lane::Top } else { Lane::Bottom };

    let macro_target = if hp_ratio < 0.28 {
        fountain
    } else if world.boss.alive && hp_ratio > 0.45 && world.tick > 18000 {
        world.boss.pos
    } else if slot == 1 && hp_ratio > 0.50 {
        // Flex jungler clears nearest live allied safe camp or river camp.
        let best_camp = world
            .camps
            .iter()
            .filter(|c| c.alive && (c.home_team == Some(h.team) || c.home_team.is_none()))
            .min_by(|a, b| a.pos.dist_sq(h.pos).total_cmp(&b.pos.dist_sq(h.pos)));
        if let Some(camp) = best_camp {
            camp.pos
        } else {
            next_lane_objective(world, h.team, Lane::Top)
        }
    } else {
        next_lane_objective(world, h.team, assigned_lane)
    };

    let steer_target = next_nav_waypoint(&world.map, h.pos, macro_target, h.team, assigned_lane);

    // 4. Combat engagement & dynamic max-HP/range spacing.
    let atk_range = h.attack_range;
    let candidates = world.enemy_candidates(h.team);
    let target = select_best_target(h.pos, atk_range.max(360.0), &candidates);

    let mut desired_move = steer_target.sub(h.pos).normalize_or(Vec2::ZERO);

    if hp_ratio >= 0.28 {
        if let Some(t) = target {
            let dist = h.pos.dist(t.pos);
            let to_target = t.pos.sub(h.pos).normalize_or(Vec2::ZERO);
            let is_tank = h.max_hp >= 1350.0;
            let is_ranged_now = spec.is_ranged || atk_range >= 180.0;

            if dist <= atk_range + t.radius {
                cmd.basic_attack = true;
            }

            if is_tank {
                if dist > atk_range * 0.85 {
                    desired_move = to_target;
                } else {
                    desired_move = to_target.perp().scale(0.6);
                }
            } else if is_ranged_now {
                let ideal = atk_range * 0.82;
                if dist < ideal * 0.72 {
                    desired_move = to_target.scale(-1.0);
                } else if dist > ideal {
                    desired_move = to_target;
                } else {
                    desired_move = to_target.perp().scale(0.75);
                }
            } else if dist > atk_range * 0.9 {
                desired_move = to_target;
            }

            // Cast unlocked ready skills only when a non-structure enemy is in effective range.
            let skill_candidates = world.enemy_non_structure_candidates(h.team);
            for s in [0usize, 1, 2] {
                if h.upgrades[s].is_unlocked() && h.skill_charges[s] > 0 {
                    let s_range = effective_skill_range(h.id, s, &h.upgrades[s]);
                    if select_best_target(h.pos, s_range, &skill_candidates).is_some() {
                        cmd.cast_skill = Some(s);
                        break;
                    }
                }
            }
        }
    }

    let raw_dir = if dodge.len_sq() > 1e-4 {
        dodge.scale(1.6).add(desired_move.scale(0.4)).normalize_or(dodge)
    } else {
        desired_move
    };

    cmd.move_dir = avoid_wall_ahead(world, h.pos, raw_dir, h.radius, h.team).quantize_8_dir();
    cmd
}

fn next_lane_objective(world: &SimWorld, my_team: Team, lane: Lane) -> Vec2 {
    let enemy = my_team.enemy();
    if let Some(outer) = world
        .towers
        .iter()
        .find(|t| t.team == enemy && t.lane == lane && t.kind == TowerKind::Outer && t.alive)
    {
        return outer.pos;
    }
    if let Some(gate) = world
        .towers
        .iter()
        .find(|t| t.team == enemy && t.lane == lane && t.kind == TowerKind::Gate && t.alive)
    {
        return gate.pos;
    }
    if world.is_core_vulnerable(enemy) {
        world.map.core_pos(enemy)
    } else {
        world.map.gate_tower_pos(enemy, if lane == Lane::Top { Lane::Bottom } else { Lane::Top })
    }
}

fn next_nav_waypoint(
    map: &MapLayout,
    pos: Vec2,
    goal: Vec2,
    _team: Team,
    lane: Lane,
) -> Vec2 {
    let in_blue_base = pos.x < 1213.0 && pos.y > 1140.0 && pos.y < map.height - 1140.0;
    let in_red_base = pos.x > map.width - 1213.0 && pos.y > 1140.0 && pos.y < map.height - 1140.0;

    if in_blue_base && goal.x > 1440.0 {
        let exit_lane = if goal.y < map.height * 0.5 {
            Lane::Top
        } else if goal.y > map.height * 0.5 {
            Lane::Bottom
        } else {
            lane
        };
        return map.gate_tower_pos(Team::Blue, exit_lane);
    }
    if in_red_base && goal.x < map.width - 1440.0 {
        let exit_lane = if goal.y < map.height * 0.5 {
            Lane::Top
        } else if goal.y > map.height * 0.5 {
            Lane::Bottom
        } else {
            lane
        };
        return map.gate_tower_pos(Team::Red, exit_lane);
    }

    let goal_in_blue_base = goal.x < 1040.0 && (goal.y - map.height * 0.5).abs() < 453.0;
    let goal_in_red_base = goal.x > map.width - 1040.0 && (goal.y - map.height * 0.5).abs() < 453.0;
    if goal_in_blue_base && pos.x > 1440.0 && pos.y > 1040.0 && pos.y < map.height - 1040.0 {
        let exit_lane = if pos.y < map.height * 0.5 { Lane::Top } else { Lane::Bottom };
        return map.gate_tower_pos(Team::Blue, exit_lane);
    }
    if goal_in_red_base && pos.x < map.width - 1440.0 && pos.y > 1040.0 && pos.y < map.height - 1040.0 {
        let exit_lane = if pos.y < map.height * 0.5 { Lane::Top } else { Lane::Bottom };
        return map.gate_tower_pos(Team::Red, exit_lane);
    }

    // Cross between lane and central jungle through the 4 wide corridors (x ~= 1495 or x ~= 2705).
    let in_top_lane = pos.y < 760.0;
    let in_bot_lane = pos.y > map.height - 760.0;
    let goal_in_jungle =
        goal.y > 933.0 && goal.y < map.height - 933.0 && goal.x > 1733.0 && goal.x < map.width - 1733.0;
    if (in_top_lane || in_bot_lane) && goal_in_jungle && pos.x > 2160.0 && pos.x < map.width - 2160.0 {
        let door_x = if pos.x < map.width * 0.5 { 1993.0 } else { map.width - 1993.0 };
        let door_y = if in_top_lane { 793.0 } else { map.height - 793.0 };
        return Vec2::new(door_x, door_y);
    }

    goal
}

fn avoid_wall_ahead(world: &SimWorld, pos: Vec2, dir: Vec2, radius: f32, team: Team) -> Vec2 {
    if dir.len_sq() < 1e-4 {
        return dir;
    }
    let probe = pos.add(dir.scale(radius + 26.0));
    if !world.hits_any_wall(probe, radius, team) {
        return dir;
    }
    for angle in [0.55f32, -0.55, 1.1, -1.1, 1.55, -1.55] {
        let cand = dir.rotate(angle);
        if !world.hits_any_wall(pos.add(cand.scale(radius + 24.0)), radius, team) {
            return cand;
        }
    }
    dir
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
                let danger = radius + h.radius + 16.0;
                let delta = h.pos.sub(t.origin);
                if delta.len_sq() < danger * danger {
                    evade = evade.add(delta.normalize_or(Vec2::new(0.0, 1.0)));
                }
            }
            TelegraphShape::Fan { dir, radius, half_angle } => {
                let delta = h.pos.sub(t.origin);
                let d_sq = delta.len_sq();
                let danger = radius + h.radius + 14.0;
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
        if ahead > 0.0 && ahead < 280.0 {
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
