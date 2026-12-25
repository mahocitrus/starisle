use raylib::prelude::*;
use xianting_sim::map::{CampKind, Lane, MapLayout, Team};
use xianting_sim::math::Vec2;
use xianting_sim::world::SimWorld;

fn to_v2(v: Vec2) -> Vector2 {
    Vector2::new(v.x, v.y)
}

/// Draws the entire 2.5D 5600x3360 twin-lane arena inspired by Ancient Stars / Kingdom Rush:
/// cliff drop-offs + waterfalls, sunlit emerald meadow, arched cobblestone twin lanes,
/// carved stone team sanctuaries, oval central jungle, 6 camp clearings, ornate Boss altar,
/// 3D rock walls, and swaying decorative grass tufts.
pub fn draw_map_terrain<T: RaylibDraw>(
    m: &mut T,
    world: &SimWorld,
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
    // Subtle shimmering canyon water bands along the bottom valley
    let wave = (time * 1.4).sin() * 14.0;
    for row in 0..8 {
        let wy = map.height - 150.0 + row as f32 * 52.0;
        if wy >= min_y - 40.0 && wy <= max_y + 40.0 {
            m.draw_rectangle(
                0,
                wy as i32,
                map.width as i32,
                16,
                Color::new(36, 98, 130, 110),
            );
            for band in 0..3 {
                let bx = 260.0 + wave + row as f32 * 110.0 + band as f32 * 1200.0;
                if bx + 260.0 >= min_x && bx <= max_x {
                    m.draw_rectangle(
                        bx as i32,
                        (wy + 4.0) as i32,
                        260,
                        6,
                        Color::new(115, 196, 224, 90),
                    );
                }
            }
        }
    }

    // 2. 2.5D rocky cliff skirt dropping off below the arena's bottom & lower-diagonal edges.
    draw_cliff_skirt(m, &poly, time);

    // 3. Main sunlit emerald meadow octagon (fan from arena center).
    let center = Vector2::new(map.width * 0.5, map.height * 0.5);
    let grass_base = Color::new(108, 166, 44, 255);
    let grass_rim = Color::new(82, 134, 34, 255);
    for i in 0..poly.len() {
        let a = to_v2(poly[i]);
        let b = to_v2(poly[(i + 1) % poly.len()]);
        // Raylib DrawTriangle expects counter-clockwise in screen space (Y-down): (center, b, a)
        m.draw_triangle(center, b, a, grass_base);
    }

    // Subtle sunlit meadow tone patches for hand-painted depth (scaled to 5600x3360).
    let meadow_patches = [
        (1213.0, 1087.0, 240.0, Color::new(124, 182, 52, 110)),
        (1213.0, 2273.0, 240.0, Color::new(124, 182, 52, 110)),
        (4387.0, 1087.0, 240.0, Color::new(124, 182, 52, 110)),
        (4387.0, 2273.0, 240.0, Color::new(124, 182, 52, 110)),
        (2800.0, 520.0, 226.0, Color::new(128, 186, 56, 90)),
        (2800.0, 2840.0, 226.0, Color::new(128, 186, 56, 90)),
    ];
    for (px, py, rad, col) in meadow_patches {
        if px + rad >= min_x && px - rad <= max_x && py + rad >= min_y && py - rad <= max_y {
            m.draw_circle(px as i32, py as i32, rad, col);
        }
    }

    // 4. Oval Central Jungle floor (richer mossy forest green, scaled to 5600x3360).
    let cx = map.width * 0.5;
    let cy = map.height * 0.5;
    m.draw_ellipse(cx as i32, cy as i32, 1086.0, 806.0, Color::new(66, 112, 42, 255));
    m.draw_ellipse(cx as i32, cy as i32, 1026.0, 753.0, Color::new(76, 126, 48, 255));
    m.draw_ellipse_lines(cx as i32, cy as i32, 1086.0, 806.0, Color::new(48, 84, 30, 190));

    // 4 wide jungle-to-lane dirt connectors linking Top/Bottom lanes into the central jungle.
    let corridor_col = Color::new(146, 134, 94, 165);
    for &(kx, ky) in &[
        (1495.0, 595.0),
        (2705.0, 595.0),
        (1495.0, 1925.0),
        (2705.0, 1925.0),
    ] {
        if kx + 140.0 >= min_x && kx - 140.0 <= max_x && ky + 180.0 >= min_y && ky - 180.0 <= max_y {
            m.draw_rectangle_rounded(
                Rectangle::new(kx - 82.0, ky - 128.0, 164.0, 256.0),
                0.45,
                8,
                corridor_col,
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
                    m.draw_circle(cp.x as i32, cp.y as i32, 66.0, Color::new(136, 132, 98, 195));
                    m.draw_circle_lines(cp.x as i32, cp.y as i32, 82.0, Color::new(56, 78, 36, 210));
                }
                CampKind::RiverSpiritTop => {
                    m.draw_circle(cp.x as i32, cp.y as i32, 90.0, Color::new(54, 128, 134, 210));
                    m.draw_circle(cp.x as i32, cp.y as i32, 72.0, Color::new(92, 178, 174, 185));
                    m.draw_circle_lines(cp.x as i32, cp.y as i32, 90.0, Color::new(140, 238, 228, 220));
                }
                CampKind::RiverSpiritBot => {
                    m.draw_circle(cp.x as i32, cp.y as i32, 90.0, Color::new(134, 102, 54, 210));
                    m.draw_circle(cp.x as i32, cp.y as i32, 72.0, Color::new(178, 146, 86, 185));
                    m.draw_circle_lines(cp.x as i32, cp.y as i32, 90.0, Color::new(244, 206, 120, 220));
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
        m.draw_line_ex(a, b, 4.5, Color::new(34, 48, 26, 230));
    }

    // 9. 3D-extruded inked rock walls & swaying decorative foliage clusters.
    draw_rock_walls(m, map, min_x, max_x, min_y, max_y);
    draw_decorative_foliage(m, map, time, min_x, max_x, min_y, max_y);
}

fn draw_cliff_skirt<T: RaylibDraw>(m: &mut T, poly: &[Vec2; 8], time: f32) {
    let drop = 116.0;
    // Lower visible cliff edges: (4->5 bot-right), (5->6 bottom), (6->7 bot-left)
    let cliff_faces = [(4, 5), (5, 6), (6, 7)];
    let rock_dark = Color::new(72, 78, 86, 255);
    let rock_mid = Color::new(98, 106, 114, 255);
    let ink = Color::new(28, 34, 42, 240);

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

    // Animated waterfalls spilling off the bottom cliff face (y = 2320)
    let foam_shift = (time * 62.0) % 28.0;
    let wy = poly[5].y;
    for &wx in &[1960.0, 2800.0, 3640.0] {
        m.draw_rectangle((wx - 28.0) as i32, wy as i32, 56, (drop + 16.0) as i32, Color::new(66, 178, 224, 220));
        m.draw_rectangle((wx - 15.0) as i32, wy as i32, 30, (drop + 16.0) as i32, Color::new(132, 220, 248, 210));
        for s in 0..3 {
            let fy = wy + ((foam_shift + s as f32 * 36.0) % drop);
            m.draw_rectangle((wx - 18.0) as i32, fy as i32, 36, 7, Color::new(230, 250, 255, 200));
        }
        let splash_r = 32.0 + (time * 5.0 + wx).sin() * 3.5;
        m.draw_ellipse(wx as i32, (wy + drop + 10.0) as i32, splash_r, 12.0, Color::new(210, 246, 255, 190));
    }
}

fn draw_twin_lanes<T: RaylibDraw>(m: &mut T, map: &MapLayout) {
    let curb = Color::new(98, 92, 64, 255);
    let stone_outer = Color::new(166, 154, 118, 255);
    let stone_inner = Color::new(192, 180, 140, 255);
    let dash_col = Color::new(218, 208, 172, 130);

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
        // Subtle paving flagstones along each segment
        for seg in pts.windows(2) {
            let delta = seg[1].sub(seg[0]);
            let len = delta.len();
            let steps = (len / 88.0) as i32;
            for k in 1..steps {
                let t = k as f32 / steps as f32;
                let p = seg[0].add(delta.scale(t));
                m.draw_circle(p.x as i32, p.y as i32, 9.0, dash_col);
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
    m.draw_circle(mid_x as i32, core.y as i32, 240.0, Color::new(34, 42, 50, 225));
    m.draw_circle(mid_x as i32, core.y as i32, 230.0, plaza_rim);
    m.draw_circle(mid_x as i32, core.y as i32, 212.0, plaza_fill);
    m.draw_circle_lines(mid_x as i32, core.y as i32, 184.0, Color::new(accent.r, accent.g, accent.b, 95));

    // Healing Fountain pool with animated ripple
    let pulse = ((time * 2.2).sin() * 0.5 + 0.5) * 16.0;
    m.draw_circle(fountain.x as i32, fountain.y as i32, 64.0, Color::new(30, 42, 54, 255));
    m.draw_circle(fountain.x as i32, fountain.y as i32, 54.0, Color::new(72, 216, 178, 210));
    m.draw_circle_lines(
        fountain.x as i32,
        fountain.y as i32,
        28.0 + pulse,
        Color::new(210, 255, 240, 220),
    );
    m.draw_text("+", (fountain.x - 6.0) as i32, (fountain.y - 10.0) as i32, 22, Color::WHITE);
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
    m.draw_circle(bp.x as i32, bp.y as i32, 176.0, Color::new(48, 42, 38, 230));
    m.draw_circle(bp.x as i32, bp.y as i32, 164.0, Color::new(118, 96, 72, 255));
    m.draw_circle(bp.x as i32, bp.y as i32, 136.0, Color::new(88, 70, 56, 255));
    let rune_col = if world.boss.alive {
        Color::new(235, 135, 255, (150.0 + pulse * 100.0) as u8)
    } else {
        Color::new(242, 198, 94, (100.0 + pulse * 80.0) as u8)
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
        m.draw_line_ex(pts[i], pts[(i + 1) % 4], 3.5, rune_col);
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
    let shadow = Color::new(20, 32, 18, 120);
    let cliff_side = Color::new(78, 86, 94, 255);
    let cliff_top = Color::new(118, 132, 116, 255);
    let moss_cap = Color::new(98, 152, 48, 255);
    let ink = Color::new(26, 32, 38, 245);

    for w in &map.walls {
        if w.x + w.w + 24.0 < min_x
            || w.x - 24.0 > max_x
            || w.y + w.h + 24.0 < min_y
            || w.y - 24.0 > max_y
        {
            continue;
        }
        // Soft ground shadow
        m.draw_rectangle_rounded(
            Rectangle::new(w.x + 8.0, w.y + 12.0, w.w, w.h),
            0.22,
            6,
            shadow,
        );
        // 3D front cliff face
        m.draw_rectangle_rounded(
            Rectangle::new(w.x, w.y, w.w, w.h),
            0.22,
            6,
            cliff_side,
        );
        // Raised sunlit top rock plateau
        let top_h = (w.h - 16.0).max(18.0);
        m.draw_rectangle_rounded(
            Rectangle::new(w.x + 4.0, w.y - 7.0, w.w - 8.0, top_h),
            0.22,
            6,
            cliff_top,
        );
        // Mossy grass cap on top of rock ridge
        m.draw_rectangle_rounded(
            Rectangle::new(w.x + 10.0, w.y - 5.0, w.w - 20.0, (top_h - 12.0).max(12.0)),
            0.25,
            6,
            moss_cap,
        );
        // Crisp dark ink border
        m.draw_rectangle_rounded_lines_ex(
            Rectangle::new(w.x, w.y, w.w, w.h),
            0.22,
            6,
            2.5,
            ink,
        );
    }
}

/// Swaying decorative grass tufts along rock walls and outer borders (scaled to 5600x3360).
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
        let sway = (time * 2.6 + idx as f32 * 0.9).sin() * 2.5;
        m.draw_ellipse(tx as i32, (ty + 8.0) as i32, 24.0, 8.0, Color::new(34, 62, 20, 110));
        for (ox, oy, r, col) in [
            (-12.0, 0.0, 12.0, Color::new(84, 152, 38, 255)),
            (12.0, 1.0, 11.0, Color::new(92, 162, 42, 255)),
            (sway * 0.5, -6.0, 13.0, Color::new(136, 204, 56, 255)),
        ] {
            m.draw_circle((tx + ox) as i32, (ty + oy) as i32, r + 1.5, Color::new(28, 44, 22, 210));
            m.draw_circle((tx + ox) as i32, (ty + oy) as i32, r, col);
        }
    }
}
