use std::ffi::CString;

use raylib::ffi;
use raylib::prelude::*;
use xianting_sim::hero::{hero_spec, HeroId};
use xianting_sim::map::Team;
use xianting_sim::world::BannerKind;

static ZH_FONT_BYTES: &[u8] = include_bytes!("../assets/zh_font.ttf");
static ZH_CHARS: &str = include_str!("../assets/zh_chars.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }
}

/// Safe wrapper around a subsetted TrueType font containing ASCII + all Chinese UI glyphs.
pub struct UiFont {
    raw: ffi::Font,
    loaded: bool,
}

impl UiFont {
    pub fn load() -> Self {
        let mut cps = collect_all_codepoints();
        let c_ext = CString::new(".ttf").unwrap();
        let raw = unsafe {
            let f = ffi::LoadFontFromMemory(
                c_ext.as_ptr(),
                ZH_FONT_BYTES.as_ptr(),
                ZH_FONT_BYTES.len() as i32,
                32,
                cps.as_mut_ptr(),
                cps.len() as i32,
            );
            if !f.glyphs.is_null() && f.texture.id != 0 {
                ffi::SetTextureFilter(f.texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            }
            f
        };
        let loaded = !raw.glyphs.is_null() && raw.texture.id != 0;
        Self { raw, loaded }
    }

    #[inline]
    pub fn draw_text(&self, text: &str, x: i32, y: i32, size: i32, color: Color) {
        if !self.loaded {
            return;
        }
        if let Ok(c_text) = CString::new(text) {
            unsafe {
                ffi::DrawTextEx(
                    self.raw,
                    c_text.as_ptr(),
                    ffi::Vector2 {
                        x: x as f32,
                        y: y as f32,
                    },
                    size as f32,
                    1.0,
                    color.into(),
                );
            }
        }
    }

    #[inline]
    pub fn measure_text(&self, text: &str, size: i32) -> i32 {
        if !self.loaded {
            return (text.chars().count() as i32) * (size / 2);
        }
        if let Ok(c_text) = CString::new(text) {
            let v = unsafe { ffi::MeasureTextEx(self.raw, c_text.as_ptr(), size as f32, 1.0) };
            v.x.ceil() as i32
        } else {
            0
        }
    }
}

impl Drop for UiFont {
    fn drop(&mut self) {
        if self.loaded {
            unsafe {
                ffi::UnloadFont(self.raw);
            }
        }
    }
}

fn collect_all_codepoints() -> Vec<i32> {
    let mut cps: Vec<i32> = (32..=126).collect();
    for ch in ZH_CHARS.chars() {
        if ch.is_control() {
            continue;
        }
        let cp = ch as i32;
        if !cps.contains(&cp) {
            cps.push(cp);
        }
    }
    cps.sort_unstable();
    cps
}

pub fn hero_name(id: HeroId, lang: Lang) -> &'static str {
    let spec = hero_spec(id);
    match lang {
        Lang::Zh => spec.name_zh,
        Lang::En => spec.name_en,
    }
}

pub fn hero_full_name(id: HeroId, lang: Lang) -> String {
    let spec = hero_spec(id);
    match lang {
        Lang::Zh => format!("{}·{}", spec.name_zh, spec.title_zh),
        Lang::En => format!("{} ({})", spec.name_en, spec.title_en),
    }
}

pub fn hero_role_and_skills(id: HeroId, lang: Lang) -> (String, String) {
    let spec = hero_spec(id);
    match lang {
        Lang::Zh => (
            spec.role_zh.to_string(),
            format!(
                "{} / {} / {}",
                spec.skills[0].name_zh, spec.skills[1].name_zh, spec.skills[2].name_zh
            ),
        ),
        Lang::En => (
            spec.role_en.to_string(),
            format!(
                "{} / {} / {}",
                spec.skills[0].name_en, spec.skills[1].name_en, spec.skills[2].name_en
            ),
        ),
    }
}

pub fn banner_message(kind: BannerKind, team: Team, lang: Lang) -> String {
    match (kind, lang) {
        (BannerKind::HeroSlain(victim), Lang::Zh) => {
            format!("{} 被击败！", hero_name(victim, lang))
        }
        (BannerKind::HeroSlain(victim), Lang::En) => {
            format!("{} SLAIN!", hero_name(victim, lang))
        }
        (BannerKind::TowerDestroyed, Lang::Zh) => {
            if team == Team::Blue {
                "红方防御塔被摧毁！".to_string()
            } else {
                "蓝方防御塔被摧毁！".to_string()
            }
        }
        (BannerKind::TowerDestroyed, Lang::En) => {
            if team == Team::Blue {
                "RED TOWER DESTROYED!".to_string()
            } else {
                "BLUE TOWER DESTROYED!".to_string()
            }
        }
        (BannerKind::BossSpawned(stage), Lang::Zh) => match stage {
            1 => "古代魔像降临中央！".to_string(),
            2 => "暴走魔像降临中央！".to_string(),
            _ => "泰坦巨像降临中央！".to_string(),
        },
        (BannerKind::BossSpawned(stage), Lang::En) => match stage {
            1 => "ANCIENT GOLEM SPAWNED!".to_string(),
            2 => "RAMPAGE GOLEM SPAWNED!".to_string(),
            _ => "ARCANE TITAN SPAWNED!".to_string(),
        },
        (BannerKind::BossSlain(stage), Lang::Zh) => {
            let side = if team == Team::Blue { "蓝方" } else { "红方" };
            let buff = match stage {
                1 => "破城祝福",
                2 => "攻城狂潮 + 投石车",
                _ => "终焉之力 + 强化攻城兵",
            };
            format!("{}击杀巨像！（全队经验 + {}）", side, buff)
        }
        (BannerKind::BossSlain(stage), Lang::En) => {
            let side = if team == Team::Blue { "BLUE" } else { "RED" };
            let buff = match stage {
                1 => "SIEGE BLESSING",
                2 => "SIEGE SURGE + CATAPULTS",
                _ => "TITAN WRATH + MEGA SIEGE",
            };
            format!("{} SLAIN TITAN! (TEAM XP + {})", side, buff)
        }
    }
}
