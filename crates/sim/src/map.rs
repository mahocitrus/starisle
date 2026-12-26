use crate::math::Vec2;

pub const WORLD_W: f32 = 5600.0;
pub const WORLD_H: f32 = 3360.0;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampKind {
    StoneGolem,     // Safe side camp: 0:25 spawn, 55s respawn, 110 XP + 18% missing HP heal
    RiverSpiritTop, // Top river camp: 1:15 spawn, 75s respawn, 180 XP + 30s speed & regen buff
    RiverSpiritBot, // Bot river camp: 1:15 spawn, 75s respawn, 180 XP + 30s CDR & lane-dmg buff
}

#[derive(Debug, Clone, Copy)]
pub struct CampSpawnInfo {
    pub pos: Vec2,
    pub kind: CampKind,
    pub home_team: Option<Team>,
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

#[derive(Debug, Clone, Copy)]
pub struct SpeedPad {
    pub pos: Vec2,
    pub radius: f32,
}

/// v2.1 5600x3360 twin-lane octagonal arena with 180-degree rotational symmetry.
#[derive(Debug, Clone)]
pub struct MapLayout {
    pub width: f32,
    pub height: f32,
    pub walls: Vec<WallRect>,
}

impl Default for MapLayout {
    fn default() -> Self {
        // Exact 4/3x scale of 4200x2520 -> 5600x3360 octagonal twin-lane dividers around center (2800, 1680).
        let walls = vec![
            // Top & bottom central jungle dividers (leaving 4 wide jungle-to-lane corridors)
            WallRect::new(2251.0, 723.0, 1098.0, 136.0),
            WallRect::new(2251.0, 2501.0, 1098.0, 136.0),
            // Left sanctuary chevron cliff (Blue side)
            WallRect::new(1179.0, 1459.0, 408.0, 442.0),
            WallRect::new(1435.0, 1248.0, 315.0, 221.0),
            WallRect::new(1435.0, 1891.0, 315.0, 221.0),
            // Right sanctuary chevron cliff (Red side, exact 180-deg mirror)
            WallRect::new(4013.0, 1459.0, 408.0, 442.0),
            WallRect::new(3850.0, 1248.0, 315.0, 221.0),
            WallRect::new(3850.0, 1891.0, 315.0, 221.0),
        ];

        Self {
            width: WORLD_W,
            height: WORLD_H,
            walls,
        }
    }
}

impl MapLayout {
    /// Clockwise vertices of the playable octagonal twin-lane arena.
    pub fn arena_polygon(&self) -> [Vec2; 8] {
        [
            Vec2::new(187.0, 1293.0),
            Vec2::new(1552.0, 267.0),
            Vec2::new(4048.0, 267.0),
            Vec2::new(5413.0, 1293.0),
            Vec2::new(5413.0, 2067.0),
            Vec2::new(4048.0, 3093.0),
            Vec2::new(1552.0, 3093.0),
            Vec2::new(187.0, 2067.0),
        ]
    }

    pub fn fountain_pos(&self, team: Team) -> Vec2 {
        match team {
            Team::Blue => Vec2::new(350.0, self.height * 0.5),
            Team::Red => Vec2::new(self.width - 350.0, self.height * 0.5),
        }
    }

    pub fn core_pos(&self, team: Team) -> Vec2 {
        match team {
            Team::Blue => Vec2::new(713.0, self.height * 0.5),
            Team::Red => Vec2::new(self.width - 713.0, self.height * 0.5),
        }
    }

    /// Inner gate tower guarding the base entrance on Top or Bottom lane.
    pub fn gate_tower_pos(&self, team: Team, lane: Lane) -> Vec2 {
        let x = match team {
            Team::Blue => 1440.0,
            Team::Red => self.width - 1440.0,
        };
        let y = match lane {
            Lane::Top => 747.0,
            Lane::Bottom => self.height - 747.0,
        };
        Vec2::new(x, y)
    }

    /// Outer lane tower guarding mid-lane on Top or Bottom lane.
    pub fn outer_tower_pos(&self, team: Team, lane: Lane) -> Vec2 {
        let x = match team {
            Team::Blue => 2160.0,
            Team::Red => self.width - 2160.0,
        };
        let y = match lane {
            Lane::Top => 480.0,
            Lane::Bottom => self.height - 480.0,
        };
        Vec2::new(x, y)
    }

    pub fn hero_spawn_pos(&self, team: Team, slot: usize) -> Vec2 {
        let base = self.fountain_pos(team);
        let dx = match team {
            Team::Blue => 90.0,
            Team::Red => -90.0,
        };
        let dy = match slot {
            0 => -76.0,
            1 => 0.0,
            _ => 76.0,
        };
        Vec2::new(base.x + dx, base.y + dy)
    }

    /// 6 rotationally symmetric jungle camps:
    /// 0: Blue Top Safe Stone Golem
    /// 1: Blue Bot Safe Stone Golem
    /// 2: Red Top Safe Stone Golem
    /// 3: Red Bot Safe Stone Golem
    /// 4: Top Contested River Spirit
    /// 5: Bottom Contested River Spirit
    pub fn camp_spawns(&self) -> [CampSpawnInfo; 6] {
        [
            CampSpawnInfo {
                pos: Vec2::new(1947.0, 1147.0),
                kind: CampKind::StoneGolem,
                home_team: Some(Team::Blue),
            },
            CampSpawnInfo {
                pos: Vec2::new(1947.0, self.height - 1147.0),
                kind: CampKind::StoneGolem,
                home_team: Some(Team::Blue),
            },
            CampSpawnInfo {
                pos: Vec2::new(self.width - 1947.0, 1147.0),
                kind: CampKind::StoneGolem,
                home_team: Some(Team::Red),
            },
            CampSpawnInfo {
                pos: Vec2::new(self.width - 1947.0, self.height - 1147.0),
                kind: CampKind::StoneGolem,
                home_team: Some(Team::Red),
            },
            CampSpawnInfo {
                pos: Vec2::new(self.width * 0.5, 1113.0),
                kind: CampKind::RiverSpiritTop,
                home_team: None,
            },
            CampSpawnInfo {
                pos: Vec2::new(self.width * 0.5, self.height - 1113.0),
                kind: CampKind::RiverSpiritBot,
                home_team: None,
            },
        ]
    }

    pub fn camp_positions(&self) -> [Vec2; 6] {
        let s = self.camp_spawns();
        [s[0].pos, s[1].pos, s[2].pos, s[3].pos, s[4].pos, s[5].pos]
    }

    pub fn boss_pos(&self) -> Vec2 {
        Vec2::new(self.width * 0.5, self.height * 0.5)
    }

    /// 4 symmetric Wind Speed Pads positioned in the jungle-to-lane corridors.
    pub fn speed_pads(&self) -> [SpeedPad; 4] {
        [
            SpeedPad { pos: Vec2::new(1993.0, 793.0), radius: 52.0 },
            SpeedPad { pos: Vec2::new(3607.0, 793.0), radius: 52.0 },
            SpeedPad { pos: Vec2::new(1993.0, 2567.0), radius: 52.0 },
            SpeedPad { pos: Vec2::new(3607.0, 2567.0), radius: 52.0 },
        ]
    }

    /// 2 symmetric contested Lane Healing Orbs on the outer rim of Top & Bottom lane midpoints.
    pub fn healing_orb_positions(&self) -> [Vec2; 2] {
        [
            Vec2::new(self.width * 0.5, 355.0),
            Vec2::new(self.width * 0.5, self.height - 355.0),
        ]
    }

    /// Arched twin-lane waypoints passing through both outer and gate towers.
    pub fn lane_waypoints(&self, team: Team, lane: Lane) -> [Vec2; 6] {
        let (y_gate, y_outer, y_mid) = match lane {
            Lane::Top => (747.0, 480.0, 453.0),
            Lane::Bottom => (self.height - 747.0, self.height - 480.0, self.height - 453.0),
        };
        let x_mid = self.width * 0.5;
        match team {
            Team::Blue => [
                Vec2::new(1440.0, y_gate),
                Vec2::new(2160.0, y_outer),
                Vec2::new(x_mid, y_mid),
                Vec2::new(self.width - 2160.0, y_outer),
                Vec2::new(self.width - 1440.0, y_gate),
                self.core_pos(Team::Red),
            ],
            Team::Red => [
                Vec2::new(self.width - 1440.0, y_gate),
                Vec2::new(self.width - 2160.0, y_outer),
                Vec2::new(x_mid, y_mid),
                Vec2::new(2160.0, y_outer),
                Vec2::new(1440.0, y_gate),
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
