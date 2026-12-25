use std::ffi::CString;

use raylib::ffi;

static WAV_UI_MOVE: &[u8] = include_bytes!("../assets/sfx/ui_move.wav");
static WAV_UI_CONFIRM: &[u8] = include_bytes!("../assets/sfx/ui_confirm.wav");
static WAV_ATTACK_MELEE: &[u8] = include_bytes!("../assets/sfx/attack_melee.wav");
static WAV_ATTACK_RANGED: &[u8] = include_bytes!("../assets/sfx/attack_ranged.wav");
static WAV_SKILL_CAST: &[u8] = include_bytes!("../assets/sfx/skill_cast.wav");
static WAV_HIT: &[u8] = include_bytes!("../assets/sfx/hit.wav");
static WAV_EXPLOSION: &[u8] = include_bytes!("../assets/sfx/explosion.wav");
static WAV_LEVEL_UP: &[u8] = include_bytes!("../assets/sfx/level_up.wav");
static WAV_UPGRADE: &[u8] = include_bytes!("../assets/sfx/upgrade.wav");
static WAV_KILL: &[u8] = include_bytes!("../assets/sfx/kill.wav");
static WAV_TOWER_DOWN: &[u8] = include_bytes!("../assets/sfx/tower_down.wav");
static WAV_BOSS_SPAWN: &[u8] = include_bytes!("../assets/sfx/boss_spawn.wav");
static WAV_VICTORY: &[u8] = include_bytes!("../assets/sfx/victory.wav");
static WAV_DEFEAT: &[u8] = include_bytes!("../assets/sfx/defeat.wav");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SfxId {
    UiMove = 0,
    UiConfirm = 1,
    AttackMelee = 2,
    AttackRanged = 3,
    SkillCast = 4,
    Hit = 5,
    Explosion = 6,
    LevelUp = 7,
    Upgrade = 8,
    Kill = 9,
    TowerDown = 10,
    BossSpawn = 11,
    Victory = 12,
    Defeat = 13,
}

const SFX_COUNT: usize = 14;

const SFX_BYTES: [&[u8]; SFX_COUNT] = [
    WAV_UI_MOVE,
    WAV_UI_CONFIRM,
    WAV_ATTACK_MELEE,
    WAV_ATTACK_RANGED,
    WAV_SKILL_CAST,
    WAV_HIT,
    WAV_EXPLOSION,
    WAV_LEVEL_UP,
    WAV_UPGRADE,
    WAV_KILL,
    WAV_TOWER_DOWN,
    WAV_BOSS_SPAWN,
    WAV_VICTORY,
    WAV_DEFEAT,
];

/// Minimum interval (in seconds) between consecutive plays of the same SFX to avoid audio clipping.
const SFX_COOLDOWNS: [f32; SFX_COUNT] = [
    0.04, // UiMove
    0.06, // UiConfirm
    0.08, // AttackMelee
    0.08, // AttackRanged
    0.10, // SkillCast
    0.06, // Hit
    0.10, // Explosion
    0.25, // LevelUp
    0.15, // Upgrade
    0.25, // Kill
    0.30, // TowerDown
    0.40, // BossSpawn
    0.50, // Victory
    0.50, // Defeat
];

/// Self-contained retro 8-bit/16-bit SFX bank using raylib FFI directly (works on Desktop & Web).
pub struct SfxBank {
    ready: bool,
    muted: bool,
    sounds: [Option<ffi::Sound>; SFX_COUNT],
    last_play: [f32; SFX_COUNT],
}

impl SfxBank {
    pub fn load() -> Self {
        let ready = unsafe {
            if !ffi::IsAudioDeviceReady() {
                ffi::InitAudioDevice();
            }
            ffi::IsAudioDeviceReady()
        };

        let mut sounds: [Option<ffi::Sound>; SFX_COUNT] = [None; SFX_COUNT];
        if ready {
            let ext = CString::new(".wav").unwrap();
            for (idx, bytes) in SFX_BYTES.iter().enumerate() {
                let snd = unsafe {
                    let wave = ffi::LoadWaveFromMemory(
                        ext.as_ptr(),
                        bytes.as_ptr(),
                        bytes.len() as i32,
                    );
                    if wave.data.is_null() || wave.frameCount == 0 {
                        None
                    } else {
                        let s = ffi::LoadSoundFromWave(wave);
                        ffi::UnloadWave(wave);
                        if s.frameCount > 0 {
                            Some(s)
                        } else {
                            None
                        }
                    }
                };
                sounds[idx] = snd;
            }
        }

        Self {
            ready,
            muted: false,
            sounds,
            last_play: [-10.0; SFX_COUNT],
        }
    }

    #[inline]
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn toggle_mute(&mut self, now: f32) {
        self.muted = !self.muted;
        if !self.muted {
            self.play(SfxId::UiConfirm, 0.55, 1.08, now);
        }
    }

    /// Plays a low-bit SFX with volume (0.0..1.0), pitch multiplier, and anti-spam cooldown.
    pub fn play(&mut self, id: SfxId, volume: f32, pitch: f32, now: f32) {
        if !self.ready || self.muted {
            return;
        }
        let idx = id as usize;
        if now - self.last_play[idx] < SFX_COOLDOWNS[idx] {
            return;
        }
        if let Some(snd) = self.sounds[idx] {
            self.last_play[idx] = now;
            unsafe {
                ffi::SetSoundVolume(snd, volume.clamp(0.0, 1.0));
                ffi::SetSoundPitch(snd, pitch.clamp(0.5, 2.0));
                ffi::PlaySound(snd);
            }
        }
    }
}

impl Drop for SfxBank {
    fn drop(&mut self) {
        if self.ready {
            for slot in &mut self.sounds {
                if let Some(snd) = slot.take() {
                    unsafe {
                        ffi::UnloadSound(snd);
                    }
                }
            }
            unsafe {
                if ffi::IsAudioDeviceReady() {
                    ffi::CloseAudioDevice();
                }
            }
        }
    }
}
