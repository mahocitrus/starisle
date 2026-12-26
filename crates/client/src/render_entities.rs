use raylib::prelude::*;
use xianting_sim::hero::{effective_skill_range, HeroId};
use xianting_sim::map::Team;
use xianting_sim::math::Vec2;
use xianting_sim::targeting::TargetId;
use xianting_sim::world::{HeroEntity, SimWorld, TelegraphShape, TowerKind, ZoneKind, OUTER_TOWER_SHIELD_END_TICK};

use crate::i18n::{Lang, UiFont};
use crate::pixel_art::PixelAtlas;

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

pub struct PixelParticle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub color: Color,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
}

pub struct VfxState {
    pub texts: Vec<FloatingText>,
    pub beams: Vec<BeamVfx>,
    pub rings: Vec<RingVfx>,
    pub particles: Vec<PixelParticle>,
    pub banner_text: String,
    pub banner_color: Color,
    pub banner_timer: f32,
    pub shake_timer: f32,
    pub shake_max_timer: f32,
    pub shake_intensity: f32,
    rng_state: u32,
}

impl Default for VfxState {
    fn default() -> Self {
        Self {
            texts: Vec::with_capacity(48),
            beams: Vec::with_capacity(24),
            rings: Vec::with_capacity(16),
            particles: Vec::with_capacity(96),
            banner_text: String::new(),
            banner_color: Color::GOLD,
            banner_timer: 0.0,
            shake_timer: 0.0,
            shake_max_timer: 0.01,
            shake_intensity: 0.0,
            rng_state: 0x1357_9BDF,
        }
    }
}

impl VfxState {
    fn next_f32(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x & 0xFFFF) as f32 / 65535.0
    }

    /// Spawns a crisp retro burst of square pixel sparks.
    pub fn spawn_burst(&mut self, pos: Vec2, color: Color, count: usize, speed: f32) {
        if self.particles.len() > 140 {
            return;
        }
        for i in 0..count {
            let angle = (i as f32 / count.max(1) as f32) * std::f32::consts::TAU
                + (self.next_f32() - 0.5) * 0.55;
            let spd = speed * (0.45 + self.next_f32() * 0.75);
            let life = 0.22 + self.next_f32() * 0.24;
            let size = if self.next_f32() > 0.5 { 6.0 } else { 4.0 };
            self.particles.push(PixelParticle {
                pos,
                vel: Vec2::new(angle.cos() * spd, angle.sin() * spd),
                color,
                size,
                life,
                max_life: life,
            });
        }
    }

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

        for p in &mut self.particles {
            p.life -= dt;
            p.pos = p.pos.add(p.vel.scale(dt));
            p.vel = p.vel.scale(0.92);
        }
        self.particles.retain(|p| p.life > 0.0);

        if self.banner_timer > 0.0 {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
        }
        if self.shake_timer > 0.0 {
            self.shake_timer = (self.shake_timer - dt).max(0.0);
        }
    }

    pub fn trigger_shake(&mut self, intensity: f32, duration: f32) {
        if intensity <= 0.1 || duration <= 0.0 {
            return;
        }
        let current_mag = if self.shake_timer > 0.0 {
            self.shake_intensity * (self.shake_timer / self.shake_max_timer.max(0.01))
        } else {
            0.0
        };
        if intensity >= current_mag {
            self.shake_intensity = intensity.min(7.5);
            self.shake_timer = duration;
            self.shake_max_timer = duration.max(0.01);
        }
    }

    pub fn shake_offset(&self, time: f32) -> (f32, f32) {
        if self.shake_timer <= 0.0 {
            return (0.0, 0.0);
        }
        let decay = (self.shake_timer / self.shake_max_timer.max(0.01)).clamp(0.0, 1.0);
        let mag = self.shake_intensity * decay * decay;
        ((time * 54.0).sin() * mag, (time * 71.0).cos() * mag)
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
    pixel_art: &PixelAtlas,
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
        m.draw_rectangle(r.x as i32 - 2, r.y as i32 - 2, r.w as i32 + 4, r.h as i32 + 4, ink);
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
        let fill = if tg.is_neutral {
            Color::new(255, 168, 36, (76.0 + progress * 114.0) as u8)
        } else if tg.team == Team::Blue {
            Color::new(66, 206, 255, (58.0 + progress * 92.0) as u8)
        } else {
            Color::new(255, 72, 72, (72.0 + progress * 108.0) as u8)
        };
        let rim = if tg.is_neutral {
            Color::new(255, 230, 128, 255)
        } else if tg.team == Team::Blue {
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

    // 3. Range preview rings (when holding A/J):
    //    Show attack ranges of ALL visible units + player's own 4-color attack/skill ranges.
    let ph = &world.heroes[player_hero_idx];
    if ph.alive && ph.show_all_ranges {
        const CAMP_ATTACK_RANGE: f32 = 210.0;
        const BOSS_ATTACK_RANGE: f32 = 260.0;

        // Towers
        for t in &world.towers {
            if !t.alive || !in_view(t.pos, t.attack_range, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if t.team == ph.team {
                Color::new(82, 192, 255, 130)
            } else {
                Color::new(255, 96, 72, 185)
            };
            m.draw_circle_lines(t.pos.x as i32, t.pos.y as i32, t.attack_range, col);
        }
        // Cores
        for c in &world.cores {
            if !c.alive || !in_view(c.pos, c.attack_range, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if c.team == ph.team {
                Color::new(82, 192, 255, 130)
            } else {
                Color::new(255, 84, 84, 185)
            };
            m.draw_circle_lines(c.pos.x as i32, c.pos.y as i32, c.attack_range, col);
        }
        // Other Heroes
        for h in &world.heroes {
            if !h.alive
                || h.index == player_hero_idx
                || !in_view(h.pos, h.attack_range, min_x, max_x, min_y, max_y)
            {
                continue;
            }
            let col = if h.team == ph.team {
                Color::new(96, 204, 255, 125)
            } else {
                Color::new(255, 102, 102, 175)
            };
            m.draw_circle_lines(h.pos.x as i32, h.pos.y as i32, h.attack_range, col);
        }
        // Minions
        for mn in &world.minions {
            if !mn.alive || !in_view(mn.pos, mn.attack_range, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if mn.team == ph.team {
                Color::new(96, 188, 255, 80)
            } else {
                Color::new(255, 118, 118, 95)
            };
            m.draw_circle_lines(mn.pos.x as i32, mn.pos.y as i32, mn.attack_range, col);
        }
        // Summons (Turrets & BombBots)
        for sm in &world.summons {
            if !sm.alive || !in_view(sm.pos, sm.range, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if sm.team == ph.team {
                Color::new(96, 218, 255, 110)
            } else {
                Color::new(255, 146, 92, 135)
            };
            m.draw_circle_lines(sm.pos.x as i32, sm.pos.y as i32, sm.range, col);
        }
        // Jungle Camps
        for cp in &world.camps {
            if !cp.alive || !in_view(cp.pos, CAMP_ATTACK_RANGE, min_x, max_x, min_y, max_y) {
                continue;
            }
            m.draw_circle_lines(
                cp.pos.x as i32,
                cp.pos.y as i32,
                CAMP_ATTACK_RANGE,
                Color::new(244, 206, 96, 130),
            );
        }
        // Central Boss
        if world.boss.alive && in_view(world.boss.pos, BOSS_ATTACK_RANGE, min_x, max_x, min_y, max_y) {
            m.draw_circle_lines(
                world.boss.pos.x as i32,
                world.boss.pos.y as i32,
                BOSS_ATTACK_RANGE,
                Color::new(224, 126, 255, 170),
            );
        }

        // Player's own 4-color attack & unlocked skill ranges on top
        let s1_r = effective_skill_range(ph.id, 0, &ph.upgrades[0]);
        let s2_r = effective_skill_range(ph.id, 1, &ph.upgrades[1]);
        let s3_r = effective_skill_range(ph.id, 2, &ph.upgrades[2]);
        m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, ph.attack_range, COLOR_RANGE_ATTACK);
        if ph.upgrades[0].is_unlocked() { m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s1_r, COLOR_RANGE_S1); }
        if ph.upgrades[1].is_unlocked() { m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s2_r, COLOR_RANGE_S2); }
        if ph.upgrades[2].is_unlocked() { m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s3_r, COLOR_RANGE_S3); }
    }

    // 4. Gate Towers (pixel-art watchtowers)
    for t in &world.towers {
        if !t.alive || !in_view(t.pos, t.radius + 55.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let team_col = if t.team == Team::Blue {
            Color::new(56, 148, 248, 255)
        } else {
            Color::new(232, 72, 76, 255)
        };
        if ph.alive && !ph.show_all_ranges && ph.pos.dist(t.pos) < t.attack_range + 150.0 {
            m.draw_circle_lines(
                t.pos.x as i32,
                t.pos.y as i32,
                t.attack_range,
                Color::new(team_col.r, team_col.g, team_col.b, 85),
            );
        }
        m.draw_ellipse(t.pos.x as i32, (t.pos.y + 18.0) as i32, t.radius + 10.0, 15.0, Color::new(14, 22, 16, 130));
        pixel_art.draw_tower(t.team, t.pos.x, t.pos.y - 18.0, 2.35, Color::WHITE);

        if t.kind == TowerKind::Outer && world.tick < OUTER_TOWER_SHIELD_END_TICK {
            m.draw_circle_lines(t.pos.x as i32, t.pos.y as i32, t.radius + 12.0, Color::new(255, 226, 118, 220));
        }
        draw_hp_bar(m, t.pos.x, t.pos.y - 72.0, 68.0, t.hp / t.max_hp, 0.0, team_col, None);
    }

    // 4b. Summons (Kui Turrets & BombBots)
    for sm in &world.summons {
        if !sm.alive || !in_view(sm.pos, sm.radius + 24.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let col = if sm.team == Team::Blue {
            Color::new(72, 198, 255, 255)
        } else {
            Color::new(255, 108, 92, 255)
        };
        m.draw_ellipse(sm.pos.x as i32, (sm.pos.y + 10.0) as i32, sm.radius + 2.0, 6.0, Color::new(14, 20, 16, 120));
        pixel_art.draw_summon(sm.team, sm.kind, sm.pos.x, sm.pos.y - 2.0, 36.0, sm.team == Team::Red, Color::WHITE);
        draw_hp_bar(m, sm.pos.x, sm.pos.y - sm.radius - 14.0, 34.0, sm.hp / sm.max_hp, 0.0, col, None);
    }

    // 5. Team Cores (pixel-art crystal monuments)
    for c in &world.cores {
        if !c.alive || !in_view(c.pos, c.radius + 65.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let col = if c.team == Team::Blue {
            Color::new(66, 176, 255, 255)
        } else {
            Color::new(246, 86, 88, 255)
        };
        let bob = (time * 2.8).sin() * 3.5;
        m.draw_ellipse(c.pos.x as i32, (c.pos.y + 24.0) as i32, c.radius + 14.0, 20.0, Color::new(14, 20, 24, 135));
        pixel_art.draw_core(c.team, c.pos.x, c.pos.y - 12.0 + bob, 2.45, Color::WHITE);

        if !world.is_core_vulnerable(c.team) {
            m.draw_circle_lines(c.pos.x as i32, c.pos.y as i32, c.radius + 12.0, Color::new(255, 232, 118, 235));
            m.draw_circle_lines(c.pos.x as i32, c.pos.y as i32, c.radius + 15.0, Color::new(255, 232, 118, 125));
        }
        draw_hp_bar(m, c.pos.x, c.pos.y - c.radius - 30.0, 88.0, c.hp / c.max_hp, 0.0, col, None);
    }

    // 6. Minions (16-bit pixel soldiers)
    for (idx, mn) in world.minions.iter().enumerate() {
        if !mn.alive || !in_view(mn.pos, mn.radius + 22.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let bob = ((time * 9.0 + idx as f32).sin().abs() * 3.0).round();
        let col = if mn.team == Team::Blue {
            Color::new(72, 168, 255, 255)
        } else {
            Color::new(238, 86, 86, 255)
        };
        let spr_sz = (mn.radius * 2.7).clamp(32.0, 48.0);
        m.draw_ellipse(mn.pos.x as i32, (mn.pos.y + 9.0) as i32, mn.radius + 1.0, 5.5, Color::new(16, 24, 16, 115));
        pixel_art.draw_minion(mn.team, mn.kind, mn.pos.x, mn.pos.y - 4.0 - bob, spr_sz, mn.team == Team::Red, Color::WHITE);
        draw_hp_bar(m, mn.pos.x, mn.pos.y - mn.radius - 14.0, 28.0, mn.hp / mn.max_hp, 0.0, col, None);
    }

    // 7. Jungle Camps (pixel golems & river spirits)
    for (idx, cp) in world.camps.iter().enumerate() {
        if !cp.alive || !in_view(cp.pos, cp.radius + 28.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let bob = ((time * 3.2 + idx as f32 * 2.0).sin() * 3.0).round();
        m.draw_ellipse(cp.pos.x as i32, (cp.pos.y + 15.0) as i32, cp.radius + 5.0, 9.5, Color::new(16, 26, 16, 125));
        pixel_art.draw_camp(cp.kind, cp.pos.x, cp.pos.y - 6.0 - bob, 56.0, Color::WHITE);
        draw_hp_bar(m, cp.pos.x, cp.pos.y - cp.radius - 20.0, 48.0, cp.hp / cp.max_hp, 0.0, Color::GOLD, None);
    }

    // 7b. Contested Lane Healing Orbs
    for orb in &world.healing_orbs {
        if !in_view(orb.pos, orb.radius + 32.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        if orb.alive {
            let bob = ((time * 4.5).sin() * 4.0).round();
            let pulse = (time * 5.0).sin() * 3.0;
            m.draw_ellipse(orb.pos.x as i32, (orb.pos.y + 12.0) as i32, 16.0, 6.0, Color::new(14, 24, 18, 120));
            m.draw_circle(orb.pos.x as i32, (orb.pos.y - 4.0 + bob) as i32, 16.0 + pulse * 0.4, Color::new(74, 242, 152, 85));
            m.draw_circle(orb.pos.x as i32, (orb.pos.y - 4.0 + bob) as i32, 11.0, Color::new(92, 255, 168, 240));
            m.draw_circle(orb.pos.x as i32, (orb.pos.y - 6.0 + bob) as i32, 5.0, Color::new(235, 255, 242, 245));
            m.draw_circle_lines(orb.pos.x as i32, (orb.pos.y - 4.0 + bob) as i32, 16.0 + pulse * 0.4, Color::new(210, 255, 182, 235));
        } else {
            let prog = 1.0 - (orb.respawn_ticks as f32 / orb.max_respawn_ticks.max(1) as f32).clamp(0.0, 1.0);
            m.draw_circle_lines(orb.pos.x as i32, orb.pos.y as i32, 14.0, Color::new(72, 142, 98, 125));
            m.draw_circle_sector_lines(
                Vector2::new(orb.pos.x, orb.pos.y),
                14.0,
                -90.0,
                -90.0 + 360.0 * prog,
                16,
                Color::new(112, 242, 168, 195),
            );
        }
    }

    // 8. Central Boss (pixel-art horned arcane guardian)
    if world.boss.alive && in_view(world.boss.pos, world.boss.radius + 45.0, min_x, max_x, min_y, max_y) {
        let bp = world.boss.pos;
        let bob = ((time * 3.2).sin() * 4.0).round();
        let pulse = (time * 4.5).sin() * 3.0;
        m.draw_ellipse(bp.x as i32, (bp.y + 24.0) as i32, world.boss.radius + 12.0, 14.0, Color::new(18, 12, 26, 145));
        m.draw_circle_lines(bp.x as i32, bp.y as i32, world.boss.radius + 12.0 + pulse, Color::new(224, 126, 255, 200));
        pixel_art.draw_boss(bp.x, bp.y - 10.0 - bob, 98.0, Color::WHITE);
        draw_hp_bar(m, bp.x, bp.y - world.boss.radius - 32.0, 86.0, world.boss.hp / world.boss.max_hp, 0.0, Color::VIOLET, None);
    }

    // 9. Heroes (crisp 16-bit pixel-art sprites + unmistakable team/player ground rings)
    for h in &world.heroes {
        if let Some(mirror) = h.mirror {
            if in_view(mirror.pos, 32.0, min_x, max_x, min_y, max_y) {
                let rot = time * 4.0;
                m.draw_circle(mirror.pos.x as i32, mirror.pos.y as i32, 16.0, Color::new(108, 234, 255, 75));
                m.draw_circle_lines(mirror.pos.x as i32, mirror.pos.y as i32, 18.0 + rot.sin() * 2.0, Color::new(165, 246, 255, 235));
            }
        }
        if !h.alive || !in_view(h.pos, h.radius + 44.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        draw_hero_character(m, h, pixel_art, h.index == player_hero_idx, time, font, lang);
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

    // 11. Projectiles (crisp pixel bolts with glowing cores)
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
        let sz = (p.radius * 1.35).clamp(10.0, 22.0) as i32;
        let half = sz / 2;
        m.draw_rectangle(p.pos.x as i32 - half - 2, p.pos.y as i32 - half - 2, sz + 4, sz + 4, ink);
        m.draw_rectangle(p.pos.x as i32 - half, p.pos.y as i32 - half, sz, sz, col);
        m.draw_rectangle(p.pos.x as i32 - half / 2, p.pos.y as i32 - half / 2, (sz / 2).max(4), (sz / 2).max(4), Color::WHITE);
    }

    // 12. Transient Combat VFX: beams, pixel sparks, detonation shockwaves, floating damage numbers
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
    for pt in &vfx.particles {
        if !in_view(pt.pos, 16.0, min_x, max_x, min_y, max_y) {
            continue;
        }
        let a = ((pt.life / pt.max_life).clamp(0.0, 1.0) * 255.0) as u8;
        let s = pt.size as i32;
        m.draw_rectangle(pt.pos.x as i32 - s / 2 - 1, pt.pos.y as i32 - s / 2 - 1, s + 2, s + 2, Color::new(14, 18, 24, a));
        m.draw_rectangle(pt.pos.x as i32 - s / 2, pt.pos.y as i32 - s / 2, s, s, Color::new(pt.color.r, pt.color.g, pt.color.b, a));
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

#[allow(clippy::too_many_arguments)]
fn draw_hero_character<T: RaylibDraw>(
    m: &mut T,
    h: &HeroEntity,
    pixel_art: &PixelAtlas,
    is_player: bool,
    time: f32,
    font: &UiFont,
    lang: Lang,
) {
    let flash = h.hit_flash_ticks > 0;
    let bob = if h.dash.is_some() {
        -4.0
    } else {
        ((time * 7.5 + h.index as f32 * 1.7).sin().abs() * 3.0).round()
    };
    let knock_y = if h.knockup_ticks > 0 { 16.0 } else { 0.0 };
    let y = h.pos.y - bob - knock_y;
    let flip_x = h.facing.x < -0.05;

    // Ground shadow + unmistakable team color aura ring under feet
    m.draw_ellipse(h.pos.x as i32, (h.pos.y + 14.0) as i32, h.radius + 4.0, 9.5, Color::new(14, 22, 16, 135));
    let foot_ring = if is_player {
        Color::new(255, 236, 102, 245)
    } else if h.team == Team::Blue {
        Color::new(72, 184, 255, 225)
    } else {
        Color::new(255, 86, 86, 225)
    };
    m.draw_ellipse_lines(h.pos.x as i32, (h.pos.y + 14.0) as i32, h.radius + 7.0, 11.5, foot_ring);
    if is_player {
        m.draw_ellipse_lines(h.pos.x as i32, (h.pos.y + 14.0) as i32, h.radius + 10.0, 13.5, Color::new(96, 255, 192, 190));
    }

    // Crisp 24x24 pixel-art hero sprite scaled up cleanly with nearest-neighbor filtering
    let tint = if flash {
        Color::new(255, 188, 188, 255)
    } else {
        Color::WHITE
    };
    pixel_art.draw_hero(h.id, h.pos.x, y - 6.0, 62.0, flip_x, tint);

    if h.shield > 0.0 {
        m.draw_circle_lines(h.pos.x as i32, (y - 2.0) as i32, h.radius + 8.0, Color::new(210, 248, 255, 235));
        m.draw_circle(h.pos.x as i32, (y - 2.0) as i32, h.radius + 7.0, Color::new(140, 235, 255, 42));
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
        font.draw_text(txt, (h.pos.x as i32) - tw / 2, (y - h.radius - 40.0) as i32, 15, col);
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
        y - h.radius - 22.0,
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
    m.draw_rectangle(x - 1, yi - 1, wi + 2, 9, Color::new(14, 18, 24, 235));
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

/// Draws a crisp pixel-art hero portrait for the BP Draft & team slots.
#[allow(clippy::too_many_arguments)]
pub fn draw_hero_portrait<T: RaylibDraw>(
    m: &mut T,
    pixel_art: &PixelAtlas,
    id: HeroId,
    cx: f32,
    cy: f32,
    primary: Color,
    _accent: Color,
    scale: f32,
    time: f32,
    dimmed: bool,
) {
    let bob = ((time * 3.0).sin() * 2.0 * scale).round();
    let y = cy - bob;
    let spr_size = (64.0 * scale).clamp(28.0, 72.0);
    m.draw_ellipse(
        cx as i32,
        (cy + 16.0 * scale) as i32,
        20.0 * scale,
        6.5 * scale,
        Color::new(10, 14, 22, 140),
    );
    m.draw_circle_lines(
        cx as i32,
        cy as i32,
        22.0 * scale,
        Color::new(primary.r, primary.g, primary.b, if dimmed { 70 } else { 145 }),
    );
    let tint = if dimmed {
        Color::new(120, 120, 128, 210)
    } else {
        Color::WHITE
    };
    pixel_art.draw_hero(id, cx, y, spr_size, false, tint);
}
