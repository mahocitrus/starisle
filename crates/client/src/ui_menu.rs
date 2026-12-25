use raylib::prelude::*;
use xianting_sim::hero::{hero_spec, HeroId};
use xianting_sim::map::Team;

use crate::render_entities::{draw_hero_portrait, hero_ascii_tag};

pub const ALL_HEROES: [HeroId; 3] = [HeroId::Pan, HeroId::Jing, HeroId::Cen];

#[derive(Default, Clone, Copy)]
pub struct MenuInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    pub mouse_pos: Vector2,
    pub mouse_clicked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuAction {
    None,
    StartDraft,
    StartQuickPick,
}

pub struct MainMenuState {
    pub selected: usize, // 0 = Play 3v3 BP Draft, 1 = Quick Pick, 2 = How to Play
    pub show_help: bool,
}

impl Default for MainMenuState {
    fn default() -> Self {
        Self {
            selected: 0,
            show_help: false,
        }
    }
}

impl MainMenuState {
    pub fn update(&mut self, input: MenuInput, sw: i32, sh: i32) -> MainMenuAction {
        if self.show_help {
            if input.confirm || input.back || input.mouse_clicked {
                self.show_help = false;
            }
            return MainMenuAction::None;
        }

        if input.up {
            self.selected = if self.selected == 0 { 2 } else { self.selected - 1 };
        }
        if input.down {
            self.selected = (self.selected + 1) % 3;
        }

        // Mouse hover & click hit-testing for the 3 menu buttons
        let compact = sw < 680 || sh < 420;
        let bw = if compact { 210 } else { 290 };
        let bh = if compact { 28 } else { 42 };
        let gap = if compact { 8 } else { 12 };
        let bx = (sw - bw) / 2;
        let start_y = if compact { sh / 2 - 14 } else { sh / 2 - 20 };

        for i in 0..3 {
            let by = start_y + i as i32 * (bh + gap);
            let rect = Rectangle::new(bx as f32, by as f32, bw as f32, bh as f32);
            if rect.check_collision_point_rec(input.mouse_pos) {
                self.selected = i;
                if input.mouse_clicked {
                    return self.activate_selected();
                }
            }
        }

        if input.confirm {
            return self.activate_selected();
        }

        MainMenuAction::None
    }

    fn activate_selected(&mut self) -> MainMenuAction {
        match self.selected {
            0 => MainMenuAction::StartDraft,
            1 => MainMenuAction::StartQuickPick,
            _ => {
                self.show_help = true;
                MainMenuAction::None
            }
        }
    }

    pub fn draw(&self, d: &mut RaylibDrawHandle<'_>, sw: i32, sh: i32, time: f32) {
        let compact = sw < 680 || sh < 420;

        // Atmospheric dark vignette over the live panning 2.5D arena
        d.draw_rectangle(0, 0, sw, sh, Color::new(10, 16, 26, 178));

        // Subtle ornate top & bottom accent bars
        d.draw_rectangle(0, 0, sw, 4, Color::new(236, 196, 92, 220));
        d.draw_rectangle(0, sh - 4, sw, 4, Color::new(72, 188, 245, 200));

        // Title emblem
        let title = "XIANTING";
        let title_fs = if compact { 32 } else { 54 };
        let tw = d.measure_text(title, title_fs);
        let title_y = if compact { 26 } else { sh / 2 - 155 };
        let glow_pulse = ((time * 2.4).sin() * 0.5 + 0.5) * 40.0;
        d.draw_text(title, (sw - tw) / 2 + 3, title_y + 3, title_fs, Color::new(8, 12, 18, 240));
        d.draw_text(
            title,
            (sw - tw) / 2,
            title_y,
            title_fs,
            Color::new(255, (215.0 + glow_pulse) as u8, 112, 255),
        );

        let sub = "3v3 TWIN-LANE ARENA  |  v0.23";
        let sub_fs = if compact { 11 } else { 16 };
        let sub_w = d.measure_text(sub, sub_fs);
        d.draw_text(
            sub,
            (sw - sub_w) / 2,
            title_y + title_fs + if compact { 4 } else { 8 },
            sub_fs,
            Color::new(172, 218, 242, 235),
        );

        // Menu buttons
        let labels = [
            "PLAY 3v3  (BP DRAFT)",
            "QUICK PICK  (NO BAN)",
            "CONTROLS & RULES",
        ];
        let bw = if compact { 210 } else { 290 };
        let bh = if compact { 28 } else { 42 };
        let gap = if compact { 8 } else { 12 };
        let bx = (sw - bw) / 2;
        let start_y = if compact { sh / 2 - 14 } else { sh / 2 - 20 };
        let btn_fs = if compact { 12 } else { 17 };

        for (i, label) in labels.iter().enumerate() {
            let by = start_y + i as i32 * (bh + gap);
            let sel = i == self.selected;
            let bg = if sel {
                Color::new(34, 72, 108, 242)
            } else {
                Color::new(16, 24, 36, 222)
            };
            let border = if sel {
                Color::GOLD
            } else {
                Color::new(84, 112, 138, 190)
            };
            d.draw_rectangle(bx, by, bw, bh, bg);
            d.draw_rectangle_lines(bx, by, bw, bh, border);
            if sel {
                d.draw_rectangle(bx, by, 5, bh, Color::GOLD);
            }
            let lw = d.measure_text(label, btn_fs);
            d.draw_text(
                label,
                bx + (bw - lw) / 2,
                by + (bh - btn_fs) / 2,
                btn_fs,
                if sel { Color::GOLD } else { Color::RAYWHITE },
            );
        }

        // Bottom controls hint
        let hint = "D-Pad / W,S: Select    A / J / Enter: Confirm";
        let hfs = if compact { 10 } else { 13 };
        let hw = d.measure_text(hint, hfs);
        d.draw_text(hint, (sw - hw) / 2, sh - if compact { 18 } else { 26 }, hfs, Color::new(178, 196, 212, 220));

        // Help / Rules modal
        if self.show_help {
            let mw = if compact { (sw - 28).min(420) } else { 520 };
            let mh = if compact { 186 } else { 250 };
            let mx = (sw - mw) / 2;
            let my = (sh - mh) / 2;
            d.draw_rectangle(mx, my, mw, mh, Color::new(12, 18, 28, 248));
            d.draw_rectangle_lines(mx, my, mw, mh, Color::GOLD);

            let tfs = if compact { 13 } else { 18 };
            let lfs = if compact { 10 } else { 14 };
            let step = if compact { 18 } else { 26 };
            d.draw_text("HOW TO PLAY XIANTING", mx + 16, my + 12, tfs, Color::GOLD);
            let lines = [
                "Move: Left Stick / D-Pad / WASD",
                "Attack: A or J  (Hold to preview all 4 ranges)",
                "Skills: X/K (S1), Y/L (S2), B/I (S3)",
                "Upgrade Live: Hold S1/S2/S3 + Left/Right (No Pause!)",
                "No Shop/Gold: Max HP sets auto-target priority",
                "Boss spawns at 5:00 & 10:00 (+1 SP to whole team)",
                "Destroy both enemy Gate Towers to unlock their Core",
            ];
            for (idx, line) in lines.iter().enumerate() {
                d.draw_text(line, mx + 16, my + if compact { 34 } else { 48 } + idx as i32 * step, lfs, Color::RAYWHITE);
            }
            let close_txt = "Press A / J / Enter / Esc to Close";
            let cw = d.measure_text(close_txt, lfs);
            d.draw_text(close_txt, mx + (mw - cw) / 2, my + mh - if compact { 20 } else { 26 }, lfs, Color::SKYBLUE);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftStep {
    BlueBan,
    RedBan,
    BluePick1, // Player's hero
    RedPick1,
    BluePick2,
    RedPick2,
    BluePick3,
    RedPick3,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftOutcome {
    InProgress,
    BackToMenu,
    StartMatch {
        blue_team: [HeroId; 3],
        red_team: [HeroId; 3],
    },
}

pub struct DraftState {
    pub step: DraftStep,
    pub cursor: usize, // 0..3 = PAN/JING/CEN, 3 = SKIP BAN (during BlueBan only)
    pub blue_ban: Option<HeroId>,
    pub red_ban: Option<HeroId>,
    pub blue_picks: [Option<HeroId>; 3],
    pub red_picks: [Option<HeroId>; 3],
    pub ai_timer: f32,
    pub seed: u64,
}

impl DraftState {
    pub fn new(with_bans: bool, seed: u64) -> Self {
        Self {
            step: if with_bans {
                DraftStep::BlueBan
            } else {
                DraftStep::BluePick1
            },
            cursor: 0,
            blue_ban: None,
            red_ban: None,
            blue_picks: [None; 3],
            red_picks: [None; 3],
            ai_timer: 0.0,
            seed,
        }
    }

    pub fn is_banned(&self, id: HeroId) -> bool {
        self.blue_ban == Some(id) || self.red_ban == Some(id)
    }

    fn first_unbanned_index(&self) -> usize {
        for (i, &h) in ALL_HEROES.iter().enumerate() {
            if !self.is_banned(h) {
                return i;
            }
        }
        0
    }

    fn pick_ai_hero(&self, team_picks: &[Option<HeroId>; 3], salt: u64) -> HeroId {
        let unbanned: Vec<HeroId> = ALL_HEROES
            .iter()
            .copied()
            .filter(|&h| !self.is_banned(h))
            .collect();
        if unbanned.is_empty() {
            return HeroId::Pan;
        }
        // Prefer an unbanned hero not already on this team for a balanced 3v3 comp
        let fresh: Vec<HeroId> = unbanned
            .iter()
            .copied()
            .filter(|&h| !team_picks.contains(&Some(h)))
            .collect();
        let pool = if !fresh.is_empty() { &fresh } else { &unbanned };
        let idx = ((self.seed.wrapping_add(salt * 31)) as usize) % pool.len();
        pool[idx]
    }

    pub fn update(&mut self, input: MenuInput, dt: f32, sw: i32, sh: i32) -> DraftOutcome {
        if input.back && self.step != DraftStep::Done {
            return DraftOutcome::BackToMenu;
        }

        match self.step {
            DraftStep::BlueBan => {
                if input.left {
                    self.cursor = if self.cursor == 0 { 2 } else if self.cursor == 3 { 0 } else { self.cursor - 1 };
                }
                if input.right {
                    self.cursor = if self.cursor >= 2 { 0 } else { self.cursor + 1 };
                }
                if input.down {
                    self.cursor = 3; // Focus SKIP BAN button
                }
                if input.up && self.cursor == 3 {
                    self.cursor = 1;
                }

                let mut confirmed = input.confirm;
                if let Some(hit) = hit_test_draft_cards(input.mouse_pos, sw, sh, true) {
                    self.cursor = hit;
                    if input.mouse_clicked {
                        confirmed = true;
                    }
                }

                if confirmed {
                    if self.cursor < 3 {
                        self.blue_ban = Some(ALL_HEROES[self.cursor]);
                    } else {
                        self.blue_ban = None;
                    }
                    self.step = DraftStep::RedBan;
                    self.ai_timer = 0.65;
                }
            }
            DraftStep::RedBan => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    // Keep at least 2 distinct heroes open in a 3-hero roster so comps stay varied:
                    // if Blue already banned a hero, Red mirrors that ban; if Blue skipped, Red bans 1.
                    if let Some(b) = self.blue_ban {
                        self.red_ban = Some(b);
                    } else {
                        let idx = (self.seed as usize) % ALL_HEROES.len();
                        self.red_ban = Some(ALL_HEROES[idx]);
                    }
                    self.step = DraftStep::BluePick1;
                    self.cursor = self.first_unbanned_index();
                }
            }
            DraftStep::BluePick1 => {
                if self.cursor >= 3 || self.is_banned(ALL_HEROES[self.cursor]) {
                    self.cursor = self.first_unbanned_index();
                }
                if input.left {
                    for _ in 0..3 {
                        self.cursor = if self.cursor == 0 { 2 } else { self.cursor - 1 };
                        if !self.is_banned(ALL_HEROES[self.cursor]) {
                            break;
                        }
                    }
                }
                if input.right {
                    for _ in 0..3 {
                        self.cursor = (self.cursor + 1) % 3;
                        if !self.is_banned(ALL_HEROES[self.cursor]) {
                            break;
                        }
                    }
                }

                let mut confirmed = input.confirm;
                if let Some(hit) = hit_test_draft_cards(input.mouse_pos, sw, sh, false) {
                    if hit < 3 && !self.is_banned(ALL_HEROES[hit]) {
                        self.cursor = hit;
                        if input.mouse_clicked {
                            confirmed = true;
                        }
                    }
                }

                if confirmed && self.cursor < 3 && !self.is_banned(ALL_HEROES[self.cursor]) {
                    self.blue_picks[0] = Some(ALL_HEROES[self.cursor]);
                    self.step = DraftStep::RedPick1;
                    self.ai_timer = 0.45;
                }
            }
            DraftStep::RedPick1 => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    self.red_picks[0] = Some(self.pick_ai_hero(&self.red_picks, 1));
                    self.step = DraftStep::BluePick2;
                    self.ai_timer = 0.45;
                }
            }
            DraftStep::BluePick2 => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    self.blue_picks[1] = Some(self.pick_ai_hero(&self.blue_picks, 2));
                    self.step = DraftStep::RedPick2;
                    self.ai_timer = 0.45;
                }
            }
            DraftStep::RedPick2 => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    self.red_picks[1] = Some(self.pick_ai_hero(&self.red_picks, 3));
                    self.step = DraftStep::BluePick3;
                    self.ai_timer = 0.45;
                }
            }
            DraftStep::BluePick3 => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    self.blue_picks[2] = Some(self.pick_ai_hero(&self.blue_picks, 4));
                    self.step = DraftStep::RedPick3;
                    self.ai_timer = 0.45;
                }
            }
            DraftStep::RedPick3 => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    self.red_picks[2] = Some(self.pick_ai_hero(&self.red_picks, 5));
                    self.step = DraftStep::Done;
                    self.ai_timer = 1.15;
                }
            }
            DraftStep::Done => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 || input.confirm {
                    let blue = [
                        self.blue_picks[0].unwrap_or(HeroId::Pan),
                        self.blue_picks[1].unwrap_or(HeroId::Jing),
                        self.blue_picks[2].unwrap_or(HeroId::Cen),
                    ];
                    let red = [
                        self.red_picks[0].unwrap_or(HeroId::Pan),
                        self.red_picks[1].unwrap_or(HeroId::Jing),
                        self.red_picks[2].unwrap_or(HeroId::Cen),
                    ];
                    return DraftOutcome::StartMatch {
                        blue_team: blue,
                        red_team: red,
                    };
                }
            }
        }

        DraftOutcome::InProgress
    }

    pub fn draw(&self, d: &mut RaylibDrawHandle<'_>, sw: i32, sh: i32, time: f32) {
        let compact = sw < 680 || sh < 420;
        d.draw_rectangle(0, 0, sw, sh, Color::new(12, 18, 28, 224));

        // 1. Top Phase Header & Ban Slots
        let top_h = if compact { 36 } else { 56 };
        d.draw_rectangle(0, 0, sw, top_h, Color::new(16, 24, 38, 242));
        d.draw_line(0, top_h, sw, top_h, Color::new(82, 112, 146, 200));

        let (phase_txt, phase_col) = match self.step {
            DraftStep::BlueBan => ("PHASE 1: YOUR BAN  (CHOOSE HERO OR SKIP)", Color::new(255, 132, 108, 255)),
            DraftStep::RedBan => ("PHASE 1: RED TEAM BANNING...", Color::new(255, 108, 108, 255)),
            DraftStep::BluePick1 => ("PHASE 2: YOUR PICK  (CHOOSE YOUR HERO)", Color::GOLD),
            DraftStep::RedPick1 | DraftStep::RedPick2 | DraftStep::RedPick3 => ("PHASE 2: RED TEAM PICKING...", Color::new(255, 122, 122, 255)),
            DraftStep::BluePick2 | DraftStep::BluePick3 => ("PHASE 2: BLUE ALLY PICKING...", Color::new(98, 204, 255, 255)),
            DraftStep::Done => ("DRAFT COMPLETE! DEPLOYING TO BASE...", Color::new(92, 245, 168, 255)),
        };
        let pfs = if compact { 11 } else { 18 };
        let pw = d.measure_text(phase_txt, pfs);
        d.draw_text(phase_txt, (sw - pw) / 2, if compact { 4 } else { 8 }, pfs, phase_col);

        // Ban badges under header
        let bfs = if compact { 9 } else { 12 };
        let b_ban_str = format!(
            "BLUE BAN: {}",
            self.blue_ban.map(hero_ascii_tag).unwrap_or("NONE")
        );
        let r_ban_str = format!(
            "RED BAN: {}",
            self.red_ban.map(hero_ascii_tag).unwrap_or("NONE")
        );
        d.draw_text(&b_ban_str, 10, top_h - bfs - 4, bfs, Color::new(128, 206, 255, 225));
        let rbw = d.measure_text(&r_ban_str, bfs);
        d.draw_text(&r_ban_str, sw - rbw - 10, top_h - bfs - 4, bfs, Color::new(255, 138, 138, 225));

        // 2. Side Team Rosters (Blue Left, Red Right)
        let side_w = if compact { 82 } else { 156 };
        let slot_h = if compact { 46 } else { 96 };
        let slot_gap = if compact { 6 } else { 14 };
        let roster_y = top_h + if compact { 12 } else { 28 };

        let active_blue = match self.step {
            DraftStep::BluePick1 => Some(0),
            DraftStep::BluePick2 => Some(1),
            DraftStep::BluePick3 => Some(2),
            _ => None,
        };
        let active_red = match self.step {
            DraftStep::RedPick1 => Some(0),
            DraftStep::RedPick2 => Some(1),
            DraftStep::RedPick3 => Some(2),
            _ => None,
        };

        for i in 0..3 {
            let y = roster_y + i as i32 * (slot_h + slot_gap);
            let b_label = if i == 0 { "YOU (B1)" } else if i == 1 { "ALLY B2" } else { "ALLY B3" };
            draw_team_slot(
                d,
                6,
                y,
                side_w,
                slot_h,
                Team::Blue,
                b_label,
                self.blue_picks[i],
                active_blue == Some(i),
                compact,
                time,
            );
            let r_label = if i == 0 { "BOT R1" } else if i == 1 { "BOT R2" } else { "BOT R3" };
            draw_team_slot(
                d,
                sw - side_w - 6,
                y,
                side_w,
                slot_h,
                Team::Red,
                r_label,
                self.red_picks[i],
                active_red == Some(i),
                compact,
                time,
            );
        }

        // 3. Center Hero Selection Cards
        let (card_w, card_h, gap, start_x, card_y) = draft_card_layout(sw, sh);
        let interactive = matches!(self.step, DraftStep::BlueBan | DraftStep::BluePick1);

        for (idx, &hid) in ALL_HEROES.iter().enumerate() {
            let cx = start_x + idx as i32 * (card_w + gap);
            let banned = self.is_banned(hid);
            let focused = interactive && self.cursor == idx;
            let spec = hero_spec(hid);

            let bg = if banned {
                Color::new(36, 20, 24, 220)
            } else if focused {
                Color::new(30, 56, 86, 245)
            } else {
                Color::new(20, 30, 44, 232)
            };
            let border = if banned {
                Color::new(210, 66, 66, 220)
            } else if focused {
                if self.step == DraftStep::BlueBan {
                    Color::new(255, 118, 92, 255)
                } else {
                    Color::GOLD
                }
            } else {
                Color::new(78, 102, 128, 195)
            };

            d.draw_rectangle(cx, card_y, card_w, card_h, bg);
            d.draw_rectangle_lines(cx, card_y, card_w, card_h, border);
            if focused {
                d.draw_rectangle_lines(cx - 1, card_y - 1, card_w + 2, card_h + 2, border);
            }

            // 2.5D hero portrait inside card
            let port_x = cx as f32 + card_w as f32 * 0.5;
            let port_y = card_y as f32 + if compact { 36.0 } else { 64.0 };
            let (pcol, acol) = if banned {
                (Color::new(96, 96, 102, 255), Color::new(132, 132, 138, 255))
            } else {
                match hid {
                    HeroId::Pan => (Color::new(56, 212, 164, 255), Color::new(248, 214, 104, 255)),
                    HeroId::Jing => (Color::new(78, 178, 255, 255), Color::new(168, 242, 255, 255)),
                    HeroId::Cen => (Color::new(242, 136, 76, 255), Color::new(252, 222, 124, 255)),
                }
            };
            draw_hero_portrait(d, hid, port_x, port_y, pcol, acol, if compact { 0.72 } else { 1.15 }, time);

            // Hero name & role
            let (role, skills_txt) = match hid {
                HeroId::Pan => ("TANK", "Drum / Ward / Rush"),
                HeroId::Jing => ("ASSASSIN", "Slash / Mirror / Dash"),
                HeroId::Cen => ("MARKSMAN", "Volley / Trap / Snipe"),
            };
            let nfs = if compact { 12 } else { 18 };
            let rfs = if compact { 9 } else { 12 };
            let tag = hero_ascii_tag(hid);
            let tag_w = d.measure_text(tag, nfs);
            d.draw_text(
                tag,
                cx + (card_w - tag_w) / 2,
                card_y + if compact { 62 } else { 112 },
                nfs,
                if banned { Color::GRAY } else { Color::RAYWHITE },
            );

            let rw = d.measure_text(role, rfs);
            d.draw_text(
                role,
                cx + (card_w - rw) / 2,
                card_y + if compact { 77 } else { 134 },
                rfs,
                if banned { Color::DARKGRAY } else { Color::SKYBLUE },
            );

            let hp_s = format!("HP {}", spec.max_hp as i32);
            let hpw = d.measure_text(&hp_s, rfs);
            d.draw_text(
                &hp_s,
                cx + (card_w - hpw) / 2,
                card_y + if compact { 91 } else { 154 },
                rfs,
                if banned { Color::DARKGRAY } else { Color::new(112, 238, 168, 255) },
            );

            if !compact {
                let sw_txt = d.measure_text(skills_txt, 11);
                d.draw_text(
                    skills_txt,
                    cx + (card_w - sw_txt) / 2,
                    card_y + 178,
                    11,
                    Color::LIGHTGRAY,
                );
            }

            if banned {
                let ban_w = d.measure_text("BANNED", nfs);
                d.draw_rectangle(cx + 4, card_y + card_h / 2 - 12, card_w - 8, 24, Color::new(165, 28, 32, 230));
                d.draw_text("BANNED", cx + (card_w - ban_w) / 2, card_y + card_h / 2 - nfs / 2, nfs, Color::WHITE);
            }
        }

        // Skip Ban button during BlueBan
        if self.step == DraftStep::BlueBan {
            let (sx, sy, sw_b, sh_b) = skip_ban_rect(sw, sh);
            let focused = self.cursor == 3;
            d.draw_rectangle(
                sx,
                sy,
                sw_b,
                sh_b,
                if focused { Color::new(62, 74, 96, 240) } else { Color::new(24, 32, 46, 225) },
            );
            d.draw_rectangle_lines(
                sx,
                sy,
                sw_b,
                sh_b,
                if focused { Color::GOLD } else { Color::GRAY },
            );
            let sfs = if compact { 10 } else { 14 };
            let txt = "SKIP BAN";
            let tw = d.measure_text(txt, sfs);
            d.draw_text(
                txt,
                sx + (sw_b - tw) / 2,
                sy + (sh_b - sfs) / 2,
                sfs,
                if focused { Color::GOLD } else { Color::LIGHTGRAY },
            );
        }

        // Bottom controls bar
        let hint = match self.step {
            DraftStep::BlueBan => "LEFT/RIGHT: Hero  DOWN: Skip Ban  A/J/Enter: Confirm  Esc/B: Menu",
            DraftStep::BluePick1 => "LEFT/RIGHT: Choose Hero   A/J/Enter: Lock In   Esc/B: Menu",
            DraftStep::Done => "All 6 heroes will spawn at home base!  Press A/J to start now",
            _ => "Drafting teams...   Esc/B: Cancel to Main Menu",
        };
        let hfs = if compact { 9 } else { 13 };
        let hw = d.measure_text(hint, hfs);
        d.draw_text(hint, (sw - hw) / 2, sh - if compact { 16 } else { 24 }, hfs, Color::new(178, 198, 214, 220));
    }
}

fn draft_card_layout(sw: i32, sh: i32) -> (i32, i32, i32, i32, i32) {
    let compact = sw < 680 || sh < 420;
    let card_w = if compact { 92 } else { 166 };
    let card_h = if compact { 114 } else { 216 };
    let gap = if compact { 8 } else { 18 };
    let total_w = card_w * 3 + gap * 2;
    let start_x = (sw - total_w) / 2;
    let card_y = if compact { 58 } else { (sh - card_h) / 2 - 12 };
    (card_w, card_h, gap, start_x, card_y)
}

fn skip_ban_rect(sw: i32, sh: i32) -> (i32, i32, i32, i32) {
    let compact = sw < 680 || sh < 420;
    let (_, card_h, _, _, card_y) = draft_card_layout(sw, sh);
    let w = if compact { 108 } else { 156 };
    let h = if compact { 22 } else { 32 };
    ((sw - w) / 2, card_y + card_h + if compact { 10 } else { 18 }, w, h)
}

fn hit_test_draft_cards(mouse: Vector2, sw: i32, sh: i32, include_skip: bool) -> Option<usize> {
    let (card_w, card_h, gap, start_x, card_y) = draft_card_layout(sw, sh);
    for idx in 0..3 {
        let cx = start_x + idx as i32 * (card_w + gap);
        let r = Rectangle::new(cx as f32, card_y as f32, card_w as f32, card_h as f32);
        if r.check_collision_point_rec(mouse) {
            return Some(idx);
        }
    }
    if include_skip {
        let (sx, sy, sw_b, sh_b) = skip_ban_rect(sw, sh);
        let r = Rectangle::new(sx as f32, sy as f32, sw_b as f32, sh_b as f32);
        if r.check_collision_point_rec(mouse) {
            return Some(3);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn draw_team_slot(
    d: &mut RaylibDrawHandle<'_>,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    team: Team,
    label: &str,
    picked: Option<HeroId>,
    is_active: bool,
    compact: bool,
    time: f32,
) {
    let (base_col, accent_col) = match team {
        Team::Blue => (Color::new(22, 42, 68, 225), Color::new(82, 188, 255, 255)),
        Team::Red => (Color::new(64, 24, 30, 225), Color::new(255, 102, 102, 255)),
    };
    let border = if is_active {
        Color::GOLD
    } else if picked.is_some() {
        accent_col
    } else {
        Color::new(72, 86, 104, 180)
    };
    d.draw_rectangle(x, y, w, h, base_col);
    d.draw_rectangle_lines(x, y, w, h, border);
    if is_active {
        d.draw_rectangle(x, y, 4, h, Color::GOLD);
    }

    let lfs = if compact { 9 } else { 12 };
    d.draw_text(label, x + 6, y + 4, lfs, if is_active { Color::GOLD } else { accent_col });

    if let Some(hid) = picked {
        let nfs = if compact { 11 } else { 16 };
        d.draw_text(hero_ascii_tag(hid), x + 6, y + h - nfs - 5, nfs, Color::RAYWHITE);
        if !compact {
            let (pcol, acol) = match team {
                Team::Blue => (Color::new(58, 178, 252, 255), Color::new(248, 224, 114, 255)),
                Team::Red => (Color::new(236, 82, 84, 255), Color::new(255, 186, 134, 255)),
            };
            draw_hero_portrait(d, hid, (x + w - 34) as f32, (y + h / 2 + 4) as f32, pcol, acol, 0.72, time);
        }
    } else {
        let wait = if is_active { "PICKING..." } else { "---" };
        d.draw_text(wait, x + 6, y + h / 2, lfs, Color::GRAY);
    }
}
