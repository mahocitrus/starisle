use raylib::prelude::*;
use xianting_sim::hero::{effective_skill_range, hero_spec};
use xianting_sim::input::{PadInputProcessor, UpgradeChoice};
use xianting_sim::map::{Lane, Team};
use xianting_sim::world::{MatchOutcome, SimWorld, LEVEL_XP, MAX_LEVEL, TICK_RATE};

use crate::i18n::{hero_name, Lang, UiFont};
use crate::pixel_art::draw_pixel_panel;
use crate::render_entities::{
    VfxState, COLOR_RANGE_ATTACK, COLOR_RANGE_S1, COLOR_RANGE_S2, COLOR_RANGE_S3,
};

/// Draws the responsive bilingual v2 HUD designed for both compact Web/handheld viewports
/// (508x286, 640x480) and desktop widescreen (960x720, 1280x720).
#[allow(clippy::too_many_arguments)]
pub fn draw_hud(
    d: &mut RaylibDrawHandle<'_>,
    world: &SimWorld,
    vfx: &VfxState,
    player_idx: usize,
    pad: &PadInputProcessor,
    show_overlay_menu: bool,
    sfx_muted: bool,
    cam_rect: (f32, f32, f32, f32),
    sw: i32,
    sh: i32,
    font: &UiFont,
    lang: Lang,
) {
    let compact = sw < 560 || sh < 360;
    let h = &world.heroes[player_idx];

    draw_top_scoreboard(d, world, sw, compact, font, lang);
    draw_minimap(d, world, player_idx, cam_rect, sw, compact);
    draw_player_badge(d, h, sfx_muted, compact, font, lang);

    // Event Toast Banner
    if vfx.banner_timer > 0.0 && !vfx.banner_text.is_empty() {
        let alpha = (vfx.banner_timer.min(0.6) / 0.6 * 235.0) as u8;
        let fs = if compact { 14 } else { 18 };
        let tw = font.measure_text(&vfx.banner_text, fs);
        let bw = tw + 28;
        let bh = if compact { 24 } else { 30 };
        let bx = (sw - bw) / 2;
        let by = if compact { 44 } else { 58 };
        d.draw_rectangle(bx, by, bw, bh, Color::new(14, 18, 26, alpha));
        d.draw_rectangle_lines(
            bx,
            by,
            bw,
            bh,
            Color::new(vfx.banner_color.r, vfx.banner_color.g, vfx.banner_color.b, alpha),
        );
        font.draw_text(
            &vfx.banner_text,
            bx + 14,
            by + (bh - fs) / 2,
            fs,
            Color::new(vfx.banner_color.r, vfx.banner_color.g, vfx.banner_color.b, alpha),
        );
    }

    // Opening Match Start Countdown
    if world.outcome == MatchOutcome::Ongoing && world.tick < 155 {
        let (msg, col) = match lang {
            Lang::Zh => {
                if world.tick < 60 {
                    ("基地集结出发：2", Color::GOLD)
                } else if world.tick < 120 {
                    ("基地集结出发：1", Color::GOLD)
                } else {
                    ("全军出击！", Color::new(92, 248, 168, 255))
                }
            }
            Lang::En => {
                if world.tick < 60 {
                    ("DEPLOY FROM BASE: 2", Color::GOLD)
                } else if world.tick < 120 {
                    ("DEPLOY FROM BASE: 1", Color::GOLD)
                } else {
                    ("FIGHT!", Color::new(92, 248, 168, 255))
                }
            }
        };
        let fs = if compact { 17 } else { 26 };
        let tw = font.measure_text(msg, fs);
        let bw = tw + 34;
        let bh = if compact { 32 } else { 46 };
        let bx = (sw - bw) / 2;
        let by = sh / 2 - bh / 2 - if compact { 26 } else { 48 };
        d.draw_rectangle(bx, by, bw, bh, Color::new(12, 18, 28, 220));
        d.draw_rectangle_lines(bx, by, bw, bh, col);
        font.draw_text(msg, (sw - tw) / 2, by + (bh - fs) / 2, fs, col);
    }

    // Respawn Banner
    if !h.alive && world.outcome == MatchOutcome::Ongoing {
        let secs = (h.respawn_ticks as f32 / TICK_RATE as f32).ceil() as i32;
        let msg = match lang {
            Lang::Zh => format!("复活倒计时：{} 秒", secs.max(1)),
            Lang::En => format!("RESPAWNING IN {}s", secs.max(1)),
        };
        let fs = if compact { 14 } else { 18 };
        let tw = font.measure_text(&msg, fs);
        let bw = tw + 28;
        let bh = if compact { 26 } else { 34 };
        let bx = (sw - bw) / 2;
        let by = if vfx.banner_timer > 0.0 && !vfx.banner_text.is_empty() {
            if compact { 72 } else { 94 }
        } else if compact {
            44
        } else {
            58
        };
        d.draw_rectangle(bx, by, bw, bh, Color::new(120, 22, 24, 215));
        d.draw_rectangle_lines(bx, by, bw, bh, Color::new(255, 190, 120, 235));
        font.draw_text(&msg, (sw - tw) / 2, by + (bh - fs) / 2, fs, Color::RAYWHITE);
    }

    let boss_tier = world.team_boss_buffs[h.team.index()].tier;
    let deck_top = draw_bottom_skill_deck(d, h, boss_tier, sw, sh, compact, font, lang);

    // Non-Pausing Live Upgrade Popup (0->1 unlock + 1->2 + 2->3)
    if let Some(popup) = pad.active_upgrade() {
        let spec = hero_spec(h.id);
        let tier = h.upgrades[popup.skill_slot].tier;
        let sk_spec = &spec.skills[popup.skill_slot];
        let pair = match tier {
            0 => &sk_spec.tier1,
            1 => &sk_spec.tier2,
            _ => &sk_spec.tier3,
        };
        let pw = if compact { (sw - 16).min(430) } else { (sw - 24).min(600) };
        let ph = if compact { 82 } else { 116 };
        let px = (sw - pw) / 2;
        let py = deck_top - ph - 8;
        draw_pixel_panel(d, px, py, pw, ph, Color::new(14, 20, 30, 244), Color::GOLD);

        let left_col = if popup.selected == Some(UpgradeChoice::Left) {
            Color::GOLD
        } else {
            Color::LIGHTGRAY
        };
        let right_col = if popup.selected == Some(UpgradeChoice::Right) {
            Color::GOLD
        } else {
            Color::LIGHTGRAY
        };
        let half_w = (pw - 26) / 2;
        let box_y = py + if compact { 22 } else { 30 };
        let box_h = if compact { 46 } else { 60 };
        d.draw_rectangle(px + 8, box_y, half_w, box_h, Color::new(24, 34, 48, 228));
        d.draw_rectangle(px + 18 + half_w, box_y, half_w, box_h, Color::new(24, 34, 48, 228));
        d.draw_rectangle_lines(px + 8, box_y, half_w, box_h, left_col);
        d.draw_rectangle_lines(px + 18 + half_w, box_y, half_w, box_h, right_col);

        let title_fs = if compact { 13 } else { 17 };
        let opt_fs = if compact { 13 } else { 16 };
        let sub_fs = if compact { 11 } else { 14 };
        let title_str = match (tier == 0, lang) {
            (true, Lang::Zh) => format!("解锁「{}」+ 定位属性（实时不暂停）", sk_spec.name_zh),
            (false, Lang::Zh) => format!("升级「{}」-> {}阶（实时不暂停）", sk_spec.name_zh, tier + 1),
            (true, Lang::En) => format!("UNLOCK {} + STAT PIVOT (LIVE)", sk_spec.name_en),
            (false, Lang::En) => format!("UPGRADE {} -> LV.{} (LIVE)", sk_spec.name_en, tier + 1),
        };
        font.draw_text(&title_str, px + 10, py + 4, title_fs, Color::GOLD);

        let (l_name, l_sum, r_name, r_sum) = match lang {
            Lang::Zh => (
                format!("< 左：{}", pair[0].name_zh),
                pair[0].summary_zh,
                format!("右：{} >", pair[1].name_zh),
                pair[1].summary_zh,
            ),
            Lang::En => (
                format!("< L: {}", pair[0].name_en),
                pair[0].summary_en,
                format!("R: {} >", pair[1].name_en),
                pair[1].summary_en,
            ),
        };
        font.draw_text(&l_name, px + 14, box_y + 4, opt_fs, left_col);
        font.draw_text(l_sum, px + 14, box_y + if compact { 22 } else { 30 }, sub_fs, Color::RAYWHITE);
        font.draw_text(&r_name, px + 24 + half_w, box_y + 4, opt_fs, right_col);
        font.draw_text(r_sum, px + 24 + half_w, box_y + if compact { 22 } else { 30 }, sub_fs, Color::RAYWHITE);

        if !compact {
            let hint = match lang {
                Lang::Zh => "十字键左/右选分支，松开确认 | 居中松开取消",
                Lang::En => "D-pad Left/Right + Release to Confirm | Center = Cancel",
            };
            let hw = font.measure_text(hint, 13);
            font.draw_text(hint, px + (pw - hw) / 2, py + ph - 20, 13, Color::GRAY);
        }
    }

    // Non-Pausing Overlay Menu
    if show_overlay_menu {
        let mw = if compact { 286 } else { 404 };
        let mh = if compact { 126 } else { 174 };
        let mx = (sw - mw) / 2;
        let my = if compact { 46 } else { 66 };
        draw_pixel_panel(d, mx, my, mw, mh, Color::new(12, 16, 24, 240), Color::SKYBLUE);
        let fs = if compact { 13 } else { 16 };
        let step = if compact { 19 } else { 26 };
        match lang {
            Lang::Zh => {
                font.draw_text("战局菜单（实时不暂停）", mx + 14, my + 8, fs, Color::SKYBLUE);
                font.draw_text("1/2/3 或 Select：切换操控英雄", mx + 14, my + 8 + step, fs, Color::RAYWHITE);
                font.draw_text("R：同阵容重开 | M：返回主菜单", mx + 14, my + 8 + step * 2, fs, Color::GOLD);
                font.draw_text("T：切换语言（中文 / EN）", mx + 14, my + 8 + step * 3, fs, Color::new(112, 236, 178, 255));
                let sfx_txt = if sfx_muted { "V：开启音效（当前静音）" } else { "V：静音 / 开启音效" };
                font.draw_text(sfx_txt, mx + 14, my + 8 + step * 4, fs, Color::new(255, 206, 112, 255));
                font.draw_text("Esc / Start：关闭菜单", mx + 14, my + 8 + step * 5, fs, Color::LIGHTGRAY);
            }
            Lang::En => {
                font.draw_text("MENU (LIVE - NO PAUSE)", mx + 14, my + 8, fs, Color::SKYBLUE);
                font.draw_text("1/2/3 or Select: Switch Hero", mx + 14, my + 8 + step, fs, Color::RAYWHITE);
                font.draw_text("R: Rematch | M: Main Menu / BP", mx + 14, my + 8 + step * 2, fs, Color::GOLD);
                font.draw_text("T: Switch Language (ZH / EN)", mx + 14, my + 8 + step * 3, fs, Color::new(112, 236, 178, 255));
                let sfx_txt = if sfx_muted { "V: Unmute SFX (Muted)" } else { "V: Mute / Unmute SFX" };
                font.draw_text(sfx_txt, mx + 14, my + 8 + step * 4, fs, Color::new(255, 206, 112, 255));
                font.draw_text("Esc / Start: Close Overlay", mx + 14, my + 8 + step * 5, fs, Color::LIGHTGRAY);
            }
        }
    }

    // Victory / Defeat Overlay
    if world.outcome != MatchOutcome::Ongoing {
        let (msg, col) = match (world.outcome, lang) {
            (MatchOutcome::Winner(Team::Blue), Lang::Zh) => {
                ("蓝方胜利！（A：再战 | B：主菜单）", Color::new(96, 214, 255, 255))
            }
            (MatchOutcome::Winner(Team::Red), Lang::Zh) => {
                ("红方胜利！（A：再战 | B：主菜单）", Color::new(255, 108, 108, 255))
            }
            (MatchOutcome::Draw, Lang::Zh) => ("平局！（A：再战 | B：主菜单）", Color::GOLD),
            (MatchOutcome::Winner(Team::Blue), Lang::En) => {
                ("BLUE VICTORY!  (A: Rematch | B: Menu)", Color::new(96, 214, 255, 255))
            }
            (MatchOutcome::Winner(Team::Red), Lang::En) => {
                ("RED VICTORY!  (A: Rematch | B: Menu)", Color::new(255, 108, 108, 255))
            }
            (MatchOutcome::Draw, Lang::En) => ("MATCH DRAW!  (A: Rematch | B: Menu)", Color::GOLD),
            (MatchOutcome::Ongoing, _) => ("", Color::GOLD),
        };
        let fs = if compact { 15 } else { 21 };
        let tw = font.measure_text(msg, fs);
        let bw = tw + 36;
        let bh = if compact { 40 } else { 54 };
        draw_pixel_panel(d, (sw - bw) / 2, sh / 2 - bh / 2, bw, bh, Color::new(12, 16, 24, 242), col);
        font.draw_text(msg, (sw - tw) / 2, sh / 2 - fs / 2, fs, col);
    }
}

fn draw_top_scoreboard(
    d: &mut RaylibDrawHandle<'_>,
    world: &SimWorld,
    sw: i32,
    compact: bool,
    font: &UiFont,
    lang: Lang,
) {
    let blue_kills: u16 = world.heroes.iter().filter(|h| h.team == Team::Blue).map(|h| h.kills).sum();
    let red_kills: u16 = world.heroes.iter().filter(|h| h.team == Team::Red).map(|h| h.kills).sum();
    let blue_towers = world.towers.iter().filter(|t| t.team == Team::Blue && t.alive).count();
    let red_towers = world.towers.iter().filter(|t| t.team == Team::Red && t.alive).count();

    // v2: Elapsed match clock (no 15-minute hard cutoff!)
    let elapsed_sec = world.tick / TICK_RATE;
    let clock = format!("{:02}:{:02}", elapsed_sec / 60, elapsed_sec % 60);

    let boss_tag = if world.boss.alive {
        match (world.boss.stage, lang) {
            (1, Lang::Zh) => "古代魔像已现！".to_string(),
            (2, Lang::Zh) => "暴走魔像已现！".to_string(),
            (_, Lang::Zh) => "泰坦巨像已现！".to_string(),
            (1, Lang::En) => "GOLEM LIVE!".to_string(),
            (2, Lang::En) => "RAMPAGE LIVE!".to_string(),
            (_, Lang::En) => "TITAN LIVE!".to_string(),
        }
    } else {
        let rem = world.boss.next_spawn_tick.saturating_sub(world.tick) / TICK_RATE;
        match lang {
            Lang::Zh => format!("巨像 {:02}:{:02}", rem / 60, rem % 60),
            Lang::En => format!("TITAN {:02}:{:02}", rem / 60, rem % 60),
        }
    };

    let pw = if compact { 184 } else if sw < 800 { 216 } else { 260 };
    let ph = if compact { 24 } else { 32 };
    let px = (sw - pw) / 2;
    let py = 4;

    draw_pixel_panel(d, px, py, pw, ph, Color::new(14, 20, 28, 228), Color::new(112, 134, 158, 220));

    let fs = if compact { 13 } else { 17 };
    let ty = py + (ph - fs) / 2;

    // 4 Blue tower pips + kills
    for i in 0..4 {
        let c = if i < blue_towers {
            Color::new(72, 178, 255, 255)
        } else {
            Color::new(48, 56, 68, 255)
        };
        d.draw_rectangle(px + 6 + i as i32 * 7, py + ph / 2 - 3, 5, 6, c);
    }
    font.draw_text(&blue_kills.to_string(), px + 38, ty, fs, Color::new(98, 198, 255, 255));

    let cw = font.measure_text(&clock, fs);
    font.draw_text(&clock, px + (pw - cw) / 2, ty, fs, Color::RAYWHITE);

    let rk_str = red_kills.to_string();
    let rkw = font.measure_text(&rk_str, fs);
    font.draw_text(&rk_str, px + pw - 38 - rkw, ty, fs, Color::new(255, 108, 108, 255));
    for i in 0..4 {
        let c = if i < red_towers {
            Color::new(248, 88, 88, 255)
        } else {
            Color::new(48, 56, 68, 255)
        };
        d.draw_rectangle(px + pw - 32 + i as i32 * 7, py + ph / 2 - 3, 5, 6, c);
    }

    // Boss pill under scoreboard
    let bfs = if compact { 12 } else { 14 };
    let btw = font.measure_text(&boss_tag, bfs);
    let bpw = btw + 16;
    let bph = if compact { 17 } else { 22 };
    let bpx = (sw - bpw) / 2;
    let bpy = py + ph + 2;
    let bcol = if world.boss.alive {
        Color::new(236, 128, 255, 255)
    } else {
        Color::new(238, 198, 96, 255)
    };
    draw_pixel_panel(d, bpx, bpy, bpw, bph, Color::new(20, 16, 28, 220), Color::new(bcol.r, bcol.g, bcol.b, 195));
    font.draw_text(&boss_tag, bpx + 7, bpy + (bph - bfs) / 2, bfs, bcol);
}

fn draw_player_badge(
    d: &mut RaylibDrawHandle<'_>,
    h: &xianting_sim::world::HeroEntity,
    sfx_muted: bool,
    compact: bool,
    font: &UiFont,
    lang: Lang,
) {
    let bw = if compact { 156 } else { 198 };
    let bh = if compact { 50 } else { 64 };
    let bx = 6;
    let by = 4;

    draw_pixel_panel(d, bx, by, bw, bh, Color::new(14, 20, 28, 228), Color::new(72, 224, 174, 215));

    let fs = if compact { 12 } else { 16 };
    let head = format!("{} Lv.{}  {}/{}", hero_name(h.id, lang), h.level, h.kills, h.deaths);
    font.draw_text(&head, bx + 6, by + 4, fs, Color::RAYWHITE);

    if h.skill_points > 0 {
        let sp = format!("+{}", h.skill_points);
        let spw = font.measure_text(&sp, fs) + 8;
        d.draw_rectangle(bx + bw - spw - 4, by + 3, spw, fs + 3, Color::GOLD);
        font.draw_text(&sp, bx + bw - spw, by + 4, fs, Color::BLACK);
    }

    // HP bar
    let bar_x = bx + 6;
    let bar_y = by + if compact { 20 } else { 25 };
    let bar_w = bw - 12;
    let bar_h = if compact { 12 } else { 16 };
    d.draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(28, 34, 42, 240));
    let fill = ((bar_w as f32) * (h.hp / h.max_hp).clamp(0.0, 1.0)) as i32;
    d.draw_rectangle(bar_x, bar_y, fill, bar_h, Color::new(62, 214, 146, 255));
    if h.shield > 0.0 {
        let sw_bar = ((bar_w as f32) * (h.shield / h.max_hp).min(1.0)) as i32;
        d.draw_rectangle(bar_x, bar_y, sw_bar, 3, Color::WHITE);
    }
    let hp_txt = format!("{}/{}", h.hp as i32, h.max_hp as i32);
    let hfs = if compact { 10 } else { 13 };
    let htw = font.measure_text(&hp_txt, hfs);
    font.draw_text(&hp_txt, bar_x + (bar_w - htw) / 2, bar_y + (bar_h - hfs) / 2, hfs, Color::BLACK);

    // XP progress bar right below HP bar
    let xp_y = bar_y + bar_h + if compact { 3 } else { 4 };
    let xp_h = if compact { 11 } else { 14 };
    d.draw_rectangle(bar_x, xp_y, bar_w, xp_h, Color::new(22, 26, 38, 240));
    let (xp_ratio, xp_txt, xp_col) = if h.level >= MAX_LEVEL {
        (1.0f32, "XP MAX".to_string(), Color::new(240, 198, 72, 255))
    } else {
        let prev = LEVEL_XP[(h.level.saturating_sub(1)) as usize];
        let next = LEVEL_XP[h.level as usize];
        let cur = (h.xp - prev).max(0.0);
        let need = (next - prev).max(1.0);
        (
            (cur / need).clamp(0.0, 1.0),
            format!("XP {}/{}", cur.floor() as i32, need as i32),
            Color::new(98, 166, 255, 255),
        )
    };
    let xp_fill = ((bar_w as f32) * xp_ratio) as i32;
    d.draw_rectangle(bar_x, xp_y, xp_fill, xp_h, xp_col);
    if xp_fill > 2 {
        d.draw_rectangle(bar_x, xp_y, xp_fill, 2, Color::new(255, 255, 255, 70));
    }
    let xfs = if compact { 10 } else { 12 };
    let xtw = font.measure_text(&xp_txt, xfs);
    let xp_txt_col = if h.level >= MAX_LEVEL { Color::BLACK } else { Color::RAYWHITE };
    font.draw_text(&xp_txt, bar_x + (bar_w - xtw) / 2, xp_y + (xp_h - xfs) / 2, xfs, xp_txt_col);

    if sfx_muted {
        let m_lbl = match lang {
            Lang::Zh => "静音 [V]",
            Lang::En => "MUTE [V]",
        };
        let mfs = if compact { 10 } else { 12 };
        let mw = font.measure_text(m_lbl, mfs) + 10;
        let my = by + bh + 3;
        draw_pixel_panel(d, bx, my, mw, mfs + 4, Color::new(48, 20, 24, 225), Color::new(240, 98, 98, 220));
        font.draw_text(m_lbl, bx + 5, my + 2, mfs, Color::new(255, 168, 168, 255));
    }
}

fn draw_minimap(
    d: &mut RaylibDrawHandle<'_>,
    world: &SimWorld,
    player_idx: usize,
    cam_rect: (f32, f32, f32, f32),
    sw: i32,
    compact: bool,
) {
    let mw = if compact { 106.0 } else if sw < 800 { 144.0 } else { 176.0 };
    let mh = mw * (world.map.height / world.map.width);
    let mx = sw as f32 - mw - 6.0;
    let my = 4.0;
    let sx = mw / world.map.width;
    let sy = mh / world.map.height;

    let to_mm = |x: f32, y: f32| Vector2::new(mx + x * sx, my + y * sy);

    draw_pixel_panel(d, mx as i32 - 2, my as i32 - 2, mw as i32 + 4, mh as i32 + 4, Color::new(10, 16, 22, 228), Color::new(118, 144, 164, 220));

    let poly = world.map.arena_polygon();
    let center = to_mm(world.map.width * 0.5, world.map.height * 0.5);
    for i in 0..poly.len() {
        let a = to_mm(poly[i].x, poly[i].y);
        let b = to_mm(poly[(i + 1) % poly.len()].x, poly[(i + 1) % poly.len()].y);
        d.draw_triangle(center, b, a, Color::new(58, 96, 36, 255));
    }

    for lane in [Lane::Top, Lane::Bottom] {
        let wps = world.map.lane_waypoints(Team::Blue, lane);
        let pts = [world.map.core_pos(Team::Blue), wps[0], wps[1], wps[2], wps[3], wps[4], wps[5]];
        for seg in pts.windows(2) {
            d.draw_line_ex(
                to_mm(seg[0].x, seg[0].y),
                to_mm(seg[1].x, seg[1].y),
                if compact { 2.2 } else { 3.2 },
                Color::new(152, 144, 112, 220),
            );
        }
    }

    for w in &world.map.walls {
        d.draw_rectangle(
            (mx + w.x * sx) as i32,
            (my + w.y * sy) as i32,
            (w.w * sx).max(2.0) as i32,
            (w.h * sy).max(2.0) as i32,
            Color::new(34, 42, 46, 240),
        );
    }

    for orb in &world.healing_orbs {
        if orb.alive {
            let p = to_mm(orb.pos.x, orb.pos.y);
            d.draw_circle(p.x as i32, p.y as i32, 2.2, Color::new(92, 255, 168, 255));
        }
    }

    for cp in &world.camps {
        if cp.alive {
            let p = to_mm(cp.pos.x, cp.pos.y);
            let col = if cp.home_team.is_none() { Color::SKYBLUE } else { Color::GOLD };
            d.draw_circle(p.x as i32, p.y as i32, 2.2, col);
        }
    }
    if world.boss.alive {
        let bp = to_mm(world.boss.pos.x, world.boss.pos.y);
        d.draw_circle(bp.x as i32, bp.y as i32, if compact { 3.5 } else { 4.5 }, Color::VIOLET);
    }

    for t in &world.towers {
        if !t.alive { continue; }
        let p = to_mm(t.pos.x, t.pos.y);
        let c = if t.team == Team::Blue { Color::SKYBLUE } else { Color::RED };
        d.draw_rectangle(p.x as i32 - 2, p.y as i32 - 2, 4, 4, c);
    }
    for c_ent in &world.cores {
        if !c_ent.alive { continue; }
        let p = to_mm(c_ent.pos.x, c_ent.pos.y);
        let c = if c_ent.team == Team::Blue {
            Color::new(96, 206, 255, 255)
        } else {
            Color::new(255, 96, 96, 255)
        };
        d.draw_circle(p.x as i32, p.y as i32, if compact { 3.5 } else { 4.5 }, c);
    }

    for h in &world.heroes {
        if !h.alive { continue; }
        let p = to_mm(h.pos.x, h.pos.y);
        let is_p = h.index == player_idx;
        let c = if is_p {
            Color::new(96, 255, 186, 255)
        } else if h.team == Team::Blue {
            Color::new(84, 174, 255, 255)
        } else {
            Color::new(255, 86, 86, 255)
        };
        let r = if is_p { 3.2 } else { 2.4 };
        d.draw_circle(p.x as i32, p.y as i32, r + 0.8, Color::BLACK);
        d.draw_circle(p.x as i32, p.y as i32, r, c);
    }

    // When holding Attack (A/J), display player's attack & unlocked skill ranges on the minimap
    // (especially useful for long-range skills that extend beyond the camera viewport).
    let ph = &world.heroes[player_idx];
    if ph.alive && ph.show_all_ranges {
        let pp = to_mm(ph.pos.x, ph.pos.y);
        unsafe {
            raylib::ffi::BeginScissorMode(mx as i32, my as i32, mw as i32, mh as i32);
        }
        d.draw_circle_lines(pp.x as i32, pp.y as i32, ph.attack_range * sx, COLOR_RANGE_ATTACK);
        let skill_cols = [COLOR_RANGE_S1, COLOR_RANGE_S2, COLOR_RANGE_S3];
        for s in 0..3 {
            if ph.upgrades[s].is_unlocked() {
                let r = effective_skill_range(ph.id, s, &ph.upgrades[s]) * sx;
                d.draw_circle_lines(pp.x as i32, pp.y as i32, r, skill_cols[s]);
            }
        }
        unsafe {
            raylib::ffi::EndScissorMode();
        }
    }

    let (vx0, vy0, vx1, vy1) = cam_rect;
    let rx = (mx + vx0.clamp(0.0, world.map.width) * sx) as i32;
    let ry = (my + vy0.clamp(0.0, world.map.height) * sy) as i32;
    let rw = ((vx1.clamp(0.0, world.map.width) - vx0.clamp(0.0, world.map.width)) * sx).max(6.0) as i32;
    let rh = ((vy1.clamp(0.0, world.map.height) - vy0.clamp(0.0, world.map.height)) * sy).max(4.0) as i32;
    d.draw_rectangle_lines(rx, ry, rw, rh, Color::new(255, 255, 255, 165));
}

#[allow(clippy::too_many_arguments)]
fn draw_bottom_skill_deck(
    d: &mut RaylibDrawHandle<'_>,
    h: &xianting_sim::world::HeroEntity,
    boss_tier: u8,
    sw: i32,
    sh: i32,
    compact: bool,
    font: &UiFont,
    lang: Lang,
) -> i32 {
    let spec = hero_spec(h.id);
    let card_w = if compact { 98 } else if sw < 800 { 156 } else { 164 };
    let card_h = if compact { 42 } else { 58 };
    let atk_w = if compact { 78 } else if sw < 800 { 116 } else { 126 };
    let gap = if compact { 6 } else { 8 };
    let total_w = atk_w + card_w * 3 + gap * 3;
    let start_x = (sw - total_w) / 2;
    let top_y = sh - card_h - 6;

    draw_pixel_panel(d, start_x - 6, top_y - 4, total_w + 12, card_h + 8, Color::new(12, 18, 26, 222), Color::new(96, 120, 146, 205));

    let atk_bg = if h.show_all_ranges {
        Color::new(72, 62, 24, 240)
    } else {
        Color::new(26, 36, 48, 230)
    };
    d.draw_rectangle(start_x, top_y, atk_w, card_h, atk_bg);
    d.draw_rectangle_lines(start_x, top_y, atk_w, card_h, COLOR_RANGE_ATTACK);
    let fs1 = if compact { 12 } else { 16 };
    let fs2 = if compact { 10 } else { 14 };
    let (atk_l1, atk_l2) = match lang {
        Lang::Zh => ("普攻 [A/J]", "按住:射程"),
        Lang::En => ("ATK [A/J]", "Hold:Rng"),
    };
    font.draw_text(atk_l1, start_x + 6, top_y + 5, fs1, COLOR_RANGE_ATTACK);
    font.draw_text(atk_l2, start_x + 6, top_y + if compact { 22 } else { 31 }, fs2, Color::LIGHTGRAY);

    let keys = ["X/K", "Y/L", "B/I"];
    let colors = [COLOR_RANGE_S1, COLOR_RANGE_S2, COLOR_RANGE_S3];
    for s in 0..3 {
        let bx = start_x + atk_w + gap + (s as i32) * (card_w + gap);
        let unlocked = h.upgrades[s].is_unlocked();
        let ready = unlocked && h.skill_charges[s] > 0;
        let can_up = h.skill_points > 0 && h.upgrades[s].tier < 3;

        let bg = if !unlocked {
            Color::new(16, 18, 24, 235)
        } else if ready {
            Color::new(26, 40, 56, 235)
        } else {
            Color::new(18, 22, 28, 230)
        };
        d.draw_rectangle(bx, top_y, card_w, card_h, bg);

        if unlocked && !ready && h.skill_cd_ticks[s] > 0 {
            let max_cd = h.effective_skill_cd_ticks(s, boss_tier).max(1) as f32;
            let ratio = (h.skill_cd_ticks[s] as f32 / max_cd).clamp(0.0, 1.0);
            let h_fill = (card_h as f32 * ratio) as i32;
            d.draw_rectangle(bx, top_y + card_h - h_fill, card_w, h_fill, Color::new(8, 12, 18, 165));
        }

        let border = if can_up {
            Color::GOLD
        } else if !unlocked {
            Color::new(66, 74, 86, 200)
        } else {
            colors[s]
        };
        d.draw_rectangle_lines(bx, top_y, card_w, card_h, border);

        let line1 = match lang {
            Lang::Zh => format!("{} [{}]", spec.skills[s].name_zh, keys[s]),
            Lang::En => format!("{} [{}]", spec.skills[s].name_en, keys[s]),
        };
        let line2 = if !unlocked {
            if can_up {
                match lang {
                    Lang::Zh => "长按解锁！".to_string(),
                    Lang::En => "HOLD=UNLOCK!".to_string(),
                }
            } else {
                match lang {
                    Lang::Zh => "未解锁 (0级)".to_string(),
                    Lang::En => "LOCKED (Lv0)".to_string(),
                }
            }
        } else if ready {
            if can_up {
                match lang {
                    Lang::Zh => "长按升级！".to_string(),
                    Lang::En => "HOLD=UPG!".to_string(),
                }
            } else {
                match lang {
                    Lang::Zh => format!("就绪 {}/{}", h.skill_charges[s], h.skill_max_charges[s]),
                    Lang::En => format!("RDY {}/{}", h.skill_charges[s], h.skill_max_charges[s]),
                }
            }
        } else {
            format!("{:.1}s", h.skill_cd_ticks[s] as f32 / TICK_RATE as f32)
        };
        font.draw_text(
            &line1,
            bx + 6,
            top_y + 4,
            fs1,
            if unlocked { colors[s] } else { Color::GRAY },
        );
        font.draw_text(
            &line2,
            bx + 6,
            top_y + if compact { 22 } else { 31 },
            fs2,
            if can_up {
                Color::GOLD
            } else if unlocked {
                Color::RAYWHITE
            } else {
                Color::DARKGRAY
            },
        );

        for t in 0..3 {
            let pip_col = if t < h.upgrades[s].tier {
                Color::GOLD
            } else {
                Color::new(56, 68, 82, 220)
            };
            d.draw_rectangle(bx + card_w - 26 + t as i32 * 7, top_y + 7, 5, 5, pip_col);
        }
    }

    top_y
}
