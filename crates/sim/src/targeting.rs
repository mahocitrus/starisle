use std::cmp::Ordering;

use crate::math::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TargetId {
    Hero(usize),
    Minion(usize),
    Camp(usize),
    Boss,
    Tower(usize),
    Core(usize),
    Summon(usize),
}

#[derive(Debug, Clone, Copy)]
pub struct TargetCandidate {
    pub id: TargetId,
    pub is_hero: bool,
    pub pos: Vec2,
    pub max_hp: f32,
    pub hp: f32,
    pub radius: f32,
}

/// Single-source-of-truth targeting rule for Xianting:
/// 1. Enemy heroes within range ALWAYS take priority over non-heroes.
/// 2. Within the same tier (heroes vs non-heroes):
///    - Highest max_hp wins (max HP doubles as threat/aggro priority).
///    - Tie-breaker 1: closer distance.
///    - Tie-breaker 2: lower current HP.
#[derive(Debug, Clone, Copy)]
pub struct TargetSelector {
    origin: Vec2,
    range: f32,
    best_hero: Option<(TargetCandidate, f32)>,
    best_other: Option<(TargetCandidate, f32)>,
}

impl TargetSelector {
    #[inline]
    pub fn new(origin: Vec2, range: f32) -> Self {
        Self {
            origin,
            range,
            best_hero: None,
            best_other: None,
        }
    }

    #[inline]
    pub fn consider(&mut self, c: TargetCandidate) {
        let d_sq = self.origin.dist_sq(c.pos);
        let eff_range = self.range + c.radius;
        if d_sq > eff_range * eff_range {
            return;
        }
        let slot = if c.is_hero {
            &mut self.best_hero
        } else {
            &mut self.best_other
        };
        match slot {
            None => *slot = Some((c, d_sq)),
            Some((cur, cur_d_sq)) => {
                if compare_priority(&c, d_sq, cur, *cur_d_sq) == Ordering::Greater {
                    *slot = Some((c, d_sq));
                }
            }
        }
    }

    #[inline]
    pub fn finish(self) -> Option<TargetCandidate> {
        self.best_hero.or(self.best_other).map(|(c, _)| c)
    }
}

pub fn select_best_target(
    origin: Vec2,
    range: f32,
    candidates: &[TargetCandidate],
) -> Option<TargetCandidate> {
    let mut sel = TargetSelector::new(origin, range);
    for &c in candidates {
        sel.consider(c);
    }
    sel.finish()
}

fn compare_priority(
    a: &TargetCandidate,
    a_dist_sq: f32,
    b: &TargetCandidate,
    b_dist_sq: f32,
) -> Ordering {
    // 1. Higher max_hp first.
    if (a.max_hp - b.max_hp).abs() > 1e-3 {
        return if a.max_hp > b.max_hp {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    // 2. Closer distance first.
    if (a_dist_sq - b_dist_sq).abs() > 1e-2 {
        return if a_dist_sq < b_dist_sq {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    // 3. Lower current HP first.
    if (a.hp - b.hp).abs() > 1e-3 {
        return if a.hp < b.hp {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    Ordering::Equal
}
