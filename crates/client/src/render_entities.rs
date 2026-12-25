use raylib::prelude::*;
use xianting_sim::hero::{effective_skill_range, HeroId};
use xianting_sim::map::Team;
use xianting_sim::math::Vec2;
use xianting_sim::targeting::TargetId;
use xianting_sim::world::{HeroEntity, SimWorld, SummonKind, TelegraphShape, TowerKind, ZoneKind, OUTER_TOWER_SHIELD_END_TICK};

use crate::i18n::{Lang, UiFont};

pub const COLOR_RANGE_ATTACK: Color = Color::new(255, 224, 118, 235);
pub const COLOR_RANGE_S1: Color = Color::new(66, 214, 255, 235);
pub const COLOR_RANGE_S2: Color = Color::new(82, 236, 148, 235);
pub const COLOR_RANGE_S3: Color = Color::new(255, 126, 86, 235);

pub struct FloatingText {
    pub pos: Vec2,
    pub text: String,
    pub color: Color,
    pub life: f32,
    pub max_life: f32,
    pub scale: i32,
}

pub struct BeamVfx {
    pub from: Vec2,
    pub to: Vec2,
    pub color: Color,
    pub width: f32,
    pub life: f32,
    pub max_life: f32,
}

pub struct RingVfx {
    pub pos: Vec2,
    pub max_radius: f32,
    pub color: Color,
    pub life: f32,
    pub max_life: f32,
}

pub struct VfxState {
    pub texts: Vec<FloatingText>,
    pub beams: Vec<BeamVfx>,
    pub rings: Vec<RingVfx>,
    pub banner_text: String,
    pub banner_color: Color,
    pub banner_timer: f32,
}

impl Default for VfxState {
    fn default() -> Self {
        Self {
            texts: Vec::with_capacity(48),
            beams: Vec::with_capacity(24),
            rings: Vec::with_capacity(16),
            banner_text: String::new(),
            banner_color: Color::GOLD,
            banner_timer: 0.0,
        }
    }
}

impl VfxState {
    pub fn update(&mut self, dt: f32) {
        for ft in &mut self.texts {
            ft.life -= dt;
            ft.pos.y -= 34.0 * dt;
        }
        self.texts.retain(|ft| ft.life > 0.0);

        for b in &mut self.beams {
            b.life -= dt;
        }
        self.beams.retain(|b| b.life > 0.0);

        for r in &mut self.rings {
            r.life -= dt;
        }
        self.rings.retain(|r| r.life > 0.0);

        if self.banner_timer > 0.0 {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
        }
    }
}

fn in_view(pos: Vec2, pad: f32, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> bool {
    pos.x + pad >= min_x && pos.x - pad <= max_x && pos.y + pad >= min_y && pos.y - pad <= max_y
}

fn target_position(world: &SimWorld, target: TargetId) -> Option<Vec2> {
    match target {
        TargetId::Hero(i) => world.heroes.get(i).filter(|h| h.alive).map(|h| h.pos),
        TargetId::Minion(i) => world.minions.get(i).filter(|m| m.alive).map(|m| m.pos),
        TargetId::Camp(i) => world.camps.get(i).filter(|c| c.alive).map(|c| c.pos),
        TargetId::Boss => world.boss.alive.then_some(world.boss.pos),
        TargetId::Tower(i) => world.towers.get(i).filter(|t| t.alive).map(|t| t.pos),
        TargetId::Core(i) => world.cores.get(i).filter(|c| c.alive).map(|c| c.pos),
        TargetId::Summon(i) => world.summons.get(i).filter(|s| s.alive).map(|s| s.pos),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_world_entities<T: RaylibDraw>(
    m: &mut T,
    world: &SimWorld,
    vfx: &VfxState,
    player_hero_idx: usize,
    time: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    font: &UiFont,
    lang: Lang,
) {
    let ink = Color::new(20, 24, 30, 255);

    // 1. Ground zones (traps, slow fields, shield auras)
    for z in &world.zones {
        if !in_view(z.pos, z.radius, min_x, max_x, min_y, max_y) {
            continue;
        }
        let col = match z.kind {
            ZoneKind::Slow => Color::new(165, 108, 245, 78),
            ZoneKind::Damage => Color::new(245, 96, 72, 82),
            ZoneKind::Shield => Color::new(72, 232, 186, 82),
            ZoneKind::Windwall => Color::new(124, 242, 214, 72),
            ZoneKind::Blizzard => Color::new(112, 204, 255, 86),
            ZoneKind::InkPool => Color::new(42, 48, 72, 130),
            ZoneKind::Magma => Color::new(255, 116, 48, 96),
            ZoneKind::OilSlick => Color::new(56, 52, 48, 125),
        };
        m.draw_circle(z.pos.x as i32, z.pos.y as i32, z.radius, col);
        m.draw_circle_lines(z.pos.x as i32, z.pos.y as i32, z.radius, Color::new(col.r, col.g, col.b, 225));
    }

    // 1b. Traps
    for tr in &world.traps {
        if !in_view(tr.pos, tr.radius, min_x, max_x, min_y, max_y) {
            continue;
        }
        let col = if tr.arm_ticks > 0 {
            Color::new(245, 206, 92, 78)
        } else {
            Color::new(248, 92, 92, 118)
        };
        m.draw_circle(tr.pos.x as i32, tr.pos.y as i32, tr.radius, col);
        m.draw_circle_lines(tr.pos.x as i32, tr.pos.y as i32, tr.radius, Color::new(col.r, col.g, col.b, 235));
    }

    // 1c. Temporary Walls (Mo Inkwall / Jin Forge Wall)
    for tw in &world.temp_walls {
        let r = tw.rect;
        if !in_view(tw.center, r.w.max(r.h), min_x, max_x, min_y, max_y) {
            continue;
        }
        let fill = if tw.ally_gate {
            Color::new(62, 188, 236, 170)
        } else if tw.corrosive {
            Color::new(112, 52, 152, 210)
        } else {
            Color::new(46, 52, 68, 225)
        };
        m.draw_rectangle(r.x as i32, r.y as i32, r.w as i32, r.h as i32, fill);
        m.draw_rectangle_lines(r.x as i32, r.y as i32, r.w as i32, r.h as i32, Color::new(220, 234, 255, 220));
    }

    // 1d. Tethers (Xiao S3)
    for te in &world.tethers {
        if world.heroes[te.owner].alive && world.heroes[te.target_hero].alive {
            let a = world.heroes[te.owner].pos;
            let b = world.heroes[te.target_hero].pos;
            m.draw_line_ex(Vector2::new(a.x, a.y), Vector2::new(b.x, b.y), 4.0, Color::new(212, 86, 255, 220));
        }
    }

    // 2. Telegraphs (always clearly visible for D-pad dodging!)
    for tg in &world.telegraphs {
        let progress = 1.0 - (tg.delay_ticks as f32 / tg.total_delay_ticks.max(1) as f32);
        let fill = if tg.team == Team::Blue {
            Color::new(66, 206, 255, (58.0 + progress * 92.0) as u8)
        } else {
            Color::new(255, 72, 72, (72.0 + progress * 108.0) as u8)
        };
        let rim = if tg.team == Team::Blue {
            Color::new(150, 238, 255, 240)
        } else {
            Color::new(255, 138, 118, 255)
        };
        match tg.shape {
            TelegraphShape::Circle { radius } => {
                if !in_view(tg.origin, radius, min_x, max_x, min_y, max_y) {
                    continue;
                }
                m.draw_circle(tg.origin.x as i32, tg.origin.y as i32, radius * progress.max(0.16), fill);
                m.draw_circle_lines(tg.origin.x as i32, tg.origin.y as i32, radius, rim);
            }
            TelegraphShape::Fan { dir, radius, half_angle } => {
                if !in_view(tg.origin, radius, min_x, max_x, min_y, max_y) {
                    continue;
                }
                let base_deg = dir.y.atan2(dir.x).to_degrees();
                let half_deg = half_angle.to_degrees();
                m.draw_circle_sector(
                    Vector2::new(tg.origin.x, tg.origin.y),
                    radius * progress.max(0.25),
                    base_deg - half_deg,
                    base_deg + half_deg,
                    18,
                    fill,
                );
                m.draw_circle_sector_lines(
                    Vector2::new(tg.origin.x, tg.origin.y),
                    radius,
                    base_deg - half_deg,
                    base_deg + half_deg,
                    18,
                    rim,
                );
            }
        }
    }

    // 3. 4-color range preview rings (when holding A/J)
    let ph = &world.heroes[player_hero_idx];
    if ph.alive && ph.show_all_ranges {
        let s1_r = effective_skill_range(ph.id, 0, &ph.upgrades[0]);
        let s2_r = effective_skill_range(ph.id, 1, &ph.upgrades[1]);
        let s3_r = effective_skill_range(ph.id, 2, &ph.upgrades[2]);
        m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, ph.attack_range, COLOR_RANGE_ATTACK);
        if ph.upgrades[0].is_unlocked() { m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s1_r, COLOR_RANGE_S1); }
        if ph.upgrades[1].is_unlocked() { m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s2_r, COLOR_RANGE_S2); }
        if ph.upgrades[2].is_unlocked() { m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s3_r, COLOR_RANGE_S3); }
    }

    // 4. Gate Towers (crenellated 2.5D watchtowers with glowing top orb)
    for t in &world.towers {
        if !t.alive || !in_view(t.pos, t.radius + 45.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let (team_col, orb_col) = if t.team == Team::Blue {
            (Color::new(56, 148, 248, 255), Color::new(142, 232, 255, 255))
        } else {
            (Color::new(232, 72, 76, 255), Color::new(255, 168, 132, 255))
        };
        if ph.alive && ph.pos.dist(t.pos) < t.attack_range + 150.0 {
            m.draw_circle_lines(
                t.pos.x as i32,
                t.pos.y as i32,
                t.attack_range,
                Color::new(team_col.r, team_col.g, team_col.b, 85),
            );
        }
        m.draw_ellipse(t.pos.x as i32, (t.pos.y + 18.0) as i32, t.radius + 8.0, 15.0, Color::new(16, 24, 18, 125));
        m.draw_circle(t.pos.x as i32, (t.pos.y + 6.0) as i32, t.radius + 2.0, ink);
        m.draw_circle(t.pos.x as i32, (t.pos.y + 6.0) as i32, t.radius - 1.0, Color::new(132, 138, 146, 255));
        m.draw_rectangle((t.pos.x - 22.0) as i32, (t.pos.y - 32.0) as i32, 44, 42, ink);
        m.draw_rectangle((t.pos.x - 19.0) as i32, (t.pos.y - 29.0) as i32, 38, 36, Color::new(178, 184, 192, 255));
        m.draw_rectangle((t.pos.x - 9.0) as i32, (t.pos.y - 16.0) as i32, 18, 22, team_col);
        for bx in [-22.0, -6.0, 10.0] {
            m.draw_rectangle((t.pos.x + bx) as i32, (t.pos.y - 38.0) as i32, 12, 10, ink);
            m.draw_rectangle((t.pos.x + bx + 2.0) as i32, (t.pos.y - 36.0) as i32, 8, 6, Color::new(204, 210, 218, 255));
        }
        let bob = (time * 3.5 + t.pos.x * 0.01).sin() * 3.5;
        m.draw_circle(t.pos.x as i32, (t.pos.y - 46.0 + bob) as i32, 11.0, ink);
        m.draw_circle(t.pos.x as i32, (t.pos.y - 46.0 + bob) as i32, 8.5, team_col);
        m.draw_circle((t.pos.x - 2.0) as i32, (t.pos.y - 48.0 + bob) as i32, 3.5, orb_col);

        if t.kind == TowerKind::Outer && world.tick < OUTER_TOWER_SHIELD_END_TICK {
            m.draw_circle_lines(t.pos.x as i32, t.pos.y as i32, t.radius + 10.0, Color::new(255, 226, 118, 210));
        }
        draw_hp_bar(m, t.pos.x, t.pos.y - 66.0, 68.0, t.hp / t.max_hp, 0.0, team_col, None);
    }

    // 4b. Summons (Kui Turrets & BombBots)
    for sm in &world.summons {
        if !sm.alive || !in_view(sm.pos, sm.radius + 20.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let col = if sm.team == Team::Blue {
            Color::new(72, 198, 255, 255)
        } else {
            Color::new(255, 108, 92, 255)
        };
        match sm.kind {
            SummonKind::Turret => {
                m.draw_circle(sm.pos.x as i32, sm.pos.y as i32, sm.radius + 2.0, ink);
                m.draw_circle(sm.pos.x as i32, sm.pos.y as i32, sm.radius - 1.0, Color::new(160, 174, 192, 255));
                m.draw_circle(sm.pos.x as i32, sm.pos.y as i32, 8.0, col);
            }
            SummonKind::BombBot | SummonKind::MiniBot => {
                m.draw_circle(sm.pos.x as i32, sm.pos.y as i32, sm.radius + 2.0, ink);
                m.draw_circle(sm.pos.x as i32, sm.pos.y as i32, sm.radius - 1.0, Color::ORANGE);
                m.draw_circle(sm.pos.x as i32, sm.pos.y as i32, 4.5, col);
            }
        }
        draw_hp_bar(m, sm.pos.x, sm.pos.y - sm.radius - 12.0, 34.0, sm.hp / sm.max_hp, 0.0, col, None);
    }

    // 5. Team Cores (grand sanctuary crystal monuments)
    for c in &world.cores {
        if !c.alive || !in_view(c.pos, c.radius + 55.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let (col, glow) = if c.team == Team::Blue {
            (Color::new(66, 176, 255, 255), Color::new(178, 240, 255, 255))
        } else {
            (Color::new(246, 86, 88, 255), Color::new(255, 186, 158, 255))
        };
        m.draw_ellipse(c.pos.x as i32, (c.pos.y + 22.0) as i32, c.radius + 10.0, 20.0, Color::new(14, 20, 24, 130));
        m.draw_circle(c.pos.x as i32, c.pos.y as i32, c.radius + 2.0, ink);
        m.draw_circle(c.pos.x as i32, c.pos.y as i32, c.radius - 2.0, Color::new(124, 134, 146, 255));
        m.draw_circle(c.pos.x as i32, c.pos.y as i32, c.radius - 11.0, Color::new(52, 62, 76, 255));
        let bob = (time * 2.8).sin() * 4.0;
        let cy = c.pos.y - 16.0 + bob;
        let top = Vector2::new(c.pos.x, cy - 30.0);
        let right = Vector2::new(c.pos.x + 22.0, cy);
        let bot = Vector2::new(c.pos.x, cy + 26.0);
        let left = Vector2::new(c.pos.x - 22.0, cy);
        m.draw_triangle(top, left, right, col);
        m.draw_triangle(bot, right, left, Color::new(col.r.saturating_sub(35), col.g.saturating_sub(35), col.b.saturating_sub(20), 255));
        m.draw_triangle(top, left, Vector2::new(c.pos.x, cy), glow);
        m.draw_line_ex(top, right, 2.5, ink);
        m.draw_line_ex(right, bot, 2.5, ink);
        m.draw_line_ex(bot, left, 2.5, ink);
        m.draw_line_ex(left, top, 2.5, ink);

        if !world.is_core_vulnerable(c.team) {
            m.draw_circle_lines(c.pos.x as i32, c.pos.y as i32, c.radius + 11.0, Color::new(255, 232, 118, 230));
            m.draw_circle_lines(c.pos.x as i32, c.pos.y as i32, c.radius + 14.0, Color::new(255, 232, 118, 120));
        }
        draw_hp_bar(m, c.pos.x, c.pos.y - c.radius - 26.0, 88.0, c.hp / c.max_hp, 0.0, col, None);
    }

    // 6. Minions (chunky inked little soldiers)
    for (idx, mn) in world.minions.iter().enumerate() {
        if !mn.alive || !in_view(mn.pos, mn.radius + 16.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let bob = (time * 9.0 + idx as f32).sin().abs() * 2.5;
        let col = if mn.team == Team::Blue {
            Color::new(72, 168, 255, 255)
        } else {
            Color::new(238, 86, 86, 255)
        };
        let dir_x = if mn.team == Team::Blue { 1.0 } else { -1.0 };
        m.draw_ellipse(mn.pos.x as i32, (mn.pos.y + 8.0) as i32, mn.radius, 5.5, Color::new(16, 24, 16, 110));
        m.draw_circle(mn.pos.x as i32, (mn.pos.y - bob) as i32, mn.radius + 1.5, ink);
        m.draw_circle(mn.pos.x as i32, (mn.pos.y - bob) as i32, mn.radius - 0.5, col);
        m.draw_circle((mn.pos.x + dir_x * 4.0) as i32, (mn.pos.y - 3.0 - bob) as i32, 4.5, Color::new(238, 242, 248, 255));
        m.draw_circle((mn.pos.x + dir_x * 9.0) as i32, (mn.pos.y + 1.0 - bob) as i32, 5.0, ink);
        m.draw_circle((mn.pos.x + dir_x * 9.0) as i32, (mn.pos.y + 1.0 - bob) as i32, 3.5, Color::new(244, 208, 108, 255));
        draw_hp_bar(m, mn.pos.x, mn.pos.y - mn.radius - 11.0, 28.0, mn.hp / mn.max_hp, 0.0, col, None);
    }

    // 7. Jungle Camps (mossy stone golems)
    for (idx, cp) in world.camps.iter().enumerate() {
        if !cp.alive || !in_view(cp.pos, cp.radius + 20.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let bob = (time * 3.0 + idx as f32 * 2.0).sin() * 2.5;
        m.draw_ellipse(cp.pos.x as i32, (cp.pos.y + 14.0) as i32, cp.radius + 4.0, 9.0, Color::new(16, 26, 16, 120));
        m.draw_circle((cp.pos.x - 16.0) as i32, (cp.pos.y - 2.0 - bob) as i32, 12.0, ink);
        m.draw_circle((cp.pos.x + 16.0) as i32, (cp.pos.y - 2.0 - bob) as i32, 12.0, ink);
        m.draw_circle((cp.pos.x - 16.0) as i32, (cp.pos.y - 2.0 - bob) as i32, 9.5, Color::new(152, 142, 118, 255));
        m.draw_circle((cp.pos.x + 16.0) as i32, (cp.pos.y - 2.0 - bob) as i32, 9.5, Color::new(152, 142, 118, 255));
        m.draw_circle(cp.pos.x as i32, (cp.pos.y - 4.0 - bob) as i32, cp.radius + 1.5, ink);
        m.draw_circle(cp.pos.x as i32, (cp.pos.y - 4.0 - bob) as i32, cp.radius - 1.0, Color::new(186, 166, 118, 255));
        m.draw_circle((cp.pos.x - 6.0) as i32, (cp.pos.y - 7.0 - bob) as i32, 3.0, Color::GOLD);
        m.draw_circle((cp.pos.x + 6.0) as i32, (cp.pos.y - 7.0 - bob) as i32, 3.0, Color::GOLD);
        draw_hp_bar(m, cp.pos.x, cp.pos.y - cp.radius - 16.0, 48.0, cp.hp / cp.max_hp, 0.0, Color::GOLD, None);
    }

    // 8. Central Boss (imposing horned arcane guardian)
    if world.boss.alive && in_view(world.boss.pos, world.boss.radius + 32.0, min_x, max_x, min_y, max_y) {
        let bp = world.boss.pos;
        let bob = (time * 3.2).sin() * 4.0;
        let pulse = (time * 4.5).sin() * 3.0;
        m.draw_ellipse(bp.x as i32, (bp.y + 22.0) as i32, world.boss.radius + 10.0, 14.0, Color::new(18, 12, 26, 140));
        m.draw_circle_lines(bp.x as i32, bp.y as i32, world.boss.radius + 12.0 + pulse, Color::new(224, 126, 255, 190));
        m.draw_triangle(
            Vector2::new(bp.x - 22.0, bp.y - 22.0 - bob),
            Vector2::new(bp.x - 42.0, bp.y - 48.0 - bob),
            Vector2::new(bp.x - 8.0, bp.y - 30.0 - bob),
            Color::new(248, 212, 112, 255),
        );
        m.draw_triangle(
            Vector2::new(bp.x + 22.0, bp.y - 22.0 - bob),
            Vector2::new(bp.x + 8.0, bp.y - 30.0 - bob),
            Vector2::new(bp.x + 42.0, bp.y - 48.0 - bob),
            Color::new(248, 212, 112, 255),
        );
        m.draw_circle(bp.x as i32, (bp.y - 6.0 - bob) as i32, world.boss.radius + 2.5, ink);
        m.draw_circle(bp.x as i32, (bp.y - 6.0 - bob) as i32, world.boss.radius - 1.0, Color::new(138, 56, 198, 255));
        m.draw_circle(bp.x as i32, (bp.y - 6.0 - bob) as i32, 15.0, Color::new(236, 154, 255, 255));
        m.draw_circle((bp.x - 10.0) as i32, (bp.y - 14.0 - bob) as i32, 4.0, Color::YELLOW);
        m.draw_circle((bp.x + 10.0) as i32, (bp.y - 14.0 - bob) as i32, 4.0, Color::YELLOW);
        draw_hp_bar(m, bp.x, bp.y - world.boss.radius - 26.0, 84.0, world.boss.hp / world.boss.max_hp, 0.0, Color::VIOLET, None);
    }

    // 9. Heroes (2.5D inked Q-style characters with distinct silhouettes & gear)
    for h in &world.heroes {
        if let Some(mirror) = h.mirror {
            if in_view(mirror.pos, 30.0, min_x, max_x, min_y, max_y) {
                let rot = time * 4.0;
                m.draw_circle(mirror.pos.x as i32, mirror.pos.y as i32, 16.0, Color::new(108, 234, 255, 75));
                m.draw_circle_lines(mirror.pos.x as i32, mirror.pos.y as i32, 18.0 + rot.sin() * 2.0, Color::new(165, 246, 255, 235));
            }
        }
        if !h.alive || !in_view(h.pos, h.radius + 40.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        draw_hero_character(m, h, h.index == player_hero_idx, time, font, lang);
    }

    // 10. Current auto-target reticle for player
    if ph.alive {
        if let Some(tid) = ph.current_target {
            if let Some(tpos) = target_position(world, tid) {
                m.draw_line_ex(
                    Vector2::new(ph.pos.x, ph.pos.y),
                    Vector2::new(tpos.x, tpos.y),
                    2.0,
                    Color::new(255, 232, 112, 130),
                );
                let pulse = (time * 6.0).sin() * 2.5;
                m.draw_circle_lines(tpos.x as i32, tpos.y as i32, 27.0 + pulse, Color::new(255, 232, 92, 245));
            }
        }
    }

    // 11. Projectiles (glowing arrows & boomerang blades)
    for p in &world.projectiles {
        if !in_view(p.pos, p.radius + 24.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let col = if p.team == Team::Blue {
            Color::new(112, 238, 255, 255)
        } else {
            Color::new(255, 128, 92, 255)
        };
        let tail = p.pos.sub(p.dir.scale(26.0));
        m.draw_line_ex(Vector2::new(tail.x, tail.y), Vector2::new(p.pos.x, p.pos.y), 6.0, Color::new(col.r, col.g, col.b, 165));
        m.draw_circle(p.pos.x as i32, p.pos.y as i32, p.radius * 0.65 + 1.5, ink);
        m.draw_circle(p.pos.x as i32, p.pos.y as i32, p.radius * 0.65, col);
        m.draw_circle(p.pos.x as i32, p.pos.y as i32, p.radius * 0.3, Color::WHITE);
    }

    // 12. Transient Combat VFX: attack beams, detonation shockwaves, floating damage numbers
    for b in &vfx.beams {
        let a = ((b.life / b.max_life).clamp(0.0, 1.0) * 235.0) as u8;
        m.draw_line_ex(
            Vector2::new(b.from.x, b.from.y - 8.0),
            Vector2::new(b.to.x, b.to.y - 8.0),
            b.width,
            Color::new(b.color.r, b.color.g, b.color.b, a),
        );
    }
    for r in &vfx.rings {
        let prog = 1.0 - (r.life / r.max_life).clamp(0.0, 1.0);
        let rad = r.max_radius * (0.3 + prog * 0.75);
        let a = ((1.0 - prog) * 230.0) as u8;
        m.draw_circle_lines(r.pos.x as i32, r.pos.y as i32, rad, Color::new(r.color.r, r.color.g, r.color.b, a));
        m.draw_circle_lines(r.pos.x as i32, r.pos.y as i32, (rad - 3.0).max(4.0), Color::new(255, 255, 255, a / 2));
    }
    for ft in &vfx.texts {
        if !in_view(ft.pos, 40.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let a = ((ft.life / ft.max_life).clamp(0.0, 1.0) * 255.0) as u8;
        let col = Color::new(ft.color.r, ft.color.g, ft.color.b, a);
        let shadow = Color::new(12, 16, 22, a);
        m.draw_text(&ft.text, ft.pos.x as i32 - 11, ft.pos.y as i32 + 1, ft.scale, shadow);
        m.draw_text(&ft.text, ft.pos.x as i32 - 12, ft.pos.y as i32, ft.scale, col);
    }
}

fn draw_hero_character<T: RaylibDraw>(
    m: &mut T,
    h: &HeroEntity,
    is_player: bool,
    time: f32,
    font: &UiFont,
    lang: Lang,
) {
    let ink = Color::new(18, 22, 28, 255);
    let flash = h.hit_flash_ticks > 0;
    let bob = if h.dash.is_some() {
        -4.0
    } else {
        (time * 7.5 + h.index as f32 * 1.7).sin().abs() * 3.0
    };
    let knock_y = if h.knockup_ticks > 0 { 16.0 } else { 0.0 };
    let y = h.pos.y - bob - knock_y;
    let f = h.facing.normalize_or(Vec2::new(1.0, 0.0));
    let perp = f.perp();

    let (primary, accent) = if flash {
        (Color::WHITE, Color::WHITE)
    } else if is_player {
        (Color::new(56, 222, 168, 255), Color::new(248, 224, 114, 255))
    } else if h.team == Team::Blue {
        (Color::new(58, 152, 252, 255), Color::new(152, 226, 255, 255))
    } else {
        (Color::new(236, 76, 78, 255), Color::new(255, 178, 134, 255))
    };

    m.draw_ellipse(h.pos.x as i32, (h.pos.y + 12.0) as i32, h.radius + 3.0, 9.0, Color::new(14, 22, 16, 130));
    if is_player {
        m.draw_ellipse_lines(h.pos.x as i32, (h.pos.y + 12.0) as i32, h.radius + 8.0, 12.0, Color::new(255, 236, 110, 235));
    }

    match h.id {
        HeroId::Pan => {
            let drum = Vec2::new(h.pos.x - f.x * 13.0, y - f.y * 8.0);
            m.draw_circle(drum.x as i32, drum.y as i32, 12.0, ink);
            m.draw_circle(drum.x as i32, drum.y as i32, 9.5, Color::new(178, 118, 56, 255));
            m.draw_circle(drum.x as i32, drum.y as i32, 6.0, Color::new(240, 224, 182, 255));
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 6.0) as i32, 12.0, ink);
            m.draw_circle(h.pos.x as i32, (y - 6.0) as i32, 9.5, Color::new(208, 214, 224, 255));
            let sh_pos = Vec2::new(h.pos.x + f.x * 16.0, y + f.y * 12.0);
            m.draw_circle(sh_pos.x as i32, sh_pos.y as i32, 13.0, ink);
            m.draw_circle(sh_pos.x as i32, sh_pos.y as i32, 10.0, accent);
            m.draw_circle(sh_pos.x as i32, sh_pos.y as i32, 5.0, primary);
        }
        HeroId::Jing => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.5, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.5, Color::new(242, 246, 255, 255));
            for k in 0..3 {
                let ang = time * 3.8 + k as f32 * 2.094;
                let sx = h.pos.x + ang.cos() * (h.radius + 7.0);
                let sy = y + ang.sin() * (h.radius + 2.0);
                m.draw_circle(sx as i32, sy as i32, 5.5, ink);
                m.draw_circle(sx as i32, sy as i32, 4.0, Color::new(152, 244, 255, 255));
            }
        }
        HeroId::Cen => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.5, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.5, accent);
            let bow_c = Vec2::new(h.pos.x + f.x * 15.0, y + f.y * 12.0);
            let bow_a = bow_c.add(perp.scale(13.0));
            let bow_b = bow_c.sub(perp.scale(13.0));
            m.draw_line_ex(Vector2::new(bow_a.x, bow_a.y), Vector2::new(bow_b.x, bow_b.y), 4.0, ink);
            m.draw_line_ex(Vector2::new(bow_a.x, bow_a.y), Vector2::new(bow_b.x, bow_b.y), 2.5, Color::new(236, 188, 92, 255));
            let tip = Vec2::new(h.pos.x + f.x * 26.0, y + f.y * 22.0);
            m.draw_line_ex(Vector2::new(h.pos.x, y), Vector2::new(tip.x, tip.y), 2.5, Color::WHITE);
        }
        HeroId::Jin => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 11.0, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.5, Color::new(255, 136, 62, 255));
            let hm = Vec2::new(h.pos.x + f.x * 19.0, y + f.y * 14.0);
            m.draw_rectangle((hm.x - 9.0) as i32, (hm.y - 7.0) as i32, 18, 14, ink);
            m.draw_rectangle((hm.x - 7.0) as i32, (hm.y - 5.0) as i32, 14, 10, Color::new(255, 168, 72, 255));
        }
        HeroId::Lan => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.0, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.0, Color::new(148, 255, 224, 255));
            let fl_a = Vec2::new(h.pos.x + f.x * 12.0 - perp.x * 12.0, y + f.y * 10.0 - perp.y * 12.0);
            let fl_b = Vec2::new(h.pos.x + f.x * 12.0 + perp.x * 12.0, y + f.y * 10.0 + perp.y * 12.0);
            m.draw_line_ex(Vector2::new(fl_a.x, fl_a.y), Vector2::new(fl_b.x, fl_b.y), 4.0, Color::new(112, 248, 198, 255));
        }
        HeroId::Mo => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.0, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.0, Color::new(236, 232, 220, 255));
            let br = Vec2::new(h.pos.x + f.x * 22.0, y + f.y * 18.0);
            m.draw_line_ex(Vector2::new(h.pos.x, y), Vector2::new(br.x, br.y), 4.0, Color::new(42, 46, 58, 255));
            m.draw_circle(br.x as i32, br.y as i32, 6.0, Color::new(28, 32, 44, 255));
        }
        HeroId::Xiao => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.5, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.5, Color::new(212, 132, 255, 255));
            let hk = Vec2::new(h.pos.x + f.x * 18.0, y + f.y * 15.0);
            m.draw_circle_lines(hk.x as i32, hk.y as i32, 8.0, Color::LIGHTGRAY);
        }
        HeroId::Li => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.5, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.5, Color::new(178, 236, 255, 255));
            m.draw_circle_lines(h.pos.x as i32, y as i32, h.radius + 4.0, Color::new(150, 230, 255, 200));
        }
        HeroId::Shuo => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 10.5, ink);
            m.draw_circle(h.pos.x as i32, (y - 5.0) as i32, 8.5, accent);
            let tip = Vec2::new(h.pos.x + f.x * 32.0, y + f.y * 26.0);
            m.draw_line_ex(Vector2::new(h.pos.x - f.x * 8.0, y - f.y * 6.0), Vector2::new(tip.x, tip.y), 4.0, ink);
            m.draw_line_ex(Vector2::new(h.pos.x - f.x * 8.0, y - f.y * 6.0), Vector2::new(tip.x, tip.y), 2.5, Color::GOLD);
        }
        HeroId::Kui => {
            m.draw_circle(h.pos.x as i32, y as i32, h.radius + 2.0, ink);
            m.draw_circle(h.pos.x as i32, y as i32, h.radius - 0.5, primary);
            m.draw_rectangle((h.pos.x - 9.0) as i32, (y - 11.0) as i32, 18, 12, ink);
            m.draw_rectangle((h.pos.x - 7.0) as i32, (y - 9.0) as i32, 14, 8, Color::new(255, 204, 84, 255));
        }
    }

    if h.shield > 0.0 {
        m.draw_circle_lines(h.pos.x as i32, y as i32, h.radius + 6.0, Color::new(210, 248, 255, 235));
        m.draw_circle(h.pos.x as i32, y as i32, h.radius + 5.0, Color::new(140, 235, 255, 42));
    }

    // Status pills (ROOTED / KNOCKUP / SLOW)
    let status = if h.knockup_ticks > 0 {
        Some((match lang { Lang::Zh => "击飞！", Lang::En => "AIR!" }, Color::GOLD))
    } else if h.root_ticks > 0 {
        Some((match lang { Lang::Zh => "禁锢", Lang::En => "ROOT" }, Color::ORANGE))
    } else if h.slow_ticks > 0 {
        Some((match lang { Lang::Zh => "减速", Lang::En => "SLOW" }, Color::SKYBLUE))
    } else {
        None
    };
    if let Some((txt, col)) = status {
        let tw = font.measure_text(txt, 15);
        font.draw_text(txt, (h.pos.x as i32) - tw / 2, (y - h.radius - 35.0) as i32, 15, col);
    }

    let bar_col = if is_player {
        Color::new(72, 236, 168, 255)
    } else if h.team == Team::Blue {
        Color::new(72, 174, 255, 255)
    } else {
        Color::new(244, 86, 86, 255)
    };
    draw_hp_bar(
        m,
        h.pos.x,
        y - h.radius - 17.0,
        56.0,
        h.hp / h.max_hp,
        (h.shield / h.max_hp).min(0.6),
        bar_col,
        Some(h.level),
    );
}

pub fn draw_hp_bar<T: RaylibDraw>(
    m: &mut T,
    cx: f32,
    y: f32,
    w: f32,
    hp_ratio: f32,
    shield_ratio: f32,
    col: Color,
    level: Option<u8>,
) {
    let x = (cx - w * 0.5) as i32;
    let yi = y as i32;
    let wi = w as i32;
    m.draw_rectangle(x - 1, yi - 1, wi + 2, 9, Color::new(14, 18, 24, 230));
    let fill_w = (w * hp_ratio.clamp(0.0, 1.0)) as i32;
    m.draw_rectangle(x, yi, fill_w, 7, col);
    if fill_w > 2 {
        m.draw_rectangle(x, yi, fill_w, 2, Color::new(255, 255, 255, 65));
    }
    if shield_ratio > 0.01 {
        m.draw_rectangle(x, yi, (w * shield_ratio.clamp(0.0, 1.0)) as i32, 3, Color::new(240, 250, 255, 235));
    }
    if let Some(lv) = level {
        m.draw_rectangle(x - 18, yi - 4, 17, 15, Color::new(22, 28, 38, 245));
        m.draw_rectangle_lines(x - 18, yi - 4, 17, 15, Color::GOLD);
        m.draw_text(&lv.to_string(), x - 13, yi - 2, 12, Color::RAYWHITE);
    }
}

/// Draws a scalable 2.5D inked hero portrait for the BP Draft & roster cards.
#[allow(clippy::too_many_arguments)]
pub fn draw_hero_portrait<T: RaylibDraw>(
    m: &mut T,
    id: HeroId,
    cx: f32,
    cy: f32,
    primary: Color,
    accent: Color,
    scale: f32,
    time: f32,
) {
    let ink = Color::new(18, 22, 28, 255);
    let r = 22.0 * scale;
    let bob = (time * 3.0).sin() * 2.0 * scale;
    let y = cy - bob;

    m.draw_ellipse(cx as i32, (cy + 14.0 * scale) as i32, r + 2.0 * scale, 7.0 * scale, Color::new(10, 14, 22, 130));
    match id {
        HeroId::Pan => {
            m.draw_circle((cx - 12.0 * scale) as i32, (y - 3.0 * scale) as i32, 11.0 * scale, ink);
            m.draw_circle((cx - 12.0 * scale) as i32, (y - 3.0 * scale) as i32, 8.5 * scale, Color::new(178, 118, 56, 255));
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 6.0 * scale) as i32, 11.0 * scale, ink);
            m.draw_circle(cx as i32, (y - 6.0 * scale) as i32, 8.5 * scale, Color::new(212, 218, 228, 255));
            m.draw_circle((cx + 14.0 * scale) as i32, (y + 4.0 * scale) as i32, 12.0 * scale, ink);
            m.draw_circle((cx + 14.0 * scale) as i32, (y + 4.0 * scale) as i32, 9.5 * scale, accent);
            m.draw_circle((cx + 14.0 * scale) as i32, (y + 4.0 * scale) as i32, 4.5 * scale, primary);
        }
        HeroId::Jing => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 10.0 * scale, ink);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 8.0 * scale, Color::new(242, 246, 255, 255));
            for k in 0..3 {
                let ang = time * 3.2 + k as f32 * 2.094;
                let sx = cx + ang.cos() * (r + 7.0 * scale);
                let sy = y + ang.sin() * (r + 2.0 * scale);
                m.draw_circle(sx as i32, sy as i32, 5.0 * scale, ink);
                m.draw_circle(sx as i32, sy as i32, 3.6 * scale, Color::new(152, 244, 255, 255));
            }
        }
        HeroId::Cen => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 10.0 * scale, ink);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 8.0 * scale, accent);
            let bx = cx + 14.0 * scale;
            m.draw_line_ex(
                Vector2::new(bx, y - 13.0 * scale),
                Vector2::new(bx, y + 13.0 * scale),
                3.5 * scale,
                ink,
            );
            m.draw_line_ex(
                Vector2::new(bx, y - 13.0 * scale),
                Vector2::new(bx, y + 13.0 * scale),
                2.0 * scale,
                Color::new(236, 188, 92, 255),
            );
            m.draw_line_ex(
                Vector2::new(cx, y),
                Vector2::new(cx + 24.0 * scale, y),
                2.2 * scale,
                Color::WHITE,
            );
        }
        HeroId::Jin => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 10.0 * scale, Color::new(255, 136, 62, 255));
            m.draw_rectangle((cx + 8.0 * scale) as i32, (y - 8.0 * scale) as i32, (16.0 * scale) as i32, (12.0 * scale) as i32, accent);
        }
        HeroId::Lan => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 9.5 * scale, Color::new(148, 255, 224, 255));
            m.draw_line_ex(Vector2::new(cx - 14.0 * scale, y + 8.0 * scale), Vector2::new(cx + 16.0 * scale, y + 2.0 * scale), 3.0 * scale, accent);
        }
        HeroId::Mo => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 9.5 * scale, Color::new(238, 234, 224, 255));
            m.draw_line_ex(Vector2::new(cx - 8.0 * scale, y + 10.0 * scale), Vector2::new(cx + 16.0 * scale, y - 10.0 * scale), 3.5 * scale, ink);
        }
        HeroId::Xiao => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 10.0 * scale, Color::new(212, 132, 255, 255));
            m.draw_circle_lines((cx + 14.0 * scale) as i32, y as i32, 7.5 * scale, Color::LIGHTGRAY);
        }
        HeroId::Li => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 10.0 * scale, Color::new(178, 236, 255, 255));
            m.draw_circle_lines(cx as i32, y as i32, r + 5.0 * scale, Color::new(168, 238, 255, 220));
        }
        HeroId::Shuo => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_circle(cx as i32, (y - 5.0 * scale) as i32, 10.0 * scale, accent);
            m.draw_line_ex(Vector2::new(cx - 12.0 * scale, y + 8.0 * scale), Vector2::new(cx + 22.0 * scale, y - 10.0 * scale), 3.2 * scale, Color::GOLD);
        }
        HeroId::Kui => {
            m.draw_circle(cx as i32, y as i32, r + 2.0 * scale, ink);
            m.draw_circle(cx as i32, y as i32, r, primary);
            m.draw_rectangle((cx - 9.0 * scale) as i32, (y - 10.0 * scale) as i32, (18.0 * scale) as i32, (11.0 * scale) as i32, Color::new(255, 204, 84, 255));
        }
    }
}
