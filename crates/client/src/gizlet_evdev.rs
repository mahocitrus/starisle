//! Direct non-blocking Linux `evdev` reader for Gizlet OS (`gizlet-drm`).
//!
//! Bypasses raylib 5.5 `rcore_drm.c`'s gamepad bugs (missing `ABS_HAT0X/Y`
//! D-pad mapping, `absinfo[axisIndex]` range corruption, and single-node
//! discovery) and applies the real handheld ABXY face-button mapping.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;

const O_NONBLOCK: i32 = 0x800;

const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;

const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_HAT0X: u16 = 16;
const ABS_HAT0Y: u16 = 17;

const KEY_UP: u16 = 103;
const KEY_LEFT: u16 = 105;
const KEY_RIGHT: u16 = 106;
const KEY_DOWN: u16 = 108;

const BTN_SOUTH: u16 = 304;
const BTN_EAST: u16 = 305;
const BTN_NORTH: u16 = 307;
const BTN_WEST: u16 = 308;
const BTN_TL: u16 = 310;
const BTN_TR: u16 = 311;
const BTN_SELECT: u16 = 314;
const BTN_START: u16 = 315;

const BTN_DPAD_UP: u16 = 544;
const BTN_DPAD_DOWN: u16 = 545;
const BTN_DPAD_LEFT: u16 = 546;
const BTN_DPAD_RIGHT: u16 = 547;

const EVIOCGABS_X: usize = 0x8018_4540;
const EVIOCGABS_Y: usize = 0x8018_4541;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

unsafe extern "C" {
    fn ioctl(fd: i32, request: usize, ...) -> i32;
}

fn query_abs_range(fd: i32, req: usize) -> (i32, i32) {
    let mut info = InputAbsInfo::default();
    let ret = unsafe { ioctl(fd, req, &mut info as *mut InputAbsInfo) };
    if ret == 0 && info.maximum > info.minimum {
        (info.minimum, info.maximum)
    } else {
        (-32768, 32767)
    }
}

fn normalize_axis(raw: i32, range: (i32, i32)) -> f32 {
    let min = range.0 as f32;
    let max = range.1 as f32;
    let center = (min + max) * 0.5;
    let half = ((max - min) * 0.5).max(1.0);
    ((raw as f32 - center) / half).clamp(-1.0, 1.0)
}

struct EvdevNode {
    file: File,
    abs_x_range: (i32, i32),
    abs_y_range: (i32, i32),
    axis_x: f32,
    axis_y: f32,
    hat_x: i32,
    hat_y: i32,
    dpad_up: bool,
    dpad_down: bool,
    dpad_left: bool,
    dpad_right: bool,
    key_up: bool,
    key_down: bool,
    key_left: bool,
    key_right: bool,
    btn_south: bool,
    btn_east: bool,
    btn_north: bool,
    btn_west: bool,
    btn_tl: bool,
    btn_tr: bool,
    btn_select: bool,
    btn_start: bool,
}

impl EvdevNode {
    fn drain_events(&mut self) {
        let mut buf = [0u8; std::mem::size_of::<InputEvent>() * 32];
        loop {
            match self.file.read(&mut buf) {
                Ok(n) if n >= std::mem::size_of::<InputEvent>() => {
                    let count = n / std::mem::size_of::<InputEvent>();
                    for i in 0..count {
                        let offset = i * std::mem::size_of::<InputEvent>();
                        let ev = unsafe {
                            std::ptr::read_unaligned(buf.as_ptr().add(offset) as *const InputEvent)
                        };
                        self.apply_event(ev);
                    }
                }
                Ok(_) => break,
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
    }

    fn apply_event(&mut self, ev: InputEvent) {
        match ev.type_ {
            EV_KEY => {
                let down = ev.value != 0;
                match ev.code {
                    BTN_DPAD_UP => self.dpad_up = down,
                    BTN_DPAD_DOWN => self.dpad_down = down,
                    BTN_DPAD_LEFT => self.dpad_left = down,
                    BTN_DPAD_RIGHT => self.dpad_right = down,
                    KEY_UP => self.key_up = down,
                    KEY_DOWN => self.key_down = down,
                    KEY_LEFT => self.key_left = down,
                    KEY_RIGHT => self.key_right = down,
                    BTN_SOUTH => self.btn_south = down,
                    BTN_EAST => self.btn_east = down,
                    BTN_NORTH => self.btn_north = down,
                    BTN_WEST => self.btn_west = down,
                    BTN_TL => self.btn_tl = down,
                    BTN_TR => self.btn_tr = down,
                    BTN_SELECT => self.btn_select = down,
                    BTN_START => self.btn_start = down,
                    _ => {}
                }
            }
            EV_ABS => match ev.code {
                ABS_X => self.axis_x = normalize_axis(ev.value, self.abs_x_range),
                ABS_Y => self.axis_y = normalize_axis(ev.value, self.abs_y_range),
                ABS_HAT0X => self.hat_x = ev.value,
                ABS_HAT0Y => self.hat_y = ev.value,
                _ => {}
            },
            _ => {}
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct EvdevSnapshot {
    pub axis_x: f32,
    pub axis_y: f32,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub a_down: bool,
    pub b_down: bool,
    pub x_down: bool,
    pub y_down: bool,
    pub start_down: bool,
    pub start_pressed: bool,
    pub select_pressed: bool,
    pub tl_pressed: bool,
    pub tr_pressed: bool,
}

pub struct GizletEvdev {
    nodes: Vec<EvdevNode>,
    prev_start: bool,
    prev_select: bool,
    prev_tl: bool,
    prev_tr: bool,
}

impl GizletEvdev {
    pub fn open_all() -> Self {
        let mut nodes = Vec::new();
        for idx in 0..32 {
            let path = format!("/dev/input/event{idx}");
            let Ok(file) = OpenOptions::new()
                .read(true)
                .custom_flags(O_NONBLOCK)
                .open(&path)
            else {
                continue;
            };
            let fd = file.as_raw_fd();
            let abs_x_range = query_abs_range(fd, EVIOCGABS_X);
            let abs_y_range = query_abs_range(fd, EVIOCGABS_Y);
            nodes.push(EvdevNode {
                file,
                abs_x_range,
                abs_y_range,
                axis_x: 0.0,
                axis_y: 0.0,
                hat_x: 0,
                hat_y: 0,
                dpad_up: false,
                dpad_down: false,
                dpad_left: false,
                dpad_right: false,
                key_up: false,
                key_down: false,
                key_left: false,
                key_right: false,
                btn_south: false,
                btn_east: false,
                btn_north: false,
                btn_west: false,
                btn_tl: false,
                btn_tr: false,
                btn_select: false,
                btn_start: false,
            });
        }
        Self {
            nodes,
            prev_start: false,
            prev_select: false,
            prev_tl: false,
            prev_tr: false,
        }
    }

    pub fn poll(&mut self, swap_ab: bool) -> EvdevSnapshot {
        let mut axis_x = 0.0f32;
        let mut axis_y = 0.0f32;
        let mut dpad_up = false;
        let mut dpad_down = false;
        let mut dpad_left = false;
        let mut dpad_right = false;
        let mut south = false;
        let mut east = false;
        let mut north = false;
        let mut west = false;
        let mut tl = false;
        let mut tr = false;
        let mut select = false;
        let mut start = false;

        for node in &mut self.nodes {
            node.drain_events();
            if node.axis_x.abs() > axis_x.abs() {
                axis_x = node.axis_x;
            }
            if node.axis_y.abs() > axis_y.abs() {
                axis_y = node.axis_y;
            }
            dpad_up |= node.dpad_up || node.hat_y < 0 || node.key_up;
            dpad_down |= node.dpad_down || node.hat_y > 0 || node.key_down;
            dpad_left |= node.dpad_left || node.hat_x < 0 || node.key_left;
            dpad_right |= node.dpad_right || node.hat_x > 0 || node.key_right;
            south |= node.btn_south;
            east |= node.btn_east;
            north |= node.btn_north;
            west |= node.btn_west;
            tl |= node.btn_tl;
            tr |= node.btn_tr;
            select |= node.btn_select;
            start |= node.btn_start;
        }

        // Real Gizlet OS handheld layout (Nintendo ABXY, standard Linux positional codes):
        //   A (Right) = BTN_EAST (305), B (Bottom) = BTN_SOUTH (304)
        //   X (Top)   = BTN_NORTH (307), Y (Left)  = BTN_WEST (308)
        let a_down = if swap_ab { south } else { east };
        let b_down = if swap_ab { east } else { south };
        let x_down = north;
        let y_down = west;

        let snap = EvdevSnapshot {
            axis_x,
            axis_y,
            dpad_up,
            dpad_down,
            dpad_left,
            dpad_right,
            a_down,
            b_down,
            x_down,
            y_down,
            start_down: start,
            start_pressed: start && !self.prev_start,
            select_pressed: select && !self.prev_select,
            tl_pressed: tl && !self.prev_tl,
            tr_pressed: tr && !self.prev_tr,
        };

        self.prev_start = start;
        self.prev_select = select;
        self.prev_tl = tl;
        self.prev_tr = tr;

        snap
    }
}
