mod audio;
#[cfg(all(target_os = "linux", feature = "gizlet-drm"))]
mod gizlet_evdev;
mod i18n;
mod pixel_art;
mod render_entities;
mod render_hud;
mod render_map;
mod ui_menu;

use std::env;

use raylib::prelude::*;
use xianting_sim::bot::decide_bot_command;
use xianting_sim::hero::HeroId;
use xianting_sim::input::{HeroCommand, PadInputProcessor, RawPadInput};
use xianting_sim::map::Team;
#[cfg(not(target_os = "emscripten"))]
use xianting_sim::world::TICK_RATE;
use xianting_sim::world::{BannerKind, MatchOutcome, SimWorld, VisualEvent, DT};

use crate::audio::{SfxBank, SfxId};
use crate::i18n::{banner_message, Lang, UiFont};
use crate::pixel_art::PixelAtlas;
use crate::render_entities::{draw_world_entities, BeamVfx, FloatingText, RingVfx, VfxState};
use crate::render_hud::draw_hud;
use crate::render_map::draw_map_terrain;
use crate::ui_menu::{DraftOutcome, DraftState, MainMenuAction, MainMenuState, MenuInput};

#[cfg(target_os = "emscripten")]
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct WebInputState {
    buttons: u32,
    presses: u32,
    sticks: [f32; 4],
    raw: [f32; 4],
    triggers: [f32; 2],
    keyboard_is_gamepad: u32,
}

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn xianting_gizlet_input_v1(state: *mut WebInputState) -> i32;
    fn xianting_screen_pixels(axis: i32) -> i32;
    fn xianting_report_ready();
    fn emscripten_set_main_loop_arg(
        func: extern "C" fn(*mut std::ffi::c_void),
        arg: *mut std::ffi::c_void,
        fps: i32,
        simulate_infinite_loop: i32,
    );
}

#[cfg(target_os = "emscripten")]
fn browser_framebuffer() -> (i32, i32) {
    unsafe {
        let w = xianting_screen_pixels(0).max(320);
        let h = xianting_screen_pixels(1).max(240);
        (w, h)
    }
}

#[cfg(target_os = "emscripten")]
fn poll_web_input() -> Option<WebInputState> {
    let mut state = WebInputState::default();
    let ok = unsafe { xianting_gizlet_input_v1(&mut state) };
    if ok != 0 {
        Some(state)
    } else {
        None
    }
}

#[derive(Default, Clone, Copy)]
struct SampledControls {
    raw: RawPadInput,
    toggle_menu_pressed: bool,
    cycle_hero_pressed: bool,
    restart_pressed: bool,
    menu_input: MenuInput,
}

#[derive(Default, Clone, Copy)]
struct NavLatch {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    confirm: bool,
    back: bool,
}

fn sample_controls(
    rl: &RaylibHandle,
    swap_ab: bool,
    latch: &mut NavLatch,
    #[cfg(all(target_os = "linux", feature = "gizlet-drm"))]
    evdev: &mut gizlet_evdev::GizletEvdev,
) -> SampledControls {
    let mut mx = 0.0f32;
    let mut my = 0.0f32;
    let mut attack_down = false;
    let mut skill_down = [false; 3];
    let mut toggle_menu_pressed = false;
    let mut cycle_hero_pressed = false;
    let mut restart_pressed = false;

    let mut nav_up = false;
    let mut nav_down = false;
    let mut nav_left = false;
    let mut nav_right = false;
    let mut nav_confirm = false;
    let mut nav_back = false;

    #[cfg(target_os = "emscripten")]
    if let Some(web) = poll_web_input() {
        let down = |bit: u32| ((web.buttons >> bit) & 1) != 0;
        let pressed = |bit: u32| ((web.presses >> bit) & 1) != 0;

        if web.sticks[0].abs() > 0.15 {
            mx = web.sticks[0];
        }
        if web.sticks[1].abs() > 0.15 {
            my = web.sticks[1];
        }
        if down(2) {
            mx = -1.0;
        }
        if down(3) {
            mx = 1.0;
        }
        if down(0) {
            my = -1.0;
        }
        if down(1) {
            my = 1.0;
        }

        let bit_a = if swap_ab { 5 } else { 4 };
        let bit_b = if swap_ab { 4 } else { 5 };
        attack_down |= down(bit_a);
        skill_down[0] |= down(6); // X
        skill_down[1] |= down(7); // Y
        skill_down[2] |= down(bit_b); // B

        toggle_menu_pressed |= pressed(13); // Start
        cycle_hero_pressed |= pressed(12) || pressed(8) || pressed(9); // Select / L1 / R1
        restart_pressed |= pressed(12) && down(13);

        nav_up |= down(0) || web.sticks[1] < -0.55;
        nav_down |= down(1) || web.sticks[1] > 0.55;
        nav_left |= down(2) || web.sticks[0] < -0.55;
        nav_right |= down(3) || web.sticks[0] > 0.55;
        nav_confirm |= down(bit_a) || down(13);
        nav_back |= down(bit_b);
    }

    if rl.is_key_down(KeyboardKey::KEY_A) || rl.is_key_down(KeyboardKey::KEY_LEFT) {
        mx = -1.0;
        nav_left = true;
    }
    if rl.is_key_down(KeyboardKey::KEY_D) || rl.is_key_down(KeyboardKey::KEY_RIGHT) {
        mx = 1.0;
        nav_right = true;
    }
    if rl.is_key_down(KeyboardKey::KEY_W) || rl.is_key_down(KeyboardKey::KEY_UP) {
        my = -1.0;
        nav_up = true;
    }
    if rl.is_key_down(KeyboardKey::KEY_S) || rl.is_key_down(KeyboardKey::KEY_DOWN) {
        my = 1.0;
        nav_down = true;
    }

    attack_down |= rl.is_key_down(KeyboardKey::KEY_J);
    skill_down[0] |= rl.is_key_down(KeyboardKey::KEY_K);
    skill_down[1] |= rl.is_key_down(KeyboardKey::KEY_L);
    skill_down[2] |= rl.is_key_down(KeyboardKey::KEY_I);

    nav_confirm |= rl.is_key_down(KeyboardKey::KEY_J)
        || rl.is_key_down(KeyboardKey::KEY_ENTER)
        || rl.is_key_down(KeyboardKey::KEY_SPACE);
    nav_back |= rl.is_key_down(KeyboardKey::KEY_ESCAPE)
        || rl.is_key_down(KeyboardKey::KEY_BACKSPACE)
        || rl.is_key_down(KeyboardKey::KEY_I);

    #[cfg(all(target_os = "linux", feature = "gizlet-drm"))]
    {
        let snap = evdev.poll(swap_ab);
        if snap.axis_x.abs() > 0.22 {
            mx = snap.axis_x;
        }
        if snap.axis_y.abs() > 0.22 {
            my = snap.axis_y;
        }
        if snap.dpad_left {
            mx = -1.0;
            nav_left = true;
        }
        if snap.dpad_right {
            mx = 1.0;
            nav_right = true;
        }
        if snap.dpad_up {
            my = -1.0;
            nav_up = true;
        }
        if snap.dpad_down {
            my = 1.0;
            nav_down = true;
        }
        if snap.axis_x < -0.55 {
            nav_left = true;
        }
        if snap.axis_x > 0.55 {
            nav_right = true;
        }
        if snap.axis_y < -0.55 {
            nav_up = true;
        }
        if snap.axis_y > 0.55 {
            nav_down = true;
        }

        attack_down |= snap.a_down;
        skill_down[0] |= snap.x_down;
        skill_down[1] |= snap.y_down;
        skill_down[2] |= snap.b_down;

        nav_confirm |= snap.a_down || snap.start_down;
        nav_back |= snap.b_down;

        toggle_menu_pressed |= snap.start_pressed;
        cycle_hero_pressed |= snap.select_pressed || snap.tl_pressed || snap.tr_pressed;
        restart_pressed |= snap.select_pressed && snap.start_down;
    }

    #[cfg(not(all(target_os = "linux", feature = "gizlet-drm")))]
    if rl.is_gamepad_available(0) {
        let ax = rl.get_gamepad_axis_movement(0, GamepadAxis::GAMEPAD_AXIS_LEFT_X);
        let ay = rl.get_gamepad_axis_movement(0, GamepadAxis::GAMEPAD_AXIS_LEFT_Y);
        if ax.abs() > 0.22 {
            mx = ax;
        }
        if ay.abs() > 0.22 {
            my = ay;
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_LEFT) {
            mx = -1.0;
            nav_left = true;
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_RIGHT) {
            mx = 1.0;
            nav_right = true;
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_UP) {
            my = -1.0;
            nav_up = true;
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_DOWN) {
            my = 1.0;
            nav_down = true;
        }
        if ax < -0.55 {
            nav_left = true;
        }
        if ax > 0.55 {
            nav_right = true;
        }
        if ay < -0.55 {
            nav_up = true;
        }
        if ay > 0.55 {
            nav_down = true;
        }

        let btn_a = if swap_ab {
            GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_RIGHT
        } else {
            GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_DOWN
        };
        let btn_b = if swap_ab {
            GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_DOWN
        } else {
            GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_RIGHT
        };

        attack_down |= rl.is_gamepad_button_down(0, btn_a);
        skill_down[0] |= rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_LEFT);
        skill_down[1] |= rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_RIGHT_FACE_UP);
        skill_down[2] |= rl.is_gamepad_button_down(0, btn_b);

        nav_confirm |= rl.is_gamepad_button_down(0, btn_a)
            || rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_RIGHT);
        nav_back |= rl.is_gamepad_button_down(0, btn_b);

        toggle_menu_pressed |= rl.is_gamepad_button_pressed(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_RIGHT);
        cycle_hero_pressed |= rl.is_gamepad_button_pressed(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_LEFT);
        restart_pressed |= rl.is_gamepad_button_pressed(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_LEFT)
            && rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_RIGHT);
    }

    let menu_input = MenuInput {
        up: nav_up && !latch.up,
        down: nav_down && !latch.down,
        left: nav_left && !latch.left,
        right: nav_right && !latch.right,
        confirm: nav_confirm && !latch.confirm,
        back: nav_back && !latch.back,
        mouse_pos: rl.get_mouse_position(),
        mouse_clicked: rl.is_mouse_button_pressed(MouseButton::MOUSE_BUTTON_LEFT),
    };
    *latch = NavLatch {
        up: nav_up,
        down: nav_down,
        left: nav_left,
        right: nav_right,
        confirm: nav_confirm,
        back: nav_back,
    };

    SampledControls {
        raw: RawPadInput {
            move_x: mx,
            move_y: my,
            attack_down,
            skill_down,
        },
        toggle_menu_pressed,
        cycle_hero_pressed,
        restart_pressed,
        menu_input,
    }
}

enum AppScreen {
    MainMenu(MainMenuState),
    Draft(DraftState),
    InMatch,
}

struct GameState {
    rl: RaylibHandle,
    thread: RaylibThread,
    font: UiFont,
    sfx: SfxBank,
    pixel_art: PixelAtlas,
    lang: Lang,
    swap_ab: bool,
    screen: AppScreen,
    nav_latch: NavLatch,
    world: SimWorld,
    drafted_blue: [HeroId; 3],
    drafted_red: [HeroId; 3],
    match_counter: u64,
    pad: PadInputProcessor,
    vfx: VfxState,
    player_hero_idx: usize,
    death_cam_pos: Option<xianting_sim::math::Vec2>,
    prev_player_level: u8,
    prev_player_tiers: [u8; 3],
    prev_outcome: MatchOutcome,
    outcome_timer: f32,
    accum: f32,
    elapsed: f32,
    show_overlay_menu: bool,
    #[cfg(all(target_os = "linux", feature = "gizlet-drm"))]
    evdev: gizlet_evdev::GizletEvdev,
    #[cfg(target_os = "emscripten")]
    web_fb: (i32, i32),
    #[cfg(target_os = "emscripten")]
    reported_ready: bool,
}

impl GameState {
    fn start_new_match(&mut self, blue: [HeroId; 3], red: [HeroId; 3]) {
        self.match_counter += 1;
        self.drafted_blue = blue;
        self.drafted_red = red;
        self.world = SimWorld::new(blue, red, 2026 + self.match_counter * 97);
        self.pad = PadInputProcessor::default();
        self.vfx = VfxState::default();
        self.player_hero_idx = 0; // Player is always Blue #1 (their drafted hero)
        self.death_cam_pos = None;
        self.prev_player_level = self.world.heroes[0].level;
        self.prev_player_tiers = self.world.heroes[0].skill_tiers();
        self.prev_outcome = MatchOutcome::Ongoing;
        self.outcome_timer = 0.0;
        self.accum = 0.0;
        self.show_overlay_menu = false;
        self.screen = AppScreen::InMatch;
        self.sfx.play(SfxId::UiConfirm, 0.72, 1.0, self.elapsed);
    }

    fn ingest_sim_events(&mut self) {
        let player_pos = self.death_cam_pos.unwrap_or(self.world.heroes[self.player_hero_idx].pos);
        let now = self.elapsed;
        for &ev in &self.world.events {
            match ev {
                VisualEvent::Damage { pos, amount, is_hero, absorbed } => {
                    if self.vfx.texts.len() < 48 {
                        let txt = if absorbed {
                            format!("({})", amount.round() as i32)
                        } else {
                            format!("-{}", amount.round() as i32)
                        };
                        let col = if absorbed {
                            Color::new(190, 240, 255, 255)
                        } else if is_hero {
                            Color::new(255, 224, 96, 255)
                        } else {
                            Color::RAYWHITE
                        };
                        self.vfx.texts.push(FloatingText {
                            pos: xianting_sim::math::Vec2::new(pos.x, pos.y - 26.0),
                            text: txt,
                            color: col,
                            life: 0.65,
                            max_life: 0.65,
                            scale: if is_hero { 15 } else { 12 },
                        });
                    }
                    let dist = pos.dist(player_pos);
                    if dist < 640.0 {
                        let spark_col = if absorbed {
                            Color::new(172, 240, 255, 255)
                        } else if is_hero {
                            Color::new(255, 212, 86, 255)
                        } else {
                            Color::new(255, 242, 210, 255)
                        };
                        self.vfx.spawn_burst(pos, spark_col, if is_hero { 5 } else { 3 }, 115.0);
                        let vol = (0.48 * (1.0 - dist / 760.0)).clamp(0.14, 0.48);
                        let pitch = if is_hero { 1.04 } else { 0.94 };
                        self.sfx.play(SfxId::Hit, vol, pitch, now);
                        if is_hero && !absorbed && amount >= 180.0 && dist < 560.0 {
                            let falloff = (1.0 - dist / 560.0).clamp(0.25, 1.0);
                            self.vfx.trigger_shake(2.8 * falloff, 0.11);
                        }
                    }
                }
                VisualEvent::Heal { pos, amount } => {
                    if self.vfx.texts.len() < 48 {
                        self.vfx.texts.push(FloatingText {
                            pos: xianting_sim::math::Vec2::new(pos.x, pos.y - 26.0),
                            text: format!("+{}", amount.round() as i32),
                            color: Color::new(92, 245, 165, 255),
                            life: 0.65,
                            max_life: 0.65,
                            scale: 14,
                        });
                    }
                    if amount >= 60.0 && pos.dist(player_pos) < 760.0 {
                        self.vfx.rings.push(RingVfx {
                            pos,
                            max_radius: 36.0,
                            color: Color::new(96, 255, 178, 225),
                            life: 0.24,
                            max_life: 0.24,
                        });
                        self.vfx.spawn_burst(pos, Color::new(118, 255, 192, 255), 6, 110.0);
                    }
                }
                VisualEvent::AttackBeam { from, to, team, is_tower } => {
                    let col = if is_tower {
                        if team == Team::Blue {
                            Color::new(124, 228, 255, 255)
                        } else {
                            Color::new(255, 128, 92, 255)
                        }
                    } else if team == Team::Blue {
                        Color::new(186, 242, 255, 255)
                    } else {
                        Color::new(255, 192, 136, 255)
                    };
                    self.vfx.beams.push(BeamVfx {
                        from,
                        to,
                        color: col,
                        width: if is_tower { 5.0 } else { 2.5 },
                        life: if is_tower { 0.18 } else { 0.11 },
                        max_life: if is_tower { 0.18 } else { 0.11 },
                    });
                }
                VisualEvent::Explosion { pos, radius, team } => {
                    let col = if team == Team::Blue {
                        Color::new(96, 224, 255, 255)
                    } else {
                        Color::new(255, 118, 86, 255)
                    };
                    self.vfx.rings.push(RingVfx {
                        pos,
                        max_radius: radius,
                        color: col,
                        life: 0.28,
                        max_life: 0.28,
                    });
                    let dist = pos.dist(player_pos);
                    if dist < 960.0 {
                        self.vfx.spawn_burst(pos, col, 10, 185.0);
                        let vol = (0.68 * (1.0 - dist / 1100.0)).clamp(0.18, 0.68);
                        self.sfx.play(SfxId::Explosion, vol, 1.0, now);
                        if dist < 850.0 {
                            let falloff = (1.0 - dist / 850.0).clamp(0.2, 1.0);
                            let mag = (radius / 38.0).clamp(2.4, 6.2) * falloff;
                            self.vfx.trigger_shake(mag, 0.18);
                        }
                    }
                }
                VisualEvent::Banner { kind, team } => {
                    let col = match kind {
                        BannerKind::HeroSlain(_) => {
                            self.sfx.play(SfxId::Kill, 0.72, 1.0, now);
                            if team == Team::Blue {
                                Color::new(112, 224, 255, 255)
                            } else {
                                Color::new(255, 112, 112, 255)
                            }
                        }
                        BannerKind::TowerDestroyed => {
                            self.sfx.play(SfxId::TowerDown, 0.78, 1.0, now);
                            self.vfx.trigger_shake(4.8, 0.22);
                            Color::GOLD
                        }
                        BannerKind::BossSlain(_) => {
                            self.sfx.play(SfxId::LevelUp, 0.80, 0.92, now);
                            self.vfx.trigger_shake(5.2, 0.24);
                            Color::GOLD
                        }
                        BannerKind::BossSpawned(_) => {
                            self.sfx.play(SfxId::BossSpawn, 0.78, 1.0, now);
                            Color::new(236, 138, 255, 255)
                        }
                    };
                    self.vfx.banner_text = banner_message(kind, team, self.lang);
                    self.vfx.banner_color = col;
                    self.vfx.banner_timer = 2.6;
                }
            }
        }
    }

    fn step_and_draw(&mut self) {
        #[cfg(target_os = "emscripten")]
        {
            let next_fb = browser_framebuffer();
            if next_fb != self.web_fb {
                self.rl.set_window_size(next_fb.0, next_fb.1);
                self.web_fb = next_fb;
            }
        }

        let frame_dt = self.rl.get_frame_time().min(0.08);
        self.elapsed += frame_dt;

        // Global live language toggle (T) & SFX mute toggle (V) — never pauses simulation
        if self.rl.is_key_pressed(KeyboardKey::KEY_T) {
            self.lang = self.lang.toggle();
            self.sfx.play(SfxId::UiConfirm, 0.55, 1.12, self.elapsed);
        }
        if self.rl.is_key_pressed(KeyboardKey::KEY_V) {
            self.sfx.toggle_mute(self.elapsed);
        }

        let sw = self.rl.get_screen_width();
        let sh = self.rl.get_screen_height();
        let sampled = sample_controls(
            &self.rl,
            self.swap_ab,
            &mut self.nav_latch,
            #[cfg(all(target_os = "linux", feature = "gizlet-drm"))]
            &mut self.evdev,
        );

        match &mut self.screen {
            AppScreen::MainMenu(menu) => {
                let prev_sel = menu.selected;
                let prev_help = menu.show_help;
                let action = menu.update(sampled.menu_input, sw, sh);
                if menu.selected != prev_sel {
                    self.sfx.play(SfxId::UiMove, 0.5, 1.0, self.elapsed);
                }
                if menu.show_help != prev_help {
                    self.sfx.play(SfxId::UiConfirm, 0.58, 1.05, self.elapsed);
                }
                match action {
                    MainMenuAction::StartDraft => {
                        self.sfx.play(SfxId::UiConfirm, 0.65, 1.0, self.elapsed);
                        let seed = 2026 + self.match_counter * 53 + (self.elapsed * 100.0) as u64;
                        self.screen = AppScreen::Draft(DraftState::new(true, seed));
                    }
                    MainMenuAction::StartQuickPick => {
                        self.sfx.play(SfxId::UiConfirm, 0.65, 1.0, self.elapsed);
                        let seed = 2026 + self.match_counter * 53 + (self.elapsed * 100.0) as u64;
                        self.screen = AppScreen::Draft(DraftState::new(false, seed));
                    }
                    MainMenuAction::ToggleLang => {
                        self.lang = self.lang.toggle();
                        self.sfx.play(SfxId::UiConfirm, 0.55, 1.12, self.elapsed);
                    }
                    MainMenuAction::None => {}
                }
            }
            AppScreen::Draft(draft) => {
                let prev_cursor = draft.cursor;
                let prev_step = draft.step;
                let outcome = draft.update(sampled.menu_input, frame_dt, sw, sh);
                if draft.cursor != prev_cursor {
                    self.sfx.play(SfxId::UiMove, 0.48, 1.0, self.elapsed);
                }
                if draft.step != prev_step {
                    self.sfx.play(SfxId::UiConfirm, 0.62, 1.06, self.elapsed);
                }
                match outcome {
                    DraftOutcome::InProgress => {}
                    DraftOutcome::BackToMenu => {
                        self.sfx.play(SfxId::UiMove, 0.55, 0.85, self.elapsed);
                        self.screen = AppScreen::MainMenu(MainMenuState::default());
                    }
                    DraftOutcome::StartMatch { blue_team, red_team } => {
                        self.start_new_match(blue_team, red_team);
                    }
                }
            }
            AppScreen::InMatch => {
                let match_ended = self.world.outcome != MatchOutcome::Ongoing;
                if match_ended {
                    self.outcome_timer += frame_dt;
                }
                let end_ready = match_ended && self.outcome_timer >= 0.45;

                if self.rl.is_key_pressed(KeyboardKey::KEY_M)
                    || (end_ready && sampled.menu_input.back)
                {
                    self.sfx.play(SfxId::UiMove, 0.55, 0.85, self.elapsed);
                    self.screen = AppScreen::MainMenu(MainMenuState::default());
                    self.show_overlay_menu = false;
                } else {
                    let prev_idx = self.player_hero_idx;
                    if self.rl.is_key_pressed(KeyboardKey::KEY_ONE) {
                        self.player_hero_idx = 0;
                    } else if self.rl.is_key_pressed(KeyboardKey::KEY_TWO) {
                        self.player_hero_idx = 1;
                    } else if self.rl.is_key_pressed(KeyboardKey::KEY_THREE) {
                        self.player_hero_idx = 2;
                    } else if sampled.cycle_hero_pressed {
                        self.player_hero_idx = (self.player_hero_idx + 1) % 3;
                    }
                    if self.player_hero_idx != prev_idx {
                        self.death_cam_pos = None;
                        let ph = &self.world.heroes[self.player_hero_idx];
                        self.prev_player_level = ph.level;
                        self.prev_player_tiers = ph.skill_tiers();
                        self.sfx.play(SfxId::UiMove, 0.55, 1.15, self.elapsed);
                    }

                    if self.rl.is_key_pressed(KeyboardKey::KEY_R)
                        || sampled.restart_pressed
                        || (end_ready && sampled.menu_input.confirm)
                    {
                        self.start_new_match(self.drafted_blue, self.drafted_red);
                    } else if !match_ended
                        && (self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) || sampled.toggle_menu_pressed)
                    {
                        self.show_overlay_menu = !self.show_overlay_menu;
                        self.sfx.play(SfxId::UiMove, 0.5, 1.0, self.elapsed);
                    }

                    self.vfx.update(frame_dt);

                    self.accum += frame_dt;
                    while self.accum >= DT {
                        self.accum -= DT;
                        let p_idx = self.player_hero_idx;
                        let p_sp = self.world.heroes[p_idx].skill_points;
                        let p_tiers = self.world.heroes[p_idx].skill_tiers();
                        let prev_atk_cd = self.world.heroes[p_idx].attack_cd_ticks;
                        let prev_charges = self.world.heroes[p_idx].skill_charges;
                        let prev_cds = self.world.heroes[p_idx].skill_cd_ticks;

                        let player_cmd = self.pad.update(sampled.raw, p_sp, p_tiers);

                        let mut cmds = [HeroCommand::default(); 6];
                        for i in 0..6 {
                            cmds[i] = if i == p_idx {
                                player_cmd
                            } else {
                                decide_bot_command(&self.world, i)
                            };
                        }
                        self.world.step(&cmds);
                        self.ingest_sim_events();

                        // Player action & progression SFX
                        let ph = &self.world.heroes[p_idx];
                        if ph.attack_cd_ticks > prev_atk_cd {
                            let sfx_id = if xianting_sim::hero::hero_spec(ph.id).is_ranged {
                                SfxId::AttackRanged
                            } else {
                                SfxId::AttackMelee
                            };
                            self.sfx.play(sfx_id, 0.55, 1.0, self.elapsed);
                        }
                        if let Some(slot) = player_cmd.cast_skill {
                            if ph.skill_charges[slot] < prev_charges[slot]
                                || ph.skill_cd_ticks[slot] > prev_cds[slot]
                            {
                                let pitch = 0.94 + slot as f32 * 0.08;
                                self.sfx.play(SfxId::SkillCast, 0.65, pitch, self.elapsed);
                            }
                        }
                        if ph.level > self.prev_player_level {
                            self.prev_player_level = ph.level;
                            self.vfx.spawn_burst(ph.pos, Color::GOLD, 12, 160.0);
                            self.sfx.play(SfxId::LevelUp, 0.72, 1.0, self.elapsed);
                        }
                        let new_tiers = ph.skill_tiers();
                        if new_tiers != self.prev_player_tiers {
                            self.prev_player_tiers = new_tiers;
                            self.vfx.spawn_burst(ph.pos, Color::new(112, 240, 255, 255), 10, 140.0);
                            self.sfx.play(SfxId::Upgrade, 0.70, 1.0, self.elapsed);
                        }
                        if self.world.outcome != self.prev_outcome {
                            self.prev_outcome = self.world.outcome;
                            match self.world.outcome {
                                MatchOutcome::Winner(Team::Blue) => {
                                    self.sfx.play(SfxId::Victory, 0.80, 1.0, self.elapsed);
                                }
                                MatchOutcome::Winner(Team::Red) => {
                                    self.sfx.play(SfxId::Defeat, 0.80, 1.0, self.elapsed);
                                }
                                _ => {}
                            }
                        }
                    }

                    // Free camera panning with D-pad / directional keys while player hero is dead
                    let player_hero = &self.world.heroes[self.player_hero_idx];
                    if player_hero.alive {
                        self.death_cam_pos = None;
                    } else {
                        let map_w = self.world.map.width;
                        let map_h = self.world.map.height;
                        let mut cam = self.death_cam_pos.unwrap_or_else(|| {
                            clamp_match_camera(player_hero.pos, sw as f32, sh as f32, map_w, map_h)
                        });
                        if !match_ended && !self.show_overlay_menu && self.pad.active_upgrade().is_none() {
                            let pan_dir = sampled.raw.move_vec().quantize_8_dir();
                            if pan_dir.len_sq() > 1e-4 {
                                cam = clamp_match_camera(
                                    cam.add(pan_dir.scale(DEATH_CAM_PAN_SPEED * frame_dt)),
                                    sw as f32,
                                    sh as f32,
                                    map_w,
                                    map_h,
                                );
                            }
                        }
                        self.death_cam_pos = Some(cam);
                    }
                }
            }
        }

        // Render current screen
        let font = &self.font;
        let pixel_art = &self.pixel_art;
        let lang = self.lang;
        let sfx_muted = self.sfx.is_muted();
        match &self.screen {
            AppScreen::MainMenu(menu) => {
                draw_backdrop_and_ui(
                    &mut self.rl,
                    &self.thread,
                    &self.world,
                    pixel_art,
                    self.elapsed,
                    |d, w, h, t| {
                        menu.draw(d, font, lang, w, h, t);
                    },
                );
            }
            AppScreen::Draft(draft) => {
                draw_backdrop_and_ui(
                    &mut self.rl,
                    &self.thread,
                    &self.world,
                    pixel_art,
                    self.elapsed,
                    |d, w, h, t| {
                        draft.draw(d, pixel_art, font, lang, w, h, t);
                    },
                );
            }
            AppScreen::InMatch => {
                let cam_focus = self
                    .death_cam_pos
                    .unwrap_or(self.world.heroes[self.player_hero_idx].pos);
                draw_match_frame(
                    &mut self.rl,
                    &self.thread,
                    &self.world,
                    &self.vfx,
                    pixel_art,
                    self.player_hero_idx,
                    cam_focus,
                    &self.pad,
                    self.show_overlay_menu,
                    sfx_muted,
                    self.elapsed,
                    font,
                    lang,
                );
            }
        }

        #[cfg(target_os = "emscripten")]
        if !self.reported_ready {
            unsafe { xianting_report_ready() };
            self.reported_ready = true;
        }
    }
}

#[cfg(target_os = "emscripten")]
extern "C" fn emscripten_frame(arg: *mut std::ffi::c_void) {
    let state = unsafe { &mut *(arg as *mut GameState) };
    state.step_and_draw();
}

fn main() {
    let swap_ab = env::var("GIZLET_SWAP_AB")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let initial_lang = env::var("GIZLET_LANG")
        .map(|v| {
            if v.to_ascii_lowercase().starts_with("en") {
                Lang::En
            } else {
                Lang::Zh
            }
        })
        .unwrap_or(Lang::Zh);

    #[cfg(target_os = "emscripten")]
    let (init_w, init_h) = browser_framebuffer();

    #[cfg(target_os = "emscripten")]
    let (mut rl, thread) = raylib::init()
        .size(init_w, init_h)
        .title("Starisle | 星屿战纪 3v3 MOBA")
        .build();
    #[cfg(all(not(target_os = "emscripten"), feature = "gizlet-drm"))]
    let (mut rl, thread) = raylib::init()
        .size(0, 0)
        .title("Starisle | 星屿战纪 3v3 MOBA")
        .build();
    #[cfg(all(not(target_os = "emscripten"), not(feature = "gizlet-drm")))]
    let (mut rl, thread) = raylib::init()
        .size(640, 480)
        .resizable()
        .title("Starisle | 星屿战纪 3v3 MOBA")
        .build();
    rl.set_exit_key(None);
    #[cfg(not(target_os = "emscripten"))]
    rl.set_target_fps(TICK_RATE);

    let font = UiFont::load();
    let sfx = SfxBank::load();
    let pixel_art = PixelAtlas::load();
    let default_team = [HeroId::Pan, HeroId::Jing, HeroId::Cen];
    let state = GameState {
        rl,
        thread,
        font,
        sfx,
        pixel_art,
        lang: initial_lang,
        swap_ab,
        screen: AppScreen::MainMenu(MainMenuState::default()),
        nav_latch: NavLatch::default(),
        world: SimWorld::new(default_team, default_team, 2026),
        drafted_blue: default_team,
        drafted_red: default_team,
        match_counter: 0,
        pad: PadInputProcessor::default(),
        vfx: VfxState::default(),
        player_hero_idx: 0,
        death_cam_pos: None,
        prev_player_level: 1,
        prev_player_tiers: [0; 3],
        prev_outcome: MatchOutcome::Ongoing,
        outcome_timer: 0.0,
        accum: 0.0,
        elapsed: 0.0,
        show_overlay_menu: false,
        #[cfg(all(target_os = "linux", feature = "gizlet-drm"))]
        evdev: gizlet_evdev::GizletEvdev::open_all(),
        #[cfg(target_os = "emscripten")]
        web_fb: (init_w, init_h),
        #[cfg(target_os = "emscripten")]
        reported_ready: false,
    };

    #[cfg(target_os = "emscripten")]
    {
        let boxed = Box::into_raw(Box::new(state));
        unsafe {
            // Keep simulate_infinite_loop = 0: Emscripten 4.x's `throw "unwind"` interacts with
            // Rust's -fwasm-exceptions landing pads and runs CloseWindow() (unloading the default
            // shader/textures and shrinking the canvas to 1x1) before Frame 1. `state` is already
            // leaked onto the heap via Box::into_raw, so returning from main() is safe.
            emscripten_set_main_loop_arg(emscripten_frame, boxed as *mut std::ffi::c_void, 0, 0);
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    {
        let mut state = state;
        while !state.rl.window_should_close() {
            state.step_and_draw();
        }
    }
}

/// Renders a scenic, gently panning view of the 2.5D octagonal arena behind the Main Menu & Draft.
fn draw_backdrop_and_ui<F>(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    world: &SimWorld,
    pixel_art: &PixelAtlas,
    time: f32,
    draw_ui: F,
) where
    F: FnOnce(&mut RaylibDrawHandle<'_>, i32, i32, f32),
{
    let sw = rl.get_screen_width();
    let sh = rl.get_screen_height();
    let sw_f = sw as f32;
    let sh_f = sh as f32;
    let zoom = (sw_f / 1450.0).min(sh_f / 860.0).clamp(0.36, 0.95);
    let cam_x = world.map.width * 0.5 + (time * 0.22).sin() * 240.0;
    let cam_y = world.map.height * 0.5 + (time * 0.16).cos() * 110.0;
    let half_vw = (sw_f * 0.5) / zoom;
    let half_vh = (sh_f * 0.5) / zoom;

    let camera = Camera2D {
        offset: Vector2::new(sw_f * 0.5, sh_f * 0.5),
        target: Vector2::new(cam_x, cam_y),
        rotation: 0.0,
        zoom,
    };

    let mut d = rl.begin_drawing(thread);
    d.clear_background(Color::new(24, 68, 96, 255));
    {
        let mut m = d.begin_mode2D(camera);
        draw_map_terrain(
            &mut m,
            world,
            pixel_art,
            time,
            cam_x - half_vw - 100.0,
            cam_x + half_vw + 100.0,
            cam_y - half_vh - 100.0,
            cam_y + half_vh + 100.0,
        );
    }
    draw_ui(&mut d, sw, sh, time);
}

const DEATH_CAM_PAN_SPEED: f32 = 760.0;

fn match_camera_zoom(sw: f32, sh: f32) -> f32 {
    (sw / 1140.0).min(sh / 680.0).clamp(0.46, 1.25)
}

fn clamp_match_camera(
    pos: xianting_sim::math::Vec2,
    sw: f32,
    sh: f32,
    map_w: f32,
    map_h: f32,
) -> xianting_sim::math::Vec2 {
    let zoom = match_camera_zoom(sw, sh);
    let half_vw = (sw * 0.5) / zoom;
    let half_vh = (sh * 0.5) / zoom;
    xianting_sim::math::Vec2::new(
        pos.x.clamp(half_vw.min(map_w * 0.5), (map_w - half_vw).max(map_w * 0.5)),
        pos.y.clamp(half_vh.min(map_h * 0.5), (map_h - half_vh).max(map_h * 0.5)),
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_match_frame(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    world: &SimWorld,
    vfx: &VfxState,
    pixel_art: &PixelAtlas,
    player_hero_idx: usize,
    cam_focus: xianting_sim::math::Vec2,
    pad: &PadInputProcessor,
    show_overlay_menu: bool,
    sfx_muted: bool,
    time: f32,
    font: &UiFont,
    lang: Lang,
) {
    let sw = rl.get_screen_width() as f32;
    let sh = rl.get_screen_height() as f32;
    let zoom = match_camera_zoom(sw, sh);
    let half_vw = (sw * 0.5) / zoom;
    let half_vh = (sh * 0.5) / zoom;
    let clamped = clamp_match_camera(cam_focus, sw, sh, world.map.width, world.map.height);
    let cam_x = clamped.x;
    let cam_y = clamped.y;
    let min_x = cam_x - half_vw - 90.0;
    let max_x = cam_x + half_vw + 90.0;
    let min_y = cam_y - half_vh - 90.0;
    let max_y = cam_y + half_vh + 90.0;

    let (sx, sy) = vfx.shake_offset(time);
    let camera = Camera2D {
        offset: Vector2::new(sw * 0.5 + sx, sh * 0.5 + sy),
        target: Vector2::new(cam_x, cam_y),
        rotation: 0.0,
        zoom,
    };

    let mut d = rl.begin_drawing(thread);
    d.clear_background(Color::new(24, 68, 96, 255));

    {
        let mut m = d.begin_mode2D(camera);
        draw_map_terrain(&mut m, world, pixel_art, time, min_x, max_x, min_y, max_y);
        draw_world_entities(
            &mut m,
            world,
            vfx,
            pixel_art,
            player_hero_idx,
            time,
            min_x,
            max_x,
            min_y,
            max_y,
            font,
            lang,
        );
    }

    draw_hud(
        &mut d,
        world,
        vfx,
        player_hero_idx,
        pad,
        show_overlay_menu,
        sfx_muted,
        (cam_x - half_vw, cam_y - half_vh, cam_x + half_vw, cam_y + half_vh),
        sw as i32,
        sh as i32,
        font,
        lang,
    );
}
