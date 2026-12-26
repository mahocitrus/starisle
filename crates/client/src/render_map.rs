use raylib::prelude::*;
use xianting_sim::map::{CampKind, Lane, MapLayout, Team};
use xianting_sim::math::Vec2;
use xianting_sim::world::SimWorld;

use crate::pixel_art::{PixelAtlas, TileKind};

fn to_v2(v: Vec2) -> Vector2 {
    Vector2::new(v.x, v.y)
}

/// Fast point-in-convex-polygon test for the octagonal arena (clockwise in Y-down space).
fn point_in_octagon(pt: Vec2, poly: &[Vec2; 8]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..8 {
        let a = poly[i];
        let b = poly[(i + 1) % 8];
        let cross = (b.x - a.x) * (pt.y - a.y) - (b.y - a.y) * (pt.x - a.x);
        if cross.abs() > 1e-3 {
            if sign == 0.0 {
                sign = cross;
            } else if (cross > 0.0) != (sign > 0.0) {
                return false;
            }
        }
    }
    true
}

/// Draws the entire 2.5D 5600x3360 twin-lane pixel-art arena:
/// tiled canyon water, cliff drop-offs + waterfalls, pixel-art meadow & mossy jungle tiles,
/// arched cobblestone twin lanes, carved stone team sanctuaries, 6 camp clearings, Boss altar,
/// pixel-block rock walls, and swaying decorative foliage.
#[allow(clippy::too_many_arguments)]
pub fn draw_map_terrain<T: RaylibDraw>(
    m: &mut T,
    world: &SimWorld,
    pixel_art: &PixelAtlas,
    time: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    let map = &world.map;
    let poly = map.arena_polygon();

    // 1. Deep canyon water / valley backdrop outside the floating octagonal arena.
    m.draw_rectangle(
        (min_x - 100.0) as i32,
        (min_y - 100.0) as i32,
        (max_x - min_x + 200.0) as i32,
        (max_y - min_y + 200.0) as i32,
        Color::new(26, 74, 102, 255),
    );

    // Pixel-art water tiles across visible viewport outside/around the island
    let tile_sz = 96.0f32;
    if pixel_art.is_loaded() {
        let drift = (time * 14.0) % tile_sz;
        let x0 = ((min_x - tile_sz) / tile_sz).floor() as i32;
        let x1 = ((max_x + tile_sz) / tile_sz).ceil() as i32;
        let y0 = ((min_y - tile_sz) / tile_sz).floor() as i32;
        let y1 = ((max_y + tile_sz) / tile_sz).ceil() as i32;
        let water_tint = Color::new(210, 232, 245, 220);
        for ty in y0..=y1 {
            let wy = ty as f32 * tile_sz;
            for tx in x0..=x1 {
                let wx = tx as f32 * tile_sz + drift;
                let center_pt = Vec2::new(wx + tile_sz * 0.5, wy + tile_sz * 0.5);
                if !point_in_octagon(center_pt, &poly) {
                    pixel_art.draw_tile(TileKind::Water, wx, wy, tile_sz, water_tint);
                }
            }
        }
    }

    // 2. 2.5D rocky cliff skirt dropping off below the arena's bottom & lower-diagonal edges.
    draw_cliff_skirt(m, &poly, time);

    // 3. Main sunlit emerald meadow octagon (base fill + seamless 16-bit pixel meadow tiles).
    let center = Vector2::new(map.width * 0.5, map.height * 0.5);
    let grass_base = Color::new(102, 160, 44, 255);
    let grass_rim = Color::new(72, 120, 32, 255);
    for i in 0..poly.len() {
        let a = to_v2(poly[i]);
        let b = to_v2(poly[(i + 1) % poly.len()]);
        // Raylib DrawTriangle expects counter-clockwise in screen space (Y-down): (center, b, a)
        m.draw_triangle(center, b, a, grass_base);
    }

    let cx = map.width * 0.5;
    let cy = map.height * 0.5;

    // 4. Oval Central Jungle floor base (richer mossy forest green, scaled to 5600x3360).
    m.draw_ellipse(cx as i32, cy as i32, 1086.0, 806.0, Color::new(58, 102, 38, 255));
    m.draw_ellipse(cx as i32, cy as i32, 1026.0, 753.0, Color::new(68, 118, 44, 255));
    m.draw_ellipse_lines(cx as i32, cy as i32, 1086.0, 806.0, Color::new(42, 74, 26, 210));

    // Seamless pixel-art meadow & jungle moss tiles culled tightly to viewport & octagon interior
    if pixel_art.is_loaded() {
        let x0 = ((min_x.max(0.0)) / tile_sz).floor() as i32;
        let x1 = ((max_x.min(map.width)) / tile_sz).ceil() as i32;
        let y0 = ((min_y.max(0.0)) / tile_sz).floor() as i32;
        let y1 = ((max_y.min(map.height)) / tile_sz).ceil() as i32;
        let meadow_tint = Color::new(255, 255, 255, 195);
        let jungle_tint = Color::new(240, 252, 236, 215);
        for ty in y0..=y1 {
            let wy = ty as f32 * tile_sz;
            for tx in x0..=x1 {
                let wx = tx as f32 * tile_sz;
                // Only draw tiles whose corners stay safely inside the octagon to preserve crisp beveled edges
                let c0 = Vec2::new(wx + 12.0, wy + 12.0);
                let c1 = Vec2::new(wx + tile_sz - 12.0, wy + tile_sz - 12.0);
                let c2 = Vec2::new(wx + tile_sz - 12.0, wy + 12.0);
                let c3 = Vec2::new(wx + 12.0, wy + tile_sz - 12.0);
                if !(point_in_octagon(c0, &poly)
                    && point_in_octagon(c1, &poly)
                    && point_in_octagon(c2, &poly)
                    && point_in_octagon(c3, &poly))
                {
                    continue;
                }
                let mid_x = wx + tile_sz * 0.5;
                let mid_y = wy + tile_sz * 0.5;
                let nx = (mid_x - cx) / 1010.0;
                let ny = (mid_y - cy) / 738.0;
                if nx * nx + ny * ny <= 1.0 {
                    pixel_art.draw_tile(TileKind::Jungle, wx, wy, tile_sz, jungle_tint);
                } else {
                    pixel_art.draw_tile(TileKind::Meadow, wx, wy, tile_sz, meadow_tint);
                }
            }
        }
    }

    // 4 wide jungle-to-lane dirt connectors linking Top/Bottom lanes into the central jungle.
    let corridor_col = Color::new(146, 134, 94, 175);
    for &(kx, ky) in &[
        (1993.0, 793.0),
        (3607.0, 793.0),
        (1993.0, 2567.0),
        (3607.0, 2567.0),
    ] {
        if kx + 150.0 >= min_x && kx - 150.0 <= max_x && ky + 190.0 >= min_y && ky - 190.0 <= max_y {
            m.draw_rectangle(
                (kx - 82.0) as i32,
                (ky - 120.0) as i32,
                164,
                240,
                corridor_col,
            );
            m.draw_rectangle_lines(
                (kx - 82.0) as i32,
                (ky - 120.0) as i32,
                164,
                240,
                Color::new(98, 92, 64, 180),
            );
        }
    }

    // 5. Arched Cobblestone Twin Lanes (Top & Bottom) following exact waypoints.
    draw_twin_lanes(m, map);

    // 6. Blue & Red Stone Sanctuaries + Glowing Rune Fountains.
    draw_base_sanctuary(m, map, Team::Blue, time, min_x, max_x, min_y, max_y);
    draw_base_sanctuary(m, map, Team::Red, time, min_x, max_x, min_y, max_y);

    // 7. 6 Jungle Camp Clearings (4 safe Stone Golems + 2 contested River Spirits) & Central Boss Altar.
    for camp in map.camp_spawns() {
        let cp = camp.pos;
        if cp.x + 110.0 >= min_x && cp.x - 110.0 <= max_x && cp.y + 110.0 >= min_y && cp.y - 110.0 <= max_y {
            match camp.kind {
                CampKind::StoneGolem => {
                    m.draw_circle(cp.x as i32, cp.y as i32, 82.0, Color::new(98, 124, 62, 220));
                    m.draw_circle(cp.x as i32, cp.y as i32, 66.0, Color::new(136, 132, 98, 200));
                    m.draw_circle_lines(cp.x as i32, cp.y as i32, 82.0, Color::new(42, 60, 28, 230));
                }
                CampKind::RiverSpiritTop => {
                    m.draw_circle(cp.x as i32, cp.y as i32, 90.0, Color::new(54, 128, 134, 215));
                    m.draw_circle(cp.x as i32, cp.y as i32, 72.0, Color::new(92, 178, 174, 195));
                    m.draw_circle_lines(cp.x as i32, cp.y as i32, 90.0, Color::new(140, 238, 228, 235));
                }
                CampKind::RiverSpiritBot => {
                    m.draw_circle(cp.x as i32, cp.y as i32, 90.0, Color::new(134, 102, 54, 215));
                    m.draw_circle(cp.x as i32, cp.y as i32, 72.0, Color::new(178, 146, 86, 195));
                    m.draw_circle_lines(cp.x as i32, cp.y as i32, 90.0, Color::new(244, 206, 120, 235));
                }
            }
        }
    }
    draw_boss_altar(m, world, time, min_x, max_x, min_y, max_y);

    // 8. Arena outer stone parapet / inked cliff rim.
    for i in 0..poly.len() {
        let a = to_v2(poly[i]);
        let b = to_v2(poly[(i + 1) % poly.len()]);
        m.draw_line_ex(a, b, 12.0, grass_rim);
        m.draw_line_ex(a, b, 4.5, Color::new(24, 34, 20, 240));
    }

    // 9. 3D-extruded inked pixel-block rock walls & swaying decorative foliage clusters.
    draw_rock_walls(m, map, min_x, max_x, min_y, max_y);
    draw_speed_pads(m, map, time, min_x, max_x, min_y, max_y);
    draw_decorative_foliage(m, map, time, min_x, max_x, min_y, max_y);
}

fn draw_speed_pads<T: RaylibDraw>(
    m: &mut T,
    map: &MapLayout,
    time: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    let pulse = (time * 4.2).sin() * 4.0;
    for pad in map.speed_pads() {
        let p = pad.pos;
        if p.x + 80.0 < min_x || p.x - 80.0 > max_x || p.y + 80.0 < min_y || p.y - 80.0 > max_y {
            continue;
        }
        m.draw_circle(p.x as i32, p.y as i32, pad.radius, Color::new(36, 148, 178, 85));
        m.draw_circle(p.x as i32, p.y as i32, pad.radius * 0.65, Color::new(98, 232, 248, 95));
        m.draw_circle_lines(p.x as i32, p.y as i32, pad.radius + pulse * 0.5, Color::new(146, 246, 255, 215));
        m.draw_circle_lines(p.x as i32, p.y as i32, (pad.radius * 0.55 + pulse * 0.4).max(12.0), Color::new(255, 234, 138, 195));
    }
}

fn draw_cliff_skirt<T: RaylibDraw>(m: &mut T, poly: &[Vec2; 8], time: f32) {
    let drop = 116.0;
    // Lower visible cliff edges: (4->5 bot-right), (5->6 bottom), (6->7 bot-left)
    let cliff_faces = [(4, 5), (5, 6), (6, 7)];
    let rock_dark = Color::new(66, 72, 82, 255);
    let rock_mid = Color::new(94, 102, 112, 255);
    let ink = Color::new(20, 26, 34, 245);

    for (i0, i1) in cliff_faces {
        let a = to_v2(poly[i0]);
        let b = to_v2(poly[i1]);
        let a_bot = Vector2::new(a.x, a.y + drop);
        let b_bot = Vector2::new(b.x, b.y + drop);

        // Two triangles forming the vertical cliff wall
        m.draw_triangle(a, b, a_bot, rock_mid);
        m.draw_triangle(b, b_bot, a_bot, rock_dark);
        m.draw_line_ex(a_bot, b_bot, 4.0, ink);
        m.draw_line_ex(a, a_bot, 3.0, ink);
        m.draw_line_ex(b, b_bot, 3.0, ink);
    }

    // Animated pixel waterfalls spilling off the bottom cliff face
    let foam_shift = ((time * 62.0) % 28.0).floor();
    let wy = poly[5].y;
    for &wx in &[1960.0, 2800.0, 3640.0] {
        m.draw_rectangle((wx - 28.0) as i32, wy as i32, 56, (drop + 16.0) as i32, Color::new(58, 168, 218, 225));
        m.draw_rectangle((wx - 16.0) as i32, wy as i32, 32, (drop + 16.0) as i32, Color::new(132, 220, 248, 215));
        for s in 0..3 {
            let fy = wy + ((foam_shift + s as f32 * 36.0) % drop);
            m.draw_rectangle((wx - 18.0) as i32, fy as i32, 36, 8, Color::new(236, 252, 255, 220));
        }
        let splash_w = (32.0 + (time * 5.0 + wx).sin() * 4.0) as i32;
        m.draw_rectangle((wx as i32) - splash_w, (wy + drop + 4.0) as i32, splash_w * 2, 12, Color::new(210, 246, 255, 200));
    }
}

fn draw_twin_lanes<T: RaylibDraw>(m: &mut T, map: &MapLayout) {
    let curb = Color::new(82, 76, 54, 255);
    let stone_outer = Color::new(158, 146, 110, 255);
    let stone_inner = Color::new(186, 174, 134, 255);
    let brick_hi = Color::new(218, 208, 172, 165);
    let brick_lo = Color::new(118, 110, 82, 155);

    for lane in [Lane::Top, Lane::Bottom] {
        let wps = map.lane_waypoints(Team::Blue, lane);
        let pts = [
            map.core_pos(Team::Blue),
            wps[0],
            wps[1],
            wps[2],
            wps[3],
            wps[4],
            wps[5],
        ];

        // Curb border pass
        for seg in pts.windows(2) {
            m.draw_line_ex(to_v2(seg[0]), to_v2(seg[1]), 136.0, curb);
            m.draw_circle(seg[0].x as i32, seg[0].y as i32, 68.0, curb);
        }
        // Outer stone pass
        for seg in pts.windows(2) {
            m.draw_line_ex(to_v2(seg[0]), to_v2(seg[1]), 120.0, stone_outer);
            m.draw_circle(seg[0].x as i32, seg[0].y as i32, 60.0, stone_outer);
        }
        // Sunlit center cobble pass
        for seg in pts.windows(2) {
            m.draw_line_ex(to_v2(seg[0]), to_v2(seg[1]), 88.0, stone_inner);
            m.draw_circle(seg[0].x as i32, seg[0].y as i32, 44.0, stone_inner);
        }
        // Crisp pixel-art flagstones along each lane segment
        for seg in pts.windows(2) {
            let delta = seg[1].sub(seg[0]);
            let len = delta.len();
            let steps = (len / 72.0) as i32;
            for k in 1..steps {
                let t = k as f32 / steps as f32;
                let p = seg[0].add(delta.scale(t));
                let px = p.x as i32;
                let py = p.y as i32;
                let offset = if k % 2 == 0 { -16 } else { 12 };
                m.draw_rectangle(px - 12, py + offset - 6, 24, 12, brick_lo);
                m.draw_rectangle(px - 10, py + offset - 5, 20, 8, brick_hi);
            }
        }
    }
}

fn draw_base_sanctuary<T: RaylibDraw>(
    m: &mut T,
    map: &MapLayout,
    team: Team,
    time: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    let core = map.core_pos(team);
    let fountain = map.fountain_pos(team);
    let mid_x = (core.x + fountain.x) * 0.5;
    if mid_x + 340.0 < min_x || mid_x - 340.0 > max_x || core.y + 340.0 < min_y || core.y - 340.0 > max_y {
        return;
    }

    let (plaza_rim, plaza_fill, accent) = match team {
        Team::Blue => (
            Color::new(42, 82, 128, 255),
            Color::new(76, 114, 152, 255),
            Color::new(112, 212, 255, 220),
        ),
        Team::Red => (
            Color::new(124, 44, 54, 255),
            Color::new(146, 78, 82, 255),
            Color::new(255, 132, 112, 220),
        ),
    };

    // Base stone courtyard spanning fountain and core
    m.draw_circle(mid_x as i32, core.y as i32, 240.0, Color::new(24, 30, 38, 235));
    m.draw_circle(mid_x as i32, core.y as i32, 230.0, plaza_rim);
    m.draw_circle(mid_x as i32, core.y as i32, 212.0, plaza_fill);
    m.draw_circle_lines(mid_x as i32, core.y as i32, 184.0, Color::new(accent.r, accent.g, accent.b, 115));

    // Healing Fountain pool with animated ripple + pixel plus emblem
    let pulse = ((time * 2.2).sin() * 0.5 + 0.5) * 16.0;
    m.draw_circle(fountain.x as i32, fountain.y as i32, 64.0, Color::new(24, 34, 44, 255));
    m.draw_circle(fountain.x as i32, fountain.y as i32, 54.0, Color::new(72, 216, 178, 215));
    m.draw_circle_lines(
        fountain.x as i32,
        fountain.y as i32,
        28.0 + pulse,
        Color::new(210, 255, 240, 230),
    );
    let fx = fountain.x as i32;
    let fy = fountain.y as i32;
    m.draw_rectangle(fx - 12, fy - 4, 24, 8, Color::WHITE);
    m.draw_rectangle(fx - 4, fy - 12, 8, 24, Color::WHITE);
}

fn draw_boss_altar<T: RaylibDraw>(
    m: &mut T,
    world: &SimWorld,
    time: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    let bp = world.map.boss_pos();
    if bp.x + 210.0 < min_x || bp.x - 210.0 > max_x || bp.y + 210.0 < min_y || bp.y - 210.0 > max_y {
        return;
    }
    let pulse = (time * 3.0).sin() * 0.5 + 0.5;
    // Outer stone dais
    m.draw_circle(bp.x as i32, bp.y as i32, 176.0, Color::new(36, 30, 28, 240));
    m.draw_circle(bp.x as i32, bp.y as i32, 164.0, Color::new(118, 96, 72, 255));
    m.draw_circle(bp.x as i32, bp.y as i32, 136.0, Color::new(84, 66, 52, 255));
    let rune_col = if world.boss.alive {
        Color::new(235, 135, 255, (160.0 + pulse * 95.0) as u8)
    } else {
        Color::new(242, 198, 94, (110.0 + pulse * 80.0) as u8)
    };
    m.draw_circle_lines(bp.x as i32, bp.y as i32, 150.0, rune_col);
    m.draw_circle_lines(bp.x as i32, bp.y as i32, 102.0, rune_col);

    // Diamond crest in the center of the altar
    let d = 38.0;
    let pts = [
        Vector2::new(bp.x, bp.y - d),
        Vector2::new(bp.x + d, bp.y),
        Vector2::new(bp.x, bp.y + d),
        Vector2::new(bp.x - d, bp.y),
    ];
    for i in 0..4 {
        m.draw_line_ex(pts[i], pts[(i + 1) % 4], 4.0, rune_col);
    }
}

fn draw_rock_walls<T: RaylibDraw>(
    m: &mut T,
    map: &MapLayout,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    let shadow = Color::new(18, 28, 16, 135);
    let cliff_side = Color::new(72, 80, 90, 255);
    let cliff_top = Color::new(114, 126, 114, 255);
    let moss_cap = Color::new(94, 148, 46, 255);
    let moss_hi = Color::new(134, 192, 62, 255);
    let ink = Color::new(20, 24, 32, 255);

    for w in &map.walls {
        if w.x + w.w + 24.0 < min_x
            || w.x - 24.0 > max_x
            || w.y + w.h + 24.0 < min_y
            || w.y - 24.0 > max_y
        {
            continue;
        }
        let wx = w.x as i32;
        let wy = w.y as i32;
        let ww = w.w as i32;
        let wh = w.h as i32;

        // Crisp 16-bit drop shadow
        m.draw_rectangle(wx + 8, wy + 12, ww, wh, shadow);
        // Dark ink outer block
        m.draw_rectangle(wx - 3, wy - 10, ww + 6, wh + 13, ink);
        // 3D front cliff face
        m.draw_rectangle(wx, wy, ww, wh, cliff_side);
        // Raised sunlit top rock plateau
        let top_h = (wh - 16).max(16);
        m.draw_rectangle(wx + 3, wy - 7, (ww - 6).max(4), top_h, cliff_top);
        // Mossy grass cap on top of rock ridge
        m.draw_rectangle(wx + 8, wy - 4, (ww - 16).max(4), (top_h - 10).max(10), moss_cap);
        m.draw_rectangle(wx + 10, wy - 4, (ww - 20).max(4), 5, moss_hi);
        // Front stone brick seam lines
        let seam_y = wy + wh - 12;
        if seam_y > wy + 4 {
            m.draw_rectangle(wx + 4, seam_y, (ww - 8).max(4), 3, Color::new(48, 54, 62, 220));
        }
    }
}

/// Swaying pixel-art decorative grass tufts along rock walls and outer borders (scaled to 5600x3360).
fn draw_decorative_foliage<T: RaylibDraw>(
    m: &mut T,
    map: &MapLayout,
    time: f32,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
) {
    let tufts: [(f32, f32); 26] = [
        (2287.0, 712.0), (2613.0, 709.0), (2987.0, 709.0), (3301.0, 712.0),
        (2287.0, 2641.0), (2613.0, 2644.0), (2987.0, 2644.0), (3301.0, 2641.0),
        (1611.0, 304.0), (2240.0, 299.0), (2800.0, 293.0), (3360.0, 299.0), (3989.0, 304.0),
        (1611.0, 3056.0), (2240.0, 3061.0), (2800.0, 3067.0), (3360.0, 3061.0), (3989.0, 3056.0),
        (1248.0, 1451.0), (4352.0, 1451.0),
        (1248.0, 1909.0), (4352.0, 1909.0),
        (1528.0, 1237.0), (4072.0, 1237.0),
        (1528.0, 2123.0), (4072.0, 2123.0),
    ];

    let _ = map;
    for (idx, &(tx, ty)) in tufts.iter().enumerate() {
        if tx + 42.0 < min_x || tx - 42.0 > max_x || ty + 42.0 < min_y || ty - 42.0 > max_y {
            continue;
        }
        let sway = ((time * 2.6 + idx as f32 * 0.9).sin() * 2.5).round() as i32;
        let x = tx as i32;
        let y = ty as i32;
        m.draw_rectangle(x - 20, y + 4, 40, 10, Color::new(30, 56, 18, 120));
        // Stepped pixel bush silhouette
        m.draw_rectangle(x - 20, y - 6, 40, 14, Color::new(24, 38, 20, 230));
        m.draw_rectangle(x - 18, y - 4, 36, 10, Color::new(76, 142, 36, 255));
        m.draw_rectangle(x - 12 + sway, y - 14, 24, 12, Color::new(24, 38, 20, 230));
        m.draw_rectangle(x - 10 + sway, y - 12, 20, 10, Color::new(124, 196, 52, 255));
        m.draw_rectangle(x - 6 + sway, y - 12, 10, 4, Color::new(168, 226, 86, 255));
    }
}
