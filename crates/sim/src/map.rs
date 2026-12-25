use crate::math::Vec2;

pub const WORLD_W: f32 = 2400.0;
pub const WORLD_H: f32 = 1440.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Team {
    Blue,
    Red,
}

impl Team {
    #[inline]
    pub const fn enemy(self) -> Self {
        match self {
            Team::Blue => Team::Red,
            Team::Red => Team::Blue,
        }
    }

    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Team::Blue => 0,
            Team::Red => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy)]
pub struct WallRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl WallRect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn intersects_circle(&self, pos: Vec2, radius: f32) -> bool {
        let closest_x = pos.x.clamp(self.x, self.x + self.w);
        let closest_y = pos.y.clamp(self.y, self.y + self.h);
        let dx = pos.x - closest_x;
        let dy = pos.y - closest_y;
        dx * dx + dy * dy < radius * radius
    }

    pub fn push_circle_out(&self, pos: Vec2, radius: f32) -> (Vec2, bool) {
        let closest_x = pos.x.clamp(self.x, self.x + self.w);
        let closest_y = pos.y.clamp(self.y, self.y + self.h);
        let dx = pos.x - closest_x;
        let dy = pos.y - closest_y;
        let dist_sq = dx * dx + dy * dy;

        if dist_sq >= radius * radius {
            return (pos, false);
        }

        if dist_sq > 1e-6 {
            let dist = dist_sq.sqrt();
            let push = radius - dist;
            return (
                Vec2::new(pos.x + (dx / dist) * push, pos.y + (dy / dist) * push),
                true,
            );
        }

        // Circle center is inside the rectangle: push along shallowest axis.
        let left = (pos.x - self.x).abs();
        let right = (self.x + self.w - pos.x).abs();
        let top = (pos.y - self.y).abs();
        let bottom = (self.y + self.h - pos.y).abs();
        let m = left.min(right).min(top).min(bottom);
        if (m - left).abs() < 1e-4 {
            (Vec2::new(self.x - radius, pos.y), true)
        } else if (m - right).abs() < 1e-4 {
            (Vec2::new(self.x + self.w + radius, pos.y), true)
        } else if (m - top).abs() < 1e-4 {
            (Vec2::new(pos.x, self.y - radius), true)
        } else {
            (Vec2::new(pos.x, self.y + self.h + radius), true)
        }
    }
}

/// Twin-lane + oval central jungle layout matching the v3 rotational-symmetry blueprint.
#[derive(Debug, Clone)]
pub struct MapLayout {
    pub width: f32,
    pub height: f32,
    pub walls: Vec<WallRect>,
}

impl Default for MapLayout {
    fn default() -> Self {
        // 180-degree rotationally symmetric rock barriers around center (1200, 720):
        // - Top & bottom center dividers separate twin lanes from the central oval jungle,
        //   leaving 4 wide jungle-to-lane corridors at x ~= 855 and x ~= 1545.
        // - Left & right sanctuary cliffs separate each base courtyard from the central jungle,
        //   channeling movement naturally along the diagonal top/bottom lanes.
        let walls = vec![
            // Top & bottom central jungle dividers
            WallRect::new(965.0, 310.0, 470.0, 58.0),
            WallRect::new(965.0, 1072.0, 470.0, 58.0),
            // Left sanctuary chevron cliff (Blue side)
            WallRect::new(505.0, 625.0, 175.0, 190.0),
            WallRect::new(615.0, 535.0, 135.0, 95.0),
            WallRect::new(615.0, 810.0, 135.0, 95.0),
            // Right sanctuary chevron cliff (Red side, exact 180-deg mirror)
            WallRect::new(1720.0, 625.0, 175.0, 190.0),
            WallRect::new(1650.0, 535.0, 135.0, 95.0),
            WallRect::new(1650.0, 810.0, 135.0, 95.0),
        ];

        Self {
            width: WORLD_W,
            height: WORLD_H,
            walls,
        }
    }
}

impl MapLayout {
    /// Clockwise vertices of the playable octagonal twin-lane arena (single source of truth for
    /// both collision clamping and 2.5D terrain/minimap rendering).
    pub fn arena_polygon(&self) -> [Vec2; 8] {
        [
            Vec2::new(80.0, 555.0),
            Vec2::new(665.0, 115.0),
            Vec2::new(1735.0, 115.0),
            Vec2::new(2320.0, 555.0),
            Vec2::new(2320.0, 885.0),
            Vec2::new(1735.0, 1325.0),
            Vec2::new(665.0, 1325.0),
            Vec2::new(80.0, 885.0),
        ]
    }

    pub fn fountain_pos(&self, team: Team) -> Vec2 {
        match team {
            Team::Blue => Vec2::new(150.0, self.height * 0.5),
            Team::Red => Vec2::new(self.width - 150.0, self.height * 0.5),
        }
    }

    pub fn core_pos(&self, team: Team) -> Vec2 {
        match team {
            Team::Blue => Vec2::new(305.0, self.height * 0.5),
            Team::Red => Vec2::new(self.width - 305.0, self.height * 0.5),
        }
    }

    pub fn gate_tower_pos(&self, team: Team, lane: Lane) -> Vec2 {
        let x = match team {
            Team::Blue => 640.0,
            Team::Red => self.width - 640.0,
        };
        let y = match lane {
            Lane::Top => 315.0,
            Lane::Bottom => self.height - 315.0,
        };
        Vec2::new(x, y)
    }

    pub fn hero_spawn_pos(&self, team: Team, slot: usize) -> Vec2 {
        let base = self.fountain_pos(team);
        let dx = match team {
            Team::Blue => 68.0,
            Team::Red => -68.0,
        };
        let dy = match slot {
            0 => -72.0,
            1 => 0.0,
            _ => 72.0,
        };
        Vec2::new(base.x + dx, base.y + dy)
    }

    /// 180-degree rotationally symmetric jungle camps (Camp A upper-left, Camp B lower-right).
    pub fn camp_positions(&self) -> [Vec2; 2] {
        [
            Vec2::new(945.0, 575.0),
            Vec2::new(self.width - 945.0, self.height - 575.0),
        ]
    }

    pub fn boss_pos(&self) -> Vec2 {
        Vec2::new(self.width * 0.5, self.height * 0.5)
    }

    /// Arched twin-lane waypoints matching the v3 blueprint.
    pub fn lane_waypoints(&self, team: Team, lane: Lane) -> [Vec2; 6] {
        let (y_gate, y_curve, y_mid) = match lane {
            Lane::Top => (315.0, 210.0, 195.0),
            Lane::Bottom => (self.height - 315.0, self.height - 210.0, self.height - 195.0),
        };
        match team {
            Team::Blue => [
                Vec2::new(640.0, y_gate),
                Vec2::new(880.0, y_curve),
                Vec2::new(1200.0, y_mid),
                Vec2::new(1520.0, y_curve),
                Vec2::new(self.width - 640.0, y_gate),
                self.core_pos(Team::Red),
            ],
            Team::Red => [
                Vec2::new(self.width - 640.0, y_gate),
                Vec2::new(1520.0, y_curve),
                Vec2::new(1200.0, y_mid),
                Vec2::new(880.0, y_curve),
                Vec2::new(640.0, y_gate),
                self.core_pos(Team::Blue),
            ],
        }
    }

    /// Returns true if a circle hits any interior rock wall or leaves the octagonal arena.
    pub fn hits_wall(&self, pos: Vec2, radius: f32) -> bool {
        for wall in &self.walls {
            if wall.intersects_circle(pos, radius) {
                return true;
            }
        }
        let poly = self.arena_polygon();
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let edge = b.sub(a);
            let len = edge.len().max(1e-4);
            // Inward normal for clockwise polygon in Y-down screen space: (-edge.y, edge.x) / len
            let inward = Vec2::new(-edge.y / len, edge.x / len);
            let signed_dist = pos.sub(a).dot(inward);
            if signed_dist < radius {
                return true;
            }
        }
        false
    }

    pub fn resolve_position(&self, pos: Vec2, radius: f32) -> (Vec2, bool) {
        let mut p = pos;
        let mut hit = false;

        // Clamp against the 8 inward half-planes of the octagonal arena.
        let poly = self.arena_polygon();
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let edge = b.sub(a);
            let len = edge.len().max(1e-4);
            let inward = Vec2::new(-edge.y / len, edge.x / len);
            let signed_dist = p.sub(a).dot(inward);
            if signed_dist < radius {
                p = p.add(inward.scale(radius - signed_dist));
                hit = true;
            }
        }

        // Push out of interior rock barriers (2 passes handles concave corners cleanly).
        for _ in 0..2 {
            for wall in &self.walls {
                let (next_p, collided) = wall.push_circle_out(p, radius);
                p = next_p;
                hit |= collided;
            }
        }

        (p, hit)
    }
}
