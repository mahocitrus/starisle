use raylib::prelude::*;
use xianting_sim::map::{Lane, MapLayout, Team};
use xianting_sim::math::Vec2;
use xianting_sim::world::SimWorld;

fn to_v2(v: Vec2) -> Vector2 {
    Vector2::new(v.x, v.y)
}

/// Draws the entire 2.5D twin-lane arena inspired by Ancient Stars / Kingdom Rush:
/// cliff drop-offs + waterfalls, sunlit emerald meadow, arched cobblestone twin lanes,
/// carved stone team sanctuaries, oval central jungle, ornate Boss altar, 3D rock walls,
/// and swaying decorative grass tufts.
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
    // Subtle shimmering canyon water bands
    let wave = (time * 1.4).sin() * 12.0;
    for row in 0..8 {
        let wy = 1350.0 + row as f32 * 44.0;
        if wy >= min_y - 40.0 && wy <= max_y + 40.0 {
            m.draw_rectangle(
                0,
                wy as i32,
                map.width as i32,
                14,
                Color::new(36, 98, 130, 110),
            );
            m.draw_rectangle(
                (180.0 + wave + row as f32 * 90.0) as i32,
                (wy + 3.0) as i32,
                210,
                5,
                Color::new(115, 196, 224, 90),
            );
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

    // Subtle sunlit meadow tone patches for hand-painted depth.
    let meadow_patches = [
        (520.0, 465.0, 115.0, Color::new(124, 182, 52, 110)),
        (520.0, 975.0, 115.0, Color::new(124, 182, 52, 110)),
        (1880.0, 465.0, 115.0, Color::new(124, 182, 52, 110)),
        (1880.0, 975.0, 115.0, Color::new(124, 182, 52, 110)),
        (1200.0, 225.0, 110.0, Color::new(128, 186, 56, 90)),
        (1200.0, 1215.0, 110.0, Color::new(128, 186, 56, 90)),
    ];
    for (px, py, rad, col) in meadow_patches {
        if px + rad >= min_x && px - rad <= max_x && py + rad >= min_y && py - rad <= max_y {
            m.draw_circle(px as i32, py as i32, rad, col);
        }
    }

    // 4. Oval Central Jungle floor (richer mossy forest green).
    let cx = map.width * 0.5;
    let cy = map.height * 0.5;
    m.draw_ellipse(cx as i32, cy as i32, 465.0, 345.0, Color::new(66, 112, 42, 255));
    m.draw_ellipse(cx as i32, cy as i32, 440.0, 322.0, Color::new(76, 126, 48, 255));
    m.draw_ellipse_lines(cx as i32, cy as i32, 465.0, 345.0, Color::new(48, 84, 30, 190));

    // 4 jungle corridor dirt connectors linking lanes to central jungle (x = 855 & 1545).
    let corridor_col = Color::new(146, 134, 94, 165);
    for &(kx, ky) in &[(855.0, 340.0), (1545.0, 340.0), (855.0, 1100.0), (1545.0, 1100.0)] {
        if kx + 95.0 >= min_x && kx - 95.0 <= max_x && ky + 120.0 >= min_y && ky - 120.0 <= max_y {
            m.draw_rectangle_rounded(
                Rectangle::new(kx - 58.0, ky - 88.0, 116.0, 176.0),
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

    // 7. Jungle Camp Clearings (Camp A upper-left, Camp B lower-right) & Central Boss Altar.
    for (idx, cp) in map.camp_positions().iter().enumerate() {
        if cp.x + 95.0 >= min_x && cp.x - 95.0 <= max_x && cp.y + 95.0 >= min_y && cp.y - 95.0 <= max_y {
            m.draw_circle(cp.x as i32, cp.y as i32, 76.0, Color::new(98, 124, 62, 220));
            m.draw_circle(cp.x as i32, cp.y as i32, 62.0, Color::new(136, 132, 98, 195));
            m.draw_circle_lines(cp.x as i32, cp.y as i32, 76.0, Color::new(56, 78, 36, 210));
            let tag = if idx == 0 { "A" } else { "B" };
            m.draw_text(tag, (cp.x - 4.0) as i32, (cp.y + 42.0) as i32, 14, Color::new(220, 232, 186, 170));
        }
    }
    draw_boss_altar(m, world, time, min_x, max_x, min_y, max_y);

    // 8. Arena outer stone parapet / inked cliff rim.
    for i in 0..poly.len() {
        let a = to_v2(poly[i]);
        let b = to_v2(poly[(i + 1) % poly.len()]);
        m.draw_line_ex(a, b, 10.0, grass_rim);
        m.draw_line_ex(a, b, 4.0, Color::new(34, 48, 26, 230));
    }

    // 9. 3D-extruded inked rock walls & swaying decorative foliage clusters.
    draw_rock_walls(m, map, min_x, max_x, min_y, max_y);
    draw_decorative_foliage(m, map, time, min_x, max_x, min_y, max_y);
}

fn draw_cliff_skirt<T: RaylibDraw>(m: &mut T, poly: &[Vec2; 8], time: f32) {
    let drop = 92.0;
    // Lower visible cliff edges: (3->4 right), (4->5 bot-right), (5->6 bottom), (6->7 bot-left)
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

    // Animated Ancient Stars-style waterfalls spilling off the bottom cliff face!
    let foam_shift = (time * 55.0) % 24.0;
    for &wx in &[840.0, 1200.0, 1560.0] {
        let wy = 1325.0;
        m.draw_rectangle((wx - 22.0) as i32, wy as i32, 44, (drop + 14.0) as i32, Color::new(66, 178, 224, 220));
        m.draw_rectangle((wx - 12.0) as i32, wy as i32, 24, (drop + 14.0) as i32, Color::new(132, 220, 248, 210));
        // Animated foam streaks
        for s in 0..3 {
            let fy = wy + ((foam_shift + s as f32 * 30.0) % drop);
            m.draw_rectangle((wx - 14.0) as i32, fy as i32, 28, 6, Color::new(230, 250, 255, 200));
        }
        // Splash pool foam at cliff bottom
        let splash_r = 26.0 + (time * 5.0 + wx).sin() * 3.0;
        m.draw_ellipse(wx as i32, (wy + drop + 8.0) as i32, splash_r, 10.0, Color::new(210, 246, 255, 190));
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
            m.draw_line_ex(to_v2(seg[0]), to_v2(seg[1]), 118.0, curb);
            m.draw_circle(seg[0].x as i32, seg[0].y as i32, 59.0, curb);
        }
        // Outer stone pass
        for seg in pts.windows(2) {
            m.draw_line_ex(to_v2(seg[0]), to_v2(seg[1]), 104.0, stone_outer);
            m.draw_circle(seg[0].x as i32, seg[0].y as i32, 52.0, stone_outer);
        }
        // Sunlit center cobble pass
        for seg in pts.windows(2) {
            m.draw_line_ex(to_v2(seg[0]), to_v2(seg[1]), 76.0, stone_inner);
            m.draw_circle(seg[0].x as i32, seg[0].y as i32, 38.0, stone_inner);
        }
        // Subtle paving flagstones along each segment
        for seg in pts.windows(2) {
            let delta = seg[1].sub(seg[0]);
            let len = delta.len();
            let steps = (len / 72.0) as i32;
            for k in 1..steps {
                let t = k as f32 / steps as f32;
                let p = seg[0].add(delta.scale(t));
                m.draw_circle(p.x as i32, p.y as i32, 8.0, dash_col);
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
    if core.x + 250.0 < min_x || core.x - 250.0 > max_x || core.y + 250.0 < min_y || core.y - 250.0 > max_y {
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

    // Base stone courtyard (sized cleanly inside the octagonal parapet)
    let center_x = match team {
        Team::Blue => 252.0,
        Team::Red => map.width - 252.0,
    };
    m.draw_circle(center_x as i32, core.y as i32, 162.0, Color::new(34, 42, 50, 225));
    m.draw_circle(center_x as i32, core.y as i32, 154.0, plaza_rim);
    m.draw_circle(center_x as i32, core.y as i32, 140.0, plaza_fill);
    m.draw_circle_lines(center_x as i32, core.y as i32, 118.0, Color::new(accent.r, accent.g, accent.b, 95));

    // Healing Fountain pool with animated ripple
    let pulse = ((time * 2.2).sin() * 0.5 + 0.5) * 14.0;
    m.draw_circle(fountain.x as i32, fountain.y as i32, 56.0, Color::new(30, 42, 54, 255));
    m.draw_circle(fountain.x as i32, fountain.y as i32, 48.0, Color::new(72, 216, 178, 210));
    m.draw_circle_lines(
        fountain.x as i32,
        fountain.y as i32,
        24.0 + pulse,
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
    if bp.x + 170.0 < min_x || bp.x - 170.0 > max_x || bp.y + 170.0 < min_y || bp.y - 170.0 > max_y {
        return;
    }
    let pulse = (time * 3.0).sin() * 0.5 + 0.5;
    // Outer stone dais
    m.draw_circle(bp.x as i32, bp.y as i32, 148.0, Color::new(48, 42, 38, 230));
    m.draw_circle(bp.x as i32, bp.y as i32, 138.0, Color::new(118, 96, 72, 255));
    m.draw_circle(bp.x as i32, bp.y as i32, 114.0, Color::new(88, 70, 56, 255));
    let rune_col = if world.boss.alive {
        Color::new(235, 135, 255, (150.0 + pulse * 100.0) as u8)
    } else {
        Color::new(242, 198, 94, (100.0 + pulse * 80.0) as u8)
    };
    m.draw_circle_lines(bp.x as i32, bp.y as i32, 126.0, rune_col);
    m.draw_circle_lines(bp.x as i32, bp.y as i32, 86.0, rune_col);

    // Diamond crest in the center of the altar
    let d = 32.0;
    let pts = [
        Vector2::new(bp.x, bp.y - d),
        Vector2::new(bp.x + d, bp.y),
        Vector2::new(bp.x, bp.y + d),
        Vector2::new(bp.x - d, bp.y),
    ];
    for i in 0..4 {
        m.draw_line_ex(pts[i], pts[(i + 1) % 4], 3.0, rune_col);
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
            Rectangle::new(w.x + 6.0, w.y + 10.0, w.w, w.h),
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
        let top_h = (w.h - 14.0).max(16.0);
        m.draw_rectangle_rounded(
            Rectangle::new(w.x + 3.0, w.y - 6.0, w.w - 6.0, top_h),
            0.22,
            6,
            cliff_top,
        );
        // Mossy grass cap on top of rock ridge (Kingdom Rush / Ancient Stars style)
        m.draw_rectangle_rounded(
            Rectangle::new(w.x + 8.0, w.y - 4.0, w.w - 16.0, (top_h - 10.0).max(10.0)),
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

/// Swaying decorative grass tufts along rock walls and outer borders (purely visual polish).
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
        (980.0, 305.0), (1120.0, 304.0), (1280.0, 304.0), (1415.0, 305.0),
        (980.0, 1132.0), (1120.0, 1133.0), (1280.0, 1133.0), (1415.0, 1132.0),
        (690.0, 130.0), (960.0, 128.0), (1200.0, 126.0), (1440.0, 128.0), (1710.0, 130.0),
        (690.0, 1310.0), (960.0, 1312.0), (1200.0, 1314.0), (1440.0, 1312.0), (1710.0, 1310.0),
        (535.0, 622.0), (1865.0, 622.0),
        (535.0, 818.0), (1865.0, 818.0),
        (655.0, 530.0), (1745.0, 530.0),
        (655.0, 910.0), (1745.0, 910.0),
    ];

    let _ = map;
    for (idx, &(tx, ty)) in tufts.iter().enumerate() {
        if tx + 36.0 < min_x || tx - 36.0 > max_x || ty + 36.0 < min_y || ty - 36.0 > max_y {
            continue;
        }
        let sway = (time * 2.6 + idx as f32 * 0.9).sin() * 2.5;
        m.draw_ellipse(tx as i32, (ty + 8.0) as i32, 22.0, 7.0, Color::new(34, 62, 20, 110));
        // 3 lush layered grass clumps with dark outline
        for (ox, oy, r, col) in [
            (-11.0, 0.0, 11.0, Color::new(84, 152, 38, 255)),
            (11.0, 1.0, 10.0, Color::new(92, 162, 42, 255)),
            (sway * 0.5, -5.0, 12.0, Color::new(136, 204, 56, 255)),
        ] {
            m.draw_circle((tx + ox) as i32, (ty + oy) as i32, r + 1.5, Color::new(28, 44, 22, 210));
            m.draw_circle((tx + ox) as i32, (ty + oy) as i32, r, col);
        }
    }
}
