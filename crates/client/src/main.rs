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

use crate::render_entities::{
    draw_world_entities, hero_ascii_tag, BeamVfx, FloatingText, RingVfx, VfxState,
};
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

fn sample_controls(rl: &RaylibHandle, swap_ab: bool, latch: &mut NavLatch) -> SampledControls {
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
    accum: f32,
    elapsed: f32,
    show_overlay_menu: bool,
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
        self.accum = 0.0;
        self.show_overlay_menu = false;
        self.screen = AppScreen::InMatch;
    }

    fn ingest_sim_events(&mut self) {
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
                }
                VisualEvent::Banner { kind, team } => {
                    let (msg, col) = match kind {
                        BannerKind::HeroSlain(victim) => (
                            format!("{} SLAIN!", hero_ascii_tag(victim)),
                            if team == Team::Blue {
                                Color::new(112, 224, 255, 255)
                            } else {
                                Color::new(255, 112, 112, 255)
                            },
                        ),
                        BannerKind::TowerDestroyed => (
                            if team == Team::Blue {
                                "RED TOWER DESTROYED!".to_string()
                            } else {
                                "BLUE TOWER DESTROYED!".to_string()
                            },
                            Color::GOLD,
                        ),
                        BannerKind::BossSpawned => (
                            "CENTRAL BOSS SPAWNED!".to_string(),
                            Color::new(236, 138, 255, 255),
                        ),
                        BannerKind::BossSlain => (
                            if team == Team::Blue {
                                "BLUE SLAIN BOSS! (+1 SP ALL)".to_string()
                            } else {
                                "RED SLAIN BOSS! (+1 SP ALL)".to_string()
                            },
                            Color::GOLD,
                        ),
                    };
                    self.vfx.banner_text = msg;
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
        let sw = self.rl.get_screen_width();
        let sh = self.rl.get_screen_height();
        let sampled = sample_controls(&self.rl, self.swap_ab, &mut self.nav_latch);

        match &mut self.screen {
            AppScreen::MainMenu(menu) => {
                let action = menu.update(sampled.menu_input, sw, sh);
                match action {
                    MainMenuAction::StartDraft => {
                        let seed = 2026 + self.match_counter * 53 + (self.elapsed * 100.0) as u64;
                        self.screen = AppScreen::Draft(DraftState::new(true, seed));
                    }
                    MainMenuAction::StartQuickPick => {
                        let seed = 2026 + self.match_counter * 53 + (self.elapsed * 100.0) as u64;
                        self.screen = AppScreen::Draft(DraftState::new(false, seed));
                    }
                    MainMenuAction::None => {}
                }
            }
            AppScreen::Draft(draft) => {
                let outcome = draft.update(sampled.menu_input, frame_dt, sw, sh);
                match outcome {
                    DraftOutcome::InProgress => {}
                    DraftOutcome::BackToMenu => {
                        self.screen = AppScreen::MainMenu(MainMenuState::default());
                    }
                    DraftOutcome::StartMatch { blue_team, red_team } => {
                        self.start_new_match(blue_team, red_team);
                    }
                }
            }
            AppScreen::InMatch => {
                if self.rl.is_key_pressed(KeyboardKey::KEY_M) {
                    self.screen = AppScreen::MainMenu(MainMenuState::default());
                    self.show_overlay_menu = false;
                } else {
                    if self.rl.is_key_pressed(KeyboardKey::KEY_ONE) {
                        self.player_hero_idx = 0;
                    } else if self.rl.is_key_pressed(KeyboardKey::KEY_TWO) {
                        self.player_hero_idx = 1;
                    } else if self.rl.is_key_pressed(KeyboardKey::KEY_THREE) {
                        self.player_hero_idx = 2;
                    } else if sampled.cycle_hero_pressed {
                        self.player_hero_idx = (self.player_hero_idx + 1) % 3;
                    }

                    if self.rl.is_key_pressed(KeyboardKey::KEY_R)
                        || sampled.restart_pressed
                        || (self.world.outcome != MatchOutcome::Ongoing && sampled.toggle_menu_pressed)
                    {
                        self.start_new_match(self.drafted_blue, self.drafted_red);
                    } else if self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) || sampled.toggle_menu_pressed {
                        self.show_overlay_menu = !self.show_overlay_menu;
                    }

                    self.vfx.update(frame_dt);

                    self.accum += frame_dt;
                    while self.accum >= DT {
                        self.accum -= DT;
                        let p_sp = self.world.heroes[self.player_hero_idx].skill_points;
                        let p_tiers = self.world.heroes[self.player_hero_idx].skill_tiers();
                        let player_cmd = self.pad.update(sampled.raw, p_sp, p_tiers);

                        let mut cmds = [HeroCommand::default(); 6];
                        for i in 0..6 {
                            cmds[i] = if i == self.player_hero_idx {
                                player_cmd
                            } else {
                                decide_bot_command(&self.world, i)
                            };
                        }
                        self.world.step(&cmds);
                        self.ingest_sim_events();
                    }
                }
            }
        }

        // Render current screen
        match &self.screen {
            AppScreen::MainMenu(menu) => {
                draw_backdrop_and_ui(&mut self.rl, &self.thread, &self.world, self.elapsed, |d, w, h, t| {
                    menu.draw(d, w, h, t);
                });
            }
            AppScreen::Draft(draft) => {
                draw_backdrop_and_ui(&mut self.rl, &self.thread, &self.world, self.elapsed, |d, w, h, t| {
                    draft.draw(d, w, h, t);
                });
            }
            AppScreen::InMatch => {
                draw_match_frame(
                    &mut self.rl,
                    &self.thread,
                    &self.world,
                    &self.vfx,
                    self.player_hero_idx,
                    &self.pad,
                    self.show_overlay_menu,
                    self.elapsed,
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

    #[cfg(target_os = "emscripten")]
    let (init_w, init_h) = browser_framebuffer();
    #[cfg(not(target_os = "emscripten"))]
    let (init_w, init_h) = (960, 720);

    #[cfg(target_os = "emscripten")]
    let (mut rl, thread) = raylib::init()
        .size(init_w, init_h)
        .title("Xianting - 3v3 Twin-Lane MOBA")
        .build();
    #[cfg(not(target_os = "emscripten"))]
    let (mut rl, thread) = raylib::init()
        .size(init_w, init_h)
        .resizable()
        .title("Xianting - 3v3 Twin-Lane MOBA")
        .build();
    rl.set_exit_key(None);
    #[cfg(not(target_os = "emscripten"))]
    rl.set_target_fps(TICK_RATE);

    let default_team = [HeroId::Pan, HeroId::Jing, HeroId::Cen];
    let state = GameState {
        rl,
        thread,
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
        accum: 0.0,
        elapsed: 0.0,
        show_overlay_menu: false,
        #[cfg(target_os = "emscripten")]
        web_fb: (init_w, init_h),
        #[cfg(target_os = "emscripten")]
        reported_ready: false,
    };

    #[cfg(target_os = "emscripten")]
    {
        let boxed = Box::into_raw(Box::new(state));
        unsafe {
            emscripten_set_main_loop_arg(emscripten_frame, boxed as *mut std::ffi::c_void, 0, 1);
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
            time,
            cam_x - half_vw - 100.0,
            cam_x + half_vw + 100.0,
            cam_y - half_vh - 100.0,
            cam_y + half_vh + 100.0,
        );
    }
    draw_ui(&mut d, sw, sh, time);
}

#[allow(clippy::too_many_arguments)]
fn draw_match_frame(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    world: &SimWorld,
    vfx: &VfxState,
    player_hero_idx: usize,
    pad: &PadInputProcessor,
    show_overlay_menu: bool,
    time: f32,
) {
    let sw = rl.get_screen_width() as f32;
    let sh = rl.get_screen_height() as f32;
    let zoom = (sw / 1140.0).min(sh / 680.0).clamp(0.46, 1.25);
    let focus = world.heroes[player_hero_idx].pos;
    let half_vw = (sw * 0.5) / zoom;
    let half_vh = (sh * 0.5) / zoom;
    let cam_x = focus
        .x
        .clamp(half_vw.min(world.map.width * 0.5), (world.map.width - half_vw).max(world.map.width * 0.5));
    let cam_y = focus
        .y
        .clamp(half_vh.min(world.map.height * 0.5), (world.map.height - half_vh).max(world.map.height * 0.5));
    let min_x = cam_x - half_vw - 90.0;
    let max_x = cam_x + half_vw + 90.0;
    let min_y = cam_y - half_vh - 90.0;
    let max_y = cam_y + half_vh + 90.0;

    let camera = Camera2D {
        offset: Vector2::new(sw * 0.5, sh * 0.5),
        target: Vector2::new(cam_x, cam_y),
        rotation: 0.0,
        zoom,
    };

    let mut d = rl.begin_drawing(thread);
    d.clear_background(Color::new(24, 68, 96, 255));

    {
        let mut m = d.begin_mode2D(camera);
        draw_map_terrain(&mut m, world, time, min_x, max_x, min_y, max_y);
        draw_world_entities(&mut m, world, vfx, player_hero_idx, time, min_x, max_x, min_y, max_y);
    }

    draw_hud(
        &mut d,
        world,
        vfx,
        player_hero_idx,
        pad,
        show_overlay_menu,
        (cam_x - half_vw, cam_y - half_vh, cam_x + half_vw, cam_y + half_vh),
        sw as i32,
        sh as i32,
    );
}
