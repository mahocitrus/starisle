use std::env;

use raylib::prelude::*;
use xianting_sim::bot::decide_bot_command;
use xianting_sim::hero::{effective_skill_range, hero_spec, HeroId};
use xianting_sim::input::{HeroCommand, PadInputProcessor, RawPadInput, UpgradeChoice};
use xianting_sim::map::Team;
use xianting_sim::math::Vec2;
use xianting_sim::targeting::TargetId;
use xianting_sim::world::{
    MatchOutcome, SimWorld, TelegraphShape, ZoneKind, BOSS_SPAWN_TICKS, DT, MATCH_DURATION_TICKS,
    TICK_RATE,
};

const COLOR_RANGE_ATTACK: Color = Color::new(255, 224, 118, 225);
const COLOR_RANGE_S1: Color = Color::new(66, 214, 255, 225);
const COLOR_RANGE_S2: Color = Color::new(82, 236, 148, 225);
const COLOR_RANGE_S3: Color = Color::new(255, 126, 86, 225);

fn hero_ascii_tag(id: HeroId) -> &'static str {
    match id {
        HeroId::Pan => "PAN",
        HeroId::Jing => "JING",
        HeroId::Cen => "CEN",
    }
}

fn target_position(world: &SimWorld, target: TargetId) -> Option<Vec2> {
    match target {
        TargetId::Hero(i) => world.heroes.get(i).filter(|h| h.alive).map(|h| h.pos),
        TargetId::Minion(i) => world.minions.get(i).filter(|m| m.alive).map(|m| m.pos),
        TargetId::Camp(i) => world.camps.get(i).filter(|c| c.alive).map(|c| c.pos),
        TargetId::Boss => world.boss.alive.then_some(world.boss.pos),
        TargetId::Tower(i) => world.towers.get(i).filter(|t| t.alive).map(|t| t.pos),
        TargetId::Core(i) => world.cores.get(i).filter(|c| c.alive).map(|c| c.pos),
    }
}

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
}

fn sample_controls(rl: &RaylibHandle, swap_ab: bool) -> SampledControls {
    let mut mx = 0.0f32;
    let mut my = 0.0f32;
    let mut attack_down = false;
    let mut skill_down = [false; 3];
    let mut toggle_menu_pressed = false;
    let mut cycle_hero_pressed = false;
    let mut restart_pressed = false;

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
    }

    if rl.is_key_down(KeyboardKey::KEY_A) || rl.is_key_down(KeyboardKey::KEY_LEFT) {
        mx = -1.0;
    }
    if rl.is_key_down(KeyboardKey::KEY_D) || rl.is_key_down(KeyboardKey::KEY_RIGHT) {
        mx = 1.0;
    }
    if rl.is_key_down(KeyboardKey::KEY_W) || rl.is_key_down(KeyboardKey::KEY_UP) {
        my = -1.0;
    }
    if rl.is_key_down(KeyboardKey::KEY_S) || rl.is_key_down(KeyboardKey::KEY_DOWN) {
        my = 1.0;
    }

    attack_down |= rl.is_key_down(KeyboardKey::KEY_J);
    skill_down[0] |= rl.is_key_down(KeyboardKey::KEY_K);
    skill_down[1] |= rl.is_key_down(KeyboardKey::KEY_L);
    skill_down[2] |= rl.is_key_down(KeyboardKey::KEY_I);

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
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_RIGHT) {
            mx = 1.0;
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_UP) {
            my = -1.0;
        }
        if rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_LEFT_FACE_DOWN) {
            my = 1.0;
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

        toggle_menu_pressed |= rl.is_gamepad_button_pressed(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_RIGHT);
        cycle_hero_pressed |= rl.is_gamepad_button_pressed(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_LEFT);
        restart_pressed |= rl.is_gamepad_button_pressed(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_LEFT)
            && rl.is_gamepad_button_down(0, GamepadButton::GAMEPAD_BUTTON_MIDDLE_RIGHT);
    }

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
    }
}

fn in_view(pos: Vec2, pad: f32, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> bool {
    pos.x + pad >= min_x && pos.x - pad <= max_x && pos.y + pad >= min_y && pos.y - pad <= max_y
}

struct GameState {
    rl: RaylibHandle,
    thread: RaylibThread,
    swap_ab: bool,
    world: SimWorld,
    pad: PadInputProcessor,
    player_hero_idx: usize,
    accum: f32,
    show_overlay_menu: bool,
    #[cfg(target_os = "emscripten")]
    web_fb: (i32, i32),
    #[cfg(target_os = "emscripten")]
    reported_ready: bool,
}

impl GameState {
    fn step_and_draw(&mut self) {
        #[cfg(target_os = "emscripten")]
        {
            let next_fb = browser_framebuffer();
            if next_fb != self.web_fb {
                self.rl.set_window_size(next_fb.0, next_fb.1);
                self.web_fb = next_fb;
            }
        }

        let sampled = sample_controls(&self.rl, self.swap_ab);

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
            self.world = SimWorld::new(
                [HeroId::Pan, HeroId::Jing, HeroId::Cen],
                [HeroId::Pan, HeroId::Jing, HeroId::Cen],
                2026 + self.world.tick as u64,
            );
            self.pad = PadInputProcessor::default();
        } else if self.rl.is_key_pressed(KeyboardKey::KEY_ESCAPE) || sampled.toggle_menu_pressed {
            self.show_overlay_menu = !self.show_overlay_menu;
        }

        let frame_dt = self.rl.get_frame_time().min(0.08);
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
        }

        draw_frame(
            &mut self.rl,
            &self.thread,
            &self.world,
            self.player_hero_idx,
            &self.pad,
            self.show_overlay_menu,
        );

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
        .title("Xianting - 3v3 Handheld MOBA")
        .build();
    #[cfg(not(target_os = "emscripten"))]
    let (mut rl, thread) = raylib::init()
        .size(init_w, init_h)
        .resizable()
        .title("Xianting - 3v3 Handheld MOBA")
        .build();
    rl.set_exit_key(None);
    #[cfg(not(target_os = "emscripten"))]
    rl.set_target_fps(TICK_RATE);

    let state = GameState {
        rl,
        thread,
        swap_ab,
        world: SimWorld::new(
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            [HeroId::Pan, HeroId::Jing, HeroId::Cen],
            2026,
        ),
        pad: PadInputProcessor::default(),
        player_hero_idx: 0,
        accum: 0.0,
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

fn draw_frame(
    rl: &mut RaylibHandle,
    thread: &RaylibThread,
    world: &SimWorld,
    player_hero_idx: usize,
    pad: &PadInputProcessor,
    show_overlay_menu: bool,
) {
    let sw = rl.get_screen_width() as f32;
    let sh = rl.get_screen_height() as f32;
    let zoom = (sw / 1024.0).min(sh / 768.0).clamp(0.55, 1.35);
    let focus = world.heroes[player_hero_idx].pos;
    let half_vw = (sw * 0.5) / zoom;
    let half_vh = (sh * 0.5) / zoom;
    let cam_x = focus.x.clamp(half_vw.min(world.map.width * 0.5), (world.map.width - half_vw).max(world.map.width * 0.5));
    let cam_y = focus.y.clamp(half_vh.min(world.map.height * 0.5), (world.map.height - half_vh).max(world.map.height * 0.5));
    let min_x = cam_x - half_vw - 80.0;
    let max_x = cam_x + half_vw + 80.0;
    let min_y = cam_y - half_vh - 80.0;
    let max_y = cam_y + half_vh + 80.0;

    let camera = Camera2D {
        offset: Vector2::new(sw * 0.5, sh * 0.5),
        target: Vector2::new(cam_x, cam_y),
        rotation: 0.0,
        zoom,
    };

    let mut d = rl.begin_drawing(thread);
    d.clear_background(Color::new(17, 23, 31, 255));

    {
        let mut m = d.begin_mode2D(camera);

        m.draw_rectangle(0, 0, world.map.width as i32, world.map.height as i32, Color::new(24, 34, 44, 255));
        m.draw_rectangle(0, 110, world.map.width as i32, 200, Color::new(34, 46, 58, 255));
        m.draw_rectangle(0, (world.map.height - 310.0) as i32, world.map.width as i32, 200, Color::new(34, 46, 58, 255));
        let bpos = world.map.boss_pos();
        m.draw_circle(bpos.x as i32, bpos.y as i32, 130.0, Color::new(40, 32, 48, 255));
        m.draw_circle_lines(bpos.x as i32, bpos.y as i32, 130.0, Color::new(140, 95, 195, 140));

        for w in &world.map.walls {
            if w.x + w.w < min_x || w.x > max_x || w.y + w.h < min_y || w.y > max_y {
                continue;
            }
            m.draw_rectangle(w.x as i32, w.y as i32, w.w as i32, w.h as i32, Color::new(56, 68, 82, 255));
            m.draw_rectangle_lines(w.x as i32, w.y as i32, w.w as i32, w.h as i32, Color::new(92, 108, 126, 255));
        }

        for z in &world.zones {
            if !in_view(z.pos, z.radius, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = match z.kind {
                ZoneKind::EnemySlow => Color::new(160, 110, 235, 75),
                ZoneKind::AllyShieldAura => Color::new(80, 225, 185, 80),
                ZoneKind::RootTrap { arm_ticks, .. } => {
                    if arm_ticks > 0 {
                        Color::new(240, 200, 90, 65)
                    } else {
                        Color::new(245, 95, 95, 105)
                    }
                }
            };
            m.draw_circle(z.pos.x as i32, z.pos.y as i32, z.radius, col);
            m.draw_circle_lines(z.pos.x as i32, z.pos.y as i32, z.radius, Color::new(col.r, col.g, col.b, 210));
        }

        for t in &world.towers {
            if !t.alive || !in_view(t.pos, t.radius + 30.0, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if t.team == Team::Blue { Color::new(66, 152, 245, 255) } else { Color::new(235, 82, 82, 255) };
            m.draw_circle(t.pos.x as i32, t.pos.y as i32, t.radius, col);
            m.draw_circle_lines(t.pos.x as i32, t.pos.y as i32, t.attack_range, Color::new(col.r, col.g, col.b, 45));
            draw_hp_bar(&mut m, t.pos.x, t.pos.y - t.radius - 14.0, 64.0, t.hp / t.max_hp, 0.0, col);
        }
        for c in &world.cores {
            if !c.alive || !in_view(c.pos, c.radius + 40.0, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if c.team == Team::Blue { Color::new(84, 185, 255, 255) } else { Color::new(255, 98, 98, 255) };
            m.draw_circle(c.pos.x as i32, c.pos.y as i32, c.radius, col);
            if !world.is_core_vulnerable(c.team) {
                m.draw_circle_lines(c.pos.x as i32, c.pos.y as i32, c.radius + 10.0, Color::new(255, 235, 130, 220));
            }
            draw_hp_bar(&mut m, c.pos.x, c.pos.y - c.radius - 16.0, 82.0, c.hp / c.max_hp, 0.0, col);
        }

        for mn in &world.minions {
            if !mn.alive || !in_view(mn.pos, mn.radius + 12.0, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if mn.team == Team::Blue { Color::new(92, 178, 255, 255) } else { Color::new(242, 108, 108, 255) };
            m.draw_circle(mn.pos.x as i32, mn.pos.y as i32, mn.radius, col);
            draw_hp_bar(&mut m, mn.pos.x, mn.pos.y - mn.radius - 8.0, 28.0, mn.hp / mn.max_hp, 0.0, col);
        }
        for cp in &world.camps {
            if !cp.alive || !in_view(cp.pos, cp.radius + 16.0, min_x, max_x, min_y, max_y) {
                continue;
            }
            m.draw_circle(cp.pos.x as i32, cp.pos.y as i32, cp.radius, Color::new(195, 155, 85, 255));
            draw_hp_bar(&mut m, cp.pos.x, cp.pos.y - cp.radius - 10.0, 44.0, cp.hp / cp.max_hp, 0.0, Color::GOLD);
        }
        if world.boss.alive && in_view(world.boss.pos, world.boss.radius + 20.0, min_x, max_x, min_y, max_y) {
            m.draw_circle(world.boss.pos.x as i32, world.boss.pos.y as i32, world.boss.radius, Color::new(186, 85, 245, 255));
            draw_hp_bar(&mut m, world.boss.pos.x, world.boss.pos.y - world.boss.radius - 14.0, 76.0, world.boss.hp / world.boss.max_hp, 0.0, Color::VIOLET);
        }

        let ph = &world.heroes[player_hero_idx];
        if ph.alive && ph.show_all_ranges {
            let spec = hero_spec(ph.id);
            let s1_r = effective_skill_range(ph.id, 0, &ph.upgrades[0]);
            let s2_r = effective_skill_range(ph.id, 1, &ph.upgrades[1]);
            let s3_r = effective_skill_range(ph.id, 2, &ph.upgrades[2]);
            m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, spec.attack_range, COLOR_RANGE_ATTACK);
            m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s1_r, COLOR_RANGE_S1);
            m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s2_r, COLOR_RANGE_S2);
            m.draw_circle_lines(ph.pos.x as i32, ph.pos.y as i32, s3_r, COLOR_RANGE_S3);
        }

        for h in &world.heroes {
            if let Some(mirror) = h.mirror {
                if in_view(mirror.pos, 26.0, min_x, max_x, min_y, max_y) {
                    m.draw_circle_lines(mirror.pos.x as i32, mirror.pos.y as i32, 18.0, Color::new(140, 240, 255, 220));
                }
            }
            if !h.alive || !in_view(h.pos, h.radius + 30.0, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if h.index == player_hero_idx {
                Color::new(72, 232, 182, 255)
            } else if h.team == Team::Blue {
                Color::new(72, 168, 255, 255)
            } else {
                Color::new(245, 92, 92, 255)
            };
            m.draw_circle(h.pos.x as i32, h.pos.y as i32, h.radius, col);
            if h.shield > 0.0 {
                m.draw_circle_lines(h.pos.x as i32, h.pos.y as i32, h.radius + 4.0, Color::new(235, 245, 255, 230));
            }
            m.draw_text(hero_ascii_tag(h.id), (h.pos.x - 14.0) as i32, (h.pos.y - 6.0) as i32, 12, Color::BLACK);
            draw_hp_bar(
                &mut m,
                h.pos.x,
                h.pos.y - h.radius - 14.0,
                54.0,
                h.hp / h.max_hp,
                (h.shield / h.max_hp).min(0.6),
                col,
            );
        }

        if ph.alive {
            if let Some(tid) = ph.current_target {
                if let Some(tpos) = target_position(world, tid) {
                    m.draw_line_ex(
                        Vector2::new(ph.pos.x, ph.pos.y),
                        Vector2::new(tpos.x, tpos.y),
                        2.5,
                        Color::new(255, 230, 110, 175),
                    );
                    m.draw_circle_lines(tpos.x as i32, tpos.y as i32, 28.0, Color::new(255, 230, 110, 240));
                }
            }
        }

        for p in &world.projectiles {
            if !in_view(p.pos, p.radius + 10.0, min_x, max_x, min_y, max_y) {
                continue;
            }
            let col = if p.team == Team::Blue { Color::new(110, 235, 255, 255) } else { Color::new(255, 130, 95, 255) };
            m.draw_circle(p.pos.x as i32, p.pos.y as i32, p.radius, col);
        }
        for tg in &world.telegraphs {
            let progress = 1.0 - (tg.remaining_ticks as f32 / tg.total_ticks.max(1) as f32);
            let fill = if tg.team == Team::Blue {
                Color::new(70, 210, 255, (55.0 + progress * 90.0) as u8)
            } else {
                Color::new(255, 78, 78, (65.0 + progress * 105.0) as u8)
            };
            let rim = if tg.team == Team::Blue { Color::SKYBLUE } else { Color::new(255, 120, 100, 255) };
            match tg.shape {
                TelegraphShape::Circle { radius } => {
                    if !in_view(tg.origin, radius, min_x, max_x, min_y, max_y) {
                        continue;
                    }
                    m.draw_circle(tg.origin.x as i32, tg.origin.y as i32, radius * progress.max(0.15), fill);
                    m.draw_circle_lines(tg.origin.x as i32, tg.origin.y as i32, radius, rim);
                }
                TelegraphShape::Fan { dir, radius, half_angle } => {
                    if !in_view(tg.origin, radius, min_x, max_x, min_y, max_y) {
                        continue;
                    }
                    let base_deg = dir.y.atan2(dir.x).to_degrees();
                    let half_deg = half_angle.to_degrees();
                    m.draw_circle_sector(
                        Vector2::new(tg.origin.x, tg.origin.y),
                        radius,
                        base_deg - half_deg,
                        base_deg + half_deg,
                        18,
                        fill,
                    );
                }
            }
        }
    }

    draw_hud(&mut d, world, player_hero_idx, pad, show_overlay_menu, sw as i32, sh as i32);
}

fn draw_hp_bar<T: RaylibDraw>(
    m: &mut T,
    cx: f32,
    y: f32,
    w: f32,
    hp_ratio: f32,
    shield_ratio: f32,
    col: Color,
) {
    let x = (cx - w * 0.5) as i32;
    let yi = y as i32;
    let wi = w as i32;
    m.draw_rectangle(x - 1, yi - 1, wi + 2, 8, Color::new(10, 14, 20, 210));
    m.draw_rectangle(x, yi, (w * hp_ratio.clamp(0.0, 1.0)) as i32, 6, col);
    if shield_ratio > 0.01 {
        m.draw_rectangle(x, yi, (w * shield_ratio.clamp(0.0, 1.0)) as i32, 3, Color::WHITE);
    }
}

fn draw_hud(
    d: &mut RaylibDrawHandle<'_>,
    world: &SimWorld,
    player_idx: usize,
    pad: &PadInputProcessor,
    show_overlay_menu: bool,
    sw: i32,
    sh: i32,
) {
    let elapsed_sec = world.tick / TICK_RATE;
    let rem_sec = (MATCH_DURATION_TICKS.saturating_sub(world.tick)) / TICK_RATE;
    let clock = format!("{:02}:{:02}  (LEFT {:02}:{:02})", elapsed_sec / 60, elapsed_sec % 60, rem_sec / 60, rem_sec % 60);

    d.draw_rectangle(0, 0, sw, 36, Color::new(10, 15, 22, 200));
    d.draw_text(&clock, 12, 10, 16, Color::RAYWHITE);

    let boss_text = if world.boss.alive {
        "BOSS: LIVE!".to_string()
    } else if world.tick < BOSS_SPAWN_TICKS[0] {
        let s = (BOSS_SPAWN_TICKS[0] - world.tick) / TICK_RATE;
        format!("BOSS: {:02}:{:02}", s / 60, s % 60)
    } else if world.tick < BOSS_SPAWN_TICKS[1] {
        let s = (BOSS_SPAWN_TICKS[1] - world.tick) / TICK_RATE;
        format!("BOSS2: {:02}:{:02}", s / 60, s % 60)
    } else {
        "BOSS: DONE".to_string()
    };
    d.draw_text(&boss_text, sw / 2 - 55, 10, 16, Color::VIOLET);

    let h = &world.heroes[player_idx];
    let status = format!(
        "{} Lv.{}  HP {}/{}  SP:{}",
        hero_ascii_tag(h.id),
        h.level,
        h.hp as i32,
        h.max_hp as i32,
        h.skill_points
    );
    d.draw_text(&status, sw - 290, 10, 16, Color::new(140, 235, 195, 255));

    let bar_y = sh - 68;
    d.draw_rectangle(0, bar_y, sw, 68, Color::new(10, 15, 22, 205));
    let keys = ["X/K", "Y/L", "B/I"];
    let colors = [COLOR_RANGE_S1, COLOR_RANGE_S2, COLOR_RANGE_S3];
    for s in 0..3 {
        let bx = 14 + (s as i32) * 142;
        let ready = h.skill_charges[s] > 0;
        let bg = if ready { Color::new(28, 40, 54, 235) } else { Color::new(20, 24, 30, 220) };
        d.draw_rectangle(bx, bar_y + 8, 132, 52, bg);
        d.draw_rectangle_lines(bx, bar_y + 8, 132, 52, colors[s]);
        let cd_s = h.skill_cd_ticks[s] as f32 / TICK_RATE as f32;
        let line1 = format!("S{} [{}] T{}", s + 1, keys[s], h.upgrades[s].tier);
        let line2 = if ready {
            format!("RDY ({}/{})", h.skill_charges[s], h.skill_max_charges[s])
        } else {
            format!("CD {:.1}s", cd_s)
        };
        d.draw_text(&line1, bx + 8, bar_y + 14, 14, colors[s]);
        d.draw_text(&line2, bx + 8, bar_y + 34, 14, Color::RAYWHITE);
    }

    d.draw_text("HOLD A/J: 4-COLOR RANGES", sw - 235, bar_y + 14, 13, COLOR_RANGE_ATTACK);
    d.draw_text("HOLD S1-3 + D-PAD: UPGRADE", sw - 235, bar_y + 36, 13, Color::LIGHTGRAY);

    if let Some(popup) = pad.active_upgrade() {
        let spec = hero_spec(h.id);
        let tier = h.upgrades[popup.skill_slot].tier;
        let pair = match tier {
            0 => &spec.skills[popup.skill_slot].tier1,
            1 => &spec.skills[popup.skill_slot].tier2,
            _ => &spec.skills[popup.skill_slot].tier3,
        };
        let pw = 360;
        let ph = 86;
        let px = (sw - pw) / 2;
        let py = bar_y - ph - 12;
        d.draw_rectangle(px, py, pw, ph, Color::new(14, 20, 30, 235));
        d.draw_rectangle_lines(px, py, pw, ph, Color::GOLD);

        let left_col = if popup.selected == Some(UpgradeChoice::Left) { Color::GOLD } else { Color::GRAY };
        let right_col = if popup.selected == Some(UpgradeChoice::Right) { Color::GOLD } else { Color::GRAY };
        d.draw_rectangle_lines(px + 10, py + 26, 165, 36, left_col);
        d.draw_rectangle_lines(px + 185, py + 26, 165, 36, right_col);

        d.draw_text(&format!("UPGRADE S{} -> TIER {} (LIVE)", popup.skill_slot + 1, tier + 1), px + 12, py + 6, 14, Color::GOLD);
        d.draw_text(&format!("< LEFT: Branch {}", pair[0].code), px + 18, py + 37, 14, left_col);
        d.draw_text(&format!("RIGHT: Branch {} >", pair[1].code), px + 193, py + 37, 14, right_col);
        d.draw_text("Release to Confirm | No D-Pad = Cancel", px + 44, py + 66, 12, Color::LIGHTGRAY);
    }

    if show_overlay_menu {
        d.draw_rectangle(sw / 2 - 140, 50, 280, 74, Color::new(10, 14, 20, 225));
        d.draw_rectangle_lines(sw / 2 - 140, 50, 280, 74, Color::SKYBLUE);
        d.draw_text("MENU (MATCH RUNNING LIVE)", sw / 2 - 118, 60, 14, Color::SKYBLUE);
        d.draw_text("1/2/3: Switch Hero | R: Reset", sw / 2 - 118, 82, 13, Color::RAYWHITE);
        d.draw_text("ESC / Start: Close Overlay", sw / 2 - 118, 100, 13, Color::LIGHTGRAY);
    }

    if world.outcome != MatchOutcome::Ongoing {
        let msg = match world.outcome {
            MatchOutcome::Winner(Team::Blue) => "BLUE TEAM VICTORY! (Press R)",
            MatchOutcome::Winner(Team::Red) => "RED TEAM VICTORY! (Press R)",
            MatchOutcome::Draw => "DRAW! (Press R)",
            MatchOutcome::Ongoing => "",
        };
        d.draw_rectangle(sw / 2 - 170, sh / 2 - 28, 340, 56, Color::new(10, 14, 20, 235));
        d.draw_rectangle_lines(sw / 2 - 170, sh / 2 - 28, 340, 56, Color::GOLD);
        d.draw_text(msg, sw / 2 - 140, sh / 2 - 8, 18, Color::GOLD);
    }
}
