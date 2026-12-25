use crate::math::Vec2;

pub const WORLD_W: f32 = 2400.0;
pub const WORLD_H: f32 = 1500.0;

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

/// Twin-lane + central jungle layout matching the v3 twin-lanes map design.
#[derive(Debug, Clone)]
pub struct MapLayout {
    pub width: f32,
    pub height: f32,
    pub walls: Vec<WallRect>,
}

impl Default for MapLayout {
    fn default() -> Self {
        // Four symmetric jungle dividers separating top lane, bottom lane, and central jungle/boss pit.
        let walls = vec![
            // Upper-left & lower-left lane/jungle dividers
            WallRect::new(660.0, 340.0, 290.0, 72.0),
            WallRect::new(660.0, 1088.0, 290.0, 72.0),
            // Upper-right & lower-right lane/jungle dividers
            WallRect::new(1450.0, 340.0, 290.0, 72.0),
            WallRect::new(1450.0, 1088.0, 290.0, 72.0),
            // Central boss pit side pillars (leave clear top/bottom/left/right approaches)
            WallRect::new(1050.0, 560.0, 52.0, 120.0),
            WallRect::new(1298.0, 560.0, 52.0, 120.0),
            WallRect::new(1050.0, 820.0, 52.0, 120.0),
            WallRect::new(1298.0, 820.0, 52.0, 120.0),
        ];

        Self {
            width: WORLD_W,
            height: WORLD_H,
            walls,
        }
    }
}

impl MapLayout {
    pub fn fountain_pos(&self, team: Team) -> Vec2 {
        match team {
            Team::Blue => Vec2::new(120.0, self.height * 0.5),
            Team::Red => Vec2::new(self.width - 120.0, self.height * 0.5),
        }
    }

    pub fn core_pos(&self, team: Team) -> Vec2 {
        match team {
            Team::Blue => Vec2::new(260.0, self.height * 0.5),
            Team::Red => Vec2::new(self.width - 260.0, self.height * 0.5),
        }
    }

    pub fn gate_tower_pos(&self, team: Team, lane: Lane) -> Vec2 {
        let x = match team {
            Team::Blue => 540.0,
            Team::Red => self.width - 540.0,
        };
        let y = match lane {
            Lane::Top => 240.0,
            Lane::Bottom => self.height - 240.0,
        };
        Vec2::new(x, y)
    }

    pub fn hero_spawn_pos(&self, team: Team, slot: usize) -> Vec2 {
        let base = self.fountain_pos(team);
        let dx = match team {
            Team::Blue => 65.0,
            Team::Red => -65.0,
        };
        let dy = match slot {
            0 => -75.0,
            1 => 0.0,
            _ => 75.0,
        };
        Vec2::new(base.x + dx, base.y + dy)
    }

    pub fn camp_positions(&self) -> [Vec2; 2] {
        [
            Vec2::new(self.width * 0.5, 470.0),
            Vec2::new(self.width * 0.5, self.height - 470.0),
        ]
    }

    pub fn boss_pos(&self) -> Vec2 {
        Vec2::new(self.width * 0.5, self.height * 0.5)
    }

    pub fn lane_waypoints(&self, team: Team, lane: Lane) -> [Vec2; 4] {
        let y = match lane {
            Lane::Top => 210.0,
            Lane::Bottom => self.height - 210.0,
        };
        match team {
            Team::Blue => [
                Vec2::new(540.0, y),
                Vec2::new(1200.0, y),
                Vec2::new(self.width - 540.0, y),
                self.core_pos(Team::Red),
            ],
            Team::Red => [
                Vec2::new(self.width - 540.0, y),
                Vec2::new(1200.0, y),
                Vec2::new(540.0, y),
                self.core_pos(Team::Blue),
            ],
        }
    }

    pub fn resolve_position(&self, pos: Vec2, radius: f32) -> (Vec2, bool) {
        let mut p = Vec2::new(
            pos.x.clamp(radius + 16.0, self.width - radius - 16.0),
            pos.y.clamp(radius + 16.0, self.height - radius - 16.0),
        );
        let mut hit = (p.x - pos.x).abs() > 1e-4 || (p.y - pos.y).abs() > 1e-4;
        for wall in &self.walls {
            let (next_p, collided) = wall.push_circle_out(p, radius);
            p = next_p;
            hit |= collided;
        }
        (p, hit)
    }
}
