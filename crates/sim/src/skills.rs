use crate::hero::{effective_skill_range, HeroId, SkillUpgradeState};
use crate::input::UpgradeChoice;
use crate::map::WallRect;
use crate::math::Vec2;
use crate::targeting::{select_best_target, TargetId};
use crate::world::{
    DashState, MirrorAnchor, Projectile, SimWorld, Summon, SummonKind, Telegraph, TelegraphShape,
    TempWall, Tether, VisualEvent, Zone, ZoneKind, ZoneTemplate, TICK_RATE,
};

fn consume_charge(w: &mut SimWorld, i: usize, slot: usize) -> bool {
    if w.heroes[i].skill_charges[slot] == 0 {
        return false;
    }
    let team = w.heroes[i].team;
    let boss_tier = w.team_boss_buffs[team.index()].tier;
    let cd = w.heroes[i].effective_skill_cd_ticks(slot, boss_tier);
    let was_full = w.heroes[i].skill_charges[slot] == w.heroes[i].skill_max_charges[slot];
    w.heroes[i].skill_charges[slot] -= 1;
    if was_full {
        w.heroes[i].skill_cd_ticks[slot] = cd;
    }
    true
}

fn dir_to_enemy_core(w: &SimWorld, i: usize) -> Vec2 {
    let h = &w.heroes[i];
    let default_dir = match h.team {
        crate::map::Team::Blue => Vec2::new(1.0, 0.0),
        crate::map::Team::Red => Vec2::new(-1.0, 0.0),
    };
    w.map.core_pos(h.team.enemy()).sub(h.pos).normalize_or(default_dir)
}

fn dir_to_allied_core(w: &SimWorld, i: usize) -> Vec2 {
    let h = &w.heroes[i];
    let default_dir = match h.team {
        crate::map::Team::Blue => Vec2::new(-1.0, 0.0),
        crate::map::Team::Red => Vec2::new(1.0, 0.0),
    };
    w.map.core_pos(h.team).sub(h.pos).normalize_or(default_dir)
}

/// Auto-aim direction for offensive/damage/engage-dash skills:
/// 1. Locks onto the best enemy target in range (heroes > non-heroes, max_hp > dist > low hp).
/// 2. If no target is in range, aims toward the enemy core (never falls back to facing).
fn aim_dir(w: &SimWorld, i: usize, range: f32) -> Vec2 {
    let h = &w.heroes[i];
    let cands = w.enemy_non_structure_candidates(h.team);
    if let Some(t) = select_best_target(h.pos, range, &cands) {
        return t.pos.sub(h.pos).normalize_or(dir_to_enemy_core(w, i));
    }
    dir_to_enemy_core(w, i)
}

/// Auto-aim direction for hero-only skillshots (e.g. Xiao S1 3R):
/// Locks onto the best enemy hero in range; otherwise aims toward the enemy core.
fn aim_hero_dir(w: &SimWorld, i: usize, range: f32) -> Vec2 {
    let h = &w.heroes[i];
    let cands: Vec<_> = w
        .enemy_non_structure_candidates(h.team)
        .into_iter()
        .filter(|c| c.is_hero)
        .collect();
    if let Some(t) = select_best_target(h.pos, range, &cands) {
        return t.pos.sub(h.pos).normalize_or(dir_to_enemy_core(w, i));
    }
    dir_to_enemy_core(w, i)
}

/// Auto-aim direction for retreat/disengage dashes:
/// 1. If an enemy target is in range, dashes directly away from the locked target.
/// 2. If no target is in range, dashes toward the allied core (never falls back to facing).
fn aim_retreat_dir(w: &SimWorld, i: usize, range: f32) -> Vec2 {
    let h = &w.heroes[i];
    let cands = w.enemy_non_structure_candidates(h.team);
    if let Some(t) = select_best_target(h.pos, range, &cands) {
        return h.pos.sub(t.pos).normalize_or(dir_to_allied_core(w, i));
    }
    dir_to_allied_core(w, i)
}

fn aim_point(w: &SimWorld, i: usize, range: f32) -> Vec2 {
    let h = &w.heroes[i];
    let cands = w.enemy_non_structure_candidates(h.team);
    if let Some(t) = select_best_target(h.pos, range, &cands) {
        return t.pos;
    }
    let dir = dir_to_enemy_core(w, i);
    h.pos.add(dir.scale(range * 0.78))
}

fn make_default_telegraph(owner: usize, team: crate::map::Team, origin: Vec2, shape: TelegraphShape, delay_ticks: u16, damage: f32) -> Telegraph {
    Telegraph {
        owner,
        team,
        origin,
        shape,
        delay_ticks,
        total_delay_ticks: delay_ticks,
        damage,
        slow_ticks: 0,
        slow_factor: 1.0,
        root_ticks: 0,
        knockup_ticks: 0,
        knockback: 0.0,
        pull_to_center: false,
        heal_per_hero_max_hp_pct: 0.0,
        execute_missing_hp_scale: 0.0,
        structure_mult: 1.0,
        spawn_zone: None,
        spawn_wall_ticks: 0,
        spawn_second_verdict: false,
    }
}

fn make_default_projectile(owner: usize, team: crate::map::Team, pos: Vec2, dir: Vec2, speed: f32, radius: f32, range: f32, damage: f32) -> Projectile {
    Projectile {
        owner,
        team,
        pos,
        dir,
        speed,
        radius,
        remaining_dist: range,
        traveled_dist: 0.0,
        damage,
        pierce_left: 0,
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
        heal_allies_passed: 0.0,
        distance_bonus_max: 0.0,
        shatter_pct_max_hp: 0.0,
        apply_frost_stack: false,
        cen_arrow_stack: false,
        spawn_laser_trail: false,
        hit_targets: Vec::new(),
    }
}

pub fn cast_hero_skill(w: &mut SimWorld, i: usize, slot: usize) {
    let id = w.heroes[i].id;
    let up = w.heroes[i].upgrades[slot];
    if !up.is_unlocked() {
        return;
    }

    match (id, slot) {
        (HeroId::Pan, 0) => cast_pan_s1(w, i, up),
        (HeroId::Pan, 1) => cast_pan_s2(w, i, up),
        (HeroId::Pan, 2) => cast_pan_s3(w, i, up),

        (HeroId::Jing, 0) => cast_jing_s1(w, i, up),
        (HeroId::Jing, 1) => cast_jing_s2(w, i, up),
        (HeroId::Jing, 2) => cast_jing_s3(w, i, up),

        (HeroId::Cen, 0) => cast_cen_s1(w, i, up),
        (HeroId::Cen, 1) => cast_cen_s2(w, i, up),
        (HeroId::Cen, 2) => cast_cen_s3(w, i, up),

        (HeroId::Jin, 0) => cast_jin_s1(w, i, up),
        (HeroId::Jin, 1) => cast_jin_s2(w, i, up),
        (HeroId::Jin, 2) => cast_jin_s3(w, i, up),

        (HeroId::Lan, 0) => cast_lan_s1(w, i, up),
        (HeroId::Lan, 1) => cast_lan_s2(w, i, up),
        (HeroId::Lan, 2) => cast_lan_s3(w, i, up),

        (HeroId::Mo, 0) => cast_mo_s1(w, i, up),
        (HeroId::Mo, 1) => cast_mo_s2(w, i, up),
        (HeroId::Mo, 2) => cast_mo_s3(w, i, up),

        (HeroId::Xiao, 0) => cast_xiao_s1(w, i, up),
        (HeroId::Xiao, 1) => cast_xiao_s2(w, i, up),
        (HeroId::Xiao, 2) => cast_xiao_s3(w, i, up),

        (HeroId::Li, 0) => cast_li_s1(w, i, up),
        (HeroId::Li, 1) => cast_li_s2(w, i, up),
        (HeroId::Li, 2) => cast_li_s3(w, i, up),

        (HeroId::Shuo, 0) => cast_shuo_s1(w, i, up),
        (HeroId::Shuo, 1) => cast_shuo_s2(w, i, up),
        (HeroId::Shuo, 2) => cast_shuo_s3(w, i, up),

        (HeroId::Kui, 0) => cast_kui_s1(w, i, up),
        (HeroId::Kui, 1) => cast_kui_s2(w, i, up),
        (HeroId::Kui, 2) => cast_kui_s3(w, i, up),
        _ => {}
    }
}

// ============================ 1. PAN ============================

fn cast_pan_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let radius = effective_skill_range(HeroId::Pan, 0, &up);
    let mut dmg = 115.0 * w.heroes[i].stats.skill_dmg_mult;
    if up.has_t2(UpgradeChoice::Right) { dmg *= 1.35; }

    let mut tg = make_default_telegraph(i, team, pos, TelegraphShape::Circle { radius }, 21, dmg);
    if up.has_t2(UpgradeChoice::Left) {
        tg.slow_ticks = 120;
        tg.slow_factor = 0.65;
    }
    if up.has_t3(UpgradeChoice::Left) {
        tg.heal_per_hero_max_hp_pct = 0.10;
        tg.slow_ticks = 120;
        tg.slow_factor = 0.50;
    }
    w.telegraphs.push(tg.clone());

    if up.has_t3(UpgradeChoice::Right) {
        let mut second = make_default_telegraph(i, team, pos, TelegraphShape::Circle { radius: radius * 0.95 }, 57, dmg * 0.80);
        second.knockup_ticks = 36;
        w.telegraphs.push(second);
    }
}

fn cast_pan_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let shield_amt = (160.0 + if up.has_t2(UpgradeChoice::Left) { 90.0 } else { 0.0 }) * w.heroes[i].stats.heal_shield_power;
    let dur = 210u16; // 3.5s
    let warbeat = up.has_t2(UpgradeChoice::Right);
    let shatter = up.has_t3(UpgradeChoice::Left);
    let sanctuary = up.has_t3(UpgradeChoice::Right);

    for hi in 0..6 {
        if w.heroes[hi].alive && w.heroes[hi].team == team && w.heroes[hi].pos.dist(pos) <= 220.0 {
            w.heroes[hi].grant_shield(shield_amt, dur);
            if warbeat {
                w.heroes[hi].speed_boost_ticks = w.heroes[hi].speed_boost_ticks.max(dur);
                w.heroes[hi].speed_boost_factor = w.heroes[hi].speed_boost_factor.max(1.20);
                w.heroes[hi].as_boost_ticks = w.heroes[hi].as_boost_ticks.max(dur);
                w.heroes[hi].as_boost_factor = w.heroes[hi].as_boost_factor.max(1.20);
            }
        }
    }
    if shatter {
        w.heroes[i].shield_break_explode_dmg = shield_amt;
        w.heroes[i].shield_break_knockback = 95.0;
    }
    if sanctuary {
        w.heroes[i].shield_sanctuary_ticks = dur;
    }
    w.events.push(VisualEvent::Explosion { pos, radius: 220.0, team });
}

fn cast_pan_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let range = effective_skill_range(HeroId::Pan, 2, &up);
    let dir = aim_dir(w, i, range);
    let speed = 640.0;
    let ticks = ((range / speed) * TICK_RATE as f32).round().max(10.0) as u16;
    let dmg = 120.0 * w.heroes[i].stats.skill_dmg_mult;

    w.heroes[i].dash = Some(DashState {
        dir,
        speed,
        remaining_ticks: ticks,
        hit_radius: 42.0,
        path_damage: dmg,
        stop_on_hero: false,
        cc_immune: up.has_t2(UpgradeChoice::Left),
        damage_reduction: if up.has_t2(UpgradeChoice::Left) { 0.40 } else { 0.0 },
        knockback: 55.0,
        knockup_ticks: 0,
        root_on_pass_ticks: 0,
        expose_debuff_ticks: 0,
        pierce_dmg_ramp: 0.0,
        end_slow_radius: if up.has_t3(UpgradeChoice::Left) { 175.0 } else { 0.0 },
        end_slow_ticks: 240,
        end_slow_factor: 0.60,
        end_shockwave_damage: 0.0,
        end_knockup_radius: if up.has_t2(UpgradeChoice::Right) { 130.0 } else { 0.0 },
        end_knockup_ticks: if up.has_t2(UpgradeChoice::Right) { 33 } else { 0 },
        end_speed_boost_ticks: 0,
        end_speed_boost_factor: 1.0,
        blood_mirror_vamp: false,
        frenzy_on_hero_hit: false,
        hit_targets: Vec::new(),
    });
}

// ============================ 2. JING ============================

fn cast_jing_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let radius = effective_skill_range(HeroId::Jing, 0, &up);
    let dir = aim_dir(w, i, radius);
    let mut dmg = 110.0 * w.heroes[i].stats.skill_dmg_mult;
    if up.has_t2(UpgradeChoice::Left) { dmg *= 1.20; }
    let is_360 = up.has_t3(UpgradeChoice::Right);
    let execute = up.has_t3(UpgradeChoice::Left);
    let mend = up.has_t2(UpgradeChoice::Right);

    let mirror_echo = w.heroes[i].mirror.filter(|m| m.echo_s1).map(|m| m.pos);

    let mut do_slash = |origin: Vec2, scale: f32| {
        let cands = w.enemy_non_structure_candidates(team);
        let mut hero_hits = 0usize;
        for c in cands {
            let d = c.pos.sub(origin);
            let dist = d.len();
            if dist > radius + c.radius { continue; }
            if !is_360 && dist > 1e-3 && d.scale(1.0 / dist).dot(dir) < (1.05f32).cos() {
                continue;
            }
            let mut hit_dmg = dmg * scale;
            if execute && c.max_hp > 0.0 && (c.hp / c.max_hp) < 0.40 {
                hit_dmg *= 1.65;
            }
            w.apply_damage(Some(i), c.id, hit_dmg);
            if matches!(c.id, TargetId::Hero(_)) {
                hero_hits += 1;
            }
        }
        if mend && hero_hits > 0 {
            w.heal_hero(i, 75.0 * hero_hits as f32);
        }
        w.events.push(VisualEvent::Explosion { pos: origin, radius, team });
    };

    do_slash(pos, 1.0);
    if let Some(mpos) = mirror_echo {
        do_slash(mpos, 0.70);
    }
}

fn cast_jing_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    // Recast swaps with active mirror!
    if let Some(m) = w.heroes[i].mirror.take() {
        let old_pos = w.heroes[i].pos;
        let team = w.heroes[i].team;
        let (dest, _) = w.resolve_entity_pos(m.pos, w.heroes[i].radius, team);
        w.heroes[i].pos = dest;
        if m.shield_on_swap {
            w.heroes[i].grant_shield(170.0, 180);
        }
        if m.detonate_on_swap {
            let cands = w.enemy_non_structure_candidates(team);
            for c in cands {
                if c.pos.dist(old_pos) <= 165.0 + c.radius {
                    w.apply_damage(Some(i), c.id, 150.0 * w.heroes[i].stats.skill_dmg_mult);
                    if let TargetId::Hero(ti) = c.id {
                        if !w.heroes[ti].is_cc_immune() {
                            w.heroes[ti].root_ticks = w.heroes[ti].root_ticks.max(60);
                        }
                    }
                }
            }
            w.events.push(VisualEvent::Explosion { pos: old_pos, radius: 165.0, team });
        }
        return;
    }

    if !consume_charge(w, i, 1) { return; }
    let pos = w.heroes[i].pos;
    let dur = if up.has_t2(UpgradeChoice::Left) { 390 } else { 270 };
    w.heroes[i].mirror = Some(MirrorAnchor {
        pos,
        remaining_ticks: dur,
        detonate_on_swap: up.has_t3(UpgradeChoice::Right),
        shield_on_swap: up.has_t2(UpgradeChoice::Right),
        echo_s1: up.has_t3(UpgradeChoice::Left),
    });
}

fn cast_jing_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    let range = effective_skill_range(HeroId::Jing, 2, &up);
    let is_return = w.heroes[i].return_dash_ticks > 0;
    let dir = if is_return {
        w.heroes[i].return_dash_ticks = 0;
        w.heroes[i].return_dash_origin.sub(w.heroes[i].pos).normalize_or(dir_to_allied_core(w, i))
    } else {
        if !consume_charge(w, i, 2) { return; }
        if up.has_t3(UpgradeChoice::Left) {
            w.heroes[i].return_dash_origin = w.heroes[i].pos;
            w.heroes[i].return_dash_ticks = 150;
        }
        aim_dir(w, i, range)
    };

    let speed = 780.0;
    let ticks = ((range / speed) * TICK_RATE as f32).round().max(8.0) as u16;
    let dmg = 105.0 * w.heroes[i].stats.skill_dmg_mult;

    w.heroes[i].dash = Some(DashState {
        dir,
        speed,
        remaining_ticks: ticks,
        hit_radius: 36.0,
        path_damage: dmg,
        stop_on_hero: false,
        cc_immune: false,
        damage_reduction: 0.0,
        knockback: 0.0,
        knockup_ticks: 0,
        root_on_pass_ticks: 0,
        expose_debuff_ticks: if up.has_t2(UpgradeChoice::Left) { 180 } else { 0 },
        pierce_dmg_ramp: 0.0,
        end_slow_radius: 0.0,
        end_slow_ticks: 0,
        end_slow_factor: 1.0,
        end_shockwave_damage: 0.0,
        end_knockup_radius: 0.0,
        end_knockup_ticks: 0,
        end_speed_boost_ticks: if up.has_t2(UpgradeChoice::Right) { 120 } else { 0 },
        end_speed_boost_factor: 1.25,
        blood_mirror_vamp: up.has_t3(UpgradeChoice::Right),
        frenzy_on_hero_hit: false,
        hit_targets: Vec::new(),
    });
}

// ============================ 3. CEN ============================

fn cast_cen_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Cen, 0, &up);
    let dir = aim_dir(w, i, range);
    let dmg = 65.0 * w.heroes[i].stats.skill_dmg_mult;
    if up.has_t2(UpgradeChoice::Right) {
        w.heroes[i].multi_shot_ticks = 180;
    }

    let angles: &[f32] = if up.has_t3(UpgradeChoice::Left) {
        &[-0.32, -0.16, 0.0, 0.16, 0.32]
    } else {
        &[-0.18, 0.0, 0.18]
    };

    for &ang in angles {
        let mut p = make_default_projectile(i, team, pos, dir.rotate(ang), 760.0, 10.0, range, dmg);
        if up.has_t2(UpgradeChoice::Left) { p.pierce_left = 1; }
        if up.has_t3(UpgradeChoice::Right) { p.cen_arrow_stack = true; }
        w.projectiles.push(p);
    }
}

fn cast_cen_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let throw = up.has_t2(UpgradeChoice::Right);
    let trap_pos = if throw {
        w.heroes[i].speed_boost_ticks = w.heroes[i].speed_boost_ticks.max(120);
        w.heroes[i].speed_boost_factor = w.heroes[i].speed_boost_factor.max(1.35);
        let dir = aim_dir(w, i, 180.0);
        w.resolve_entity_pos(pos.add(dir.scale(160.0)), 20.0, team).0
    } else {
        pos
    };

    w.traps.push(crate::world::Trap {
        owner: i,
        team,
        pos: trap_pos,
        radius: if up.has_t2(UpgradeChoice::Left) { 62.0 } else { 36.0 },
        arm_ticks: 30,
        remaining_ticks: 18 * TICK_RATE as u16,
        damage: 90.0 * w.heroes[i].stats.skill_dmg_mult,
        root_ticks: 66,
        spawn_snare_field: up.has_t3(UpgradeChoice::Left),
        shred_debuff: up.has_t3(UpgradeChoice::Right),
    });
}

fn cast_cen_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Cen, 2, &up);
    let dir = aim_dir(w, i, range);
    let mut dmg = 180.0 * w.heroes[i].stats.skill_dmg_mult;
    if up.has_t2(UpgradeChoice::Left) { dmg *= 1.35; }

    let mut p = make_default_projectile(i, team, pos, dir, 980.0, 14.0, range, dmg);
    p.pierce_left = 12;
    if up.has_t3(UpgradeChoice::Left) {
        p.wall_pierce = true;
        p.distance_bonus_max = 0.45;
    }
    if up.has_t3(UpgradeChoice::Right) {
        p.spawn_laser_trail = true;
    }
    w.projectiles.push(p);

    if up.has_t2(UpgradeChoice::Right) {
        let retreat_dir = aim_retreat_dir(w, i, range);
        w.heroes[i].dash = Some(DashState {
            dir: retreat_dir,
            speed: 720.0,
            remaining_ticks: 16,
            hit_radius: 0.0,
            path_damage: 0.0,
            stop_on_hero: false,
            cc_immune: false,
            damage_reduction: 0.0,
            knockback: 0.0,
            knockup_ticks: 0,
            root_on_pass_ticks: 0,
            expose_debuff_ticks: 0,
            pierce_dmg_ramp: 0.0,
            end_slow_radius: 0.0,
            end_slow_ticks: 0,
            end_slow_factor: 1.0,
            end_shockwave_damage: 0.0,
            end_knockup_radius: 0.0,
            end_knockup_ticks: 0,
            end_speed_boost_ticks: 0,
            end_speed_boost_factor: 1.0,
            blood_mirror_vamp: false,
            frenzy_on_hero_hit: false,
            hit_targets: Vec::new(),
        });
    }
}

// ============================ 4. JIN ============================

fn cast_jin_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let team = w.heroes[i].team;
    let dir = aim_dir(w, i, 180.0);
    let origin = w.heroes[i].pos.add(dir.scale(75.0));
    let radius = 150.0 + if up.has_t2(UpgradeChoice::Left) { 55.0 } else { 0.0 };
    let delay = if up.has_t2(UpgradeChoice::Right) { 9 } else { 18 };
    let dmg = 130.0 * w.heroes[i].stats.skill_dmg_mult * if up.has_t2(UpgradeChoice::Right) { 1.25 } else { 1.0 };

    let mut tg = make_default_telegraph(i, team, origin, TelegraphShape::Circle { radius }, delay, dmg);
    tg.slow_ticks = 90;
    tg.slow_factor = 0.75;
    if up.has_t3(UpgradeChoice::Left) {
        tg.spawn_zone = Some(ZoneTemplate {
            kind: ZoneKind::Magma,
            radius: radius * 0.9,
            duration_ticks: 240,
            dps: 55.0,
            slow_factor: 0.65,
            dwell_root_limit: 0,
            dwell_root_duration: 0,
        });
    }
    w.telegraphs.push(tg);

    if up.has_t3(UpgradeChoice::Right) {
        let mut second = make_default_telegraph(i, team, origin, TelegraphShape::Circle { radius }, delay + 22, dmg * 0.85);
        second.root_ticks = 51; // 0.85s stun/root
        w.telegraphs.push(second);
    }
}

fn cast_jin_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    // Recast Overheat detonate early
    if w.heroes[i].furnace_ticks > 0 && w.heroes[i].furnace_detonate {
        let pos = w.heroes[i].pos;
        let team = w.heroes[i].team;
        let r = w.heroes[i].furnace_radius + 30.0;
        let dmg = 210.0 * w.heroes[i].stats.skill_dmg_mult;
        w.heroes[i].furnace_ticks = 0;
        w.heroes[i].furnace_detonate = false;
        let cands = w.enemy_non_structure_candidates(team);
        for c in cands {
            if c.pos.dist(pos) <= r + c.radius {
                w.apply_damage(Some(i), c.id, dmg);
            }
        }
        w.events.push(VisualEvent::Explosion { pos, radius: r, team });
        return;
    }

    if !consume_charge(w, i, 1) { return; }
    let h = &mut w.heroes[i];
    h.furnace_ticks = 270; // 4.5s
    h.furnace_radius = 170.0 + if up.has_t2(UpgradeChoice::Right) { 45.0 } else { 0.0 };
    h.furnace_dps = 55.0 * h.stats.skill_dmg_mult * if up.has_t2(UpgradeChoice::Right) { 1.45 } else { 1.0 };
    h.furnace_thorns = up.has_t3(UpgradeChoice::Left);
    h.furnace_detonate = up.has_t3(UpgradeChoice::Right);
    if up.has_t2(UpgradeChoice::Left) {
        h.damage_reduction = h.damage_reduction.max(0.25);
        h.damage_reduction_ticks = h.damage_reduction_ticks.max(270);
    }
}

fn cast_jin_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Jin, 2, &up);
    let target_pos = aim_point(w, i, range);
    let dmg = 140.0 * w.heroes[i].stats.skill_dmg_mult;

    let mut tg = make_default_telegraph(i, team, target_pos, TelegraphShape::Circle { radius: 130.0 }, 27, dmg);
    tg.slow_ticks = 120;
    tg.slow_factor = 0.60;
    if up.has_t2(UpgradeChoice::Left) { tg.damage *= 1.25; }
    if up.has_t2(UpgradeChoice::Right) { tg.pull_to_center = true; }
    if up.has_t3(UpgradeChoice::Left) { tg.spawn_wall_ticks = 210; }
    if up.has_t3(UpgradeChoice::Right) {
        tg.damage *= 1.65;
        tg.knockup_ticks = tg.knockup_ticks.max(48);
    }
    w.telegraphs.push(tg);
}

// ============================ 5. LAN ============================

fn cast_lan_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Lan, 0, &up);
    let dir = aim_dir(w, i, range);
    let dmg = 95.0 * w.heroes[i].stats.skill_dmg_mult;

    let mut p = make_default_projectile(i, team, pos, dir, 720.0, 22.0, range, dmg);
    p.pierce_left = 10;
    p.knockback = if up.has_t2(UpgradeChoice::Left) { 125.0 } else { 75.0 };
    if up.has_t2(UpgradeChoice::Right) { p.heal_allies_passed = 110.0; }
    if up.has_t3(UpgradeChoice::Left) {
        p.wall_slam_stun_ticks = 72;
        p.wall_slam_bonus_dmg = 110.0 * w.heroes[i].stats.skill_dmg_mult;
    }
    w.projectiles.push(p);
}

fn cast_lan_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let radius = effective_skill_range(HeroId::Lan, 1, &up);
    let burst = up.has_t2(UpgradeChoice::Left);
    let inspire = up.has_t2(UpgradeChoice::Right);
    let overheal = up.has_t3(UpgradeChoice::Left);
    let cleanse = up.has_t3(UpgradeChoice::Right);

    if burst {
        w.heal_allies_in_radius(i, team, pos, radius, 210.0, overheal);
    } else {
        // Immediate tick + 3s HoT zone following Lan
        w.heal_allies_in_radius(i, team, pos, radius, 60.0, overheal);
        w.zones.push(Zone {
            owner: i,
            team,
            kind: ZoneKind::Shield,
            pos,
            radius,
            remaining_ticks: 180,
            dps: 0.0,
            slow_factor: 1.0,
            ally_ms_bonus: 0.0,
            ally_haste: false,
            blocks_enemy_projectiles: false,
            follow_hero: Some(i),
            dwell_root_limit: 0,
            dwell_root_duration: 0,
            dwell_timers: [0; 6],
            end_knockup: false,
            heal_per_sec: 45.0 * w.heroes[i].stats.heal_shield_power,
        });
    }

    for hi in 0..6 {
        if w.heroes[hi].alive && w.heroes[hi].team == team && w.heroes[hi].pos.dist(pos) <= radius {
            if inspire {
                w.heroes[hi].speed_boost_ticks = w.heroes[hi].speed_boost_ticks.max(210);
                w.heroes[hi].speed_boost_factor = w.heroes[hi].speed_boost_factor.max(1.22);
                w.heroes[hi].as_boost_ticks = w.heroes[hi].as_boost_ticks.max(210);
                w.heroes[hi].as_boost_factor = w.heroes[hi].as_boost_factor.max(1.22);
            }
            if cleanse {
                w.heroes[hi].slow_ticks = 0;
                w.heroes[hi].root_ticks = 0;
                w.heroes[hi].knockup_ticks = 0;
                w.heroes[hi].cc_immune_ticks = w.heroes[hi].cc_immune_ticks.max(72);
            }
        }
    }
    w.events.push(VisualEvent::Explosion { pos, radius, team });
}

fn cast_lan_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let dur = if up.has_t3(UpgradeChoice::Right) { 360 } else { 240 };

    w.zones.push(Zone {
        owner: i,
        team,
        kind: ZoneKind::Windwall,
        pos,
        radius: 230.0,
        remaining_ticks: dur,
        dps: 0.0,
        slow_factor: 1.0,
        ally_ms_bonus: if up.has_t2(UpgradeChoice::Right) { 0.40 } else { 0.25 },
        ally_haste: up.has_t2(UpgradeChoice::Right),
        blocks_enemy_projectiles: up.has_t2(UpgradeChoice::Left),
        follow_hero: if up.has_t3(UpgradeChoice::Right) { Some(i) } else { None },
        dwell_root_limit: 0,
        dwell_root_duration: 0,
        dwell_timers: [0; 6],
        end_knockup: up.has_t3(UpgradeChoice::Left),
        heal_per_sec: 0.0,
    });
}

// ============================ 6. MO ============================

fn cast_mo_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Mo, 0, &up);
    let dir = aim_dir(w, i, range);
    let base_target = aim_point(w, i, range);
    let dmg = 120.0 * w.heroes[i].stats.skill_dmg_mult * if up.has_t2(UpgradeChoice::Right) { 1.35 } else { 1.0 };

    let pool_tpl = if up.has_t2(UpgradeChoice::Left) || up.has_t3(UpgradeChoice::Right) {
        Some(ZoneTemplate {
            kind: ZoneKind::InkPool,
            radius: 120.0,
            duration_ticks: 210,
            dps: if up.has_t3(UpgradeChoice::Right) { 42.0 } else { 0.0 },
            slow_factor: 0.65,
            dwell_root_limit: if up.has_t3(UpgradeChoice::Right) { 72 } else { 0 },
            dwell_root_duration: 66,
        })
    } else {
        None
    };

    if up.has_t3(UpgradeChoice::Left) {
        for step in 0..3 {
            let p = w.heroes[i].pos.add(dir.scale(150.0 + step as f32 * 135.0));
            let mut tg = make_default_telegraph(i, team, p, TelegraphShape::Circle { radius: 115.0 }, 18 + step as u16 * 12, dmg * 0.78);
            tg.spawn_zone = pool_tpl;
            w.telegraphs.push(tg);
        }
    } else {
        let mut tg = make_default_telegraph(i, team, base_target, TelegraphShape::Circle { radius: 115.0 }, 22, dmg);
        tg.spawn_zone = pool_tpl;
        w.telegraphs.push(tg);
    }
}

fn cast_mo_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    // Recast Shatter Wall if owned wall with shatter_dmg exists
    if let Some(pos_idx) = w.temp_walls.iter().position(|tw| tw.owner == i && tw.shatter_dmg > 0.0) {
        let tw = w.temp_walls.swap_remove(pos_idx);
        let cands = w.enemy_non_structure_candidates(tw.team);
        for c in cands {
            if c.pos.dist(tw.center) <= 185.0 + c.radius {
                w.apply_damage(Some(i), c.id, tw.shatter_dmg);
            }
        }
        w.events.push(VisualEvent::Explosion { pos: tw.center, radius: 185.0, team: tw.team });
        return;
    }

    if !consume_charge(w, i, 1) { return; }
    let team = w.heroes[i].team;
    let dir = aim_dir(w, i, 240.0);
    let center = w.heroes[i].pos.add(dir.scale(220.0));
    let width = 180.0 + if up.has_t2(UpgradeChoice::Left) { 90.0 } else { 0.0 };
    let dur = 210 + if up.has_t2(UpgradeChoice::Left) { 90 } else { 0 };
    let horizontal = dir.y.abs() > dir.x.abs();
    let (rw, rh) = if horizontal { (width, 32.0) } else { (32.0, width) };

    w.temp_walls.push(TempWall {
        owner: i,
        team,
        rect: WallRect::new(center.x - rw * 0.5, center.y - rh * 0.5, rw, rh),
        center,
        remaining_ticks: dur,
        corrosive: up.has_t2(UpgradeChoice::Right),
        ally_gate: up.has_t3(UpgradeChoice::Right),
        shatter_dmg: if up.has_t3(UpgradeChoice::Left) { 190.0 * w.heroes[i].stats.skill_dmg_mult } else { 0.0 },
        hit_cooldowns: [0; 6],
    });
}

fn cast_mo_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let team = w.heroes[i].team;
    let target = aim_point(w, i, 480.0);
    let delay = if up.has_t2(UpgradeChoice::Left) { 24 } else { 36 };
    let radius = 135.0 + if up.has_t2(UpgradeChoice::Right) { 55.0 } else { 0.0 };
    let dmg = 200.0 * w.heroes[i].stats.skill_dmg_mult * if up.has_t2(UpgradeChoice::Right) { 1.30 } else { 1.0 };

    let mut tg = make_default_telegraph(i, team, target, TelegraphShape::Circle { radius }, delay, dmg);
    if up.has_t3(UpgradeChoice::Left) { tg.spawn_second_verdict = true; }
    if up.has_t3(UpgradeChoice::Right) { tg.execute_missing_hp_scale = 0.008; }
    w.telegraphs.push(tg);
}

// ============================ 7. XIAO ============================

fn cast_xiao_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Xiao, 0, &up);
    let dir = if up.has_t3(UpgradeChoice::Right) {
        aim_hero_dir(w, i, range)
    } else {
        aim_dir(w, i, range)
    };
    let speed = if up.has_t2(UpgradeChoice::Left) { 945.0 } else { 700.0 };
    let dmg = 105.0 * w.heroes[i].stats.skill_dmg_mult;

    let mut p = make_default_projectile(i, team, pos, dir, speed, 18.0, range, dmg);
    p.hook_pull_target = !up.has_t3(UpgradeChoice::Left);
    p.hook_pull_self = up.has_t3(UpgradeChoice::Left);
    p.hero_only = up.has_t3(UpgradeChoice::Right);
    if up.has_t2(UpgradeChoice::Right) { p.hook_shield_amount = 200.0; }
    w.projectiles.push(p);
}

fn cast_xiao_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let low_hp = w.heroes[i].hp / w.heroes[i].max_hp < 0.45;
    let berserk = up.has_t3(UpgradeChoice::Left) && low_hp;

    let mut dmg = 115.0 * w.heroes[i].stats.skill_dmg_mult;
    let mut vamp = 0.35;
    if up.has_t2(UpgradeChoice::Left) {
        dmg *= 1.25;
        vamp = 0.65;
    }
    if berserk {
        dmg *= 2.0;
        vamp *= 2.0;
    }

    let cands = w.enemy_non_structure_candidates(team);
    let mut hero_hits = 0usize;
    let mut total_dealt = 0.0f32;
    for c in cands {
        if c.pos.dist(pos) <= 165.0 + c.radius {
            total_dealt += w.apply_damage(Some(i), c.id, dmg);
            if matches!(c.id, TargetId::Hero(_)) {
                hero_hits += 1;
            }
        }
    }
    if total_dealt > 0.0 {
        w.heal_hero(i, total_dealt * vamp);
    }
    if up.has_t3(UpgradeChoice::Right) && hero_hits > 0 {
        w.heroes[i].grant_shield(110.0 * hero_hits as f32, 180);
        let reduce = (hero_hits as u16) * TICK_RATE as u16;
        w.heroes[i].skill_cd_ticks[1] = w.heroes[i].skill_cd_ticks[1].saturating_sub(reduce);
    }
    w.events.push(VisualEvent::Explosion { pos, radius: 165.0, team });
}

fn cast_xiao_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let range = effective_skill_range(HeroId::Xiao, 2, &up);
    let max_targets = if up.has_t3(UpgradeChoice::Right) { 2 } else { 1 };

    let mut enemy_heroes: Vec<(usize, f32, f32)> = w
        .heroes
        .iter()
        .filter(|h| h.alive && h.team != team && h.pos.dist(pos) <= range + h.radius)
        .map(|h| (h.index, h.max_hp, h.pos.dist(pos)))
        .collect();
    if enemy_heroes.is_empty() {
        return;
    }
    // Sort by highest max_hp, then closest (respects [自锁] targeting!)
    enemy_heroes.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.2.total_cmp(&b.2)));

    if !consume_charge(w, i, 2) { return; }

    if up.has_t2(UpgradeChoice::Left) {
        w.heroes[i].speed_boost_ticks = w.heroes[i].speed_boost_ticks.max(180);
        w.heroes[i].speed_boost_factor = w.heroes[i].speed_boost_factor.max(1.20);
    }
    if up.has_t2(UpgradeChoice::Right) {
        w.heroes[i].damage_reduction = w.heroes[i].damage_reduction.max(0.30);
        w.heroes[i].damage_reduction_ticks = w.heroes[i].damage_reduction_ticks.max(180);
    }

    let break_range = range + 60.0;
    for &(ti, _, _) in enemy_heroes.iter().take(max_targets) {
        w.tethers.push(Tether {
            owner: i,
            team,
            target_hero: ti,
            remaining_ticks: 180,
            elapsed_ticks: 0,
            max_range: break_range,
            dps: 65.0 * w.heroes[i].stats.skill_dmg_mult,
            snap_root_and_burst: up.has_t3(UpgradeChoice::Left),
        });
    }
}

// ============================ 8. LI ============================

fn cast_li_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let dir = aim_dir(w, i, 420.0);
    let dmg = 95.0 * w.heroes[i].stats.skill_dmg_mult;

    let angles: &[f32] = if up.has_t3(UpgradeChoice::Left) {
        &[-0.20, 0.0, 0.20]
    } else {
        &[0.0]
    };

    for &ang in angles {
        let mut p = make_default_projectile(i, team, pos, dir.rotate(ang), 820.0, 12.0, 420.0, dmg);
        p.slow_ticks = 90;
        p.slow_factor = 0.80;
        p.apply_frost_stack = up.has_t2(UpgradeChoice::Right);
        if up.has_t3(UpgradeChoice::Right) { p.shatter_pct_max_hp = 0.08; }
        w.projectiles.push(p);
    }
}

fn cast_li_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let shield_amt = 180.0 + if up.has_t2(UpgradeChoice::Left) { 120.0 } else { 0.0 };
    w.heroes[i].grant_shield(shield_amt, 240);
    if up.has_t2(UpgradeChoice::Right) {
        w.heroes[i].shield_break_explode_dmg = 150.0 * w.heroes[i].stats.skill_dmg_mult;
        w.heroes[i].shield_break_slow_factor = 0.55;
    }
    if up.has_t3(UpgradeChoice::Left) {
        w.heroes[i].shield_thorns_dmg = 40.0;
        w.heroes[i].shield_thorns_slow = true;
    }
    if up.has_t3(UpgradeChoice::Right) {
        w.heroes[i].shield_cc_immune = true;
    }

    for hi in 0..6 {
        if w.heroes[hi].alive && w.heroes[hi].team != team && w.heroes[hi].pos.dist(pos) <= 175.0 {
            if !w.heroes[hi].is_cc_immune() {
                w.heroes[hi].slow_ticks = w.heroes[hi].slow_ticks.max(120);
                w.heroes[hi].slow_factor = w.heroes[hi].slow_factor.min(0.75);
            }
        }
    }
    w.events.push(VisualEvent::Explosion { pos, radius: 175.0, team });
}

fn cast_li_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let team = w.heroes[i].team;
    let follow = up.has_t3(UpgradeChoice::Right);
    let pos = if follow { w.heroes[i].pos } else { aim_point(w, i, 320.0) };
    let radius = 185.0 + if up.has_t2(UpgradeChoice::Left) { 60.0 } else { 0.0 };
    let dps = 65.0 * w.heroes[i].stats.skill_dmg_mult * if up.has_t2(UpgradeChoice::Right) { 1.45 } else { 1.0 };
    let dur = 210 + if up.has_t2(UpgradeChoice::Right) { 60 } else { 0 };

    w.zones.push(Zone {
        owner: i,
        team,
        kind: ZoneKind::Blizzard,
        pos,
        radius,
        remaining_ticks: dur,
        dps,
        slow_factor: if up.has_t2(UpgradeChoice::Left) { 0.55 } else { 0.70 },
        ally_ms_bonus: 0.0,
        ally_haste: false,
        blocks_enemy_projectiles: false,
        follow_hero: if follow { Some(i) } else { None },
        dwell_root_limit: if up.has_t3(UpgradeChoice::Left) { 90 } else { 0 },
        dwell_root_duration: 72,
        dwell_timers: [0; 6],
        end_knockup: false,
        heal_per_sec: 0.0,
    });
}

// ============================ 9. SHUO ============================

fn cast_shuo_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let pos = w.heroes[i].pos;
    let team = w.heroes[i].team;
    let len = effective_skill_range(HeroId::Shuo, 0, &up);
    let dir = aim_dir(w, i, len);
    let hits = if up.has_t3(UpgradeChoice::Left) { 3 } else { 1 };
    let base_dmg = 115.0 * w.heroes[i].stats.skill_dmg_mult * if hits == 3 { 0.55 } else { 1.0 };
    let sweetspot = up.has_t2(UpgradeChoice::Left);
    let pve_bonus = up.has_t2(UpgradeChoice::Right);
    let sustain = up.has_t3(UpgradeChoice::Right);

    let cands = w.enemy_non_structure_candidates(team);
    let mut hit_hero = false;
    for c in cands {
        let rel = c.pos.sub(pos);
        let along = rel.dot(dir);
        let lateral = rel.dot(dir.perp()).abs();
        if along >= -10.0 && along <= len + c.radius && lateral <= 38.0 + c.radius {
            let mut dmg = base_dmg * hits as f32;
            if sweetspot && along >= len * 0.65 {
                dmg *= 1.45;
                if let TargetId::Hero(ti) = c.id {
                    if !w.heroes[ti].is_cc_immune() {
                        let (pr, _) = w.resolve_entity_pos(w.heroes[ti].pos.add(dir.scale(65.0)), w.heroes[ti].radius, w.heroes[ti].team);
                        w.heroes[ti].pos = pr;
                    }
                }
            }
            if pve_bonus && matches!(c.id, TargetId::Minion(_) | TargetId::Camp(_)) {
                dmg *= 1.30;
            }
            w.apply_damage(Some(i), c.id, dmg);
            if matches!(c.id, TargetId::Hero(_)) {
                hit_hero = true;
            }
        }
    }
    if sustain && hit_hero {
        w.heal_hero(i, 80.0);
        w.heroes[i].skill_cd_ticks[1] = w.heroes[i].skill_cd_ticks[1].saturating_sub(90);
        w.heroes[i].skill_cd_ticks[2] = w.heroes[i].skill_cd_ticks[2].saturating_sub(90);
    }
    w.events.push(VisualEvent::AttackBeam { from: pos, to: pos.add(dir.scale(len)), team, is_tower: false });
}

fn cast_shuo_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let dir = aim_dir(w, i, 200.0);
    if up.has_t2(UpgradeChoice::Right) {
        w.heroes[i].grant_shield(160.0, 180);
    }
    w.heroes[i].empowered_stride_ticks = 240;
    w.heroes[i].empowered_stride_sweep = up.has_t3(UpgradeChoice::Left);

    w.heroes[i].dash = Some(DashState {
        dir,
        speed: 740.0,
        remaining_ticks: 16,
        hit_radius: 36.0,
        path_damage: 0.0,
        stop_on_hero: false,
        cc_immune: false,
        damage_reduction: 0.0,
        knockback: 0.0,
        knockup_ticks: 0,
        root_on_pass_ticks: if up.has_t3(UpgradeChoice::Right) { 54 } else { 0 },
        expose_debuff_ticks: 0,
        pierce_dmg_ramp: 0.0,
        end_slow_radius: 0.0,
        end_slow_ticks: 0,
        end_slow_factor: 1.0,
        end_shockwave_damage: 0.0,
        end_knockup_radius: 0.0,
        end_knockup_ticks: 0,
        end_speed_boost_ticks: if up.has_t2(UpgradeChoice::Left) { 120 } else { 0 },
        end_speed_boost_factor: 1.15,
        blood_mirror_vamp: false,
        frenzy_on_hero_hit: false,
        hit_targets: Vec::new(),
    });
}

fn cast_shuo_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 2) { return; }
    let dir = aim_dir(w, i, 390.0);
    let dmg = 150.0 * w.heroes[i].stats.skill_dmg_mult;

    w.heroes[i].dash = Some(DashState {
        dir,
        speed: 820.0,
        remaining_ticks: 29,
        hit_radius: 44.0,
        path_damage: dmg,
        stop_on_hero: !up.has_t2(UpgradeChoice::Right),
        cc_immune: up.has_t2(UpgradeChoice::Left),
        damage_reduction: 0.0,
        knockback: 45.0,
        knockup_ticks: 0,
        root_on_pass_ticks: 0,
        expose_debuff_ticks: 0,
        pierce_dmg_ramp: if up.has_t2(UpgradeChoice::Right) { 0.15 } else { 0.0 },
        end_slow_radius: 0.0,
        end_slow_ticks: 0,
        end_slow_factor: 1.0,
        end_shockwave_damage: 0.0,
        end_knockup_radius: if up.has_t3(UpgradeChoice::Left) { 180.0 } else { 0.0 },
        end_knockup_ticks: if up.has_t3(UpgradeChoice::Left) { 48 } else { 0 },
        end_speed_boost_ticks: 0,
        end_speed_boost_factor: 1.0,
        blood_mirror_vamp: false,
        frenzy_on_hero_hit: up.has_t3(UpgradeChoice::Right),
        hit_targets: Vec::new(),
    });
}

// ============================ 10. KUI ============================

fn cast_kui_s1(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 0) { return; }
    let team = w.heroes[i].team;
    let dir = aim_dir(w, i, 150.0);
    let pos = w.resolve_entity_pos(w.heroes[i].pos.add(dir.scale(85.0)), 18.0, team).0;

    let max_turrets = if up.has_t2(UpgradeChoice::Left) { 2 } else { 1 };
    let owned_indices: Vec<usize> = w
        .summons
        .iter()
        .enumerate()
        .filter(|(_, s)| s.alive && s.owner == i && s.kind == SummonKind::Turret)
        .map(|(idx, _)| idx)
        .collect();
    if owned_indices.len() >= max_turrets {
        w.summons[owned_indices[0]].alive = false;
    }

    let hp = 320.0 + if up.has_t2(UpgradeChoice::Right) { w.heroes[i].max_hp * 0.35 } else { 0.0 };
    let range = effective_skill_range(HeroId::Kui, 0, &up);

    w.summons.push(Summon {
        owner: i,
        team,
        kind: SummonKind::Turret,
        pos,
        max_hp: hp,
        hp,
        radius: 17.0,
        remaining_ticks: 18 * TICK_RATE as u16,
        attack_cd_ticks: 15,
        shot_count: 0,
        range,
        damage: 52.0 * w.heroes[i].stats.skill_dmg_mult,
        move_speed: 0.0,
        beam_every_3rd: up.has_t3(UpgradeChoice::Left),
        slow_on_hit: up.has_t3(UpgradeChoice::Right),
        structure_mult: 1.0,
        split_on_death: false,
        oil_slick_on_death: false,
        alive: true,
    });
}

fn cast_kui_s2(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    if !consume_charge(w, i, 1) { return; }
    let team = w.heroes[i].team;
    let dir = aim_dir(w, i, 200.0);
    let pos = w.resolve_entity_pos(w.heroes[i].pos.add(dir.scale(48.0)), 14.0, team).0;

    w.summons.push(Summon {
        owner: i,
        team,
        kind: SummonKind::BombBot,
        pos,
        max_hp: 180.0,
        hp: 180.0,
        radius: 13.0,
        remaining_ticks: 8 * TICK_RATE as u16,
        attack_cd_ticks: 0,
        shot_count: 0,
        range: 420.0,
        damage: 135.0 * w.heroes[i].stats.skill_dmg_mult * w.heroes[i].stats.summon_tower_mult,
        move_speed: if up.has_t2(UpgradeChoice::Left) { 275.0 } else { 220.0 },
        beam_every_3rd: false,
        slow_on_hit: false,
        structure_mult: if up.has_t2(UpgradeChoice::Right) { 1.85 } else { 1.0 },
        split_on_death: up.has_t3(UpgradeChoice::Left),
        oil_slick_on_death: up.has_t3(UpgradeChoice::Right),
        alive: true,
    });
}

fn cast_kui_s3(w: &mut SimWorld, i: usize, up: SkillUpgradeState) {
    // Recast Self-Destruct detonates all owned summons!
    if w.heroes[i].overdrive_ticks > 0 && w.heroes[i].overdrive_recast_detonate {
        let team = w.heroes[i].team;
        let dmg = 220.0 * w.heroes[i].stats.skill_dmg_mult * w.heroes[i].stats.summon_tower_mult;
        w.heroes[i].overdrive_ticks = 0;
        w.heroes[i].overdrive_recast_detonate = false;
        let mut blast_positions = Vec::new();
        for s in &mut w.summons {
            if s.alive && s.owner == i {
                s.alive = false;
                blast_positions.push(s.pos);
            }
        }
        for bp in blast_positions {
            let cands = w.enemy_non_structure_candidates(team);
            for c in cands {
                if c.pos.dist(bp) <= 170.0 + c.radius {
                    w.apply_damage(Some(i), c.id, dmg);
                }
            }
            w.events.push(VisualEvent::Explosion { pos: bp, radius: 170.0, team });
        }
        return;
    }

    if !consume_charge(w, i, 2) { return; }
    let team = w.heroes[i].team;
    w.heroes[i].overdrive_ticks = 300; // 5s
    w.heroes[i].overdrive_recast_detonate = up.has_t3(UpgradeChoice::Right);
    w.heroes[i].speed_boost_ticks = w.heroes[i].speed_boost_ticks.max(300);
    w.heroes[i].speed_boost_factor = w.heroes[i].speed_boost_factor.max(1.20);

    if up.has_t2(UpgradeChoice::Right) {
        w.heroes[i].grant_shield(220.0, 300);
    }

    let repair = up.has_t2(UpgradeChoice::Left);
    let barrage = up.has_t3(UpgradeChoice::Left);
    let mut barrage_origins = Vec::new();

    for s in &mut w.summons {
        if s.alive && s.owner == i {
            if repair {
                s.hp = (s.hp + s.max_hp * 0.50).min(s.max_hp);
            }
            if barrage && s.kind == SummonKind::Turret {
                s.attack_cd_ticks = 0;
                barrage_origins.push((s.pos, s.range, s.damage));
            }
        }
    }

    for (bpos, brange, bdmg) in barrage_origins {
        let cands = w.enemy_non_structure_candidates(team);
        if let Some(t) = select_best_target(bpos, brange, &cands) {
            let dir = t.pos.sub(bpos).normalize_or(Vec2::new(1.0, 0.0));
            for ang in [-0.14f32, 0.0, 0.14] {
                let mut p = make_default_projectile(i, team, bpos, dir.rotate(ang), 820.0, 10.0, brange + 80.0, bdmg * 1.15);
                p.pierce_left = 4;
                w.projectiles.push(p);
            }
        }
    }
}
