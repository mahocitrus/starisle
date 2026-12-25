use crate::math::Vec2;

/// Hold duration thresholds (in 60 Hz ticks).
pub const ATTACK_RANGE_PREVIEW_TICKS: u16 = 11; // ~0.18s
pub const SKILL_UPGRADE_HOLD_TICKS: u16 = 17; // ~0.28s

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeChoice {
    Left,  // Tier 1: A, Tier 2: C, Tier 3: E
    Right, // Tier 1: B, Tier 2: D, Tier 3: F
}

/// Raw per-tick controller state for one player (serializable for future multiplayer).
#[derive(Debug, Clone, Copy, Default)]
pub struct RawPadInput {
    pub move_x: f32,
    pub move_y: f32,
    pub attack_down: bool,
    pub skill_down: [bool; 3],
}

impl RawPadInput {
    pub fn move_vec(self) -> Vec2 {
        Vec2::new(self.move_x, self.move_y).clamp_len(1.0)
    }
}

/// High-level commands emitted by the non-pausing handheld input state machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct HeroCommand {
    pub move_dir: Vec2,
    pub basic_attack: bool,
    pub show_all_ranges: bool,
    pub cast_skill: Option<usize>,
    pub upgrade_skill: Option<(usize, UpgradeChoice)>,
}

/// HUD-visible overlay state for the active player (never pauses the match).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradePopupState {
    pub skill_slot: usize,
    pub selected: Option<UpgradeChoice>,
}

/// Stateful per-player input processor implementing:
/// - Attack button: tap attacks; hold shows attack + all 3 skill ranges (color-coded).
/// - Skill buttons: always cast on release; hold past threshold opens non-pausing 2-branch upgrade box.
///   While open, D-pad Left/Right selects branch; release confirms; release without D-pad cancels without casting.
#[derive(Debug, Clone, Default)]
pub struct PadInputProcessor {
    attack_held_ticks: u16,
    skill_held_ticks: [u16; 3],
    active_upgrade: Option<UpgradePopupState>,
}

impl PadInputProcessor {
    pub fn active_upgrade(&self) -> Option<UpgradePopupState> {
        self.active_upgrade
    }

    pub fn update(
        &mut self,
        raw: RawPadInput,
        skill_points: u8,
        skill_tiers: [u8; 3],
    ) -> HeroCommand {
        let mut cmd = HeroCommand::default();

        // 1. Attack button: tap attacks; hold >= threshold shows all ranges (color-coded).
        if raw.attack_down {
            if self.attack_held_ticks == 0 {
                cmd.basic_attack = true;
            }
            self.attack_held_ticks = self.attack_held_ticks.saturating_add(1);
            if self.attack_held_ticks >= ATTACK_RANGE_PREVIEW_TICKS {
                cmd.show_all_ranges = true;
            }
        } else {
            self.attack_held_ticks = 0;
        }

        // 2. Skill buttons: always release-to-cast, or hold past threshold to pop upgrade box.
        for slot in 0..3 {
            let down = raw.skill_down[slot];
            let can_upgrade = skill_points > 0 && skill_tiers[slot] < 3;

            if down {
                self.skill_held_ticks[slot] = self.skill_held_ticks[slot].saturating_add(1);
                if self.active_upgrade.is_none()
                    && can_upgrade
                    && self.skill_held_ticks[slot] >= SKILL_UPGRADE_HOLD_TICKS
                {
                    self.active_upgrade = Some(UpgradePopupState {
                        skill_slot: slot,
                        selected: None,
                    });
                }
            } else if self.skill_held_ticks[slot] > 0 {
                // Just released this skill button!
                if let Some(popup) = self.active_upgrade {
                    if popup.skill_slot == slot {
                        if let Some(choice) = popup.selected {
                            cmd.upgrade_skill = Some((slot, choice));
                        }
                        // Whether confirmed or cancelled (selected == None), do NOT cast the skill.
                        self.active_upgrade = None;
                        self.skill_held_ticks[slot] = 0;
                        continue;
                    }
                }
                // Normal release-to-cast.
                cmd.cast_skill = Some(slot);
                self.skill_held_ticks[slot] = 0;
            }
        }

        // 3. D-pad routing: while upgrade popup is open, Left/Right picks branch (game does NOT pause).
        if let Some(popup) = &mut self.active_upgrade {
            if raw.move_x < -0.35 {
                popup.selected = Some(UpgradeChoice::Left);
            } else if raw.move_x > 0.35 {
                popup.selected = Some(UpgradeChoice::Right);
            }
            // Keep hero stationary while flicking D-pad to pick upgrade branch.
            cmd.move_dir = Vec2::ZERO;
        } else {
            cmd.move_dir = raw.move_vec().quantize_8_dir();
        }

        cmd
    }
}
