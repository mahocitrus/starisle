"""Pygame UI for the Xianting bot-match prototype."""

from __future__ import annotations

import math
import os
import random
import sys
from dataclasses import dataclass
from pathlib import Path

os.environ.setdefault("PYGAME_HIDE_SUPPORT_PROMPT", "1")

import pygame

from .audio import AudioManager
from .draft import DRAFT_ORDER, Draft
from .game import (
    BOSS_DAMAGE,
    BOSS_HP,
    CORE_POSITIONS,
    DIFFICULTY_LABELS,
    GEAR,
    GEAR_BY_ID,
    GEAR_UPGRADES,
    MAX_LEVEL,
    RUNE_RADIUS,
    TOWER_POSITIONS,
    Game,
    assign_roles,
)
from .geometry import (
    BASE_CENTERS,
    BASE_RX,
    BASE_RY,
    BOSS_POSITION,
    BOT_LANE,
    CAMP_POSITIONS,
    CENTER,
    GATE_HALF_WIDTH,
    GATE_SEGMENTS,
    JUNGLE_RX,
    JUNGLE_RY,
    LANE_HALF_WIDTH,
    MAP_SCALE,
    TOP_LANE,
    WORLD_H,
    WORLD_W,
    lane_path,
    path_length,
    quantize8,
)
from .heroes import HEROES, HERO_ORDER, PASSIVES, ROLE_LABEL, upgrade_options

CANVAS_W, CANVAS_H = 960, 720
WORLD_SCALE = 1.0
DIFFICULTY_ORDER = ("novice", "standard", "veteran")
# The arena is 1920 x 1440 design units (the blueprint enlarged 3x).  The
# camera shows about 441 x 331 design units: 23% of the map width, close to
# Honor of Kings' roughly 24% vision-diameter-to-map-width proportion.
WORLD_PX_W = int(round(WORLD_W * WORLD_SCALE))
WORLD_PX_H = int(round(WORLD_H * WORLD_SCALE))
CAMERA_ZOOM = 2.175
MINIMAP_RECT = pygame.Rect(776, 510, 170, 128)

ROOT = Path(__file__).resolve().parents[1]
FONT_PATH = ROOT / "assets" / "fonts" / "NotoSansSC-Variable.ttf"

# Palette echoes the map blueprint.
BG = "#09121A"
PANEL = "#0E1B25"
PANEL_LIGHT = "#122633"
LINE = "#294657"
LINE_BRIGHT = "#3B657A"
TEXT = "#EAF4FA"
MUTED = "#9FB7C7"
GOLD = "#F2C15A"
GOLD_LIGHT = "#FFE8A6"
BLUE = "#64B8FF"
RED = "#FF8278"
BLUE_DARK = "#254D70"
RED_DARK = "#5B3744"
GREEN = "#8FD59A"
FLOOR = "#30556A"
JUNGLE = "#2D4B46"
WALL = "#13232E"

KEY_HINT = {
    0: "A",
    1: "B",
    2: "X",
    3: "Y",
}


def rgb(value):
    if isinstance(value, str):
        return pygame.Color(value)
    return pygame.Color(*value)


@dataclass
class InputFrame:
    move: tuple[float, float]
    held: set[str]
    pressed: set[str]
    dirs: list[str]
    click: tuple[float, float] | None
    raw_move: tuple[float, float]


def _clip_text(text: str, font: pygame.font.Font, max_width: int) -> str:
    if font.size(text)[0] <= max_width:
        return text
    suffix = "…"
    while text and font.size(text + suffix)[0] > max_width:
        text = text[:-1]
    return text + suffix


def _wrap_text(text: str, font: pygame.font.Font, max_width: int, max_lines: int = 2) -> list[str]:
    """Greedy character wrap (CJK text has no spaces to split on)."""
    lines: list[str] = []
    line = ""
    for ch in text:
        if font.size(line + ch)[0] <= max_width or not line:
            line += ch
        else:
            lines.append(line)
            line = ch
            if len(lines) >= max_lines:
                break
    if len(lines) < max_lines and line:
        lines.append(line)
    if len(lines) == max_lines:
        joined = "".join(lines)
        if len(joined) < len(text):
            last = lines[-1]
            while last and font.size(last + "…")[0] > max_width:
                last = last[:-1]
            lines[-1] = last + "…"
    return lines


class App:
    def __init__(self, web: bool = False, web_size: tuple[int, int] | None = None) -> None:
        self.web = bool(web)
        self.fullscreen = (not self.web) and bool(os.environ.get("GIZLET_APP_DIR"))
        self.swap_ab = os.environ.get("GIZLET_SWAP_AB", "0") == "1"
        pygame.display.init()
        pygame.font.init()
        if not self.web:
            pygame.joystick.init()
        pygame.display.set_caption("弦庭")
        if self.web:
            self.window = pygame.display.set_mode(web_size or (1024, 576))
        elif self.fullscreen:
            self.window = pygame.display.set_mode((0, 0), pygame.FULLSCREEN)
        else:
            self.window = pygame.display.set_mode((CANVAS_W, CANVAS_H), pygame.RESIZABLE)
        self.canvas = pygame.Surface((CANVAS_W, CANVAS_H)).convert()
        self._world_layer = pygame.Surface((WORLD_PX_W, WORLD_PX_H)).convert()
        self.audio = AudioManager()
        self.clock = pygame.time.Clock()
        self.running = True
        self._fonts: dict[tuple[int, bool], pygame.font.Font] = {}
        self.view_rect = pygame.Rect(0, 0, CANVAS_W, CANVAS_H)
        self.pending_click: tuple[float, float] | None = None

        self.scene = "title"
        self.difficulty = "standard"
        self.practice_mode = False
        self.blitz_mode = False
        self.tutorial_open = False
        self.tutorial_page = 0
        self.tutorial_seen = False
        self.kit_open = False
        self.draft: Draft | None = None
        self.draft_selected = 0
        self.bot_timer = 0.0
        self.choose_selected = 0
        self.game: Game | None = None
        self.upgrade_options: list[dict] | None = None
        self.upgrade_selected = 0
        self.result_timer = 0.0
        self.result_page = 0
        self.training_tasks: dict[str, bool] = {}
        self.training_anchor: tuple[float, float] | None = None
        self.training_prev_attack_cd = 0.0
        self.training_prev_skill_cd = [0.0, 0.0, 0.0]
        self.pause_open = False
        self.pause_selected = 0
        self.shop_open = False
        self.shop_selected = 0
        self.shop_upgrade_base: str | None = None
        self.shop_upgrade_choice = 0

        self._prev_buttons: set[str] = set()
        self._prev_dir_code: str | None = None
        self._dir_hold_time = 0.0
        self._dir_next_repeat = 0.38

        self.joystick: pygame.joystick.Joystick | None = None
        if not self.web and pygame.joystick.get_count() > 0:
            try:
                self.joystick = pygame.joystick.Joystick(0)
                self.joystick.init()
            except pygame.error:
                self.joystick = None

        self.world_bg = self._build_map_background()
        self.map_bg = pygame.transform.smoothscale(self.world_bg, (CANVAS_W, CANVAS_H))
        self._bg_dots = self._build_dots()
        self._minimap_bg = self._build_minimap_bg()

    # ------------------------------------------------------------------ fonts
    def F(self, size: int, bold: bool = False) -> pygame.font.Font:
        key = (int(size), bool(bold))
        if key not in self._fonts:
            try:
                f = pygame.font.Font(str(FONT_PATH), int(size))
            except Exception:
                f = pygame.font.SysFont("microsoftyahei", int(size))
            if bold:
                f.set_bold(True)
            self._fonts[key] = f
        return self._fonts[key]

    # ------------------------------------------------------------- map drawing
    def _P(self, x: float, y: float) -> tuple[int, int]:
        return int(round(x * WORLD_SCALE)), int(round(y * WORLD_SCALE))

    def _build_dots(self, size: tuple[int, int] = (CANVAS_W, CANVAS_H)) -> pygame.Surface:
        s = pygame.Surface(size, pygame.SRCALPHA)
        for y in range(22, size[1], 39):
            for x in range(18, size[0], 39):
                pygame.draw.circle(s, (24, 44, 56, 160), (x, y), 2)
        return s

    def _build_minimap_bg(self) -> pygame.Surface:
        mini = pygame.transform.smoothscale(self.map_bg, MINIMAP_RECT.size)
        dim = pygame.Surface(MINIMAP_RECT.size, pygame.SRCALPHA)
        dim.fill((5, 15, 22, 82))
        mini.blit(dim, (0, 0))
        return mini

    def _lane_canvas_points(self, lane: str) -> list[tuple[int, int]]:
        return [self._P(x, y) for x, y in (TOP_LANE if lane == "top" else BOT_LANE)]

    def _build_map_background(self) -> pygame.Surface:
        s = pygame.Surface((WORLD_PX_W, WORLD_PX_H)).convert()
        s.fill(rgb(WALL))
        s.blit(self._build_dots((WORLD_PX_W, WORLD_PX_H)), (0, 0))
        outline = rgb("#6E9EB5")
        floor = rgb(FLOOR)
        jungle_col = rgb(JUNGLE)
        half = int(LANE_HALF_WIDTH * WORLD_SCALE)
        border = 5

        def lane_shape(color, extra: int) -> None:
            for lane in ("top", "bottom"):
                pts = self._lane_canvas_points(lane)
                width = half * 2 + extra * 2
                for a, b in zip(pts, pts[1:]):
                    pygame.draw.line(s, color, a, b, width)
                for p in pts:
                    pygame.draw.circle(s, color, p, half + extra)

        def base_shape(color, extra: int) -> None:
            for center in BASE_CENTERS.values():
                cx, cy = self._P(*center)
                rect = pygame.Rect(0, 0, int(BASE_RX * WORLD_SCALE) * 2 + extra * 2, int(BASE_RY * WORLD_SCALE) * 2 + extra * 2)
                rect.center = (cx, cy)
                pygame.draw.ellipse(s, color, rect)
            if extra:
                pass

        def gate_shape(color, extra: int) -> None:
            for x0, y0, x1, y1 in GATE_SEGMENTS:
                a, b = self._P(x0, y0), self._P(x1, y1)
                pygame.draw.line(s, color, a, b, int(2 * GATE_HALF_WIDTH * WORLD_SCALE) + extra * 2)
                pygame.draw.circle(s, color, a, int(GATE_HALF_WIDTH * WORLD_SCALE) + extra)
                pygame.draw.circle(s, color, b, int(GATE_HALF_WIDTH * WORLD_SCALE) + extra)

        def jungle_shape(color, extra: int) -> None:
            cx, cy = self._P(*CENTER)
            rect = pygame.Rect(0, 0, int(2 * JUNGLE_RX * WORLD_SCALE) + extra * 2, int(2 * JUNGLE_RY * WORLD_SCALE) + extra * 2)
            rect.center = (cx, cy)
            pygame.draw.ellipse(s, color, rect)

        # Shoreline: expanded silhouettes under all floor fills.
        lane_shape(outline, border)
        base_shape(outline, border)
        gate_shape(outline, border)
        jungle_shape(outline, border)
        # Walkable floor.
        lane_shape(floor, 0)
        gate_shape(floor, 0)
        base_shape(floor, 0)
        # Jungle floor and gate mouths.
        jungle_shape(jungle_col, 0)
        gate_shape(jungle_col, 0)
        # Team bases.
        for team, center in BASE_CENTERS.items():
            cx, cy = self._P(*center)
            rect = pygame.Rect(0, 0, int(2 * BASE_RX * WORLD_SCALE), int(2 * BASE_RY * WORLD_SCALE))
            rect.center = (cx, cy)
            pygame.draw.ellipse(s, rgb(BLUE_DARK if team == 0 else RED_DARK), rect)
        # Boss arena and the two camps.
        bx, by = self._P(*BOSS_POSITION)
        pygame.draw.circle(s, rgb("#514535"), (bx, by), int(48 * MAP_SCALE * WORLD_SCALE))
        pygame.draw.circle(s, rgb("#8D7953"), (bx, by), int(48 * MAP_SCALE * WORLD_SCALE), 2)
        for i, (cx, cy) in enumerate(CAMP_POSITIONS):
            px, py = self._P(cx, cy)
            pygame.draw.circle(s, rgb("#3A604A"), (px, py), int(29 * MAP_SCALE * WORLD_SCALE))
            pygame.draw.circle(s, rgb("#5D8A67"), (px, py), int(29 * MAP_SCALE * WORLD_SCALE), 2)
        # Subtle lane centre hints.
        for lane in ("top", "bottom"):
            pts = self._lane_canvas_points(lane)
            for a, b in zip(pts, pts[1:]):
                for t in (0.25, 0.72):
                    mx, my = int(a[0] + (b[0] - a[0]) * t), int(a[1] + (b[1] - a[1]) * t)
                    pygame.draw.circle(s, (100, 144, 165), (mx, my), 2)
        # Lane names are not baked onto the map: the match camera zooms in, and
        # the minimap plus the fixed HUD carry the overview now.
        return s

    def _map_badge(self, surf: pygame.Surface, text: str, center: tuple[int, int], size: int, color) -> None:
        font = self.F(size, True)
        img = font.render(text, True, color)
        rect = img.get_rect(center=center).inflate(16, 8)
        pygame.draw.rect(surf, rgb("#10212B"), rect, border_radius=8)
        pygame.draw.rect(surf, rgb("#36566A"), rect, 1, border_radius=8)
        surf.blit(img, img.get_rect(center=center))

    # ---------------------------------------------------------------- input
    def _menu_directions(self, qx: float, qy: float, dt: float) -> list[str]:
        """D-pad / left-stick menu edges with a hold-to-repeat after 0.38 s."""
        code: str | None = None
        if abs(qx) + abs(qy) > 1e-6:
            if abs(qx) >= abs(qy):
                code = "right" if qx > 0 else "left"
            else:
                code = "down" if qy > 0 else "up"
        dirs: list[str] = []
        if code != self._prev_dir_code:
            self._prev_dir_code = code
            self._dir_hold_time = 0.0
            self._dir_next_repeat = 0.38
            if code is not None:
                dirs.append(code)
        elif code is not None:
            self._dir_hold_time += dt
            if self._dir_hold_time >= self._dir_next_repeat:
                dirs.append(code)
                self._dir_next_repeat += 0.14
        else:
            self._dir_hold_time = 0.0
        return dirs

    def poll_input(self, dt: float) -> InputFrame:
        keys = pygame.key.get_pressed()
        a_keys = (pygame.K_SPACE, pygame.K_k, pygame.K_RETURN)
        b_keys = (pygame.K_j, pygame.K_BACKSPACE)
        x_keys = (pygame.K_i,)
        y_keys = (pygame.K_u,)
        held: set[str] = set()
        if any(keys[k] for k in a_keys):
            held.add("A")
        if any(keys[k] for k in b_keys):
            held.add("B")
        if any(keys[k] for k in x_keys):
            held.add("X")
        if any(keys[k] for k in y_keys):
            held.add("Y")
        if keys[pygame.K_ESCAPE] or keys[pygame.K_p]:
            held.add("START")

        raw_x = (1 if keys[pygame.K_d] or keys[pygame.K_RIGHT] else 0) - (1 if keys[pygame.K_a] or keys[pygame.K_LEFT] else 0)
        raw_y = (1 if keys[pygame.K_s] or keys[pygame.K_DOWN] else 0) - (1 if keys[pygame.K_w] or keys[pygame.K_UP] else 0)

        jx = jy = 0.0
        if self.joystick is not None:
            try:
                if self.joystick.get_numhats() > 0:
                    hx, hy = self.joystick.get_hat(0)
                    jx, jy = float(hx), -float(hy)
                if self.joystick.get_numaxes() >= 2 and abs(jx) + abs(jy) < 0.5:
                    ax, ay = self.joystick.get_axis(0), self.joystick.get_axis(1)
                    if math.hypot(ax, ay) > 0.35:
                        jx, jy = ax, ay
                for b in range(min(4, self.joystick.get_numbuttons())):
                    if not self.joystick.get_button(b):
                        continue
                    if self.swap_ab and b in (0, 1):
                        logical = 1 - b
                    else:
                        logical = b
                    if logical == 0:
                        held.add("A")
                    elif logical == 1:
                        held.add("B")
                    elif logical == 2:
                        held.add("X")
                    elif logical == 3:
                        held.add("Y")
                if self.joystick.get_numbuttons() > 7 and self.joystick.get_button(7):
                    held.add("START")
            except pygame.error:
                self.joystick = None

        if abs(jx) + abs(jy) > 0.2:
            raw_x, raw_y = jx, jy
        # Snap the movement vector to eight equal-length directions.
        if abs(raw_x) + abs(raw_y) > 1e-6:
            ang = math.atan2(raw_y, raw_x)
            k = round(ang / (math.pi / 4.0))
            ang = k * math.pi / 4.0
            qx, qy = math.cos(ang), math.sin(ang)
        else:
            qx, qy = 0.0, 0.0

        dirs = self._menu_directions(qx, qy, dt)

        pressed = held - self._prev_buttons
        self._prev_buttons = set(held)
        click = self.pending_click
        self.pending_click = None
        return InputFrame((qx, qy), held, pressed, dirs, click, (raw_x, raw_y))

    def _web_input(self, bits: int, press_bits: int, left_x: float, left_y: float, dt: float) -> InputFrame:
        """Build the same logical InputFrame from gizlet-input's held / pressed bits."""
        held: set[str] = set()
        pressed: set[str] = set()
        for bit, name in ((4, "A"), (5, "B"), (6, "X"), (7, "Y"), (13, "START")):
            if bits & (1 << bit):
                held.add(name)
            if press_bits & (1 << bit):
                pressed.add(name)
        pressed |= held - self._prev_buttons
        self._prev_buttons = set(held)
        raw_x = (1 if bits & (1 << 3) else 0) - (1 if bits & (1 << 2) else 0)
        raw_y = (1 if bits & (1 << 1) else 0) - (1 if bits & (1 << 0) else 0)
        if abs(left_x) + abs(left_y) > 0.25:
            raw_x, raw_y = float(left_x), float(left_y)
        qx, qy = quantize8(float(raw_x), float(raw_y))
        dirs = self._menu_directions(qx, qy, dt)
        if not dirs:
            # A D-pad tap can begin and end between two animation frames.
            for bit, name in ((0, "up"), (1, "down"), (2, "left"), (3, "right")):
                if press_bits & (1 << bit):
                    dirs.append(name)
        return InputFrame((qx, qy), held, pressed, dirs, None, (raw_x, raw_y))

    def resize_web(self, width: int, height: int) -> None:
        size = (max(320, int(width)), max(240, int(height)))
        if self.window.get_size() == size:
            return
        self.window = pygame.display.set_mode(size)

    def web_frame(
        self,
        bits: int,
        press_bits: int,
        left_x: float,
        left_y: float,
        active: bool,
        dt: float,
    ) -> None:
        """One browser animation frame; controls arrive only from gizlet-input."""
        dt = max(0.0, min(float(dt), 0.06))
        inp = self._web_input(int(bits), int(press_bits), float(left_x), float(left_y), dt)
        if active:
            self.handle_input(inp, dt)
        elif (
            self.scene == "game"
            and self.game is not None
            and not self.game.over
            and self.upgrade_options is None
            and not self.pause_open
        ):
            # The player frame never has focus.  gizlet-input's active() is the
            # player's "in front, focused and visible" signal, so opening the
            # normal pause overlay here freezes the match when the player hides.
            self.pause_open = True
            self.pause_selected = 0
            self.shop_open = False
            self.shop_upgrade_base = None
        self.draw()
        self.present()

    # ------------------------------------------------------------- state flow
    def start_draft(self) -> None:
        self.draft = Draft(seed=random.randrange(1, 1_000_000))
        self.draft_selected = 0
        self.bot_timer = 0.65 if not self.draft.is_human_turn() else 0.0
        self.scene = "draft"
        self.pause_open = False
        self.shop_open = False
        self.shop_upgrade_base = None
        self.kit_open = False

    def start_game(
        self,
        blue_keys: list[str],
        red_keys: list[str],
        human_slot: int,
        difficulty: str | None = None,
        practice: bool | None = None,
        blitz: bool | None = None,
    ) -> None:
        difficulty = self.difficulty if difficulty is None else difficulty
        if difficulty not in DIFFICULTY_LABELS:
            difficulty = "standard"
        practice_flag = self.practice_mode if practice is None else bool(practice)
        blitz_flag = self.blitz_mode if blitz is None else bool(blitz)
        if practice_flag:
            blitz_flag = False
        self.difficulty = difficulty
        self.practice_mode = practice_flag
        self.blitz_mode = blitz_flag
        self.game = Game(
            blue_keys, red_keys, human_slot=human_slot,
            seed=random.randrange(1, 1_000_000), difficulty=difficulty, practice=practice_flag, blitz=blitz_flag,
        )
        self.scene = "game"
        self.upgrade_options = None
        self.upgrade_selected = 0
        self.result_timer = 0.0
        self.result_page = 0
        self.pause_open = False
        self.pause_selected = 0
        self.shop_open = False
        self.shop_selected = 0
        self.shop_upgrade_base = None
        self.shop_upgrade_choice = 0
        self.kit_open = False
        human = self.game.human
        self.training_tasks = (
            {"move": False, "basic": False, "skill": False, "shop": False, "upgrade": False}
            if practice_flag and human is not None else {}
        )
        self.training_anchor = (human.x, human.y) if self.training_tasks and human is not None else None
        self.training_prev_attack_cd = human.attack_cd if human is not None else 0.0
        self.training_prev_skill_cd = list(human.skill_cd) if human is not None else [0.0, 0.0, 0.0]

    def _update_training_tasks(self) -> None:
        g = self.game
        if g is None or not g.practice or not self.training_tasks or g.human is None:
            return
        h = g.human
        if h.alive:
            if (
                self.training_anchor is not None
                and math.hypot(h.x - self.training_anchor[0], h.y - self.training_anchor[1]) >= 28.0
            ):
                self.training_tasks["move"] = True
            if h.attack_cd > self.training_prev_attack_cd + 0.01:
                self.training_tasks["basic"] = True
            if any(h.skill_cd[i] > self.training_prev_skill_cd[i] + 0.01 for i in range(3)):
                self.training_tasks["skill"] = True
            if h.items:
                self.training_tasks["shop"] = True
            if any(rank > 0 for rank in h.skill_ranks):
                self.training_tasks["upgrade"] = True
        self.training_prev_attack_cd = h.attack_cd
        self.training_prev_skill_cd = list(h.skill_cd)

    def _open_upgrade_overlay_if_needed(self) -> None:
        g = self.game
        if g is None or g.over or g.human is None:
            return
        if g.human.upgrade_points <= 0:
            self.upgrade_options = None
            return
        opts = g.available_upgrades(g.human)
        if not opts:
            g.human.upgrade_points = 0
            self.upgrade_options = None
            return
        self.upgrade_options = opts
        self.upgrade_selected = max(0, min(self.upgrade_selected, len(opts) - 1))

    def _draft_card_rects(self) -> list[pygame.Rect]:
        rects = []
        for i in range(10):
            col, row = i % 5, i // 5
            rects.append(pygame.Rect(20 + col * 184, 92 + row * 144, 172, 132))
        return rects

    def _choose_card_rects(self) -> list[pygame.Rect]:
        rects = []
        for i in range(3):
            rects.append(pygame.Rect(165 + i * 220, 250, 190, 260))
        return rects

    def _play_game_cues(self, game: Game) -> None:
        """Drain the simulation's sound cues into the optional speech/sfx mixer."""
        for cue in game.cues:
            self.audio.play(cue)
        game.cues.clear()

    def _tutorial_pages(self) -> list[tuple[str, list[str]]]:
        return [
            ("目标：推进兵线，攻破核心", [
                "跟随小兵沿上、下两路推进。先拆两座门塔，再伤害并击破敌方核心。",
                "补刀、击败英雄、清野和击杀 Boss 都给经验与金币；连杀 3 次以上有额外终结赏金。",
                "中央 Boss 会按顶部倒计时出现；击杀后全队 +1 升级点，等级最高 6 级。",
                "河道两侧的回复符可回复 15% 最大生命并加速 4 秒，55 秒后重生。",
                "阵亡后会在基地重生。时间到仍未分胜负，会按核心耐久、再按门塔总耐久判定。",
            ]),
            ("操作：自动索敌，专注走位", [
                "十字键 / WASD 移动；A / 空格 / Enter 普攻。普攻和技能自动选择范围内最大生命值最高的敌人。",
                "B / J 技能一， X / I 技能二， Y / U 技能三；技能冷却好就能施放，不需要手动瞄准。",
                "START / P 暂停并打开菜单；暂停里可以进入装备商店、开关音效，B 返回上一级。",
                "标题画面：←／→ 切换难度，X 循环标准／训练场／极速对决，Y 打开本指南。",
            ]),
            ("成长：升级二选一，金币自由出装", [
                "获得升级点后，方向键选择技能强化、A 确认。每个技能最多升级 3 次，第 3 次是专属质变。",
                "英雄在 1 级时拥有一个常驻被动，选人画面会显示说明；升级不会改变最大生命值。",
                "金币足够时，START → 装备商店 → 方向键选择 → A 购买。六件装备不限顺序；已拥有的装备再按 A，可从两个进阶分支中选一个并立即生效。",
                "每个英雄都能打任何位置：分路决定起点，角色决定机器人队友的自动出装顺序。",
            ]),
        ]

    def _close_tutorial(self, sound: str = "ui_confirm") -> None:
        self.tutorial_open = False
        self.tutorial_page = 0
        self.tutorial_seen = True
        self.audio.play(sound)

    def _handle_tutorial(self, inp: InputFrame) -> None:
        pages = self._tutorial_pages()
        if "B" in inp.pressed or "START" in inp.pressed:
            self._close_tutorial("ui_back")
            return
        if "A" in inp.pressed:
            if self.tutorial_page >= len(pages) - 1:
                self._close_tutorial()
            else:
                self.tutorial_page += 1
                self.audio.play("ui_confirm")
            return
        for direction in inp.dirs:
            if direction == "left":
                self.tutorial_page = (self.tutorial_page - 1) % len(pages)
                self.audio.play("ui_move")
            elif direction == "right":
                self.tutorial_page = (self.tutorial_page + 1) % len(pages)
                self.audio.play("ui_move")

    def handle_input(self, inp: InputFrame, dt: float) -> None:
        if self.tutorial_open:
            self._handle_tutorial(inp)
            return
        if self.kit_open:
            self._handle_hero_kit(inp)
            return
        if self.scene == "title":
            if any(direction in ("left", "right") for direction in inp.dirs):
                step = -1 if "left" in inp.dirs else 1
                self.difficulty = DIFFICULTY_ORDER[(DIFFICULTY_ORDER.index(self.difficulty) + step) % len(DIFFICULTY_ORDER)]
                self.audio.play("ui_move")
            if "X" in inp.pressed:
                if self.practice_mode:
                    self.practice_mode = False
                    self.blitz_mode = True
                elif self.blitz_mode:
                    self.blitz_mode = False
                else:
                    self.practice_mode = True
                self.audio.play("ui_confirm")
            if "Y" in inp.pressed:
                self.tutorial_page = 0
                self.tutorial_open = True
                self.audio.play("ui_confirm")
                return
            if "A" in inp.pressed or (inp.click is not None and pygame.Rect(300, 444, 360, 74).collidepoint(inp.click)):
                self.audio.play("ui_confirm")
                self.start_draft()
            return
        if self.scene == "draft":
            self._handle_draft(inp, dt)
            return
        if self.scene == "choose":
            self._handle_choose(inp)
            return
        if self.scene == "game":
            self._handle_game(inp, dt)

    def _handle_draft(self, inp: InputFrame, dt: float) -> None:
        assert self.draft is not None
        d = self.draft
        if d.done:
            self.scene = "choose"
            self.choose_selected = 0
            return
        if not d.is_human_turn():
            self.bot_timer -= dt
            if self.bot_timer <= 0:
                d.bot_step()
                self.bot_timer = 0.65
                self._after_draft_action()
            return
        # Human turn: mouse click or D-pad + A.
        clicked = None
        if inp.click is not None:
            for i, rect in enumerate(self._draft_card_rects()):
                if rect.collidepoint(inp.click):
                    clicked = i
                    break
        if clicked is not None:
            self.draft_selected = clicked
        if inp.dirs:
            self.audio.play("ui_move")
        for direction in inp.dirs:
            if direction == "left" and self.draft_selected % 5 > 0:
                self.draft_selected -= 1
            elif direction == "right" and self.draft_selected % 5 < 4:
                self.draft_selected += 1
            elif direction == "up" and self.draft_selected >= 5:
                self.draft_selected -= 5
            elif direction == "down" and self.draft_selected < 5:
                self.draft_selected += 5
        confirm = "A" in inp.pressed or clicked is not None
        if confirm:
            key = HERO_ORDER[self.draft_selected]
            if key in d.available:
                d.apply(key)
                self.audio.play("ui_confirm")
                self._after_draft_action()
        if "B" in inp.pressed:
            self.audio.play("ui_back")
            self.scene = "title"

    def _after_draft_action(self) -> None:
        d = self.draft
        assert d is not None
        if d.done:
            self.scene = "choose"
            self.choose_selected = 0
            return
        # Keep the cursor on a still-available hero.
        if HERO_ORDER[self.draft_selected] not in d.available:
            for i in range(10):
                idx = (self.draft_selected + i) % 10
                if HERO_ORDER[idx] in d.available:
                    self.draft_selected = idx
                    break
        if not d.is_human_turn():
            self.bot_timer = 0.65

    def _handle_choose(self, inp: InputFrame) -> None:
        assert self.draft is not None
        if not self.draft.blue_picks:
            self.scene = "title"
            return
        if "Y" in inp.pressed:
            self.kit_open = True
            self.audio.play("ui_confirm")
            return
        clicked = None
        if inp.click is not None:
            for i, rect in enumerate(self._choose_card_rects()):
                if rect.collidepoint(inp.click):
                    clicked = i
                    break
        if clicked is not None:
            self.choose_selected = clicked
        if inp.dirs:
            self.audio.play("ui_move")
        for direction in inp.dirs:
            if direction in ("left", "up"):
                self.choose_selected = (self.choose_selected - 1) % len(self.draft.blue_picks)
            elif direction in ("right", "down"):
                self.choose_selected = (self.choose_selected + 1) % len(self.draft.blue_picks)
        if "A" in inp.pressed or clicked is not None:
            self.audio.play("ui_confirm")
            self.start_game(self.draft.blue_picks, self.draft.red_picks, self.choose_selected)
        elif "B" in inp.pressed:
            self.audio.play("ui_back")
            self.scene = "title"

    def _handle_hero_kit(self, inp: InputFrame) -> None:
        if self.draft is None or not self.draft.blue_picks:
            self.kit_open = False
            return
        if "B" in inp.pressed or "Y" in inp.pressed or "A" in inp.pressed:
            self.audio.play("ui_back")
            self.kit_open = False
            return
        moved = False
        for direction in inp.dirs:
            if direction in ("left", "up"):
                self.choose_selected = (self.choose_selected - 1) % len(self.draft.blue_picks)
                moved = True
            elif direction in ("right", "down"):
                self.choose_selected = (self.choose_selected + 1) % len(self.draft.blue_picks)
                moved = True
        if moved:
            self.audio.play("ui_move")

    def _skill_summary(self, skill: dict) -> str:
        shape_names = {
            "line": "直线弹道", "cone": "扇形", "zone": "区域",
            "self_aoe": "自身范围", "self_buff": "自身／队伍增益", "dash": "位移", "single": "单体",
        }
        parts: list[str] = []
        if skill.get("shape") in shape_names:
            parts.append(shape_names[skill["shape"]])
        if skill.get("damage", 0) > 0:
            parts.append(f"伤害 {int(skill['damage'])}")
        if int(skill.get("hits", 1)) > 1:
            parts.append(f"{int(skill['hits'])} 段")
        if skill.get("heal", 0) > 0:
            parts.append(f"治疗 {int(skill['heal'])}")
        if skill.get("self_heal", 0) > 0:
            parts.append(f"自疗 {int(skill['self_heal'])}")
        if skill.get("shield", 0) > 0:
            parts.append(f"护盾 {int(skill['shield'])}")
        if skill.get("speed_buff_pct", 0) > 0:
            parts.append(f"加速 {round(skill['speed_buff_pct'] * 100)}%")
        if skill.get("slow", 0) > 0:
            parts.append(f"减速 {round(skill['slow'] * 100)}%")
        if skill.get("root_duration", 0) > 0:
            parts.append(f"定身 {skill['root_duration']:g}s")
        for knockback_key in ("knockback_first", "knockback"):
            if skill.get(knockback_key, 0) > 0:
                parts.append(f"击退 {int(skill[knockback_key])}")
                break
        if skill.get("pull_first_hero", 0) > 0:
            parts.append(f"拉近 {int(skill['pull_first_hero'])}")
        if skill.get("execute_bonus", 0) > 0:
            parts.append(f"处决 +{round(skill['execute_bonus'] * 100)}%")
        if skill.get("zone_damage", 0) > 0:
            parts.append(f"区域伤害 {int(skill['zone_damage'])}/跳")
        if skill.get("zone_trigger_damage", 0) > 0:
            parts.append(f"触发伤害 {int(skill['zone_trigger_damage'])}")
        if skill.get("zone_duration", 0) > 0:
            parts.append(f"持续 {skill['zone_duration']:g}s")
        if skill.get("zone_pull", 0) > 0:
            parts.append(f"牵引 {int(skill['zone_pull'])}")
        if skill.get("zone_root_after", 0) > 0:
            parts.append(f"定身延迟 {skill['zone_root_after']:g}s")
        if skill.get("zone_root_duration", 0) > 0:
            parts.append(f"定身 {skill['zone_root_duration']:g}s")
        if skill.get("zone_slow", 0) > 0:
            parts.append(f"减速 {round(skill['zone_slow'] * 100)}%")
        if skill.get("zone_silence"):
            parts.append("沉默")
        if skill.get("zone_trigger_root", 0) > 0:
            parts.append(f"触发定身 {skill['zone_trigger_root']:g}s")
        if skill.get("backstep", 0) > 0:
            parts.append(f"后撤 {int(skill['backstep'])}")
        if skill.get("recast_window", 0) > 0:
            parts.append(f"返回窗口 {skill['recast_window']:g}s")
        return " · ".join(parts) if parts else "功能技能"

    def _upgrade_card_rects(self) -> list[pygame.Rect]:
        n = len(self.upgrade_options or [])
        rects: list[pygame.Rect] = []
        for i in range(n):
            row, col = i // 2, i % 2
            rects.append(pygame.Rect(246 + col * 354, 150 + row * 162, 334, 132))
        return rects

    def _handle_upgrade_overlay(self, inp: InputFrame) -> None:
        g = self.game
        assert g is not None and g.human is not None and self.upgrade_options is not None
        opts = self.upgrade_options
        n = len(opts)
        if n == 0:
            self.upgrade_options = None
            return
        clicked = None
        if inp.click is not None:
            for i, rect in enumerate(self._upgrade_card_rects()):
                if rect.collidepoint(inp.click):
                    clicked = i
                    break
        if clicked is not None:
            self.upgrade_selected = clicked
        if inp.dirs:
            self.audio.play("ui_move")
        for direction in inp.dirs:
            if direction in ("left", "right"):
                self.upgrade_selected = (self.upgrade_selected + (1 if direction == "right" else -1)) % n
            elif direction == "up":
                self.upgrade_selected = (self.upgrade_selected - 2) % n if n > 1 else 0
            elif direction == "down":
                self.upgrade_selected = (self.upgrade_selected + 2) % n if n > 1 else 0
        if "A" in inp.pressed or clicked is not None:
            opt = opts[self.upgrade_selected]
            ok = g.apply_upgrade(g.human, opt["skill_idx"], opt["option_idx"])
            if ok:
                self._play_game_cues(g)
                self.upgrade_selected = min(self.upgrade_selected, max(0, len(opts) - 1))
                if g.human.upgrade_points > 0:
                    self._open_upgrade_overlay_if_needed()
                else:
                    self.upgrade_options = None
        elif "B" in inp.pressed:
            # Do not discard the point; simply keep the overlay open.
            pass

    def _restart_to_title(self) -> None:
        self.scene = "title"
        self.game = None
        self.draft = None
        self.upgrade_options = None
        self.pause_open = False
        self.shop_open = False
        self.shop_upgrade_base = None
        self.kit_open = False

    def _pause_button_rects(self) -> list[pygame.Rect]:
        return [pygame.Rect(270, 292 + i * 62, 420, 54) for i in range(4)]

    def _shop_card_rects(self) -> list[pygame.Rect]:
        rects: list[pygame.Rect] = []
        for i in range(len(GEAR)):
            row, col = i // 2, i % 2
            rects.append(pygame.Rect(96 + col * 384, 160 + row * 154, 366, 138))
        return rects

    def _shop_branch_rects(self) -> list[pygame.Rect]:
        return [pygame.Rect(82, 196, 386, 342), pygame.Rect(492, 196, 386, 342)]

    def _handle_shop_branch(self, inp: InputFrame) -> None:
        g = self.game
        assert g is not None and g.human is not None
        base_id = self.shop_upgrade_base
        branches = GEAR_UPGRADES.get(base_id) if base_id is not None else None
        if branches is None:
            self.shop_upgrade_base = None
            return
        if "START" in inp.pressed:
            self.audio.play("ui_confirm")
            self.shop_open = False
            self.pause_open = False
            self.shop_upgrade_base = None
            return
        if "B" in inp.pressed:
            self.audio.play("ui_back")
            self.shop_upgrade_base = None
            return
        clicked = None
        if inp.click is not None:
            for i, rect in enumerate(self._shop_branch_rects()):
                if rect.collidepoint(inp.click):
                    clicked = i
                    break
        if clicked is not None:
            self.shop_upgrade_choice = clicked
        elif inp.dirs:
            self.shop_upgrade_choice = 1 - self.shop_upgrade_choice
        if "A" in inp.pressed or clicked is not None:
            if g.upgrade_gear(g.human, base_id, self.shop_upgrade_choice):
                self._play_game_cues(g)
                self.shop_upgrade_base = None
                self.shop_upgrade_choice = 0
            else:
                self.audio.play("ui_back")

    def _handle_shop(self, inp: InputFrame) -> None:
        g = self.game
        assert g is not None and g.human is not None
        human = g.human
        if self.shop_upgrade_base is not None:
            self._handle_shop_branch(inp)
            return
        if "START" in inp.pressed:
            self.audio.play("ui_confirm")
            self.shop_open = False
            self.pause_open = False
            return
        if "B" in inp.pressed:
            self.audio.play("ui_back")
            self.shop_open = False
            return
        clicked = None
        if inp.click is not None:
            for i, rect in enumerate(self._shop_card_rects()):
                if rect.collidepoint(inp.click):
                    clicked = i
                    break
        if clicked is not None:
            self.shop_selected = clicked
        n = len(GEAR)
        for direction in inp.dirs:
            if direction in ("left", "right"):
                self.shop_selected = (self.shop_selected + (1 if direction == "right" else -1)) % n
            elif direction == "up":
                self.shop_selected = (self.shop_selected - 2) % n
            elif direction == "down":
                self.shop_selected = (self.shop_selected + 2) % n
        if "A" in inp.pressed or clicked is not None:
            gear_id = GEAR[self.shop_selected]["id"]
            branches = GEAR_UPGRADES[gear_id]
            if any(branch["id"] in human.items for branch in branches):
                self.audio.play("ui_back")
            elif gear_id in human.items:
                self.shop_upgrade_base = gear_id
                self.shop_upgrade_choice = 0
                self.audio.play("ui_confirm")
            elif g.buy_gear(human, gear_id):
                self._play_game_cues(g)
            else:
                self.audio.play("ui_back")

    def _handle_pause(self, inp: InputFrame) -> None:
        if self.shop_open:
            self._handle_shop(inp)
            return
        if "START" in inp.pressed or "B" in inp.pressed:
            self.audio.play("ui_back")
            self.pause_open = False
            return
        clicked = None
        if inp.click is not None:
            for i, rect in enumerate(self._pause_button_rects()):
                if rect.collidepoint(inp.click):
                    clicked = i
                    break
        if clicked is not None:
            self.pause_selected = clicked
        for direction in inp.dirs:
            if direction in ("left", "up"):
                self.pause_selected = (self.pause_selected - 1) % 4
            elif direction in ("right", "down"):
                self.pause_selected = (self.pause_selected + 1) % 4
        if "A" in inp.pressed or clicked is not None:
            if self.pause_selected == 0:
                self.audio.play("ui_confirm")
                self.pause_open = False
            elif self.pause_selected == 1:
                self.audio.play("ui_confirm")
                self.shop_open = True
                self.shop_selected = 0
                self.shop_upgrade_base = None
                self.shop_upgrade_choice = 0
            elif self.pause_selected == 2:
                self.audio.enabled = not self.audio.enabled
                if self.audio.enabled:
                    self.audio.play("ui_confirm")
            else:
                self.audio.play("ui_back")
                self._restart_to_title()

    def _handle_game(self, inp: InputFrame, dt: float) -> None:
        g = self.game
        assert g is not None
        if g.over:
            # Two large result buttons: rematch (A) / title (B).
            if "X" in inp.pressed:
                self.result_page = 1 - self.result_page
                self.audio.play("ui_confirm")
                return
            if "A" in inp.pressed or (inp.click is not None and pygame.Rect(286, 560, 186, 52).collidepoint(inp.click)):
                self.audio.play("ui_confirm")
                self.start_draft()
            elif "B" in inp.pressed or (inp.click is not None and pygame.Rect(488, 560, 186, 52).collidepoint(inp.click)):
                self.audio.play("ui_back")
                self._restart_to_title()
            return
        if self.pause_open:
            self._handle_pause(inp)
            return
        if self.upgrade_options is not None:
            self._handle_upgrade_overlay(inp)
            return
        if "START" in inp.pressed:
            self.pause_open = True
            self.pause_selected = 0
            self.shop_open = False
            self.shop_upgrade_base = None
            self.audio.play("pause")
            return
        if g.human is not None and not g.human.alive:
            human_input = {"move": (0.0, 0.0), "basic": False, "skills": []}
        else:
            skills = []
            for key, idx in (("B", 0), ("X", 1), ("Y", 2)):
                if key in inp.pressed:
                    skills.append(idx)
            human_input = {
                "move": inp.move,
                "basic": "A" in inp.held or "A" in inp.pressed,
                "skills": skills,
            }
        g.update(dt, human_input)
        self._play_game_cues(g)
        self._update_training_tasks()
        if not g.over:
            self._open_upgrade_overlay_if_needed()
        else:
            self.upgrade_options = None
            self.result_timer = 0.0

    # --------------------------------------------------------------- drawing
    def draw(self) -> None:
        if self.scene == "title":
            self._draw_title()
        elif self.scene == "draft":
            self._draw_draft()
        elif self.scene == "choose":
            self._draw_choose()
        elif self.scene == "game":
            self._draw_game()
            if self.game is not None and self.game.over:
                if self.result_page == 1:
                    self._draw_scoreboard()
                else:
                    self._draw_result()
            elif self.pause_open:
                if self.shop_open:
                    self._draw_shop_overlay()
                else:
                    self._draw_pause_overlay()
            elif self.upgrade_options is not None:
                self._draw_upgrade_overlay()
        if self.tutorial_open:
            self._draw_tutorial_overlay()
        if self.kit_open and self.scene == "choose":
            self._draw_hero_kit_overlay()

    def _draw_text(self, surf: pygame.Surface, text: str, size: int, color, pos, bold: bool = False, anchor="topleft") -> pygame.Rect:
        img = self.F(size, bold).render(text, True, rgb(color))
        rect = img.get_rect(**{anchor: pos})
        surf.blit(img, rect)
        return rect

    def _panel(self, surf: pygame.Surface, rect: pygame.Rect, fill=PANEL, outline=LINE, radius: int = 16, width: int = 2) -> None:
        pygame.draw.rect(surf, rgb(fill), rect, border_radius=radius)
        pygame.draw.rect(surf, rgb(outline), rect, width, border_radius=radius)

    def _draw_bar(self, surf: pygame.Surface, rect: pygame.Rect, ratio: float, color, back="#10212B") -> None:
        ratio = max(0.0, min(1.0, ratio))
        pygame.draw.rect(surf, rgb(back), rect, border_radius=rect.height // 2)
        if ratio > 0:
            inner = pygame.Rect(rect.x, rect.y, max(2, int(rect.w * ratio)), rect.h)
            pygame.draw.rect(surf, rgb(color), inner, border_radius=rect.height // 2)

    def _draw_title(self) -> None:
        s = self.canvas
        s.blit(self._bg_dots, (0, 0))
        # A faint piece of the arena underneath.
        bg = self.map_bg.copy()
        fade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        fade.fill((7, 14, 22, 228))
        s.blit(bg, (0, 0))
        s.blit(fade, (0, 0))
        # Decorative rings.
        for r, alpha in ((280, 24), (200, 36), (125, 48)):
            ring = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
            pygame.draw.circle(ring, (242, 193, 90, alpha), (CANVAS_W // 2, 286), r, 2)
            s.blit(ring, (0, 0))
        self._draw_text(s, "弦庭", 132, TEXT, (CANVAS_W // 2, 210), True, "center")
        self._draw_text(s, "X I A N T I N G", 24, GOLD, (CANVAS_W // 2, 302), True, "center")
        self._draw_text(s, "3v3 双线 · 掌机 2D MOBA", 26, MUTED, (CANVAS_W // 2, 352), False, "center")
        # Start button.
        rect = pygame.Rect(300, 444, 360, 74)
        self._panel(s, rect, fill="#163242", outline=GOLD, radius=22, width=2)
        self._draw_text(s, "开始对战", 30, GOLD_LIGHT, rect.center, True, "center")
        start_hint = "按 A / Enter 开始 · Y 新手指南" if self.web else "按 A / Enter 或点击开始 · Y 新手指南"
        self._draw_text(s, start_hint, 18, MUTED, (CANVAS_W // 2, 536), False, "center")
        mode_label = "训练场" if self.practice_mode else ("极速对决" if self.blitz_mode else "标准对战")
        self._draw_text(
            s,
            f"难度：{DIFFICULTY_LABELS[self.difficulty]}（←／→ 切换） · 模式：{mode_label}（X 切换）",
            16,
            GOLD_LIGHT if (self.practice_mode or self.blitz_mode) else MUTED,
            (CANVAS_W // 2, 560),
            False,
            "center",
        )
        # Controls and rules.
        controls = [
            "十字键 / WASD  移动      A / 空格·Enter·K  确认、普攻",
            "B / J·Backspace  技能一      X / I  技能二      Y / U  技能三",
            "START / P  暂停／继续／装备商店      B  返回上一级",
            "技能自动选择最大生命值最高的目标；不需要手动瞄准",
        ]
        y = 584
        for line in controls:
            self._draw_text(s, line, 18, MUTED, (CANVAS_W // 2, y), False, "center")
            y += 25
        self._draw_text(s, "v0.19 · 河道回复符 / 训练任务清单 / 全队数据 / 极速对决 / 装备双分支 · 队友与对手由 bot 控制", 16, "#7896A8", (CANVAS_W // 2, 700), False, "center")

    def _hero_emblem(self, surf: pygame.Surface, cx: int, cy: int, r: int, key: str, ring=None, dim: bool = False) -> None:
        data = HEROES[key]
        color = rgb(data["color"])
        if dim:
            color = color.lerp(rgb("#13232E"), 0.55)
        pygame.draw.circle(surf, rgb("#08141C"), (cx + 3, cy + 4), r + 3)
        pygame.draw.circle(surf, ring if ring is not None else color, (cx, cy), r + 3)
        pygame.draw.circle(surf, color, (cx, cy), r)
        # light top-left highlight
        pygame.draw.arc(surf, (255, 255, 255), (cx - r + 5, cy - r + 5, r * 2 - 10, r * 2 - 10), math.radians(205), math.radians(305), max(2, r // 14))
        glyph_color = rgb("#071219") if sum(color[:3]) > 380 else rgb("#F4FBFF")
        glyph = self.F(int(r * 0.92), True).render(data["glyph"], True, glyph_color)
        surf.blit(glyph, glyph.get_rect(center=(cx, cy + 1)))

    def _draw_hero_card(self, rect: pygame.Rect, key: str, state: str = "available", selected: bool = False, big: bool = False) -> None:
        s = self.canvas
        data = HEROES[key]
        if state in ("blue_ban", "red_ban"):
            fill, edge = "#121C25", "#4E2D30" if state == "red_ban" else "#334B61"
        elif state == "blue_pick":
            fill, edge = "#163247", BLUE
        elif state == "red_pick":
            fill, edge = "#35212A", RED
        else:
            fill, edge = PANEL, LINE_BRIGHT if not selected else GOLD
        if selected:
            edge = GOLD
        self._panel(s, rect, fill=fill, outline=edge, radius=14, width=4 if selected else 2)
        dim = state in ("blue_ban", "red_ban")
        ring_col = rgb(BLUE if state == "blue_pick" else RED if state == "red_pick" else LINE_BRIGHT)
        title_col = TEXT if not dim else MUTED
        if big:
            self._hero_emblem(s, rect.x + 54, rect.y + 62, 36, key, ring=ring_col, dim=dim)
            self._draw_text(s, data["name"], 36, title_col, (rect.x + 104, rect.y + 20), True)
            self._draw_text(s, data["title"], 20, MUTED, (rect.x + 104, rect.y + 64), False)
            self._draw_text(s, f"生命 {data['max_hp']}", 17, "#C8DDE9", (rect.x + 18, rect.y + 122), False)
            self._draw_text(s, f"{ROLE_LABEL[data['role']]} · {data['role_detail']}", 16, "#B4CCDA", (rect.x + 18, rect.y + 150), False)
            if data.get("jungle"):
                self._draw_text(s, "可打野", 15, GREEN, (rect.x + 18, rect.y + 182), False)
            self._draw_text(s, f"难度 {data['difficulty']}", 15, MUTED, (rect.right - 16, rect.y + 182), False, "topright")
        else:
            self._hero_emblem(s, rect.x + 38, rect.y + 42, 26, key, ring=ring_col, dim=dim)
            self._draw_text(s, data["name"], 25, title_col, (rect.x + 74, rect.y + 15), True)
            self._draw_text(s, data["title"], 16, MUTED, (rect.x + 74, rect.y + 46), False)
            self._draw_text(s, f"生命 {data['max_hp']} · {ROLE_LABEL[data['role']]}", 13, "#B6CEDD", (rect.x + 12, rect.y + 86), False)
            if state == "available":
                self._draw_text(s, "可野" if data.get("jungle") else data["role_detail"], 12, GREEN if data.get("jungle") else "#86A4B7", (rect.x + 12, rect.y + 108), False)
                if data.get("jungle"):
                    self._draw_text(s, data["role_detail"], 11, "#7F9CAC", (rect.x + 52, rect.y + 109), False)
        # Status ribbon.
        label = {"blue_ban": "蓝方禁用", "red_ban": "红方禁用", "blue_pick": "蓝方选择", "red_pick": "红方选择"}.get(state)
        if label and not big:
            col = BLUE if state.startswith("blue") else RED
            badge = pygame.Rect(rect.right - 80, rect.bottom - 29, 70, 22)
            pygame.draw.rect(s, col, badge, border_radius=8)
            self._draw_text(s, label, 13, "#07131B", badge.center, True, "center")

    def _draw_draft(self) -> None:
        s = self.canvas
        assert self.draft is not None
        d = self.draft
        s.fill(rgb(BG))
        s.blit(self._bg_dots, (0, 0))
        self._draw_text(s, "禁用与选择", 38, TEXT, (24, 16), True)
        sub = "十名英雄全部用完 · 六选四禁" if not d.done else "选人完成"
        self._draw_text(s, sub, 18, MUTED, (24, 64), False)
        # current prompt
        if not d.done:
            human = d.is_human_turn()
            prompt = f"轮到你：{d.current_label}" if human else f"机器人行动中：{d.current_label}"
            color = GOLD_LIGHT if human else MUTED
            self._draw_text(s, prompt, 23, color, (CANVAS_W - 26, 28), True, "topright")
            tip = ("方向键选择 · A 确认" if self.web else "方向键选择 · A 确认 · 点击英雄也可选择") if human else "请稍候…"
            self._draw_text(s, tip, 16, MUTED, (CANVAS_W - 26, 62), False, "topright")
        # hero grid
        for i, rect in enumerate(self._draft_card_rects()):
            key = HERO_ORDER[i]
            state = d.hero_state(key)
            self._draw_hero_card(rect, key, state, selected=(i == self.draft_selected and d.is_human_turn()))
        # action history strip
        hist = pygame.Rect(20, 390, 920, 234)
        self._panel(s, hist, fill=PANEL, outline=LINE, radius=16)
        self._draw_text(s, "选人记录", 20, GOLD, (hist.x + 18, hist.y + 12), True)
        for i, (team, kind) in enumerate(DRAFT_ORDER):
            col, row = i % 5, i // 5
            x = hist.x + 18 + col * 181
            y = hist.y + 51 + row * 78
            chip = pygame.Rect(x, y, 169, 64)
            done = i < len(d.actions)
            self._panel(s, chip, fill="#132633" if done else "#0B1721", outline=COLOR_FOR_TEAM[team], radius=10, width=2 if done else 1)
            step_text = f"{'蓝方' if team == 0 else '红方'} {'禁' if kind == 'ban' else '选'}"
            self._draw_text(s, step_text, 14, COLOR_FOR_TEAM[team], (chip.x + 10, chip.y + 6), True)
            if done:
                act = d.actions[i]
                hero = HEROES[act.hero_key]
                self._draw_text(s, f"{hero['name']} · {hero['title']}", 20, TEXT, (chip.x + 10, chip.y + 27), True)
            else:
                self._draw_text(s, "—", 20, "#496171", (chip.x + 10, chip.y + 27), False)
        self._draw_text(s, "顺序：蓝禁 → 红禁 → 蓝禁 → 红禁 → 红选 → 蓝选 → 红选 → 蓝选 → 红选 → 蓝选", 14, MUTED, (24, 690), False, "midleft")
        self._draw_text(s, "B 返回标题", 15, MUTED, (CANVAS_W - 24, 690), False, "midright")

    def _draw_choose(self) -> None:
        s = self.canvas
        assert self.draft is not None
        s.fill(rgb(BG))
        s.blit(self._bg_dots, (0, 0))
        self._draw_text(s, "选择你操控的英雄", 40, TEXT, (CANVAS_W // 2, 80), True, "center")
        self._draw_text(s, "蓝方已选三名英雄；另外两名将由机器人控制", 21, MUTED, (CANVAS_W // 2, 132), False, "center")
        rects = self._choose_card_rects()
        for i, key in enumerate(self.draft.blue_picks):
            self._draw_hero_card(rects[i], key, state="blue_pick", selected=(i == self.choose_selected), big=True)
        self._panel(s, pygame.Rect(200, 574, 560, 58), fill="#163242", outline=GOLD, radius=16)
        choose_hint = "方向键切换 · A 确认出战 · Y 英雄档案" if self.web else "方向键 · A 出战 · Y 档案 · 点击选择"
        self._draw_text(s, choose_hint, 19, GOLD_LIGHT, (CANVAS_W // 2, 603), True, "center")
        self._draw_text(s, "选中一名你愿意操作的英雄，开始对局。", 14, MUTED, (CANVAS_W // 2, 650), False, "center")
        if self.draft.blue_picks:
            selected_key = self.draft.blue_picks[self.choose_selected % len(self.draft.blue_picks)]
            passive = PASSIVES.get(selected_key, {"name": "", "desc": ""})
            self._draw_text(s, f"被动 · {passive['name']}：{passive['desc']}", 14, GOLD_LIGHT, (CANVAS_W // 2, 675), True, "center")

    def _draw_hero_kit_overlay(self) -> None:
        s = self.canvas
        assert self.draft is not None and self.draft.blue_picks
        key = self.draft.blue_picks[self.choose_selected % len(self.draft.blue_picks)]
        data = HEROES[key]
        passive = PASSIVES.get(key, {"name": "", "desc": ""})
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 242))
        s.blit(shade, (0, 0))
        panel = pygame.Rect(54, 20, 852, 680)
        self._panel(s, panel, fill="#08141D", outline=LINE_BRIGHT, radius=24, width=2)
        self._draw_text(s, "英雄档案", 36, GOLD_LIGHT, (CANVAS_W // 2, 48), True, "center")
        role_text = f"{ROLE_LABEL.get(data['role'], data['role'])} · {data['role_detail']}"
        self._draw_text(
            s, f"{data['name']} · {data['title']}    {role_text}    生命 {int(data['max_hp'])} · 攻击 {int(data['attack_damage'])}",
            22, GOLD_LIGHT, (CANVAS_W // 2, 88), True, "center",
        )
        self._draw_text(s, f"被动 · {passive['name']}：{passive['desc']}", 15, "#C9DCE8", (CANVAS_W // 2, 115), False, "center")
        y = 142
        for idx, skill in enumerate(data["skills"]):
            block = pygame.Rect(72, y, 816, 132)
            self._panel(s, block, fill="#0B1A24", outline=LINE_BRIGHT, radius=12, width=1)
            self._draw_text(s, f"技能{'一二三'[idx]} · {skill['name']}", 24, TEXT, (block.x + 18, block.y + 10), True)
            self._draw_text(s, f"冷却 {skill['cooldown']:g}s", 16, GOLD_LIGHT, (block.right - 18, block.y + 14), False, "topright")
            summary = self._skill_summary(skill)
            for li, row in enumerate(_wrap_text(summary, self.F(17), block.w - 36)[:2]):
                self._draw_text(s, row, 17, "#BFD6E3", (block.x + 18, block.y + 46 + li * 22), False)
            names = " / ".join(opt["name"] for opt in upgrade_options(key, idx, 2))
            self._draw_text(s, f"第 3 次质变：{names}", 15, GOLD_LIGHT, (block.x + 18, block.y + 100), False)
            y += 140
        self._draw_text(s, "←／→ 查看其他候选英雄 · A／B／Y 返回选英雄", 18, GOLD_LIGHT, (CANVAS_W // 2, 604), True, "center")
        self._draw_text(s, "此处显示基础技能数值；实际效果会随本局等级、装备与升级选项变化。", 14, MUTED, (CANVAS_W // 2, 636), False, "center")

    # ----------------------------------------------------------- game drawing
    def _draw_game(self) -> None:
        g = self.game
        s = self.canvas
        assert g is not None
        world = self._world_layer
        world.blit(self.world_bg, (0, 0))
        self._draw_zones(world, g)
        self._draw_runes(world, g)
        self._draw_units(world, g)
        self._draw_beams_and_fx(world, g)
        camera = self._camera_view(g)
        if camera is None:
            s.blit(world, (0, 0))
        else:
            left, top, view_w, view_h = camera
            crop = pygame.Rect(
                int(round(left * WORLD_SCALE)),
                int(round(top * WORLD_SCALE)),
                int(round(view_w * WORLD_SCALE)),
                int(round(view_h * WORLD_SCALE)),
            )
            crop.clamp_ip(world.get_rect())
            frame = pygame.transform.smoothscale(world.subsurface(crop), (CANVAS_W, CANVAS_H))
            if g.shake > 0.05:
                dx = int(round(math.sin(g.time * 93.0) * g.shake))
                dy = int(round(math.cos(g.time * 71.0) * g.shake * 0.78))
                s.fill((5, 12, 18))
                s.blit(frame, (dx, dy))
            else:
                s.blit(frame, (0, 0))
        self._draw_minimap(s, g, camera)
        self._draw_hud(s, g)

    def _camera_view(self, g: Game) -> tuple[float, float, float, float] | None:
        """Return (left, top, width, height) in design units for the follow camera."""
        human = g.human
        if human is None:
            return None
        view_w = CANVAS_W / (WORLD_SCALE * CAMERA_ZOOM)
        view_h = CANVAS_H / (WORLD_SCALE * CAMERA_ZOOM)
        left = max(0.0, min(WORLD_W - view_w, human.x - view_w / 2.0))
        top = max(0.0, min(WORLD_H - view_h, human.y - view_h / 2.0))
        return left, top, view_w, view_h

    def _draw_minimap(self, s: pygame.Surface, g: Game, camera: tuple[float, float, float, float] | None) -> None:
        rect = MINIMAP_RECT
        s.blit(self._minimap_bg, rect)
        inner = rect.inflate(-10, -10)

        def point(x: float, y: float) -> tuple[int, int]:
            return (
                int(round(inner.x + x / WORLD_W * inner.w)),
                int(round(inner.y + y / WORLD_H * inner.h)),
            )

        for rune in g.runes:
            if g.time < rune["respawn_at"]:
                continue
            rx, ry = point(*rune["pos"])
            pygame.draw.circle(s, rgb("#0E3A36"), (rx, ry), 3)
            pygame.draw.circle(s, rgb("#8DFFD4"), (rx, ry), 3, 1)
        for u in g.units:
            if not u.alive:
                continue
            px, py = point(u.x, u.y)
            team_col = rgb(BLUE if u.team == 0 else RED if u.team == 1 else GREEN)
            if u.kind == "minion":
                pygame.draw.circle(s, team_col, (px, py), 1)
            elif u.kind == "tower":
                pygame.draw.rect(s, team_col, pygame.Rect(px - 3, py - 3, 6, 6), border_radius=1)
            elif u.kind == "core":
                pygame.draw.circle(s, team_col, (px, py), 4)
                pygame.draw.circle(s, rgb("#F3FCFF"), (px, py), 4, 1)
            elif u.kind == "camp":
                pygame.draw.circle(s, rgb("#9DDB9D"), (px, py), 2)
            elif u.kind == "boss":
                pygame.draw.circle(s, rgb(GOLD_LIGHT), (px, py), 4)
                pygame.draw.circle(s, rgb("#9A6A21"), (px, py), 4, 1)
        for h in g.heroes:
            if not h.alive:
                continue
            px, py = point(h.x, h.y)
            col = rgb(BLUE if h.team == 0 else RED)
            if h is g.human:
                pygame.draw.circle(s, rgb("#FFFFFF"), (px, py), 4)
                pygame.draw.circle(s, col, (px, py), 3)
            else:
                pygame.draw.circle(s, col, (px, py), 3)
        if camera is not None:
            left, top, view_w, view_h = camera
            view_rect = pygame.Rect(
                int(round(inner.x + left / WORLD_W * inner.w)),
                int(round(inner.y + top / WORLD_H * inner.h)),
                max(2, int(round(view_w / WORLD_W * inner.w))),
                max(2, int(round(view_h / WORLD_H * inner.h))),
            )
            pygame.draw.rect(s, rgb(GOLD_LIGHT), view_rect, 1)
        pygame.draw.rect(s, rgb("#6C93A8"), rect.inflate(4, 4), 2, border_radius=8)

    def _draw_zones(self, s: pygame.Surface, g: Game) -> None:
        overlay = pygame.Surface(s.get_size(), pygame.SRCALPHA)
        # Pending telegraphs: cones and self AOE bursts.
        for pe in g.pending:
            hero = pe.caster
            if not hero.alive:
                continue
            hx, hy = self._P(hero.x, hero.y)
            if pe.kind == "cone":
                r = int(pe.data.get("range", 150) * WORLD_SCALE)
                ang = math.degrees(math.atan2(pe.dy, pe.dx))
                half = pe.data.get("angle", 90.0) / 2.0
                points = [(hx, hy)]
                for k in range(9):
                    a = math.radians(ang - half + (2 * half) * k / 8)
                    points.append((int(hx + math.cos(a) * r), int(hy + math.sin(a) * r)))
                pygame.draw.polygon(overlay, (255, 219, 130, 48), points)
                pygame.draw.lines(overlay, (255, 228, 155, 180), False, points[1:] + [points[1]], 2)
            elif pe.kind == "self_aoe":
                r = int(pe.data.get("radius", 70) * WORLD_SCALE)
                pygame.draw.circle(overlay, (255, 180, 110, 48), (hx, hy), r)
                pygame.draw.circle(overlay, (255, 220, 155, 190), (hx, hy), r, 2)
        # Zones and line zones.
        for z in g.zones:
            if z.shape == "circle":
                cx, cy = self._P(z.x, z.y)
                r = int(z.radius * WORLD_SCALE)
                if not z.active:
                    pygame.draw.circle(overlay, (255, 210, 120, 26), (cx, cy), r)
                    pygame.draw.circle(overlay, (255, 225, 145, 190), (cx, cy), r, 2)
                    rem = max(0.0, z.delay - z.age)
                    if rem > 0:
                        self._draw_alpha_text(overlay, f"{rem:.1f}", 11, (255, 236, 188, 210), (cx, cy + r + 8), True, "center")
                else:
                    damage = z.data.get("zone_damage", 0) > 0 or z.data.get("zone_trigger_damage", 0) > 0 or z.data.get("damage", 0) > 0
                    slow = z.data.get("zone_slow", 0) > 0 or z.data.get("zone_silence") or z.data.get("root_after", 0) > 0
                    col = (255, 184, 104) if damage else (155, 210, 255)
                    pygame.draw.circle(overlay, (*col, 30), (cx, cy), r)
                    pygame.draw.circle(overlay, (*col, 180), (cx, cy), r, 2)
                    if z.data.get("zone_trigger_once") and not z.triggered:
                        for k in range(3):
                            a = math.radians(90 + k * 120)
                            pygame.draw.line(overlay, (255, 235, 170, 180), (cx + math.cos(a) * r * 0.25, cy + math.sin(a) * r * 0.25), (cx + math.cos(a) * r * 0.8, cy + math.sin(a) * r * 0.8), 2)
            else:
                ax, ay = self._P(z.x, z.y)
                bx, by = self._P(z.x + z.dx * z.length, z.y + z.dy * z.length)
                w = int(max(10, z.width * WORLD_SCALE))
                if not z.active:
                    pygame.draw.line(overlay, (255, 225, 145, 170), (ax, ay), (bx, by), w + 2)
                    pygame.draw.line(overlay, (255, 210, 120, 26), (ax, ay), (bx, by), max(2, w - 4))
                else:
                    pygame.draw.line(overlay, (255, 184, 104, 34), (ax, ay), (bx, by), w)
                    pygame.draw.line(overlay, (255, 211, 140, 150), (ax, ay), (bx, by), 2)
        # Projectiles.
        for p in g.projectiles:
            if p.delay > 0:
                continue
            px, py = self._P(p.x, p.y)
            col = (255, 220, 150) if p.boomerang else (190, 235, 255)
            pygame.draw.circle(overlay, (*col, 130), (px, py), max(4, int(p.width * WORLD_SCALE * 0.35)))
            pygame.draw.circle(overlay, (255, 255, 255, 230), (px, py), max(2, int(p.width * WORLD_SCALE * 0.12)))
            # tail
            for k in range(1, 4):
                tx = int(px - p.dx * k * 8)
                ty = int(py - p.dy * k * 8)
                pygame.draw.circle(overlay, (*col, max(10, 100 - 20 * k)), (tx, ty), max(2, int(p.width * WORLD_SCALE * 0.3) - k))
        s.blit(overlay, (0, 0))

    def _draw_alpha_text(self, surf: pygame.Surface, text: str, size: int, color, center, bold=False, anchor="center") -> None:
        img = self.F(size, bold).render(text, True, color[:3])
        img.set_alpha(color[3] if len(color) > 3 else 255)
        surf.blit(img, img.get_rect(**{anchor: center}))

    def _draw_runes(self, s: pygame.Surface, g: Game) -> None:
        for rune in g.runes:
            if g.time < rune["respawn_at"]:
                continue
            px, py = self._P(*rune["pos"])
            pulse = int(2 + 2 * math.sin(g.time * 4.0 + rune["pos"][0] * 0.01))
            radius = int(RUNE_RADIUS * WORLD_SCALE) + pulse
            pygame.draw.circle(s, rgb("#0E3A36"), (px, py), radius)
            pygame.draw.circle(s, rgb("#8DFFD4"), (px, py), radius, 2)
            self._draw_text(s, "+", 22, "#C8FFF0", (px, py), True, "center")

    def _draw_units(self, s: pygame.Surface, g: Game) -> None:
        # Structures / minions / neutrals, then heroes.  Draw back-to-front by y.
        drawables: list[tuple[float, str, object]] = []
        for u in g.units:
            if not u.alive:
                continue
            drawables.append((u.y, "unit", u))
        for h in g.heroes:
            if h.alive:
                drawables.append((h.y, "hero", h))
        drawables.sort(key=lambda item: item[0])
        for _, kind, u in drawables:
            if kind == "hero":
                self._draw_hero(s, g, u)
            elif u.kind == "minion":
                self._draw_minion(s, u)
            elif u.kind == "tower":
                self._draw_tower(s, u)
            elif u.kind == "core":
                self._draw_core(s, g, u)
            elif u.kind == "camp":
                self._draw_camp(s, u)
            elif u.kind == "boss":
                self._draw_boss(s, u)
        # Highlight the unit the human's next basic attack would pick.
        if g.human is not None and g.human.alive:
            t = g.hero_target(g.human, g.human.attack_range)
            if t is not None:
                tx, ty = self._P(t.x, t.y)
                r = int(t.radius * WORLD_SCALE) + 12
                for ox, oy, sx, sy in ((-1, -1, 1, 1), (1, -1, -1, 1), (-1, 1, 1, -1), (1, 1, -1, -1)):
                    p1 = (tx + ox * r, ty + oy * r)
                    p2 = (tx + ox * r + sx * 11, ty + oy * r)
                    p3 = (tx + ox * r, ty + oy * r + sy * 11)
                    pygame.draw.lines(s, rgb(GOLD_LIGHT), False, [p2, p1, p3], 2)

    def _unit_hp_bar(self, s: pygame.Surface, u, width: int, y_offset: int, color=None) -> None:
        cx, cy = self._P(u.x, u.y)
        r = int(u.radius * WORLD_SCALE)
        bar = pygame.Rect(cx - width // 2, cy - r - y_offset, width, 6)
        ratio = max(0.0, min(1.0, u.hp / max(1.0, u.max_hp)))
        self._draw_bar(s, bar, ratio, color if color is not None else (BLUE if u.team == 0 else RED if u.team == 1 else GOLD))
        sh = u.alive_shield(self.game.time) if self.game is not None else 0.0
        if sh > 0:
            sh_bar = pygame.Rect(bar.x, bar.y - 5, max(2, int(bar.w * min(1.0, sh / max(1.0, u.max_hp)))), 3)
            pygame.draw.rect(s, rgb("#D7F3FF"), sh_bar, border_radius=2)

    def _draw_minion(self, s: pygame.Surface, u) -> None:
        cx, cy = self._P(u.x, u.y)
        r = max(4, int(u.radius * WORLD_SCALE))
        col = rgb("#70B9FF" if u.team == 0 else "#FF8C82")
        pygame.draw.circle(s, rgb("#09151D"), (cx + 1, cy + 2), r + 2)
        pygame.draw.circle(s, col, (cx, cy), r)
        pygame.draw.circle(s, (255, 255, 255), (cx, cy), 2)
        if u.hp < u.max_hp:
            self._unit_hp_bar(s, u, max(18, r * 3), 8)

    def _draw_tower(self, s: pygame.Surface, u) -> None:
        cx, cy = self._P(u.x, u.y)
        col = rgb(BLUE if u.team == 0 else RED)
        dark = rgb(BLUE_DARK if u.team == 0 else RED_DARK)
        body = pygame.Rect(cx - 18, cy - 22, 36, 44)
        pygame.draw.rect(s, rgb("#0A1720"), body.inflate(8, 8), border_radius=8)
        pygame.draw.rect(s, dark, body, border_radius=5)
        pygame.draw.rect(s, col, body, 3, border_radius=5)
        for dx in (-13, 0, 13):
            notch = pygame.Rect(cx + dx - 5, cy - 32, 10, 12)
            pygame.draw.rect(s, col, notch, border_radius=2)
        pygame.draw.circle(s, (245, 250, 255), (cx, cy - 4), 5)
        self._unit_hp_bar(s, u, 50, 43, col)

    def _draw_core(self, s: pygame.Surface, g: Game, u=None) -> None:
        if u is None:
            return
        cx, cy = self._P(u.x, u.y)
        col = rgb(BLUE if u.team == 0 else RED)
        dark = rgb(BLUE_DARK if u.team == 0 else RED_DARK)
        is_open = g.core_open(u.team)
        r = 29
        # halo
        for rr, alpha in ((r + 13, 28), (r + 6, 45)):
            pygame.draw.circle(s, (*col[:3], alpha) if False else col, (cx, cy), rr, 2)
        diamond = [(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)]
        pygame.draw.polygon(s, rgb("#09151D"), [(x + 3, y + 4) for x, y in diamond])
        pygame.draw.polygon(s, dark if not is_open else col, diamond)
        pygame.draw.lines(s, rgb("#F4FBFF"), True, diamond, 3)
        pygame.draw.circle(s, rgb("#FFF3C4"), (cx, cy), 6)
        if not is_open:
            # shield arcs
            for k in range(4):
                a = math.radians(20 + k * 90)
                pygame.draw.arc(s, rgb("#A9D8F1"), (cx - r - 13, cy - r - 13, (r + 13) * 2, (r + 13) * 2), a, a + math.radians(40), 3)
        self._unit_hp_bar(s, u, 70, 36, col)
        self._draw_text(s, "核心", 13, "#E9F5FF", (cx, cy + r + 20), True, "center")

    def _draw_camp(self, s: pygame.Surface, u) -> None:
        cx, cy = self._P(u.x, u.y)
        for dx, dy, rr in ((-13, 5, 6), (0, -5, 8), (13, 5, 6)):
            pygame.draw.circle(s, rgb("#173B2C"), (cx + dx + 2, cy + dy + 3), rr + 2)
            pygame.draw.circle(s, rgb("#7CCE8D"), (cx + dx, cy + dy), rr)
            pygame.draw.circle(s, rgb("#DDF7DF"), (cx + dx, cy + dy), 2)
        self._unit_hp_bar(s, u, 42, 26, GREEN)

    def _draw_boss(self, s: pygame.Surface, u) -> None:
        cx, cy = self._P(u.x, u.y)
        r = 27
        diamond = [(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)]
        pygame.draw.polygon(s, rgb("#20150B"), [(x + 4, y + 5) for x, y in diamond])
        pygame.draw.polygon(s, rgb("#D9A23D"), diamond)
        pygame.draw.lines(s, rgb("#FFF0B5"), True, diamond, 3)
        pygame.draw.circle(s, rgb("#FFF8D4"), (cx, cy), 7)
        self._unit_hp_bar(s, u, 80, 38, GOLD)
        self._draw_text(s, "中央 Boss", 16, GOLD_LIGHT, (cx, cy - r - 32), True, "center")

    def _draw_hero(self, s: pygame.Surface, g: Game, h) -> None:
        cx, cy = self._P(h.x, h.y)
        team_col = rgb(BLUE if h.team == 0 else RED)
        r = 17
        # silhouette shadow
        pygame.draw.ellipse(s, rgb("#06121A"), (cx - 23, cy + 11, 46, 16))
        # Current-target selection for the human's basic attack uses GOLD.
        ring = team_col
        if g.human is h:
            ring = rgb(GOLD_LIGHT)
        pygame.draw.circle(s, rgb("#07131B"), (cx + 2, cy + 3), r + 5)
        pygame.draw.circle(s, ring, (cx, cy), r + 4)
        self._hero_emblem(s, cx, cy, r, h.key, ring=ring)
        # player marker
        if g.human is h:
            pygame.draw.polygon(s, rgb(GOLD_LIGHT), [(cx, cy - r - 17), (cx - 7, cy - r - 27), (cx + 7, cy - r - 27)])
        # root/silence marker
        if h.root_until > g.time:
            pygame.draw.arc(s, rgb("#D6C8A3"), (cx - r - 9, cy - r - 9, (r + 9) * 2, (r + 9) * 2), 0, math.pi * 2, 2)
        if h.silence_until > g.time:
            self._draw_text(s, "×", 18, "#BCD8EA", (cx + r + 10, cy - r - 8), True, "center")
        # HP + shield + level
        hp_rect = pygame.Rect(cx - 27, cy - r - 20, 54, 6)
        self._draw_bar(s, hp_rect, h.hp / max(1.0, h.max_hp), team_col)
        sh = h.alive_shield(g.time)
        if sh > 0:
            pygame.draw.rect(s, rgb("#D7F3FF"), pygame.Rect(hp_rect.x, hp_rect.y - 4, max(2, int(hp_rect.w * min(1.0, sh / h.max_hp))), 3), border_radius=2)
        self._draw_text(s, f"{h.name} Lv{h.level}", 14, "#EAF4FA" if h.team == 0 else "#FFE4DE", (cx, cy - r - 35), True, "center")
        # mirror marker
        if h.mirror_until > g.time and h.mirror_pos is not None:
            mx, my = self._P(*h.mirror_pos)
            pygame.draw.circle(s, rgb("#9DD8EF"), (mx, my), 13, 2)
            pygame.draw.circle(s, rgb("#DFF8FF"), (mx, my), 4)
        # revive timer
        if not h.alive and h.respawn_at > g.time:
            pass

    def _draw_beams_and_fx(self, s: pygame.Surface, g: Game) -> None:
        overlay = pygame.Surface(s.get_size(), pygame.SRCALPHA)
        for b in g.beams:
            a = max(0.0, min(1.0, b.ttl / 0.12))
            ax, ay = self._P(b.x1, b.y1)
            bx, by = self._P(b.x2, b.y2)
            pygame.draw.line(overlay, (*b.color, int(170 * a)), (ax, ay), (bx, by), 2)
        for f in g.fx:
            cx, cy = self._P(f.x, f.y)
            a = max(0.0, min(1.0, f.ttl / max(0.01, f.max_ttl)))
            rr = int(f.radius * WORLD_SCALE * (0.7 + 0.3 * (1 - a)))
            pygame.draw.circle(overlay, (*f.color, int(160 * a)), (cx, cy), max(4, rr), 2)
            if f.text:
                self._draw_alpha_text(overlay, f.text, 12, (*f.color, int(255 * a)), (cx, cy - rr - 8), True, "center")
        for particle in g.particles:
            px, py = self._P(particle.x, particle.y)
            a = max(0.0, min(1.0, particle.ttl / max(0.01, particle.max_ttl)))
            radius = max(1, int(round(particle.size * WORLD_SCALE * (0.45 + 0.55 * a))))
            pygame.draw.circle(overlay, (*particle.color, int(225 * a)), (px, py), radius)
        for floater in g.floaters:
            fx_x, fx_y = self._P(floater.x, floater.y)
            a = max(0.0, min(1.0, floater.ttl / max(0.01, floater.max_ttl)))
            self._draw_alpha_text(overlay, floater.text, floater.size, (*floater.color, int(255 * a)),
                                  (fx_x, fx_y), True, "center")
        s.blit(overlay, (0, 0))

    def _draw_hud(self, s: pygame.Surface, g: Game) -> None:
        # Top bar
        pygame.draw.rect(s, rgb("#0A1620"), pygame.Rect(0, 0, CANVAS_W, 46))
        pygame.draw.line(s, rgb("#36566A"), (0, 46), (CANVAS_W, 46), 2)
        # timer and boss status
        remain = max(0.0, g.match_duration - g.time)
        mm, ss = int(remain // 60), int(remain % 60)
        self._draw_text(s, f"{mm:02d}:{ss:02d}", 27, "#F6F7EA", (CANVAS_W // 2, 17), True, "center")
        if g.boss is not None and g.boss.alive:
            boss_text = f"Boss 已出现 · HP {int(g.boss.hp)}"
        else:
            next_time = next((t for t in g.boss_spawn_times if t > g.time), None)
            if next_time is None:
                boss_text = "Boss 已全部结束"
            else:
                b = int(next_time - g.time)
                boss_text = f"Boss {b // 60}:{b % 60:02d} 后出现"
        if g.practice:
            boss_text = "训练场 · " + boss_text
        elif g.blitz:
            boss_text = "极速对决 · " + boss_text
        elif g.difficulty != "standard":
            boss_text = f"{DIFFICULTY_LABELS[g.difficulty]}难度 · " + boss_text
        self._draw_text(s, boss_text, 13, GOLD_LIGHT if (g.boss and g.boss.alive) or g.practice or g.blitz else MUTED, (CANVAS_W // 2, 35), False, "center")
        # Left and right team blocks
        for team, sign in ((0, -1), (1, 1)):
            core = g.cores[team]
            base_x = 12 if team == 0 else CANVAS_W - 12 - 260
            col = BLUE if team == 0 else RED
            self._draw_text(s, "蓝方" if team == 0 else "红方", 18, col, (base_x, 4), True)
            self._draw_text(s, f"核心 {int(round(core.hp_ratio() * 100))}%", 14, MUTED, (base_x + 244, 6), False, "topright")
            bar = pygame.Rect(base_x, 23, 242, 8)
            self._draw_bar(s, bar, core.hp_ratio(), col)
            # two tower pips
            for j, lane in enumerate(("top", "bottom")):
                tower = g.towers[team][lane]
                px = base_x + j * 124
                txt = f"{'上' if lane == 'top' else '下'}塔 {'✓' if tower.alive else '×'}"
                self._draw_text(s, txt, 13, "#D7E8F2" if tower.alive else "#6B8494", (px, 33), False)
                self._draw_bar(s, pygame.Rect(px + 45, 35, 58, 4), tower.hp_ratio() if tower.alive else 0.0, col)
        # Bottom bar
        bottom = pygame.Rect(0, 646, CANVAS_W, 74)
        pygame.draw.rect(s, rgb("#0A1620"), bottom)
        pygame.draw.line(s, rgb("#36566A"), (0, 646), (CANVAS_W, 646), 2)
        h = g.human
        if h is None:
            return
        # Hero panel
        self._hero_emblem(s, 47, 684, 25, h.key)
        self._draw_text(s, f"{h.name} · {h.title}", 21, TEXT, (82, 651), True)
        can_buy = any(
            gear["id"] not in h.items
            and not any(branch["id"] in h.items for branch in GEAR_UPGRADES[gear["id"]])
            and h.gold + 1e-6 >= gear["cost"]
            for gear in GEAR
        )
        can_buy = can_buy or any(
            base_id in h.items and any(h.gold + 1e-6 >= branch["cost"] for branch in branches)
            for base_id, branches in GEAR_UPGRADES.items()
        )
        self._draw_text(s, f"金币 {int(h.gold)}", 14, GOLD if can_buy else GOLD_LIGHT, (322, 650), True, "topright")
        for i in range(6):
            slot = pygame.Rect(198 + i * 20, 667, 17, 14)
            if i < len(h.items):
                item = GEAR_BY_ID[h.items[i]]
                self._panel(s, slot, fill="#142936", outline=item.get("color", GOLD), radius=3, width=1)
                self._draw_text(s, item.get("glyph", "·"), 10, item.get("color", GOLD_LIGHT), slot.center, True, "center")
            else:
                self._panel(s, slot, fill="#0B1721", outline="#294657", radius=3, width=1)
        self._draw_text(s, f"Lv.{h.level}   K/D {h.kills}/{h.deaths}", 14, MUTED, (82, 681), False)
        self._draw_bar(s, pygame.Rect(196, 683, 116, 8), h.hp / max(1.0, h.max_hp), BLUE if h.team == 0 else RED)
        xp_ratio = 0.0 if h.level >= MAX_LEVEL else h.xp / max(1.0, h.xp_next())
        self._draw_bar(s, pygame.Rect(82, 702, 240, 4), xp_ratio, GOLD)
        # abilities
        skills = h.skills() if h.alive else [{"name": "倒下", "cooldown": 0, "rank": 0} for _ in range(3)]
        labels = ["普攻", skills[0]["name"], skills[1]["name"], skills[2]["name"]]
        for i in range(4):
            cx = 368 + i * 66
            cy = 682
            ready = (i == 0 or h.skill_cd[i - 1] <= 0) and not (i > 0 and h.silence_until > g.time)
            ring = rgb("#8AD5FF" if h.team == 0 else "#FFAAA0") if ready else rgb("#365568")
            pygame.draw.circle(s, rgb("#0B1923"), (cx, cy), 29)
            pygame.draw.circle(s, ring, (cx, cy), 29, 3)
            self._draw_text(s, KEY_HINT[i], 13, GOLD_LIGHT if ready else "#7E97A7", (cx - 23, cy - 25), True)
            if i > 0 and h.skill_cd[i - 1] > 0:
                self._draw_text(s, f"{h.skill_cd[i - 1]:.1f}", 22, "#C8DDE9", (cx, cy - 4), True, "center")
                self._draw_text(s, labels[i], 11, MUTED, (cx, cy + 17), False, "center")
            elif i == 0:
                self._draw_text(s, "攻击", 20, TEXT, (cx, cy - 4), True, "center")
                self._draw_text(s, "自动索敌", 10, MUTED, (cx, cy + 17), False, "center")
            else:
                self._draw_text(s, labels[i], 18, TEXT, (cx, cy - 4), True, "center")
                self._draw_text(s, "技 能", 10, MUTED, (cx, cy + 17), False, "center")
                rank = h.skill_ranks[i - 1]
                for j in range(3):
                    pip_col = rgb(GOLD) if j < rank else rgb("#3B5668")
                    pygame.draw.circle(s, pip_col, (cx - 9 + j * 9, cy + 32), 2)
        # upgrade points / respawn
        if not h.alive:
            wait = max(0.0, h.respawn_at - g.time)
            self._draw_text(s, f"重生 {wait:.1f}s", 15, "#FFB3AA", (322, 654), True, "topright")
        elif h.upgrade_points > 0:
            self._draw_text(s, f"升级点 {h.upgrade_points}", 14, GOLD_LIGHT, (322, 654), True, "topright")
        # Logs (right side)
        logs = g.log[-2:]
        y = 657
        for entry in logs:
            line = _clip_text(entry.text, self.F(15), 320)
            self._draw_text(s, line, 15, MUTED if entry is not logs[-1] else "#C6DAE7", (634, y), False)
            y += 23
        self._draw_text(s, "索敌：最大生命值 · START 暂停／商店", 12, "#7F9AAA", (944, 706), False, "midright")
        if g.announce and g.time <= g.announce_until:
            banner = pygame.Rect(285, 58, 390, 38)
            self._panel(s, banner, fill="#123040", outline=GOLD, radius=12, width=2)
            self._draw_text(s, _clip_text(g.announce, self.F(18), 360), 18, GOLD_LIGHT, banner.center, True, "center")
        if g.practice and g.human is not None and self.training_tasks:
            done = sum(1 for value in self.training_tasks.values() if value)
            all_done = done == len(self.training_tasks)
            panel = pygame.Rect(14, 56, 252, 176)
            self._panel(s, panel, fill="#0B1A24", outline=GREEN if all_done else LINE_BRIGHT, radius=12, width=2)
            header = "训练任务完成！" if all_done else f"训练任务 {done}/{len(self.training_tasks)}"
            self._draw_text(s, header, 17, GREEN if all_done else GOLD_LIGHT, (28, 66), True)
            labels = (
                ("move", "移动一段距离"),
                ("basic", "普攻攻击一次"),
                ("skill", "释放任意技能"),
                ("shop", "在暂停商店买装备"),
                ("upgrade", "选择一次技能升级"),
            )
            y = 94
            for key, label in labels:
                checked = bool(self.training_tasks.get(key, False))
                self._draw_text(s, "✓" if checked else "○", 15, GREEN if checked else "#6E8798", (28, y), True)
                self._draw_text(s, label, 15, "#BFD6E3" if checked else TEXT, (52, y), False)
                y += 23

    def _draw_tutorial_overlay(self) -> None:
        s = self.canvas
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 242))
        s.blit(shade, (0, 0))
        panel = pygame.Rect(90, 54, 780, 612)
        self._panel(s, panel, fill="#08151F", outline=LINE_BRIGHT, radius=24, width=2)
        pages = self._tutorial_pages()
        idx = self.tutorial_page % len(pages)
        title, lines = pages[idx]
        self._draw_text(s, "新手指南", 38, GOLD_LIGHT, (CANVAS_W // 2, 82), True, "center")
        self._draw_text(s, title, 27, TEXT, (CANVAS_W // 2, 140), True, "center")
        pygame.draw.line(s, rgb("#36566A"), (150, 184), (810, 184), 1)
        y = 208
        for line in lines:
            wrapped = _wrap_text(line, self.F(20), 664)
            for li, row in enumerate(wrapped):
                if li == 0:
                    self._draw_text(s, "·", 20, GOLD, (138, y), True)
                self._draw_text(s, row, 20, "#C9DCE8", (164, y), False)
                y += 29
            y += 9
        for i in range(len(pages)):
            col = GOLD if i == idx else "#314A5A"
            pygame.draw.circle(s, rgb(col), (CANVAS_W // 2 - (len(pages) - 1) * 10 + i * 20, 558), 4)
        if idx == len(pages) - 1:
            hint = "←／→ 翻页 · A 完成 · B 关闭"
        else:
            hint = "←／→ 翻页 · A 下一步 · B 关闭"
        self._draw_text(s, hint, 19, GOLD_LIGHT, (CANVAS_W // 2, 590), True, "center")
        self._draw_text(s, f"{idx + 1} / {len(pages)} · 随时可在标题画面按 Y 再次打开", 14, MUTED, (CANVAS_W // 2, 630), False, "center")

    def _draw_pause_overlay(self) -> None:
        s = self.canvas
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 222))
        s.blit(shade, (0, 0))
        panel = pygame.Rect(190, 120, 580, 470)
        self._panel(s, panel, fill="#0B1B26", outline=LINE_BRIGHT, radius=24, width=2)
        self._draw_text(s, "已暂停", 46, GOLD_LIGHT, (CANVAS_W // 2, 166), True, "center")
        self._draw_text(s, "对局已冻结。可打开装备商店、开关音效，或结束这局回到标题。", 19, MUTED, (CANVAS_W // 2, 222), False, "center")
        labels = ["继续游戏", "装备商店", f"音效：{'开' if self.audio.enabled else '关'}", "返回标题"]
        for i, (rect, label) in enumerate(zip(self._pause_button_rects(), labels)):
            selected = i == self.pause_selected
            self._panel(
                s, rect, fill="#1A3140" if selected else PANEL,
                outline=GOLD if selected else LINE_BRIGHT, radius=14, width=3 if selected else 2,
            )
            self._draw_text(s, label, 26, GOLD_LIGHT if selected else TEXT, rect.center, True, "center")
        self._draw_text(s, "方向键选择 · A 确认 · START 或 B 直接继续", 17, MUTED, (CANVAS_W // 2, 548), False, "center")

    def _draw_shop_overlay(self) -> None:
        s = self.canvas
        g = self.game
        assert g is not None and g.human is not None
        h = g.human
        if self.shop_upgrade_base is not None:
            self._draw_shop_branch_overlay()
            return
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 238))
        s.blit(shade, (0, 0))
        panel = pygame.Rect(54, 24, 852, 672)
        self._panel(s, panel, fill="#08141D", outline=LINE_BRIGHT, radius=24, width=2)
        self._draw_text(s, "装备商店", 38, GOLD_LIGHT, (CANVAS_W // 2, 58), True, "center")
        upgraded_count = sum(
            1 for branches in GEAR_UPGRADES.values() for branch in branches if branch["id"] in h.items
        )
        self._draw_text(
            s,
            f"{h.name} · 金币 {int(h.gold)} · 已购 {len(h.items)}/6 · 已进阶 {upgraded_count}/6 · 对局暂停中",
            18,
            MUTED,
            (CANVAS_W // 2, 99),
            False,
            "center",
        )
        rects = self._shop_card_rects()
        for i, (gear, rect) in enumerate(zip(GEAR, rects)):
            selected = i == self.shop_selected
            branches = GEAR_UPGRADES[gear["id"]]
            upgrade = next((branch for branch in branches if branch["id"] in h.items), None)
            base_owned = gear["id"] in h.items
            upgraded = upgrade is not None
            owned = base_owned or upgraded
            shown = upgrade if upgraded else gear
            affordable = h.gold + 1e-6 >= gear["cost"]
            can_upgrade = any(h.gold + 1e-6 >= branch["cost"] for branch in branches)
            fill = "#1A3140" if selected else PANEL
            edge = GOLD if selected else (GREEN if owned else LINE_BRIGHT)
            self._panel(s, rect, fill=fill, outline=edge, radius=14, width=3 if selected else 2)
            gx, gy = rect.x + 42, rect.y + 46
            pygame.draw.circle(s, rgb("#0B1923"), (gx, gy), 27)
            pygame.draw.circle(s, rgb(shown["color"]), (gx, gy), 27, 2)
            self._draw_text(s, shown["glyph"], 25, shown["color"], (gx, gy), True, "center")
            self._draw_text(s, shown["name"], 27, TEXT, (rect.x + 80, rect.y + 17), True)
            self._draw_text(s, shown["desc"], 17, "#BFD6E3", (rect.x + 80, rect.y + 56), False)
            if upgraded:
                status, status_col = "已进阶", GREEN
            elif base_owned:
                status, status_col = "可进阶", GREEN
            elif affordable:
                status, status_col = f"{gear['cost']} 金", GOLD_LIGHT
            else:
                status, status_col = f"{gear['cost']} 金", "#7E97A7"
            self._draw_text(s, status, 19, status_col, (rect.right - 16, rect.y + 18), True, "topright")
            if selected:
                if upgraded:
                    self._draw_text(s, "已达最高阶", 13, MUTED, (rect.x + 80, rect.y + 91), False)
                elif base_owned:
                    self._draw_text(s, "A 选择进阶分支", 13, GOLD_LIGHT if can_upgrade else "#B68D78", (rect.x + 80, rect.y + 91), False)
                elif affordable:
                    self._draw_text(s, "A 购买", 13, GOLD_LIGHT, (rect.x + 80, rect.y + 91), False)
                else:
                    self._draw_text(s, f"还差 {int(gear['cost'] - h.gold + 0.999)} 金", 13, "#B68D78", (rect.x + 80, rect.y + 91), False)
        self._draw_text(s, "方向键选择 · A 购买／进阶 · B 返回暂停选单", 18, GOLD_LIGHT, (CANVAS_W // 2, 644), True, "center")
        self._draw_text(s, "每件基础装备有两个进阶分支 · 只能二选一 · 买下立即生效 · 对局保持暂停", 15, MUTED, (CANVAS_W // 2, 674), False, "center")

    def _draw_shop_branch_overlay(self) -> None:
        s = self.canvas
        g = self.game
        assert g is not None and g.human is not None and self.shop_upgrade_base is not None
        h = g.human
        base = GEAR_BY_ID.get(self.shop_upgrade_base)
        branches = GEAR_UPGRADES.get(self.shop_upgrade_base)
        if base is None or branches is None:
            return
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 238))
        s.blit(shade, (0, 0))
        panel = pygame.Rect(54, 24, 852, 672)
        self._panel(s, panel, fill="#08141D", outline=LINE_BRIGHT, radius=24, width=2)
        self._draw_text(s, "选择进阶分支", 38, GOLD_LIGHT, (CANVAS_W // 2, 58), True, "center")
        self._draw_text(
            s,
            f"{base['name']} → 二选一 · 金币 {int(h.gold)} · 确认后原地替换为所选分支",
            18,
            MUTED,
            (CANVAS_W // 2, 99),
            False,
            "center",
        )
        for i, (branch, rect) in enumerate(zip(branches, self._shop_branch_rects())):
            selected = i == self.shop_upgrade_choice
            affordable = h.gold + 1e-6 >= branch["cost"]
            edge = GOLD if selected else LINE_BRIGHT
            self._panel(s, rect, fill="#1A3140" if selected else PANEL, outline=edge, radius=18, width=3 if selected else 2)
            self._draw_text(
                s, "方案 A" if i == 0 else "方案 B", 18,
                GOLD_LIGHT if selected else MUTED, (rect.x + 22, rect.y + 18), True,
            )
            self._draw_text(
                s, f"{base['glyph']} → {branch['glyph']}", 16, MUTED,
                (rect.right - 22, rect.y + 20), False, "topright",
            )
            gx, gy = rect.x + 64, rect.y + 102
            pygame.draw.circle(s, rgb("#0B1923"), (gx, gy), 36)
            pygame.draw.circle(s, rgb(branch["color"]), (gx, gy), 36, 3)
            self._draw_text(s, branch["glyph"], 32, branch["color"], (gx, gy), True, "center")
            self._draw_text(s, branch["name"], 33, TEXT, (rect.x + 118, rect.y + 60), True)
            self._draw_text(s, f"由「{base['name']}」进阶", 15, MUTED, (rect.x + 120, rect.y + 108), False)
            y = rect.y + 166
            for row in _wrap_text(branch["desc"], self.F(23), rect.w - 52):
                self._draw_text(s, row, 23, "#D6E7F1", (rect.x + 26, y), False)
                y += 31
            self._draw_text(
                s, f"{branch['cost']} 金", 24,
                GOLD_LIGHT if affordable else "#B68D78", (rect.x + 26, rect.y + 244), True,
            )
            if not affordable:
                short = int(branch["cost"] - h.gold + 0.999)
                self._draw_text(s, f"还差 {short} 金", 16, "#B68D78", (rect.right - 24, rect.y + 251), False, "topright")
            if selected:
                self._draw_text(s, "A 确认进阶", 17, GOLD_LIGHT if affordable else MUTED, (rect.x + 26, rect.y + 292), True)
            else:
                self._draw_text(s, "按方向键切换并比较两种路线", 15, MUTED, (rect.x + 26, rect.y + 294), False)
        self._draw_text(s, "←／→ 或十字键切换 · A 确认进阶 · B 返回装备列表", 18, GOLD_LIGHT, (CANVAS_W // 2, 602), True, "center")
        self._draw_text(s, "确认后消耗金币并替换原基础装备；同一件装备只能选择一种分支，不可更改", 15, MUTED, (CANVAS_W // 2, 636), False, "center")

    def _draw_upgrade_overlay(self) -> None:
        s = self.canvas
        g = self.game
        assert g is not None and g.human is not None and self.upgrade_options is not None
        h = g.human
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 232))
        s.blit(shade, (0, 0))
        # Clean header / footer strips so the paused battlefield never becomes
        # visual noise behind the menu text.
        pygame.draw.rect(s, rgb("#08121B"), pygame.Rect(0, 0, CANVAS_W, 127))
        pygame.draw.line(s, rgb("#36566A"), (0, 127), (CANVAS_W, 127), 2)
        pygame.draw.rect(s, rgb("#08121B"), pygame.Rect(0, 638, CANVAS_W, 82))
        pygame.draw.line(s, rgb("#36566A"), (0, 638), (CANVAS_W, 638), 2)
        self._draw_text(s, "技能升级", 42, GOLD_LIGHT, (CANVAS_W // 2, 38), True, "center")
        self._draw_text(s, f"{h.name} · 剩余 {h.upgrade_points} 个升级点 · 游戏暂停中", 20, MUTED, (CANVAS_W // 2, 88), False, "center")
        upgrade_hint = "方向键选择 · A 确认" if self.web else "方向键选择 · A 确认 · 点击卡片也可选择"
        self._draw_text(s, upgrade_hint, 16, MUTED, (CANVAS_W // 2, 116), False, "center")
        opts = self.upgrade_options
        rects = self._upgrade_card_rects()
        for i, (opt, rect) in enumerate(zip(opts, rects)):
            selected = i == self.upgrade_selected
            fill = "#1A3140" if selected else PANEL
            edge = GOLD if selected else LINE_BRIGHT
            self._panel(s, rect, fill=fill, outline=edge, radius=14, width=3 if selected else 2)
            tier = opt["tier"] + 1
            tag = "专属质变" if opt.get("signature") else ("质变" if opt["transforms"] else "升级")
            self._draw_text(s, f"{opt['skill_name']} · 第{tier}次{tag}", 18, GOLD_LIGHT if opt["transforms"] else MUTED, (rect.x + 16, rect.y + 12), True)
            self._draw_text(s, opt["name"], 30, TEXT, (rect.x + 16, rect.y + 42), True)
            for li, line in enumerate(_wrap_text(opt["desc"], self.F(15), rect.w - 26, 2)):
                self._draw_text(s, line, 15, "#BFD6E3", (rect.x + 16, rect.y + 84 + li * 20), False)
        # A reminder of the tier ladder.
        self._draw_text(s, "每个技能最多 3 次升级，第三次为质变；每个技能全部升满共需 9 点。", 16, MUTED, (CANVAS_W // 2, 672), False, "center")
        self._draw_text(s, "每次升级二选一 · 升级不会改变最大生命值 · 最大生命值决定自动索敌顺序", 15, "#7E9BAC", (CANVAS_W // 2, 697), False, "center")

    def _draw_result(self) -> None:
        s = self.canvas
        g = self.game
        assert g is not None
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 214))
        s.blit(shade, (0, 0))
        if g.winner is None:
            title = "平局"
            color = MUTED
            sub = "双方核心与门塔状态相同"
        else:
            title = "蓝方胜利" if g.winner == 0 else "红方胜利"
            color = BLUE if g.winner == 0 else RED
            if g.reason == "core":
                sub = "击破敌方核心"
            else:
                sub = f"{int(g.match_duration // 60)}:{int(g.match_duration % 60):02d} 时间到：核心耐久 → 两座门塔总耐久"
        self._draw_text(s, title, 64, color, (CANVAS_W // 2, 180), True, "center")
        self._draw_text(s, sub, 22, TEXT, (CANVAS_W // 2, 244), False, "center")
        # Summary cards
        for team, x in ((0, 120), (1, 516)):
            card = pygame.Rect(x, 300, 324, 212)
            self._panel(s, card, fill="#0E1C26", outline=COLOR_FOR_TEAM[team], radius=16, width=2)
            self._draw_text(s, "蓝方" if team == 0 else "红方", 24, COLOR_FOR_TEAM[team], (card.x + 18, card.y + 14), True)
            core = g.cores[team]
            self._draw_text(s, f"核心耐久 {int(round(core.hp_ratio() * 100))}%", 19, TEXT, (card.x + 18, card.y + 54), False)
            self._draw_bar(s, pygame.Rect(card.x + 18, card.y + 84, 288, 10), core.hp_ratio(), COLOR_FOR_TEAM[team])
            towers = g.towers[team]
            for j, lane in enumerate(("top", "bottom")):
                tw = towers[lane]
                yy = card.y + 110 + j * 28
                self._draw_text(s, f"{'上' if lane == 'top' else '下'}塔", 16, MUTED, (card.x + 18, yy), False)
                self._draw_bar(s, pygame.Rect(card.x + 66, yy + 6, 140, 8), tw.hp_ratio() if tw.alive else 0.0, COLOR_FOR_TEAM[team])
                self._draw_text(s, "存活" if tw.alive else "已毁", 14, TEXT if tw.alive else "#6E8798", (card.x + 218, yy), False)
        human = g.human
        if human is not None:
            self._panel(s, pygame.Rect(120, 520, 720, 28), fill="#0B1923", outline=LINE_BRIGHT, radius=12, width=1)
            self._draw_text(
                s,
                f"你 · 伤害 {int(human.damage_done)} · 击败 {human.kills} · 助攻 {human.assists} · 阵亡 {human.deaths} · 金币 {int(human.gold)} · 装备 {len(human.items)}/6",
                14,
                GOLD_LIGHT,
                (CANVAS_W // 2, 534),
                True,
                "center",
            )
        # buttons
        btn1 = pygame.Rect(286, 560, 186, 52)
        btn2 = pygame.Rect(488, 560, 186, 52)
        pygame.draw.rect(s, rgb("#08121B"), pygame.Rect(0, 634, CANVAS_W, 86))
        pygame.draw.line(s, rgb("#36566A"), (0, 634), (CANVAS_W, 634), 2)
        self._panel(s, btn1, fill="#173548", outline=GOLD, radius=14, width=2)
        self._panel(s, btn2, fill="#142530", outline=LINE_BRIGHT, radius=14, width=2)
        self._draw_text(s, "再来一局  A", 21, GOLD_LIGHT, btn1.center, True, "center")
        self._draw_text(s, "返回标题  B", 21, TEXT, btn2.center, True, "center")
        self._draw_text(
            s,
            f"难度 {DIFFICULTY_LABELS.get(g.difficulty, '标准')}{' · 训练场' if g.practice else (' · 极速对决' if g.blitz else '')} · 对局时间 {g.time:04.1f}s · X 查看全队数据",
            15,
            MUTED,
            (CANVAS_W // 2, 650),
            False,
            "center",
        )

    def _draw_scoreboard(self) -> None:
        s = self.canvas
        g = self.game
        assert g is not None
        shade = pygame.Surface((CANVAS_W, CANVAS_H), pygame.SRCALPHA)
        shade.fill((3, 9, 14, 228))
        s.blit(shade, (0, 0))
        self._draw_text(s, "全队数据", 54, GOLD_LIGHT, (CANVAS_W // 2, 64), True, "center")
        if g.winner is None:
            sub = "平局 · 双方核心与门塔状态相同"
        else:
            sub = f"{'蓝方' if g.winner == 0 else '红方'}胜利 · {'击破核心' if g.reason == 'core' else '时间到结算'}"
        self._draw_text(s, sub, 20, TEXT, (CANVAS_W // 2, 108), False, "center")
        mvp = max(g.heroes, key=lambda h: h.damage_done + h.kills * 500 + h.assists * 150)
        self._draw_text(
            s,
            f"MVP · {mvp.name} · 伤害 {int(mvp.damage_done)} · 击败 {mvp.kills} · 助攻 {mvp.assists}",
            17, GOLD_LIGHT, (CANVAS_W // 2, 140), True, "center",
        )
        columns = [("击败", 470), ("阵亡", 540), ("助攻", 610), ("伤害", 720), ("金币", 830)]
        self._draw_text(s, "英雄", 15, MUTED, (116, 178), False)
        for label, x in columns:
            self._draw_text(s, label, 15, MUTED, (x, 178), False, "center")
        y = 198
        for hero in g.heroes:
            row = pygame.Rect(70, y, 820, 50)
            is_human = hero is g.human
            team_col = COLOR_FOR_TEAM[hero.team]
            self._panel(s, row, fill="#163242" if is_human else "#0E1C26", outline=GOLD if is_human else LINE_BRIGHT,
                        radius=12, width=2 if is_human else 1)
            pygame.draw.circle(s, team_col, (92, y + 25), 10)
            self._draw_text(s, hero.name, 14, "#071018", (92, y + 25), True, "center")
            name = f"{hero.name} · {hero.title}" + ("  你" if is_human else "")
            self._draw_text(s, name, 19, TEXT, (116, y + 5), True)
            self._draw_text(s, f"Lv.{hero.level} · 装备 {len(hero.items)}/6", 13, MUTED, (116, y + 29), False)
            for value, x, col in (
                (str(hero.kills), 470, team_col),
                (str(hero.deaths), 540, TEXT),
                (str(hero.assists), 610, GOLD_LIGHT),
                (str(int(hero.damage_done)), 720, TEXT),
                (str(int(hero.gold)), 830, GOLD_LIGHT),
            ):
                self._draw_text(s, value, 20, col, (x, y + 25), True, "center")
            y += 58
        blue_kills = sum(h.kills for h in g.blue_heroes)
        red_kills = sum(h.kills for h in g.red_heroes)
        blue_damage = sum(h.damage_done for h in g.blue_heroes)
        red_damage = sum(h.damage_done for h in g.red_heroes)
        self._draw_text(
            s,
            f"蓝方：击败 {blue_kills} · 伤害 {int(blue_damage)}      红方：击败 {red_kills} · 伤害 {int(red_damage)}",
            16, MUTED, (CANVAS_W // 2, 564), False, "center",
        )
        pygame.draw.rect(s, rgb("#08121B"), pygame.Rect(0, 634, CANVAS_W, 86))
        pygame.draw.line(s, rgb("#36566A"), (0, 634), (CANVAS_W, 634), 2)
        self._draw_text(s, "X 返回战局总览 · A 再来一局 · B 返回标题", 19, GOLD_LIGHT, (CANVAS_W // 2, 654), True, "center")
        self._draw_text(s, "伤害统计包含对英雄、小兵、野怪、Boss 与建筑的实际结算", 14, MUTED, (CANVAS_W // 2, 682), False, "center")

    # ------------------------------------------------------------ presentation
    def present(self) -> None:
        win_w, win_h = self.window.get_size()
        scale = min(win_w / CANVAS_W, win_h / CANVAS_H)
        w, h = max(1, int(CANVAS_W * scale)), max(1, int(CANVAS_H * scale))
        x, y = (win_w - w) // 2, (win_h - h) // 2
        self.view_rect = pygame.Rect(x, y, w, h)
        self.window.fill(rgb("#03080C"))
        if (w, h) == (CANVAS_W, CANVAS_H):
            self.window.blit(self.canvas, (x, y))
        else:
            self.window.blit(pygame.transform.smoothscale(self.canvas, (w, h)), (x, y))
        pygame.display.flip()

    def _handle_pygame_event(self, event) -> None:
        if event.type == pygame.QUIT:
            self.running = False
        elif event.type == pygame.VIDEORESIZE:
            if not self.fullscreen:
                self.window = pygame.display.set_mode((max(480, event.w), max(360, event.h)), pygame.RESIZABLE)
        elif event.type == pygame.MOUSEBUTTONDOWN and event.button == 1:
            if self.view_rect.w > 0 and self.view_rect.h > 0:
                mx, my = event.pos
                if self.view_rect.collidepoint(mx, my):
                    self.pending_click = (
                        (mx - self.view_rect.x) / self.view_rect.w * CANVAS_W,
                        (my - self.view_rect.y) / self.view_rect.h * CANVAS_H,
                    )
        elif event.type == pygame.KEYDOWN and event.key == pygame.K_ESCAPE:
            if self.scene == "title":
                self.running = False
            elif self.scene == "draft":
                self.scene = "title"
            elif self.scene == "choose":
                self.scene = "title"

    def run(self) -> int:
        while self.running:
            dt = min(self.clock.tick(60) / 1000.0, 0.06)
            for event in pygame.event.get():
                self._handle_pygame_event(event)
            inp = self.poll_input(dt)
            self.handle_input(inp, dt)
            self.draw()
            self.present()
        pygame.quit()
        return 0


COLOR_FOR_TEAM = {0: rgb(BLUE), 1: rgb(RED)}


def run() -> int:
    app = App()
    return app.run()
