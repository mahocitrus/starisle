use raylib::prelude::*;
use xianting_sim::hero::{hero_spec, HeroId};
use xianting_sim::map::Team;

use crate::i18n::{hero_full_name, hero_name, hero_role_and_skills, Lang, UiFont};
use crate::render_entities::draw_hero_portrait;

pub const ALL_HEROES: [HeroId; 10] = HeroId::ALL;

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
    ToggleLang,
}

pub struct MainMenuState {
    pub selected: usize, // 0 = Play 3v3 BP Draft, 1 = Quick Pick, 2 = Controls, 3 = Language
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
            self.selected = if self.selected == 0 { 3 } else { self.selected - 1 };
        }
        if input.down {
            self.selected = (self.selected + 1) % 4;
        }

        // Mouse hover & click hit-testing for the 4 menu buttons
        let compact = sw < 560 || sh < 360;
        let bw = if compact { 224 } else { 340 };
        let bh = if compact { 26 } else { 42 };
        let gap = if compact { 6 } else { 12 };
        let bx = (sw - bw) / 2;
        let start_y = if compact { sh / 2 - 22 } else { (sh / 2 - 58).max(152) };

        for i in 0..4 {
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
            2 => {
                self.show_help = true;
                MainMenuAction::None
            }
            _ => MainMenuAction::ToggleLang,
        }
    }

    pub fn draw(
        &self,
        d: &mut RaylibDrawHandle<'_>,
        font: &UiFont,
        lang: Lang,
        sw: i32,
        sh: i32,
        time: f32,
    ) {
        let compact = sw < 560 || sh < 360;

        // Atmospheric dark vignette over the live panning 2.5D arena
        d.draw_rectangle(0, 0, sw, sh, Color::new(10, 16, 26, 178));

        // Subtle ornate top & bottom accent bars
        d.draw_rectangle(0, 0, sw, 4, Color::new(236, 196, 92, 220));
        d.draw_rectangle(0, sh - 4, sw, 4, Color::new(72, 188, 245, 200));

        // Title emblem
        let title = match lang {
            Lang::Zh => "弦庭  XIANTING",
            Lang::En => "XIANTING",
        };
        let title_fs = if compact { 28 } else { 46 };
        let tw = font.measure_text(title, title_fs);
        let title_y = if compact { 18 } else { (sh / 2 - 196).max(34) };
        let glow_pulse = ((time * 2.4).sin() * 0.5 + 0.5) * 40.0;
        font.draw_text(title, (sw - tw) / 2 + 3, title_y + 3, title_fs, Color::new(8, 12, 18, 240));
        font.draw_text(
            title,
            (sw - tw) / 2,
            title_y,
            title_fs,
            Color::new(255, (215.0 + glow_pulse) as u8, 112, 255),
        );

        let sub = match lang {
            Lang::Zh => "3v3 双线竞技场  |  v0.24 双语版",
            Lang::En => "3v3 TWIN-LANE ARENA  |  v0.24",
        };
        let sub_fs = if compact { 13 } else { 18 };
        let sub_w = font.measure_text(sub, sub_fs);
        font.draw_text(
            sub,
            (sw - sub_w) / 2,
            title_y + title_fs + if compact { 3 } else { 8 },
            sub_fs,
            Color::new(172, 218, 242, 235),
        );

        // Menu buttons
        let labels = match lang {
            Lang::Zh => [
                "开始 3v3（BP 选人）",
                "快速选人（无禁用）",
                "操作与规则",
                "语言：中文  [切换 EN]",
            ],
            Lang::En => [
                "PLAY 3v3  (BP DRAFT)",
                "QUICK PICK  (NO BAN)",
                "CONTROLS & RULES",
                "LANGUAGE: EN  [切换 中文]",
            ],
        };
        let bw = if compact { 224 } else { 340 };
        let bh = if compact { 26 } else { 42 };
        let gap = if compact { 6 } else { 12 };
        let bx = (sw - bw) / 2;
        let start_y = if compact { sh / 2 - 22 } else { (sh / 2 - 58).max(152) };
        let btn_fs = if compact { 14 } else { 20 };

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
            let lw = font.measure_text(label, btn_fs);
            font.draw_text(
                label,
                bx + (bw - lw) / 2,
                by + (bh - btn_fs) / 2,
                btn_fs,
                if sel { Color::GOLD } else { Color::RAYWHITE },
            );
        }

        // Bottom controls hint
        let hint = match lang {
            Lang::Zh => "方向键/WS: 选择   A/J/Enter: 确认   T: 切换语言",
            Lang::En => "D-Pad / W,S: Select   A / J / Enter: Confirm   T: Language",
        };
        let hfs = if compact { 12 } else { 15 };
        let hw = font.measure_text(hint, hfs);
        font.draw_text(hint, (sw - hw) / 2, sh - if compact { 18 } else { 28 }, hfs, Color::new(178, 196, 212, 220));

        // Help / Rules modal
        if self.show_help {
            let mw = if compact { (sw - 24).min(440) } else { (sw - 32).min(588) };
            let mh = if compact { 200 } else { 304 };
            let mx = (sw - mw) / 2;
            let my = (sh - mh) / 2;
            d.draw_rectangle(mx, my, mw, mh, Color::new(12, 18, 28, 248));
            d.draw_rectangle_lines(mx, my, mw, mh, Color::GOLD);

            let tfs = if compact { 15 } else { 22 };
            let lfs = if compact { 12 } else { 16 };
            let step = if compact { 19 } else { 30 };
            let header = match lang {
                Lang::Zh => "弦庭 · 操作与核心规则",
                Lang::En => "HOW TO PLAY XIANTING",
            };
            font.draw_text(header, mx + 16, my + 12, tfs, Color::GOLD);
            let lines = match lang {
                Lang::Zh => [
                    "移动：左摇杆 / 方向键 / WASD",
                    "普攻：A 或 J（长按可预览四色射程圈）",
                    "技能：X/K（1技能）、Y/L（2技能）、B/I（3技能）",
                    "实时升级：长按技能键 + 左右选分支（全程不暂停）",
                    "无商店无金币：最大生命值决定自动锁敌优先级",
                    "中央首领 5:00 与 10:00 刷新（击杀全队 +1 技能点）",
                    "摧毁敌方两座门塔即可解锁水晶核，先破核者胜",
                ],
                Lang::En => [
                    "Move: Left Stick / D-Pad / WASD",
                    "Attack: A or J  (Hold to preview all 4 ranges)",
                    "Skills: X/K (S1), Y/L (S2), B/I (S3)",
                    "Upgrade Live: Hold S1/S2/S3 + Left/Right (No Pause!)",
                    "No Shop/Gold: Max HP sets auto-target priority",
                    "Boss spawns at 5:00 & 10:00 (+1 SP to whole team)",
                    "Destroy both enemy Gate Towers to unlock their Core",
                ],
            };
            for (idx, line) in lines.iter().enumerate() {
                font.draw_text(line, mx + 16, my + if compact { 36 } else { 50 } + idx as i32 * step, lfs, Color::RAYWHITE);
            }
            let close_txt = match lang {
                Lang::Zh => "按 A / J / Enter / Esc 或点击关闭",
                Lang::En => "Press A / J / Enter / Esc to Close",
            };
            let cw = font.measure_text(close_txt, lfs);
            font.draw_text(close_txt, mx + (mw - cw) / 2, my + mh - if compact { 20 } else { 28 }, lfs, Color::SKYBLUE);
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
                    self.cursor = if self.cursor == 0 { 9 } else if self.cursor == 10 { 5 } else { self.cursor - 1 };
                }
                if input.right {
                    self.cursor = if self.cursor >= 9 { 0 } else { self.cursor + 1 };
                }
                if input.down {
                    self.cursor = if self.cursor < 5 { self.cursor + 5 } else { 10 };
                }
                if input.up {
                    self.cursor = if self.cursor == 10 { 7 } else if self.cursor >= 5 { self.cursor - 5 } else { self.cursor };
                }

                let mut confirmed = input.confirm;
                if let Some(hit) = hit_test_draft_cards(input.mouse_pos, sw, sh, true) {
                    self.cursor = hit;
                    if input.mouse_clicked {
                        confirmed = true;
                    }
                }

                if confirmed {
                    if self.cursor < 10 {
                        self.blue_ban = Some(ALL_HEROES[self.cursor]);
                    } else {
                        self.blue_ban = None;
                    }
                    self.step = DraftStep::RedBan;
                    self.ai_timer = 0.55;
                }
            }
            DraftStep::RedBan => {
                self.ai_timer -= dt;
                if self.ai_timer <= 0.0 {
                    let mut idx = (self.seed as usize) % ALL_HEROES.len();
                    if self.blue_ban == Some(ALL_HEROES[idx]) {
                        idx = (idx + 1) % ALL_HEROES.len();
                    }
                    self.red_ban = Some(ALL_HEROES[idx]);
                    self.step = DraftStep::BluePick1;
                    self.cursor = self.first_unbanned_index();
                }
            }
            DraftStep::BluePick1 => {
                if self.cursor >= 10 || self.is_banned(ALL_HEROES[self.cursor]) {
                    self.cursor = self.first_unbanned_index();
                }
                if input.left {
                    for _ in 0..10 {
                        self.cursor = if self.cursor == 0 { 9 } else { self.cursor - 1 };
                        if !self.is_banned(ALL_HEROES[self.cursor]) { break; }
                    }
                }
                if input.right {
                    for _ in 0..10 {
                        self.cursor = (self.cursor + 1) % 10;
                        if !self.is_banned(ALL_HEROES[self.cursor]) { break; }
                    }
                }
                if input.up || input.down {
                    let next = (self.cursor + 5) % 10;
                    if !self.is_banned(ALL_HEROES[next]) {
                        self.cursor = next;
                    }
                }

                let mut confirmed = input.confirm;
                if let Some(hit) = hit_test_draft_cards(input.mouse_pos, sw, sh, false) {
                    if hit < 10 && !self.is_banned(ALL_HEROES[hit]) {
                        self.cursor = hit;
                        if input.mouse_clicked {
                            confirmed = true;
                        }
                    }
                }

                if confirmed && self.cursor < 10 && !self.is_banned(ALL_HEROES[self.cursor]) {
                    self.blue_picks[0] = Some(ALL_HEROES[self.cursor]);
                    self.step = DraftStep::RedPick1;
                    self.ai_timer = 0.35;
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

    pub fn draw(
        &self,
        d: &mut RaylibDrawHandle<'_>,
        font: &UiFont,
        lang: Lang,
        sw: i32,
        sh: i32,
        time: f32,
    ) {
        let compact = sw < 560 || sh < 360;
        let handheld = !compact && (sw < 900 || sh < 600);
        d.draw_rectangle(0, 0, sw, sh, Color::new(12, 18, 28, 224));

        // 1. Top Phase Header & Ban Slots
        let top_h = if compact { 38 } else { 56 };
        d.draw_rectangle(0, 0, sw, top_h, Color::new(16, 24, 38, 242));
        d.draw_line(0, top_h, sw, top_h, Color::new(82, 112, 146, 200));

        let (phase_txt, phase_col) = match (self.step, lang) {
            (DraftStep::BlueBan, Lang::Zh) => ("阶段一：我方禁用（选择英雄或跳过）", Color::new(255, 132, 108, 255)),
            (DraftStep::BlueBan, Lang::En) => ("PHASE 1: YOUR BAN  (CHOOSE HERO OR SKIP)", Color::new(255, 132, 108, 255)),
            (DraftStep::RedBan, Lang::Zh) => ("阶段一：红方禁用中...", Color::new(255, 108, 108, 255)),
            (DraftStep::RedBan, Lang::En) => ("PHASE 1: RED TEAM BANNING...", Color::new(255, 108, 108, 255)),
            (DraftStep::BluePick1, Lang::Zh) => ("阶段二：我方选人（选择你的英雄）", Color::GOLD),
            (DraftStep::BluePick1, Lang::En) => ("PHASE 2: YOUR PICK  (CHOOSE YOUR HERO)", Color::GOLD),
            (DraftStep::RedPick1 | DraftStep::RedPick2 | DraftStep::RedPick3, Lang::Zh) => ("阶段二：红方选人中...", Color::new(255, 122, 122, 255)),
            (DraftStep::RedPick1 | DraftStep::RedPick2 | DraftStep::RedPick3, Lang::En) => ("PHASE 2: RED TEAM PICKING...", Color::new(255, 122, 122, 255)),
            (DraftStep::BluePick2 | DraftStep::BluePick3, Lang::Zh) => ("阶段二：蓝方队友选人中...", Color::new(98, 204, 255, 255)),
            (DraftStep::BluePick2 | DraftStep::BluePick3, Lang::En) => ("PHASE 2: BLUE ALLY PICKING...", Color::new(98, 204, 255, 255)),
            (DraftStep::Done, Lang::Zh) => ("阵容锁定！全员准备从家出发...", Color::new(92, 245, 168, 255)),
            (DraftStep::Done, Lang::En) => ("DRAFT COMPLETE! DEPLOYING TO BASE...", Color::new(92, 245, 168, 255)),
        };
        let pfs = if compact { 13 } else { 19 };
        let pw = font.measure_text(phase_txt, pfs);
        font.draw_text(phase_txt, (sw - pw) / 2, if compact { 4 } else { 8 }, pfs, phase_col);

        // Ban badges under header
        let bfs = if compact { 11 } else { 14 };
        let none_lbl = match lang {
            Lang::Zh => "无",
            Lang::En => "NONE",
        };
        let b_ban_str = match lang {
            Lang::Zh => format!("蓝方禁用：{}", self.blue_ban.map(|h| hero_name(h, lang)).unwrap_or(none_lbl)),
            Lang::En => format!("BLUE BAN: {}", self.blue_ban.map(|h| hero_name(h, lang)).unwrap_or(none_lbl)),
        };
        let r_ban_str = match lang {
            Lang::Zh => format!("红方禁用：{}", self.red_ban.map(|h| hero_name(h, lang)).unwrap_or(none_lbl)),
            Lang::En => format!("RED BAN: {}", self.red_ban.map(|h| hero_name(h, lang)).unwrap_or(none_lbl)),
        };
        font.draw_text(&b_ban_str, 10, top_h - bfs - 4, bfs, Color::new(128, 206, 255, 225));
        let rbw = font.measure_text(&r_ban_str, bfs);
        font.draw_text(&r_ban_str, sw - rbw - 10, top_h - bfs - 4, bfs, Color::new(255, 138, 138, 225));

        // 2. Side Team Rosters (Blue Left, Red Right)
        let side_w = if compact { 82 } else if handheld { 104 } else { 156 };
        let slot_h = if compact { 46 } else if handheld { 74 } else { 96 };
        let slot_gap = if compact { 6 } else if handheld { 10 } else { 14 };
        let roster_y = top_h + if compact { 10 } else if handheld { 14 } else { 28 };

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
            let b_label = match (i, lang) {
                (0, Lang::Zh) => "你 (蓝1)",
                (1, Lang::Zh) => "队友 蓝2",
                (_, Lang::Zh) => "队友 蓝3",
                (0, Lang::En) => "YOU (B1)",
                (1, Lang::En) => "ALLY B2",
                (_, Lang::En) => "ALLY B3",
            };
            draw_team_slot(
                d,
                font,
                lang,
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
            let r_label = match (i, lang) {
                (0, Lang::Zh) => "电脑 红1",
                (1, Lang::Zh) => "电脑 红2",
                (_, Lang::Zh) => "电脑 红3",
                (0, Lang::En) => "BOT R1",
                (1, Lang::En) => "BOT R2",
                (_, Lang::En) => "BOT R3",
            };
            draw_team_slot(
                d,
                font,
                lang,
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

        // 3. Center 2x5 Hero Selection Grid (10 Heroes)
        let (card_w, card_h, gap, start_x, start_y) = draft_card_layout(sw, sh);
        let interactive = matches!(self.step, DraftStep::BlueBan | DraftStep::BluePick1);

        for (idx, &hid) in ALL_HEROES.iter().enumerate() {
            let col_i = (idx % 5) as i32;
            let row_i = (idx / 5) as i32;
            let cx = start_x + col_i * (card_w + gap);
            let cy = start_y + row_i * (card_h + gap);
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

            d.draw_rectangle(cx, cy, card_w, card_h, bg);
            d.draw_rectangle_lines(cx, cy, card_w, card_h, border);
            if focused {
                d.draw_rectangle_lines(cx - 1, cy - 1, card_w + 2, card_h + 2, border);
            }

            let port_x = cx as f32 + card_w as f32 * 0.5;
            let port_y = cy as f32 + if compact { 24.0 } else if handheld { 32.0 } else { 40.0 };
            let (pcol, acol) = if banned {
                (Color::new(96, 96, 102, 255), Color::new(132, 132, 138, 255))
            } else {
                match hid {
                    HeroId::Pan => (Color::new(56, 212, 164, 255), Color::new(248, 214, 104, 255)),
                    HeroId::Jing => (Color::new(78, 178, 255, 255), Color::new(168, 242, 255, 255)),
                    HeroId::Cen => (Color::new(242, 136, 76, 255), Color::new(252, 222, 124, 255)),
                    HeroId::Jin => (Color::new(232, 92, 54, 255), Color::new(255, 198, 86, 255)),
                    HeroId::Lan => (Color::new(76, 226, 186, 255), Color::new(178, 255, 232, 255)),
                    HeroId::Mo => (Color::new(112, 128, 172, 255), Color::new(236, 232, 218, 255)),
                    HeroId::Xiao => (Color::new(166, 86, 226, 255), Color::new(232, 168, 255, 255)),
                    HeroId::Li => (Color::new(98, 196, 255, 255), Color::new(212, 246, 255, 255)),
                    HeroId::Shuo => (Color::new(226, 164, 62, 255), Color::new(255, 232, 142, 255)),
                    HeroId::Kui => (Color::new(186, 148, 88, 255), Color::new(255, 212, 96, 255)),
                }
            };
            draw_hero_portrait(d, hid, port_x, port_y, pcol, acol, if compact { 0.52 } else if handheld { 0.66 } else { 0.78 }, time);

            let nfs = if compact { 12 } else { 16 };
            let rfs = if compact { 10 } else { 13 };
            let tag = hero_name(hid, lang);
            let tag_w = font.measure_text(tag, nfs);
            font.draw_text(
                tag,
                cx + (card_w - tag_w) / 2,
                cy + if compact { 43 } else if handheld { 58 } else { 70 },
                nfs,
                if banned { Color::GRAY } else { Color::RAYWHITE },
            );

            let hp_s = format!("HP {}", spec.base_max_hp as i32);
            let hpw = font.measure_text(&hp_s, rfs);
            font.draw_text(
                &hp_s,
                cx + (card_w - hpw) / 2,
                cy + if compact { 58 } else if handheld { 77 } else { 90 },
                rfs,
                if banned { Color::DARKGRAY } else { Color::new(112, 238, 168, 255) },
            );

            if banned {
                let ban_lbl = match lang {
                    Lang::Zh => "禁用",
                    Lang::En => "BAN",
                };
                let ban_w = font.measure_text(ban_lbl, nfs);
                d.draw_rectangle(cx + 4, cy + card_h / 2 - 10, card_w - 8, 20, Color::new(165, 28, 32, 230));
                font.draw_text(ban_lbl, cx + (card_w - ban_w) / 2, cy + card_h / 2 - nfs / 2, nfs, Color::WHITE);
            }
        }

        // Focused Hero Detail Bar below 2x5 grid
        if self.cursor < 10 {
            let hid = ALL_HEROES[self.cursor];
            let spec = hero_spec(hid);
            let (role, skills_txt) = hero_role_and_skills(hid, lang);
            let info_y = start_y + card_h * 2 + gap + if compact { 6 } else { 12 };
            let detail = match lang {
                Lang::Zh => format!(
                    "{}  |  {}  |  每级 +{}HP +{}攻  |  {}",
                    hero_full_name(hid, lang), role, spec.hp_per_lvl as i32, spec.dmg_per_lvl as i32, skills_txt
                ),
                Lang::En => format!(
                    "{}  |  {}  |  +{}HP +{}ATK/Lv  |  {}",
                    hero_full_name(hid, lang), role, spec.hp_per_lvl as i32, spec.dmg_per_lvl as i32, skills_txt
                ),
            };
            let mut dfs = if compact { 11 } else { 15 };
            let mut dw = font.measure_text(&detail, dfs);
            if dw > sw - 16 && dfs > 12 {
                dfs = 13;
                dw = font.measure_text(&detail, dfs);
            }
            font.draw_text(&detail, (sw - dw) / 2, info_y, dfs, Color::new(220, 236, 250, 245));
        }

        // Skip Ban button during BlueBan
        if self.step == DraftStep::BlueBan {
            let (sx, sy, sw_b, sh_b) = skip_ban_rect(sw, sh);
            let focused = self.cursor == 10;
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
            let sfs = if compact { 12 } else { 16 };
            let txt = match lang {
                Lang::Zh => "跳过禁用",
                Lang::En => "SKIP BAN",
            };
            let tw = font.measure_text(txt, sfs);
            font.draw_text(
                txt,
                sx + (sw_b - tw) / 2,
                sy + (sh_b - sfs) / 2,
                sfs,
                if focused { Color::GOLD } else { Color::LIGHTGRAY },
            );
        }

        // Bottom controls bar
        let hint = match (self.step, lang) {
            (DraftStep::BlueBan, Lang::Zh) => "左右: 选英雄   下: 跳过禁用   A/J/Enter: 确认   Esc/B: 返回",
            (DraftStep::BlueBan, Lang::En) => "LEFT/RIGHT: Hero  DOWN: Skip Ban  A/J/Enter: Confirm  Esc/B: Menu",
            (DraftStep::BluePick1, Lang::Zh) => "左右: 选择英雄   A/J/Enter: 锁定   Esc/B: 返回主菜单",
            (DraftStep::BluePick1, Lang::En) => "LEFT/RIGHT: Choose Hero   A/J/Enter: Lock In   Esc/B: Menu",
            (DraftStep::Done, Lang::Zh) => "双方 6 名英雄将从各自基地出发！按 A/J 立即进入",
            (DraftStep::Done, Lang::En) => "All 6 heroes will spawn at home base!  Press A/J to start now",
            (_, Lang::Zh) => "正在完成 BP 选人...   Esc/B: 返回主菜单",
            (_, Lang::En) => "Drafting teams...   Esc/B: Cancel to Main Menu",
        };
        let hfs = if compact { 11 } else { 14 };
        let hw = font.measure_text(hint, hfs);
        font.draw_text(hint, (sw - hw) / 2, sh - if compact { 16 } else { 24 }, hfs, Color::new(178, 198, 214, 220));
    }
}

fn draft_card_layout(sw: i32, sh: i32) -> (i32, i32, i32, i32, i32) {
    let compact = sw < 560 || sh < 360;
    let handheld = !compact && (sw < 900 || sh < 600);
    let card_w = if compact { 58 } else if handheld { 76 } else { 104 };
    let card_h = if compact { 74 } else if handheld { 98 } else { 112 };
    let gap = if compact { 5 } else if handheld { 6 } else { 10 };
    let total_w = card_w * 5 + gap * 4;
    let start_x = (sw - total_w) / 2;
    let start_y = if compact { 44 } else if handheld { 70 } else { (sh - (card_h * 2 + gap)) / 2 - 22 };
    (card_w, card_h, gap, start_x, start_y)
}

fn skip_ban_rect(sw: i32, sh: i32) -> (i32, i32, i32, i32) {
    let compact = sw < 560 || sh < 360;
    let (_, card_h, gap, _, start_y) = draft_card_layout(sw, sh);
    let w = if compact { 110 } else { 168 };
    let h = if compact { 22 } else { 32 };
    ((sw - w) / 2, start_y + card_h * 2 + gap + if compact { 24 } else { 36 }, w, h)
}

fn hit_test_draft_cards(mouse: Vector2, sw: i32, sh: i32, include_skip: bool) -> Option<usize> {
    let (card_w, card_h, gap, start_x, start_y) = draft_card_layout(sw, sh);
    for idx in 0..10 {
        let col_i = (idx % 5) as i32;
        let row_i = (idx / 5) as i32;
        let cx = start_x + col_i * (card_w + gap);
        let cy = start_y + row_i * (card_h + gap);
        let r = Rectangle::new(cx as f32, cy as f32, card_w as f32, card_h as f32);
        if r.check_collision_point_rec(mouse) {
            return Some(idx);
        }
    }
    if include_skip {
        let (sx, sy, sw_b, sh_b) = skip_ban_rect(sw, sh);
        let r = Rectangle::new(sx as f32, sy as f32, sw_b as f32, sh_b as f32);
        if r.check_collision_point_rec(mouse) {
            return Some(10);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn draw_team_slot(
    d: &mut RaylibDrawHandle<'_>,
    font: &UiFont,
    lang: Lang,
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

    let lfs = if compact { 10 } else { 14 };
    font.draw_text(label, x + 6, y + 4, lfs, if is_active { Color::GOLD } else { accent_col });

    if let Some(hid) = picked {
        let nfs = if compact { 12 } else { 17 };
        font.draw_text(hero_name(hid, lang), x + 6, y + h - nfs - 5, nfs, Color::RAYWHITE);
        if !compact {
            let (pcol, acol) = match team {
                Team::Blue => (Color::new(58, 178, 252, 255), Color::new(248, 224, 114, 255)),
                Team::Red => (Color::new(236, 82, 84, 255), Color::new(255, 186, 134, 255)),
            };
            let pscale = if w < 120 { 0.56 } else { 0.72 };
            let px_off = if w < 120 { 24 } else { 34 };
            draw_hero_portrait(d, hid, (x + w - px_off) as f32, (y + h / 2 + 4) as f32, pcol, acol, pscale, time);
        }
    } else {
        let wait = if is_active {
            match lang {
                Lang::Zh => "选人中...",
                Lang::En => "PICKING...",
            }
        } else {
            "---"
        };
        font.draw_text(wait, x + 6, y + h / 2, lfs, Color::GRAY);
    }
}
