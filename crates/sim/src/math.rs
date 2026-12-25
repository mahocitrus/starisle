#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    #[inline]
    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    #[inline]
    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }

    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    #[inline]
    pub fn len_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn len(self) -> f32 {
        self.len_sq().sqrt()
    }

    #[inline]
    pub fn dist_sq(self, other: Self) -> f32 {
        self.sub(other).len_sq()
    }

    #[inline]
    pub fn dist(self, other: Self) -> f32 {
        self.dist_sq(other).sqrt()
    }

    #[inline]
    pub fn normalize_or(self, fallback: Self) -> Self {
        let l = self.len();
        if l > 1e-5 {
            self.scale(1.0 / l)
        } else {
            fallback
        }
    }

    #[inline]
    pub fn clamp_len(self, max_len: f32) -> Self {
        let l2 = self.len_sq();
        if l2 > max_len * max_len && l2 > 1e-8 {
            self.scale(max_len / l2.sqrt())
        } else {
            self
        }
    }

    #[inline]
    pub fn rotate(self, radians: f32) -> Self {
        let (s, c) = radians.sin_cos();
        Self::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }

    #[inline]
    pub fn perp(self) -> Self {
        Self::new(-self.y, self.x)
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// Snaps any non-zero direction vector to the nearest of the 8 cardinal/diagonal unit vectors.
    #[inline]
    pub fn quantize_8_dir(self) -> Self {
        if self.len_sq() <= 1e-6 {
            return Self::ZERO;
        }
        let sector = (self.y.atan2(self.x) / core::f32::consts::FRAC_PI_4).round() as i32;
        let idx = sector.rem_euclid(8);
        let d = core::f32::consts::FRAC_1_SQRT_2;
        match idx {
            0 => Self::new(1.0, 0.0),
            1 => Self::new(d, d),
            2 => Self::new(0.0, 1.0),
            3 => Self::new(-d, d),
            4 => Self::new(-1.0, 0.0),
            5 => Self::new(-d, -d),
            6 => Self::new(0.0, -1.0),
            _ => Self::new(d, -d),
        }
    }
}

/// Deterministic XorShift64* RNG so simulation replays and future multiplayer stay lockstep-safe.
#[derive(Debug, Clone)]
pub struct SimRng {
    state: u64,
}

impl SimRng {
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }
}
