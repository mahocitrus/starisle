use std::ffi::CString;

use raylib::ffi;
use raylib::prelude::*;
use xianting_sim::hero::HeroId;
use xianting_sim::map::{CampKind, Team};
use xianting_sim::world::{MinionKind, SummonKind};

static PIXEL_ATLAS_BYTES: &[u8] = include_bytes!("../assets/pixel_atlas.png");
static PIXEL_TILES_BYTES: &[u8] = include_bytes!("../assets/pixel_tiles.png");

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    Meadow = 0,
    Jungle = 1,
    Lane = 2,
    Water = 3,
}

/// Crisp nearest-neighbor (TEXTURE_FILTER_POINT) pixel-art sprite & tile atlas.
pub struct PixelAtlas {
    atlas: ffi::Texture2D,
    tiles: ffi::Texture2D,
    loaded: bool,
}

impl PixelAtlas {
    pub fn load() -> Self {
        let atlas = load_point_texture(PIXEL_ATLAS_BYTES);
        let tiles = load_point_texture(PIXEL_TILES_BYTES);
        let loaded = atlas.id != 0 && tiles.id != 0;
        Self {
            atlas,
            tiles,
            loaded,
        }
    }

    #[inline]
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    #[inline]
    fn draw_region(
        tex: ffi::Texture2D,
        sx: f32,
        sy: f32,
        sw: f32,
        sh: f32,
        cx: f32,
        cy: f32,
        dw: f32,
        dh: f32,
        flip_x: bool,
        tint: Color,
    ) {
        if tex.id == 0 {
            return;
        }
        let src = ffi::Rectangle {
            x: sx,
            y: sy,
            width: if flip_x { -sw } else { sw },
            height: sh,
        };
        let dst = ffi::Rectangle {
            x: cx,
            y: cy,
            width: dw,
            height: dh,
        };
        let origin = ffi::Vector2 {
            x: dw * 0.5,
            y: dh * 0.5,
        };
        unsafe {
            ffi::DrawTexturePro(tex, src, dst, origin, 0.0, tint.into());
        }
    }

    /// Draws a 32x32 pixel-art terrain tile aligned to world (x, y) top-left.
    #[inline]
    pub fn draw_tile(&self, kind: TileKind, x: f32, y: f32, size: f32, tint: Color) {
        if !self.loaded {
            return;
        }
        let sx = (kind as usize as f32) * 32.0;
        let src = ffi::Rectangle {
            x: sx,
            y: 0.0,
            width: 32.0,
            height: 32.0,
        };
        let dst = ffi::Rectangle {
            x,
            y,
            width: size,
            height: size,
        };
        let origin = ffi::Vector2 { x: 0.0, y: 0.0 };
        unsafe {
            ffi::DrawTexturePro(self.tiles, src, dst, origin, 0.0, tint.into());
        }
    }

    /// Draws one of the 10 pixel-art heroes (24x24 source sprite).
    pub fn draw_hero(
        &self,
        id: HeroId,
        cx: f32,
        cy: f32,
        size: f32,
        flip_x: bool,
        tint: Color,
    ) {
        if !self.loaded {
            return;
        }
        let idx = hero_atlas_index(id);
        let col = (idx % 5) as f32;
        let row = (idx / 5) as f32;
        Self::draw_region(
            self.atlas,
            col * 24.0,
            row * 24.0,
            24.0,
            24.0,
            cx,
            cy,
            size,
            size,
            flip_x,
            tint,
        );
    }

    /// Draws a pixel-art minion (16x16 source sprite).
    pub fn draw_minion(
        &self,
        team: Team,
        kind: MinionKind,
        cx: f32,
        cy: f32,
        size: f32,
        flip_x: bool,
        tint: Color,
    ) {
        if !self.loaded {
            return;
        }
        let base_x = match team {
            Team::Blue => 0.0,
            Team::Red => 48.0,
        };
        let kind_off = match kind {
            MinionKind::Melee => 0.0,
            MinionKind::Ranged => 16.0,
            MinionKind::Cannon | MinionKind::Siege | MinionKind::EmpoweredSiege => 32.0,
        };
        Self::draw_region(
            self.atlas,
            base_x + kind_off,
            48.0,
            16.0,
            16.0,
            cx,
            cy,
            size,
            size,
            flip_x,
            tint,
        );
    }

    /// Draws a pixel-art Kui turret or BombBot summon (16x16 source sprite).
    pub fn draw_summon(
        &self,
        team: Team,
        kind: SummonKind,
        cx: f32,
        cy: f32,
        size: f32,
        flip_x: bool,
        tint: Color,
    ) {
        if !self.loaded {
            return;
        }
        let sx = match (kind, team) {
            (SummonKind::Turret, Team::Blue) => 96.0,
            (SummonKind::Turret, Team::Red) => 112.0,
            (SummonKind::BombBot | SummonKind::MiniBot, Team::Blue) => 128.0,
            (SummonKind::BombBot | SummonKind::MiniBot, Team::Red) => 144.0,
        };
        Self::draw_region(
            self.atlas,
            sx,
            48.0,
            16.0,
            16.0,
            cx,
            cy,
            size,
            size,
            flip_x,
            tint,
        );
    }

    /// Draws a pixel-art jungle camp monster (20x20 source sprite).
    pub fn draw_camp(&self, kind: CampKind, cx: f32, cy: f32, size: f32, tint: Color) {
        if !self.loaded {
            return;
        }
        let sx = match kind {
            CampKind::StoneGolem => 0.0,
            CampKind::RiverSpiritTop => 24.0,
            CampKind::RiverSpiritBot => 48.0,
        };
        Self::draw_region(
            self.atlas,
            sx,
            64.0,
            20.0,
            20.0,
            cx,
            cy,
            size,
            size,
            false,
            tint,
        );
    }

    /// Draws the central Ancient Boss (32x32 source sprite).
    pub fn draw_boss(&self, cx: f32, cy: f32, size: f32, tint: Color) {
        if !self.loaded {
            return;
        }
        Self::draw_region(
            self.atlas,
            80.0,
            64.0,
            32.0,
            32.0,
            cx,
            cy,
            size,
            size,
            false,
            tint,
        );
    }

    /// Draws a Gate Tower (32x40 source sprite).
    pub fn draw_tower(&self, team: Team, cx: f32, cy: f32, scale: f32, tint: Color) {
        if !self.loaded {
            return;
        }
        let sx = match team {
            Team::Blue => 0.0,
            Team::Red => 32.0,
        };
        Self::draw_region(
            self.atlas,
            sx,
            104.0,
            32.0,
            40.0,
            cx,
            cy,
            32.0 * scale,
            40.0 * scale,
            false,
            tint,
        );
    }

    /// Draws a Team Crystal Core (40x40 source sprite).
    pub fn draw_core(&self, team: Team, cx: f32, cy: f32, scale: f32, tint: Color) {
        if !self.loaded {
            return;
        }
        let sx = match team {
            Team::Blue => 64.0,
            Team::Red => 104.0,
        };
        Self::draw_region(
            self.atlas,
            sx,
            104.0,
            40.0,
            40.0,
            cx,
            cy,
            40.0 * scale,
            40.0 * scale,
            false,
            tint,
        );
    }
}

impl Drop for PixelAtlas {
    fn drop(&mut self) {
        unsafe {
            if self.atlas.id != 0 {
                ffi::UnloadTexture(self.atlas);
            }
            if self.tiles.id != 0 {
                ffi::UnloadTexture(self.tiles);
            }
        }
    }
}

fn load_point_texture(bytes: &[u8]) -> ffi::Texture2D {
    let ext = CString::new(".png").unwrap();
    unsafe {
        let img = ffi::LoadImageFromMemory(ext.as_ptr(), bytes.as_ptr(), bytes.len() as i32);
        if img.data.is_null() {
            return ffi::Texture2D {
                id: 0,
                width: 0,
                height: 0,
                mipmaps: 0,
                format: 0,
            };
        }
        let tex = ffi::LoadTextureFromImage(img);
        ffi::UnloadImage(img);
        if tex.id != 0 {
            ffi::SetTextureFilter(tex, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);
        }
        tex
    }
}

fn hero_atlas_index(id: HeroId) -> usize {
    match id {
        HeroId::Pan => 0,
        HeroId::Jing => 1,
        HeroId::Cen => 2,
        HeroId::Jin => 3,
        HeroId::Lan => 4,
        HeroId::Mo => 5,
        HeroId::Xiao => 6,
        HeroId::Li => 7,
        HeroId::Shuo => 8,
        HeroId::Kui => 9,
    }
}

/// Draws a crisp 16-bit retro pixel-bevel UI frame with inner highlight & corner accents.
pub fn draw_pixel_panel<T: RaylibDraw>(
    d: &mut T,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fill: Color,
    border: Color,
) {
    // Dark outer 1px shadow rim
    d.draw_rectangle(x - 1, y - 1, w + 2, h + 2, Color::new(8, 10, 16, 220));
    // Main panel fill
    d.draw_rectangle(x, y, w, h, fill);
    // Subtle top/left inner highlight bevel
    d.draw_rectangle(x + 1, y + 1, (w - 2).max(0), 2, Color::new(255, 255, 255, 28));
    d.draw_rectangle(x + 1, y + h - 3, (w - 2).max(0), 2, Color::new(0, 0, 0, 65));
    // Crisp 1px border + 2x2 pixel corner studs
    d.draw_rectangle_lines(x, y, w, h, border);
    d.draw_rectangle(x, y, 2, 2, border);
    d.draw_rectangle(x + w - 2, y, 2, 2, border);
    d.draw_rectangle(x, y + h - 2, 2, 2, border);
    d.draw_rectangle(x + w - 2, y + h - 2, 2, 2, border);
}
