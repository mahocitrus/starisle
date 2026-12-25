"""Pure-Python match simulation for the Xianting prototype.

The module deliberately does not import pygame.  The UI polls and renders this
state, while tests can advance complete bot-vs-bot matches without a display.
"""

from __future__ import annotations

import math
import random
from copy import deepcopy
from dataclasses import dataclass, field

from .geometry import (
    BASE_CENTERS,
    BASE_HEAL_RADIUS,
    BOSS_POSITION,
    CAMP_POSITIONS,
    CORE_POSITIONS,
    LANE_HALF_WIDTH,
    SPAWN_POSITIONS,
    START_POSITIONS,
    TOWER_POSITIONS,
    WORLD_H,
    WORLD_W,
    NavGrid,
    clamp,
    collided_move,
    dist,
    is_walkable,
    lane_path,
    nearest_progress_on_path,
    nearest_walkable,
    normalize,
    path_length,
    point_at,
    quantize8,
    seg_distance,
)
from .heroes import GENERIC_UPGRADE_IDS, HEROES, HERO_ORDER, effective_skill, upgrade_options

MATCH_DURATION = 900.0
DIFFICULTY_LABELS = {"novice": "新兵", "standard": "标准", "veteran": "精锐"}
DIFFICULTY_SCALING = {
    "novice": (0.88, 0.86),   # enemy max HP, enemy damage
    "standard": (1.0, 1.0),
    "veteran": (1.12, 1.12),
}
BLITZ_DURATION = 480.0
BLITZ_BOSS_SPAWN_TIMES = (150.0, 300.0)
BLITZ_GOLD_MULT = 1.6
BLITZ_STRUCTURE_HP_MULT = 0.8
BLITZ_COOLDOWN_MULT = 0.75
RUNE_POSITIONS = ((780.0, 720.0), (1140.0, 720.0))
RUNE_RADIUS = 16.0
RUNE_PICKUP_RADIUS = 26.0
RUNE_RESPAWN = 55.0
RUNE_HEAL_PCT = 0.15
RUNE_SPEED_BUFF_PCT = 0.12
RUNE_SPEED_BUFF_DURATION = 4.0
FIRST_WAVE = 5.0
WAVE_INTERVAL = 20.0
BOSS_SPAWN_TIMES = (300.0, 600.0)
CAMP_INITIAL_SPAWN = 20.0
CAMP_RESPAWN = 45.0
MINION_XP = 14.0
XP_NEXT = (180.0, 270.0, 310.0, 290.0, 350.0)  # level 1->2 ... 5->6
MAX_LEVEL = 6
TOWER_HP = 1900.0
TOWER_DAMAGE = 48.0
TOWER_RANGE = 94.0
TOWER_INTERVAL = 0.95
TOWER_AGGRO_SECONDS = 2.5
CORE_HP = 3600.0
CAMP_HP = 360.0
CAMP_DAMAGE = 24.0
CAMP_RANGE = 38.0
CAMP_INTERVAL = 1.0
BOSS_HP = (2700.0, 3900.0)
BOSS_DAMAGE = (52.0, 70.0)
BOSS_RANGE = 88.0
BOSS_INTERVAL = 1.15
MINION_HP = 230.0
MINION_DAMAGE = 14.0
MINION_RANGE = 36.0
MINION_INTERVAL = 1.0
ARENA_SPEED_SCALE = 1.2
MINION_SPEED = 54.0 * ARENA_SPEED_SCALE
HERO_MAX_HP_GROWTH = 0.07
HERO_AD_GROWTH = 0.05
HUMAN_COLOR = (255, 255, 255)
PASSIVE_GOLD_RATE = 2.0

# Auto-purchased progression gear.  Every hero follows a role build order and
# buys the next affordable item; this gives lane last hits and takedowns a
# persistent payoff without adding a seventh control scheme to a handheld.
GEAR = (
    {"id": "edge", "name": "锋弦", "glyph": "锋", "color": "#F3B36A", "desc": "攻击 +14", "cost": 340, "attack": 14},
    {"id": "echo", "name": "回音", "glyph": "回", "color": "#87D7FF", "desc": "技能冷却 −10%", "cost": 400, "cdr": 0.10},
    {"id": "bulwark", "name": "铁壁", "glyph": "壁", "color": "#B1C7D1", "desc": "最大生命 +240", "cost": 400, "hp": 240},
    {"id": "haste", "name": "疾风", "glyph": "疾", "color": "#9CE7C8", "desc": "移动速度 +8%", "cost": 340, "speed_pct": 0.08},
    {"id": "leech", "name": "汲音", "glyph": "汲", "color": "#F08FB1", "desc": "伤害回复 8%", "cost": 440, "vamp": 0.08},
    {"id": "resonance", "name": "共鸣", "glyph": "鸣", "color": "#FFE59A", "desc": "攻击 +16，最大生命 +120", "cost": 540, "attack": 16, "hp": 120},
)
# Every basic item has two advanced branches.  Branch 0 is the pure-scaling
# form; branch 1 trades some raw power for a second useful stat, giving each
# purchase a real build decision instead of one linear upgrade.
GEAR_UPGRADES = {
    "edge": (
        {"id": "edge_plus", "base": "edge", "name": "破晓锋弦", "glyph": "破", "color": "#FFD479",
         "desc": "攻击 +30", "cost": 520, "attack": 30},
        {"id": "edge_vamp_plus", "base": "edge", "name": "饮羽锋弦", "glyph": "饮", "color": "#FFB08A",
         "desc": "攻击 +20，伤害回复 6%", "cost": 560, "attack": 20, "vamp": 0.06},
    ),
    "echo": (
        {"id": "echo_plus", "base": "echo", "name": "回响之心", "glyph": "响", "color": "#7BD9FF",
         "desc": "技能冷却 −18%，攻击 +8", "cost": 560, "cdr": 0.18, "attack": 8},
        {"id": "echo_swift_plus", "base": "echo", "name": "流音回响", "glyph": "流", "color": "#8AF0E4",
         "desc": "技能冷却 −12%，移动速度 +6%", "cost": 560, "cdr": 0.12, "speed_pct": 0.06},
    ),
    "bulwark": (
        {"id": "bulwark_plus", "base": "bulwark", "name": "玄铁壁垒", "glyph": "垒", "color": "#DCE8EE",
         "desc": "最大生命 +480", "cost": 560, "hp": 480},
        {"id": "bulwark_burn_plus", "base": "bulwark", "name": "炽刃壁垒", "glyph": "炽", "color": "#FFC08A",
         "desc": "最大生命 +320，攻击 +14", "cost": 560, "hp": 320, "attack": 14},
    ),
    "haste": (
        {"id": "haste_plus", "base": "haste", "name": "逐风靴", "glyph": "靴", "color": "#86F0CA",
         "desc": "移动速度 +14%", "cost": 520, "speed_pct": 0.14},
        {"id": "haste_cast_plus", "base": "haste", "name": "踏音靴", "glyph": "踏", "color": "#9BD8FF",
         "desc": "移动速度 +8%，技能冷却 −6%", "cost": 520, "speed_pct": 0.08, "cdr": 0.06},
    ),
    "leech": (
        {"id": "leech_plus", "base": "leech", "name": "血弦", "glyph": "血", "color": "#FF7FA9",
         "desc": "伤害回复 14%", "cost": 580, "vamp": 0.14},
        {"id": "leech_battle_plus", "base": "leech", "name": "战歌弦", "glyph": "歌", "color": "#FF9E8A",
         "desc": "伤害回复 8%，攻击 +12", "cost": 580, "vamp": 0.08, "attack": 12},
    ),
    "resonance": (
        {"id": "resonance_plus", "base": "resonance", "name": "万籁共鸣", "glyph": "籁", "color": "#FFE59A",
         "desc": "攻击 +28，最大生命 +260", "cost": 720, "attack": 28, "hp": 260},
        {"id": "resonance_guard_plus", "base": "resonance", "name": "回生共鸣", "glyph": "生", "color": "#B5EFC0",
         "desc": "最大生命 +380，技能冷却 −6%", "cost": 720, "hp": 380, "cdr": 0.06},
    ),
}
BASE_GEAR_IDS = frozenset(item["id"] for item in GEAR)
GEAR_BY_ID = {item["id"]: item for item in GEAR}
for _gear_branches in GEAR_UPGRADES.values():
    for _branch in _gear_branches:
        GEAR_BY_ID[_branch["id"]] = _branch
GEAR_ORDER = {
    "tank": ("bulwark", "edge", "haste", "echo", "leech", "resonance"),
    "damage": ("edge", "echo", "haste", "leech", "bulwark", "resonance"),
    "support": ("echo", "bulwark", "haste", "edge", "leech", "resonance"),
}

_NAV: NavGrid | None = None


def get_nav() -> NavGrid:
    global _NAV
    if _NAV is None:
        _NAV = NavGrid(24.0)
    return _NAV


def assign_roles(hero_keys: list[str], human_slot: int | None = None) -> list[str]:
    """Choose top / bottom / jungle for three heroes, without hard locking."""
    roles = ["top", "bottom", "jungle"]
    result: list[str | None] = [None] * len(hero_keys)
    if human_slot is not None and 0 <= human_slot < len(hero_keys):
        prefs = [r for r in HEROES[hero_keys[human_slot]]["positions"] if r in roles]
        result[human_slot] = prefs[0] if prefs else "top"
    for role in ("jungle", "top", "bottom"):
        if role in result:
            continue
        for i, key in enumerate(hero_keys):
            if result[i] is None and role in HEROES[key]["positions"]:
                result[i] = role
                break
    missing = [r for r in roles if r not in result]
    for i in range(len(hero_keys)):
        if result[i] is None:
            result[i] = missing.pop(0) if missing else "top"
    return [r or "top" for r in result]


def start_positions(team: int, role: str) -> tuple[float, float]:
    return START_POSITIONS[team][role]


class Unit:
    """Any targetable unit: hero, minion, tower, core, camp or boss."""

    _next_id = 1

    def __init__(
        self,
        team: int,
        kind: str,
        name: str,
        x: float,
        y: float,
        max_hp: float,
        radius: float = 10.0,
        attack_damage: float = 0.0,
        attack_range: float = 0.0,
        attack_interval: float = 1.0,
        move_speed: float = 0.0,
    ):
        self.id = Unit._next_id
        Unit._next_id += 1
        self.team = team
        self.kind = kind
        self.name = name
        self.x = float(x)
        self.y = float(y)
        self.radius = float(radius)
        self.max_hp = float(max_hp)
        self.hp = float(max_hp)
        self.alive = True
        self.attack_damage = float(attack_damage)
        self.attack_range = float(attack_range)
        self.attack_interval = float(attack_interval)
        self.attack_cd = 0.0
        self.move_speed = float(move_speed)
        self.shield = 0.0
        self.shield_until = -1.0
        self.slow_until = -1.0
        self.slow_pct = 0.0
        self.root_until = -1.0
        self.silence_until = -1.0
        self.speed_buff_until = -1.0
        self.speed_buff_pct = 0.0
        self.last_combat_time = -100.0
        self.home_x = self.x
        self.home_y = self.y

    @property
    def is_structure(self) -> bool:
        return self.kind in ("tower", "core")

    def hp_ratio(self) -> float:
        return max(0.0, self.hp) / max(1.0, self.max_hp)

    def alive_shield(self, time: float) -> float:
        return self.shield if self.shield > 0 and self.shield_until > time else 0.0


class Hero(Unit):
    def __init__(
        self,
        key: str,
        team: int,
        slot: int,
        lane_role: str,
        is_human: bool = False,
    ):
        data = HEROES[key]
        x, y = start_positions(team, lane_role)
        super().__init__(
            team,
            "hero",
            data["name"],
            x,
            y,
            float(data["max_hp"]),
            radius=9.0,
            attack_damage=float(data["attack_damage"]),
            attack_range=float(data["attack_range"]),
            attack_interval=float(data["attack_interval"]),
            move_speed=float(data["move_speed"]) * ARENA_SPEED_SCALE,
        )
        self.key = key
        self.title = data["title"]
        self.glyph = data["glyph"]
        self.color = data["color"]
        self.accent = data["accent"]
        self.role = data["role"]
        self.role_detail = data["role_detail"]
        self.human = is_human
        self.slot = slot
        self.lane_role = lane_role
        self.level = 1
        self.xp = 0.0
        self.base_max_hp = float(data["max_hp"])
        self.base_attack_damage = float(data["attack_damage"])
        self.skill_ranks = [0, 0, 0]
        self.skill_choices: list[list[int]] = [[], [], []]
        self.skill_cd = [0.0, 0.0, 0.0]
        self.upgrade_points = 0
        self.kills = 0
        self.deaths = 0
        self.assists = 0
        self.kill_streak = 0
        self.damage_done = 0.0
        self.respawn_at = 0.0
        self.gold = 0.0
        self.items: list[str] = []
        self.gear_ad = 0.0
        self.gear_hp = 0.0
        self.gear_cdr = 0.0
        self.gear_vamp = 0.0
        self.passive_ready_at = 0.0
        self.mirror_pos: tuple[float, float] | None = None
        self.mirror_until = 0.0
        self.auto_counter = 0
        # bot navigation scratch
        self.ai_path: list[tuple[float, float]] = []
        self.ai_goal: tuple[float, float] | None = None
        self.ai_path_time = -100.0
        self.ai_goal_mode = ""
        self.ai_stuck_time = 0.0

    def skills(self) -> list[dict]:
        return [
            effective_skill(self.key, i, self.skill_ranks, self.skill_choices)
            for i in range(3)
        ]

    def skill(self, index: int) -> dict:
        return effective_skill(self.key, index, self.skill_ranks, self.skill_choices)

    def xp_next(self) -> float:
        if self.level >= MAX_LEVEL:
            return 0.0
        return XP_NEXT[self.level - 1]


@dataclass
class LogEntry:
    time: float
    text: str


@dataclass
class Projectile:
    x: float
    y: float
    dx: float
    dy: float
    speed: float
    remaining: float
    width: float
    data: dict
    owner: Hero | None
    team: int
    delay: float = 0.0
    hit_ids: set[int] = field(default_factory=set)
    pulled_first: bool = False
    boomerang: bool = False
    origin: tuple[float, float] = (0.0, 0.0)
    travelled: float = 0.0
    max_range: float = 0.0
    returning: bool = False
    dead: bool = False


@dataclass
class PendingEffect:
    kind: str
    caster: Hero
    team: int
    dx: float
    dy: float
    data: dict
    delay: float


@dataclass
class Zone:
    shape: str
    x: float
    y: float
    radius: float
    team: int
    owner: Hero | None
    data: dict
    delay: float
    duration: float
    dx: float = 0.0
    dy: float = 0.0
    length: float = 0.0
    width: float = 0.0
    age: float = 0.0
    active_age: float = 0.0
    active: bool = False
    dead: bool = False
    tick_timer: float = 0.0
    root_done: bool = False
    triggered: bool = False


@dataclass
class BeamFX:
    x1: float
    y1: float
    x2: float
    y2: float
    color: tuple[int, int, int]
    ttl: float


@dataclass
class RingFX:
    x: float
    y: float
    radius: float
    color: tuple[int, int, int]
    ttl: float
    max_ttl: float
    text: str = ""


@dataclass
class Particle:
    x: float
    y: float
    vx: float
    vy: float
    ttl: float
    max_ttl: float
    color: tuple[int, int, int]
    size: float
    gravity: float = 0.0


@dataclass
class FloatingText:
    x: float
    y: float
    text: str
    color: tuple[int, int, int]
    ttl: float
    max_ttl: float
    size: int = 17
    vy: float = -34.0


class Game:
    def __init__(
        self,
        blue_keys: list[str],
        red_keys: list[str],
        human_slot: int | None = 0,
        seed: int = 1,
        difficulty: str = "standard",
        practice: bool = False,
        blitz: bool = False,
    ):
        self.rng = random.Random(seed)
        self.difficulty = difficulty if difficulty in DIFFICULTY_SCALING else "standard"
        self.practice = bool(practice)
        self.blitz = bool(blitz)
        self.match_duration = BLITZ_DURATION if self.blitz else MATCH_DURATION
        self.boss_spawn_times = BLITZ_BOSS_SPAWN_TIMES if self.blitz else BOSS_SPAWN_TIMES
        self.time = 0.0
        self.over = False
        self.winner: int | None = None
        self.reason = ""
        self.log: list[LogEntry] = []
        self.beams: list[BeamFX] = []
        self.fx: list[RingFX] = []
        self.particles: list[Particle] = []
        self.floaters: list[FloatingText] = []
        self.cues: list[str] = []
        self.announce = ""
        self.announce_until = 0.0
        self.shake = 0.0
        self.pending: list[PendingEffect] = []
        self.projectiles: list[Projectile] = []
        self.zones: list[Zone] = []
        self.units: list[Unit] = []
        self.heroes: list[Hero] = []
        self.nav = get_nav()
        self.next_wave = FIRST_WAVE
        self.wave_number = 0
        self.next_boss_idx = 0
        self.boss: Unit | None = None
        self.camp_slots: list[dict] = [
            {"unit": None, "respawn_at": CAMP_INITIAL_SPAWN, "pos": CAMP_POSITIONS[0]},
            {"unit": None, "respawn_at": CAMP_INITIAL_SPAWN, "pos": CAMP_POSITIONS[1]},
        ]
        self.runes: list[dict] = [{"pos": pos, "respawn_at": 0.0} for pos in RUNE_POSITIONS]
        self.towers: dict[int, dict[str, Unit]] = {0: {}, 1: {}}
        self.cores: dict[int, Unit] = {}
        self.blue_keys = list(blue_keys)
        self.red_keys = list(red_keys)
        self.human_slot = human_slot if human_slot is not None and 0 <= human_slot < len(blue_keys) else None
        blue_roles = assign_roles(blue_keys, self.human_slot)
        red_roles = assign_roles(red_keys, None)
        for team, keys, roles in ((0, blue_keys, blue_roles), (1, red_keys, red_roles)):
            for slot, (key, role) in enumerate(zip(keys, roles)):
                hero = Hero(key, team, slot, role, is_human=(team == 0 and slot == self.human_slot))
                self.heroes.append(hero)
        self.blue_heroes = [h for h in self.heroes if h.team == 0]
        self.red_heroes = [h for h in self.heroes if h.team == 1]
        hp_factor, damage_factor = DIFFICULTY_SCALING[self.difficulty]
        if hp_factor != 1.0 or damage_factor != 1.0:
            for h in self.red_heroes:
                h.base_max_hp *= hp_factor
                h.max_hp = float(h.max_hp) * hp_factor
                h.hp = h.max_hp
                h.base_attack_damage *= damage_factor
                h.attack_damage *= damage_factor
        self.human = self.blue_heroes[self.human_slot] if self.human_slot is not None else None
        self._create_structures()
        self.add_log("对局开始：蓝方 3 人对红方 3 人")
        boss_schedule = " 与 ".join(f"{int(t // 60)}:{int(t % 60):02d}" for t in self.boss_spawn_times)
        self.add_log(f"{boss_schedule} 中央 Boss 出现，击杀后全队各 +1 升级点")

    # ------------------------------------------------------------------ setup
    def _create_structures(self) -> None:
        for team in (0, 1):
            for lane in ("top", "bottom"):
                tx, ty = TOWER_POSITIONS[team][lane]
                tower = Unit(
                    team, "tower", f"{'蓝' if team == 0 else '红'}方门塔",
                    tx, ty, TOWER_HP * (BLITZ_STRUCTURE_HP_MULT if self.blitz else 1.0), radius=15.0, attack_damage=TOWER_DAMAGE,
                    attack_range=TOWER_RANGE, attack_interval=TOWER_INTERVAL,
                )
                tower.lane = lane
                tower.aggro_target = None
                tower.aggro_until = 0.0
                self.units.append(tower)
                self.towers[team][lane] = tower
            cx, cy = CORE_POSITIONS[team]
            core = Unit(team, "core", f"{'蓝' if team == 0 else '红'}方核心", cx, cy, CORE_HP * (BLITZ_STRUCTURE_HP_MULT if self.blitz else 1.0), radius=23.0)
            self.cores[team] = core
            self.units.append(core)

    # --------------------------------------------------------------- utilities
    def add_log(self, text: str) -> None:
        self.log.append(LogEntry(self.time, text))
        if len(self.log) > 40:
            self.log = self.log[-40:]

    def add_announcement(self, text: str, duration: float = 2.6) -> None:
        """A short, high-priority centre banner for objectives and fight results."""
        self.announce = text
        self.announce_until = self.time + duration

    def add_beam(self, ax: float, ay: float, bx: float, by: float, color: tuple[int, int, int], ttl: float = 0.12) -> None:
        self.beams.append(BeamFX(ax, ay, bx, by, color, ttl))
        if len(self.beams) > 80:
            self.beams = self.beams[-80:]

    def add_fx(self, x: float, y: float, radius: float, color: tuple[int, int, int], ttl: float = 0.35, text: str = "") -> None:
        self.fx.append(RingFX(x, y, radius, color, ttl, ttl, text))
        if len(self.fx) > 60:
            self.fx = self.fx[-60:]

    def cue(self, name: str) -> None:
        """Queue a sound/feedback cue for the UI without touching the mixer."""
        self.cues.append(name)
        if len(self.cues) > 160:
            del self.cues[:-160]

    def add_particles(self, x: float, y: float, color: tuple[int, int, int], count: int = 6,
                      speed: float = 120.0, ttl: float = 0.4, size: float = 3.0,
                      gravity: float = 0.0) -> None:
        for _ in range(max(0, count)):
            angle = self.rng.uniform(0.0, math.tau)
            magnitude = self.rng.uniform(speed * 0.35, speed)
            self.particles.append(Particle(
                x, y, math.cos(angle) * magnitude, math.sin(angle) * magnitude,
                ttl * self.rng.uniform(0.65, 1.15), ttl, color,
                size * self.rng.uniform(0.7, 1.25), gravity,
            ))
        if len(self.particles) > 260:
            del self.particles[:-260]

    def add_float(self, x: float, y: float, text: str, color: tuple[int, int, int],
                  ttl: float = 0.65, size: int = 17, vy: float = -34.0) -> None:
        self.floaters.append(FloatingText(x, y, text, color, ttl, ttl, size, vy))
        if len(self.floaters) > 48:
            del self.floaters[:-48]

    def add_shake(self, amount: float) -> None:
        self.shake = min(16.0, max(self.shake, float(amount)))

    def gain_gold(self, hero: Hero, amount: float) -> None:
        if amount <= 0 or hero is None:
            return
        hero.gold += amount
        self.auto_buy(hero)

    def auto_buy(self, hero: Hero) -> None:
        """Bots buy the next affordable item; the human chooses in the shop."""
        if hero is self.human:
            return
        order = GEAR_ORDER.get(hero.role, GEAR_ORDER["damage"])
        while len(hero.items) < len(GEAR):
            gear_id = next((candidate for candidate in order if candidate not in hero.items), None)
            if gear_id is None:
                return
            if not self.buy_gear(hero, gear_id):
                return
        # Once all six slots are filled, bots spend spare gold upgrading their
        # basic gear in role order, slightly preferring the utility branch for
        # tanks/supports and spreading choices across slots.
        for base_id in order:
            if base_id in hero.items:
                self.upgrade_gear(hero, base_id, self._bot_upgrade_choice(hero, base_id))

    def _bot_upgrade_choice(self, hero: Hero, base_id: str) -> int:
        order = GEAR_ORDER.get(hero.role, GEAR_ORDER["damage"])
        index = order.index(base_id) if base_id in order else 0
        role_bias = 1 if hero.role in ("tank", "support") else 0
        return (hero.slot + role_bias + index) % 2

    def upgrade_gear(self, hero: Hero, gear_id: str, choice_idx: int = 0) -> bool:
        """Upgrade one owned basic item into one of its two branches."""
        branches = GEAR_UPGRADES.get(gear_id)
        if branches is None or hero is None or gear_id not in hero.items:
            return False
        if choice_idx not in (0, 1) or any(branch["id"] in hero.items for branch in branches):
            return False
        upgrade = branches[choice_idx]
        if hero.gold + 1e-6 < upgrade["cost"]:
            return False
        old = GEAR_BY_ID[gear_id]
        hero.gold -= upgrade["cost"]
        index = hero.items.index(gear_id)
        hero.items[index] = upgrade["id"]
        attack = upgrade.get("attack", 0) - old.get("attack", 0)
        if attack:
            hero.gear_ad += attack
            hero.attack_damage += attack
        hp = upgrade.get("hp", 0) - old.get("hp", 0)
        if hp:
            hero.gear_hp += hp
            hero.max_hp += hp
            hero.hp = min(hero.max_hp, hero.hp + hp)
        old_speed = old.get("speed_pct", 0.0)
        new_speed = upgrade.get("speed_pct", 0.0)
        if old_speed != new_speed:
            hero.move_speed *= (1.0 + new_speed) / (1.0 + old_speed)
        cdr = upgrade.get("cdr", 0.0) - old.get("cdr", 0.0)
        if cdr:
            hero.gear_cdr = max(0.0, min(0.4, hero.gear_cdr + cdr))
        vamp = upgrade.get("vamp", 0.0) - old.get("vamp", 0.0)
        if vamp:
            hero.gear_vamp = max(0.0, hero.gear_vamp + vamp)
        if hero is self.human:
            self.add_log(f"{hero.name} 进阶 {upgrade['name']} · {upgrade['desc']}")
            self.add_float(hero.x, hero.y - 28, f"进阶 {upgrade['name']}", (255, 226, 140), ttl=0.9, size=13)
            self.add_particles(hero.x, hero.y, (255, 226, 140), 8, speed=100.0, ttl=0.5, size=2.7)
            self.cue("buy")
        return True

    def buy_gear(self, hero: Hero, gear_id: str) -> bool:
        """Buy one of the six items for gold; also used by the human shop."""
        if gear_id not in BASE_GEAR_IDS:
            return False
        item = GEAR_BY_ID.get(gear_id)
        if item is None or hero is None or gear_id in hero.items or len(hero.items) >= len(GEAR):
            return False
        if hero.gold + 1e-6 < item["cost"]:
            return False
        hero.gold -= item["cost"]
        hero.items.append(gear_id)
        if item.get("attack", 0):
            hero.gear_ad += item["attack"]
            hero.attack_damage += item["attack"]
        if item.get("hp", 0):
            hero.gear_hp += item["hp"]
            hero.max_hp += item["hp"]
            hero.hp += item["hp"]
        if item.get("speed_pct", 0):
            hero.move_speed *= 1.0 + item["speed_pct"]
        if item.get("cdr", 0):
            hero.gear_cdr = min(0.4, hero.gear_cdr + item["cdr"])
        if item.get("vamp", 0):
            hero.gear_vamp += item["vamp"]
        if hero is self.human:
            self.add_log(f"{hero.name} 购入 {item['name']} · {item['desc']}")
            self.add_float(hero.x, hero.y - 28, f"装备 {item['name']}", (255, 226, 140), ttl=0.9, size=13)
            self.add_particles(hero.x, hero.y, (255, 226, 140), 6, speed=90, ttl=0.45, size=2.5)
            self.cue("buy")
        return True

    def core_open(self, team: int) -> bool:
        return not any(t.alive for t in self.towers[team].values())

    def all_units(self) -> list[Unit]:
        return [u for u in self.heroes + self.units if u.alive]

    def is_targetable(self, unit: Unit) -> bool:
        if not unit.alive:
            return False
        if unit.kind == "core" and not self.core_open(unit.team):
            return False
        return True

    def enemy_core(self, team: int) -> Unit:
        return self.cores[1 - team]

    def _toward_enemy_core(self, hero: Hero) -> tuple[float, float]:
        core = self.enemy_core(hero.team)
        dx, dy = core.x - hero.x, core.y - hero.y
        if math.hypot(dx, dy) < 1e-6:
            return (1.0, 0.0) if hero.team == 0 else (-1.0, 0.0)
        return normalize(dx, dy)

    def _toward_own_core(self, hero: Hero) -> tuple[float, float]:
        core = self.cores[hero.team]
        dx, dy = core.x - hero.x, core.y - hero.y
        if math.hypot(dx, dy) < 1e-6:
            return (-1.0, 0.0) if hero.team == 0 else (1.0, 0.0)
        return normalize(dx, dy)

    # --------------------------------------------------------------- targeting
    def hero_target(self, hero: Hero, cast_range: float, include_structures: bool = True) -> Unit | None:
        """Highest max-HP enemy in range; enemy heroes first, then other units."""
        if not hero.alive:
            return None
        candidates: list[tuple[Unit, float]] = []
        limit = max(0.0, cast_range)
        for u in self.all_units():
            if u.team == hero.team:
                continue
            if not self.is_targetable(u):
                continue
            if not include_structures and u.is_structure:
                continue
            d = dist(hero.x, hero.y, u.x, u.y)
            if d <= limit + u.radius:
                candidates.append((u, d))
        if not candidates:
            return None
        heroes = [(u, d) for u, d in candidates if u.kind == "hero"]
        pool = heroes if heroes else candidates
        pool.sort(key=lambda t: (-t[0].max_hp, t[1], t[0].hp_ratio()))
        return pool[0][0]

    def _minion_target(self, minion: Unit) -> Unit | None:
        enemy_team = 1 - minion.team
        in_range: list[tuple[Unit, float]] = []
        for u in self.all_units():
            if u.team != enemy_team or not self.is_targetable(u):
                continue
            d = dist(minion.x, minion.y, u.x, u.y)
            if d <= minion.attack_range + u.radius:
                in_range.append((u, d))
        if not in_range:
            return None
        # Lane minions prefer opposing minions, then heroes, then structures.
        order = {"minion": 0, "hero": 1, "tower": 2, "core": 3}
        in_range.sort(key=lambda t: (order.get(t[0].kind, 5), t[1]))
        return in_range[0][0]

    def _tower_target(self, tower: Unit) -> Unit | None:
        enemy_team = 1 - tower.team
        aggro = getattr(tower, "aggro_target", None)
        if (
            aggro is not None
            and aggro.alive
            and aggro.team == enemy_team
            and getattr(tower, "aggro_until", 0.0) > self.time
            and dist(tower.x, tower.y, aggro.x, aggro.y) <= tower.attack_range + aggro.radius
        ):
            # A hero who attacks an allied hero in tower range draws the tower
            # for a few seconds, even while a minion wave is present.
            return aggro
        mins: list[tuple[Unit, float]] = []
        heroes: list[tuple[Unit, float]] = []
        for u in self.all_units():
            if u.team != enemy_team or not self.is_targetable(u) or u.kind not in ("minion", "hero"):
                continue
            d = dist(tower.x, tower.y, u.x, u.y)
            if d <= tower.attack_range + u.radius:
                (mins if u.kind == "minion" else heroes).append((u, d))
        if mins:
            mins.sort(key=lambda t: (-t[0].max_hp, t[1]))
            return mins[0][0]
        if heroes:
            heroes.sort(key=lambda t: (-t[0].max_hp, t[1], t[0].hp_ratio()))
            return heroes[0][0]
        return None

    def _neutral_target(self, unit: Unit) -> Unit | None:
        best: tuple[Unit, float] | None = None
        for u in self.all_units():
            if u.team < 0 or u.kind not in ("hero", "minion") or not self.is_targetable(u):
                continue
            d = dist(unit.x, unit.y, u.x, u.y)
            if d <= unit.attack_range + u.radius:
                if best is None or (u.max_hp, -d) > (best[0].max_hp, -best[1]):
                    best = (u, d)
        return best[0] if best else None

    # ---------------------------------------------------------------- damage
    def _mark_combat(self, hero: Hero | None) -> None:
        if hero is not None and hero.alive:
            hero.last_combat_time = self.time

    def deal_damage(self, target: Unit, amount: float, source_team: int, source: Unit | None = None) -> float:
        if amount <= 0 or not target.alive:
            return 0.0
        if target.kind == "core" and not self.core_open(target.team):
            return 0.0
        if self.practice and target.team == 0 and target.is_structure:
            return 0.0
        if isinstance(source, Hero) and source.key == "zhuo":
            amount *= 1.08
        applied = amount
        active_shield = target.alive_shield(self.time)
        if active_shield > 0:
            absorbed = min(active_shield, applied)
            target.shield -= absorbed
            applied -= absorbed
            if applied <= 0:
                self._mark_combat(source if isinstance(source, Hero) else None)
                if isinstance(target, Hero):
                    self._mark_combat(target)
                    self.add_particles(target.x, target.y, (190, 235, 255), 4, speed=100.0, ttl=0.24, size=2.0)
                    self.cue("hit_shield")
                return absorbed
        target.hp -= applied
        if isinstance(source, Hero):
            source.damage_done += applied
            self._mark_combat(source)
            if source.gear_vamp > 0 and target.kind in ("hero", "minion", "camp", "boss") and source.alive:
                heal = min(applied * source.gear_vamp, max(0.0, source.max_hp - source.hp))
                if heal > 0.0:
                    source.hp += heal
        if isinstance(target, Hero):
            self._mark_combat(target)
            if (
                target.key == "heng"
                and isinstance(source, Hero)
                and applied > 0
                and target.hp > 0
                and self.time >= target.passive_ready_at
            ):
                target.passive_ready_at = self.time + 4.0
                self._apply_speed_buff(target, 0.15, 1.5)
        if isinstance(source, Hero) and isinstance(target, Hero) and source.team != target.team:
            for tower in self.towers.get(target.team, {}).values():
                if tower.alive and dist(tower.x, tower.y, source.x, source.y) <= tower.attack_range + source.radius + 8.0:
                    tower.aggro_target = source
                    tower.aggro_until = self.time + TOWER_AGGRO_SECONDS
        if applied > 0:
            self._damage_feedback(target, applied, source)
        if target.hp <= 0:
            self.handle_death(target, source_team, source)
        return applied

    def _damage_feedback(self, target: Unit, applied: float, source: Unit | None) -> None:
        """Hit sparks, floating damage numbers and the cue for one landed hit."""
        amount = max(1, int(round(applied)))
        if target.kind == "hero":
            self.add_particles(target.x, target.y, (255, 229, 174), min(9, 3 + amount // 45),
                               speed=155.0, ttl=0.32, size=2.6)
            self.add_float(target.x, target.y - target.radius - 18, str(amount), (255, 234, 190),
                           ttl=0.55, size=11 if amount < 85 else 13)
            self.cue("hit_hero")
            if target is self.human:
                self.add_shake(min(5.0, 0.7 + amount * 0.035))
        elif target.kind in ("tower", "core"):
            self.add_particles(target.x, target.y, (255, 207, 122), 6 if target.kind == "core" else 3,
                               speed=135.0, ttl=0.34, size=2.4)
            if target.kind == "tower":
                self.add_float(target.x, target.y - 28, str(amount), (255, 218, 148), ttl=0.55, size=10)
            self.cue("hit_structure")
        elif target.kind == "boss":
            self.add_particles(target.x, target.y, (255, 214, 130), 3, speed=120.0, ttl=0.3, size=2.3)
            self.cue("hit_structure")
        elif isinstance(source, Hero) and target.kind in ("minion", "camp"):
            self.add_particles(target.x, target.y, (255, 226, 172), 2, speed=90.0, ttl=0.24, size=2.0)
            self.cue("hit_minion")

    def handle_death(self, target: Unit, killer_team: int, source: Unit | None) -> None:
        if not target.alive:
            return
        target.alive = False
        target.hp = 0.0
        victim_team = target.team
        if target.kind == "hero":
            assert isinstance(target, Hero)
            enemy_team = 1 - victim_team
            killer = source if isinstance(source, Hero) and source.team == enemy_team else None
            victim_streak = target.kill_streak
            target.kill_streak = 0
            target.deaths += 1
            target.respawn_at = self.time + clamp(4.0 + target.level * 0.5 + self.time / 180.0, 4.0, 10.0)
            target.shield = 0.0
            target.slow_until = -1.0
            target.root_until = -1.0
            target.silence_until = -1.0
            target.speed_buff_until = -1.0
            target.mirror_pos = None
            target.mirror_until = 0.0
            team_color = (130, 190, 255) if victim_team == 0 else (255, 135, 120)
            self.add_particles(target.x, target.y, team_color, 18, speed=220.0, ttl=0.7, size=3.4)
            self.add_particles(target.x, target.y, (255, 236, 190), 6, speed=130.0, ttl=0.45, size=2.4)
            self.add_fx(target.x, target.y, 48, team_color, 0.45)
            self.add_shake(6.0)
            self.cue("hero_down")
            if source is self.human:
                self.cue("kill_confirm")
            self.add_log(f"{target.name} 被击败")
            bounty = 0
            if killer is not None:
                killer.kills += 1
                killer.kill_streak += 1
                if victim_streak >= 3:
                    bounty = min(200, 50 * (victim_streak - 2))
                    self.add_log(f"{killer.name} 终结了 {target.name} 的 {victim_streak} 连杀 · 赏金 +{bounty} 金")
                    self.add_announcement(f"终结！{killer.name} 击败 {target.name} · 赏金 +{bounty} 金", 3.0)
                elif killer.kill_streak >= 3:
                    self.add_announcement(f"{'蓝' if killer.team == 0 else '红'}方 {killer.name} 达成 {killer.kill_streak} 连杀！", 2.8)
                else:
                    self.add_announcement(f"{'蓝' if killer.team == 0 else '红'}方击杀 · {killer.name} 击败了 {target.name}", 2.4)
            else:
                self.add_announcement(f"{'蓝' if victim_team == 0 else '红'}方 {target.name} 倒下了", 2.4)
            if enemy_team in (0, 1):
                if killer is not None:
                    self.gain_xp(killer, 95.0)
                    self.gain_gold(killer, 120.0 + bounty)
                for h in self.heroes:
                    if h.team == enemy_team and h is not killer and h.alive and dist(h.x, h.y, target.x, target.y) <= 190:
                        h.assists += 1
                        self.gain_xp(h, 45.0)
                        self.gain_gold(h, 50.0)
                if not isinstance(source, Hero) and enemy_team in (0, 1):
                    for h in self.heroes:
                        if h.team == enemy_team and h.alive:
                            h.assists += 1
                            self.gain_xp(h, 35.0)
                            self.gain_gold(h, 30.0)
            return
        if target.kind == "minion":
            enemy_team = 1 - victim_team
            nearby = [h for h in self.heroes if h.team == enemy_team and h.alive and dist(h.x, h.y, target.x, target.y) <= 140]
            if nearby:
                share = MINION_XP / len(nearby)
                for h in nearby:
                    self.gain_xp(h, share)
                    if h is not source:
                        self.gain_gold(h, 4.0)
            if isinstance(source, Hero) and source.team == enemy_team:
                self.gain_gold(source, 26.0)
                self.add_particles(target.x, target.y, (255, 226, 150), 2, speed=70.0, ttl=0.25, size=1.8)
            return
        if target.kind == "tower":
            enemy_team = 1 - victim_team
            self.add_log(f"{'蓝' if victim_team == 0 else '红'}方门塔倒塌")
            self.add_announcement(f"{'蓝' if victim_team == 0 else '红'}方门塔被摧毁", 2.8)
            self.add_particles(target.x, target.y, (255, 192, 104), 24, speed=240.0, ttl=0.8, size=4.0)
            self.add_particles(target.x, target.y, (255, 241, 200), 8, speed=150.0, ttl=0.55, size=2.8)
            self.add_fx(target.x, target.y, 70, (255, 210, 120), 0.55)
            self.add_shake(10.0)
            self.cue("tower_fall")
            for h in self.heroes:
                if h.team == enemy_team:
                    self.gain_xp(h, 55.0)
                    self.gain_gold(h, 75.0)
            if self.core_open(victim_team):
                self.add_log(f"{'蓝' if victim_team == 0 else '红'}方核心护盾解除")
                self.add_announcement(f"{'蓝' if victim_team == 0 else '红'}方核心护盾解除 · 可以攻击核心了", 3.0)
            return
        if target.kind == "core":
            self.add_log(f"{'蓝' if victim_team == 0 else '红'}方核心被摧毁")
            self.add_announcement(f"{'蓝' if victim_team == 0 else '红'}方核心被摧毁 · 对局结束", 3.0)
            self.add_particles(target.x, target.y, (255, 215, 135), 32, speed=280.0, ttl=1.0, size=4.5)
            self.add_particles(target.x, target.y, (255, 250, 230), 10, speed=170.0, ttl=0.7, size=3.0)
            self.add_shake(14.0)
            self.cue("core_down")
            self.finish(1 - victim_team, "core")
            return
        if target.kind == "camp":
            slot = getattr(target, "camp_slot", None)
            if slot is not None and 0 <= slot < len(self.camp_slots):
                self.camp_slots[slot]["respawn_at"] = self.time + CAMP_RESPAWN
            self.add_particles(target.x, target.y, (160, 235, 170), 9, speed=140.0, ttl=0.5, size=2.6)
            self.cue("camp_clear")
            if isinstance(source, Hero):
                self.gain_xp(source, 60.0)
                self.gain_gold(source, 35.0)
            else:
                enemy_team = 1 - target.team if target.team in (0, 1) else killer_team
                for h in self.heroes:
                    if h.team == enemy_team and h.alive and dist(h.x, h.y, target.x, target.y) <= 160:
                        self.gain_xp(h, 40.0)
                        self.gain_gold(h, 20.0)
            team = source.team if isinstance(source, Hero) else killer_team
            if team in (0, 1):
                for h in self.heroes:
                    if h.team == team and h.alive and (h is source or dist(h.x, h.y, target.x, target.y) <= 260.0):
                        self._apply_speed_buff(h, 0.12, 8.0)
                        h.hp = min(h.max_hp, h.hp + h.max_hp * 0.08)
                        self.add_particles(h.x, h.y, (160, 235, 170), 5, speed=90.0, ttl=0.5, size=2.2, gravity=-12.0)
                self.add_log("小野点已清理 · 附近队友短暂加速")
            return
        if target.kind == "boss":
            self.add_log(f"中央 Boss 被{'蓝' if killer_team == 0 else '红'}方击杀：全队 +1 升级点")
            self.add_announcement(f"{'蓝' if killer_team == 0 else '红'}方击杀中央 Boss · 全队 +1 升级点", 3.2)
            self.add_particles(target.x, target.y, (255, 210, 110), 26, speed=250.0, ttl=0.9, size=4.2)
            self.add_particles(target.x, target.y, (255, 246, 215), 8, speed=160.0, ttl=0.6, size=2.8)
            self.add_shake(8.0)
            self.cue("boss_down")
            for h in self.heroes:
                if h.team == killer_team:
                    h.upgrade_points += 1
                    self.gain_xp(h, 80.0)
                    self.gain_gold(h, 80.0)
                    if not h.human:
                        self.auto_spend(h)
                if h.team == killer_team:
                    self.add_fx(h.x, h.y, 30, (255, 210, 90), 0.5, "+1 升级点")
            return

    # --------------------------------------------------------- xp and upgrades
    def gain_xp(self, hero: Hero, amount: float) -> None:
        if amount <= 0 or hero.level >= MAX_LEVEL:
            if hero.level >= MAX_LEVEL:
                hero.xp = 0.0
            return
        hero.xp += amount
        while hero.level < MAX_LEVEL:
            need = XP_NEXT[hero.level - 1]
            if hero.xp < need:
                break
            hero.xp -= need
            old_max = hero.max_hp
            hero.level += 1
            hero.max_hp = round(hero.base_max_hp * (1 + HERO_MAX_HP_GROWTH * (hero.level - 1)) + hero.gear_hp)
            hero.attack_damage = hero.base_attack_damage * (1 + HERO_AD_GROWTH * (hero.level - 1)) + hero.gear_ad
            if hero.alive:
                hero.hp += hero.max_hp - old_max
            hero.upgrade_points += 1
            self.add_fx(hero.x, hero.y, 28, (140, 230, 255), 0.5, f"升级 Lv.{hero.level}")
            self.add_particles(hero.x, hero.y, (165, 238, 255), 10, speed=115.0, ttl=0.6, size=2.6, gravity=-14.0)
            self.cue("level_up")
            self.add_log(f"{hero.name} 升到 {hero.level} 级")
            if not hero.human:
                self.auto_spend(hero)
        if hero.level >= MAX_LEVEL:
            hero.xp = 0.0

    def auto_spend(self, hero: Hero) -> None:
        guard = 0
        while hero.upgrade_points > 0 and guard < 12:
            guard += 1
            idx = next((i for i in range(3) if hero.skill_ranks[i] < 3), None)
            if idx is None:
                hero.upgrade_points = 0
                break
            tier = hero.skill_ranks[idx]
            # deterministic but varied: alternate the two options per hero/skill/tier
            option_idx = (hero.slot + tier + idx) % 2
            self.apply_upgrade(hero, idx, option_idx)

    def available_upgrades(self, hero: Hero) -> list[dict]:
        options: list[dict] = []
        for idx in range(3):
            tier = hero.skill_ranks[idx]
            if tier >= 3:
                continue
            skill = HEROES[hero.key]["skills"][idx]
            for opt_idx, opt in enumerate(upgrade_options(hero.key, idx, tier)):
                options.append({
                    "skill_idx": idx,
                    "option_idx": opt_idx,
                    "tier": tier,
                    "skill_name": skill["name"],
                    "name": opt["name"],
                    "desc": opt["desc"],
                    "transforms": tier == 2,
                    "signature": tier == 2 and opt.get("id") not in GENERIC_UPGRADE_IDS,
                })
        return options

    def apply_upgrade(self, hero: Hero, skill_idx: int, option_idx: int) -> bool:
        tier = hero.skill_ranks[skill_idx]
        if tier >= 3 or option_idx not in (0, 1) or hero.upgrade_points <= 0:
            return False
        hero.skill_choices[skill_idx].append(option_idx)
        hero.skill_ranks[skill_idx] = tier + 1
        hero.upgrade_points -= 1
        self.add_fx(hero.x, hero.y, 25, (255, 220, 120), 0.45, "技能升级")
        if hero is self.human:
            self.add_particles(hero.x, hero.y, (255, 226, 140), 10, speed=120.0, ttl=0.55, size=2.6)
            self.cue("upgrade")
        return True

    # ------------------------------------------------------------- skill logic
    def _aim_direction(self, hero: Hero, target: Unit | None) -> tuple[float, float]:
        if target is not None:
            return normalize(target.x - hero.x, target.y - hero.y)
        return self._toward_enemy_core(hero)

    def _dash_hero(self, hero: Hero, dx: float, dy: float, distance: float, width: float, data: dict) -> list[Unit]:
        """Move along a fixed direction, stopping at walls.  Returns enemies hit."""
        if math.hypot(dx, dy) < 1e-6:
            return []
        dx, dy = normalize(dx, dy)
        step = 7.0
        moved = 0.0
        sx, sy = hero.x, hero.y
        hit_units: list[Unit] = []
        first_hero_pushed = False
        first_hero_stop = bool(data.get("stop_on_first_hero", False))
        while moved < distance:
            inc = min(step, distance - moved)
            nx, ny = hero.x + dx * inc, hero.y + dy * inc
            if not is_walkable(nx, ny):
                break
            oldx, oldy = hero.x, hero.y
            hero.x, hero.y = nx, ny
            moved += inc
            for u in self.all_units():
                if u.team == hero.team or not self.is_targetable(u) or u.id in [h.id for h in hit_units]:
                    continue
                if u.is_structure:
                    continue
                if seg_distance(u.x, u.y, oldx, oldy, hero.x, hero.y) <= width * 0.5 + u.radius:
                    hit_units.append(u)
                    if u.kind == "hero" and first_hero_stop:
                        # stop at the point nearest the hero; fine for prototype.
                        first_hero_stop = False
                        moved = distance
                        break
            if moved >= distance:
                break
        # Apply damage and displacement after movement.
        dmg = data.get("damage", 0.0)
        for u in hit_units:
            if dmg > 0:
                self.deal_damage(u, dmg, hero.team, hero)
            if u.kind == "hero" and not first_hero_pushed:
                kb = data.get("knockback_first", 0.0)
                if kb > 0 and u.alive:
                    self._displace(u, dx, dy, kb)
                first_hero_pushed = True
            for kind in ("slow",):
                if data.get(kind, 0) > 0:
                    self._apply_slow(u, data.get("slow", 0.0), data.get("slow_duration", 0.0))
        return hit_units

    def _displace(self, unit: Unit, dx: float, dy: float, distance: float) -> None:
        if distance <= 0 or not unit.alive or unit.is_structure or unit.kind in ("boss",):
            return
        dx, dy = normalize(dx, dy)
        if math.hypot(dx, dy) < 1e-6:
            return
        steps = max(1, int(distance / 4.0))
        step = distance / steps
        for _ in range(steps):
            nx, ny = unit.x + dx * step, unit.y + dy * step
            if not is_walkable(nx, ny):
                break
            unit.x, unit.y = nx, ny

    def _apply_slow(self, unit: Unit, pct: float, duration: float) -> None:
        if not unit.alive or pct <= 0 or duration <= 0 or unit.is_structure:
            return
        until = self.time + duration
        if pct >= unit.slow_pct or until >= unit.slow_until:
            unit.slow_pct = max(unit.slow_pct if unit.slow_until > self.time else 0.0, pct)
            unit.slow_until = max(unit.slow_until, until)

    def _apply_root(self, unit: Unit, duration: float) -> None:
        if not unit.alive or duration <= 0 or unit.is_structure or unit.kind == "boss":
            return
        unit.root_until = max(unit.root_until, self.time + duration)

    def _apply_shield(self, unit: Unit, amount: float, duration: float) -> None:
        if not unit.alive or amount <= 0:
            return
        unit.shield = max(unit.shield if unit.shield_until > self.time else 0.0, amount)
        unit.shield_until = max(unit.shield_until, self.time + max(0.1, duration))

    def _apply_speed_buff(self, unit: Unit, pct: float, duration: float) -> None:
        if not unit.alive or pct <= 0 or duration <= 0:
            return
        unit.speed_buff_pct = max(unit.speed_buff_pct if unit.speed_buff_until > self.time else 0.0, pct)
        unit.speed_buff_until = max(unit.speed_buff_until, self.time + duration)

    def _team_aura(self, hero: Hero, data: dict, include_team: bool = True) -> None:
        radius = data.get("radius", 80.0)
        targets = [h for h in self.heroes if h.alive and h.team == hero.team and dist(h.x, h.y, hero.x, hero.y) <= radius] if include_team else [hero]
        if hero not in targets:
            targets.append(hero)
        for h in targets:
            if data.get("heal", 0) > 0:
                heal = data["heal"] * (0.5 if h is not hero else 1.0)
                if hero.key == "luo":
                    heal *= 1.20
                h.hp = min(h.max_hp, h.hp + heal)
            if data.get("shield", 0) > 0:
                amount = data["shield"] * (0.65 if h is not hero else 1.0)
                if hero.key == "luo":
                    amount *= 1.20
                self._apply_shield(h, amount, data.get("shield_duration", 2.0))
            if data.get("speed_buff_pct", 0) > 0 and (h is hero or data.get("team_share")):
                self._apply_speed_buff(h, data["speed_buff_pct"] * (0.8 if h is not hero else 1.0), data.get("speed_buff_duration", 1.5))
            if hero.key == "che":
                h.slow_until = -1.0
                h.slow_pct = 0.0
        self.add_fx(hero.x, hero.y, radius, (140, 235, 220), 0.45, "护盾" if data.get("shield", 0) > 0 else "回复")
        self.add_particles(hero.x, hero.y, (150, 240, 222), 9, speed=95.0, ttl=0.5, size=2.2, gravity=-16.0)
        self.cue("heal" if data.get("heal", 0) > 0 else "shield")

    def _apply_zone_burst(self, z: Zone) -> None:
        data = z.data
        dmg = data.get("damage", 0.0)
        slow = data.get("slow", 0.0)
        slow_d = data.get("slow_duration", 0.0)
        root = data.get("root_duration", 0.0)
        for u in list(self.all_units()):
            if u.kind == "hero" and u.team == z.team:
                continue
            if u.team != -1 and u.team == z.team:
                continue
            if u.team >= 0 and u.team == z.team:
                continue
            if not self.is_targetable(u):
                continue
            d = dist(u.x, u.y, z.x, z.y)
            if d <= z.radius + u.radius * 0.25:
                if dmg > 0:
                    self.deal_damage(u, dmg, z.team, z.owner)
                if slow > 0:
                    self._apply_slow(u, slow, slow_d)
                if root > 0:
                    self._apply_root(u, root)
        r = min(100.0, z.radius * 0.55)
        self.add_fx(z.x, z.y, z.radius, (255, 185, 90), 0.35)

    def cast_skill(self, hero: Hero, idx: int) -> bool:
        if not hero.alive or idx not in (0, 1, 2):
            return False
        if hero.silence_until > self.time:
            return False
        skill = hero.skill(idx)
        shape = skill["shape"]
        # Mirror return is a free recast on the same skill button.
        if shape == "mirror_dash" and hero.mirror_until > self.time and hero.mirror_pos is not None:
            mx, my = hero.mirror_pos
            if is_walkable(mx, my):
                hero.x, hero.y = mx, my
            hero.mirror_pos = None
            hero.mirror_until = 0.0
            self.add_fx(hero.x, hero.y, 30, (190, 225, 255), 0.35)
            self.add_particles(hero.x, hero.y, (190, 225, 255), 8, speed=120.0, ttl=0.35, size=2.3)
            self.cue("cast_mirror_dash")
            self._apply_shield(hero, 50.0, 2.0)
            return True
        if hero.skill_cd[idx] > 0:
            return False
        cast_range = skill.get("cast_range", 0.0)
        target: Unit | None = None
        if shape == "single":
            target = self.hero_target(hero, cast_range)
            if target is None:
                return False
        elif shape == "dash":
            if skill.get("dash_mode") == "away":
                target = self.hero_target(hero, 240.0)
            else:
                target = self.hero_target(hero, cast_range)
        elif shape == "self_aoe":
            target = None
        elif shape == "self_buff":
            target = None
        elif shape == "mirror_dash":
            target = self.hero_target(hero, cast_range)
        else:
            target = self.hero_target(hero, cast_range)
        # Set cooldown before scheduling delayed effects.
        cooldown_mult = BLITZ_COOLDOWN_MULT if self.blitz else 1.0
        hero.skill_cd[idx] = float(skill.get("cooldown", 5.0)) * (1.0 - hero.gear_cdr) * cooldown_mult
        self.cue("cast_" + shape)
        if hero.key == "lan":
            self._apply_speed_buff(hero, 0.12, 1.0)

        if shape == "cone":
            dx, dy = self._aim_direction(hero, target)
            delay = float(skill.get("delay", 0.2))
            hits = max(1, int(skill.get("hits", 1)))
            interval = float(skill.get("hit_interval", 0.22))
            for k in range(hits):
                self.pending.append(PendingEffect("cone", hero, hero.team, dx, dy, deepcopy(skill), delay + k * interval))
            return True

        if shape == "line" or shape == "boomerang":
            dx, dy = self._aim_direction(hero, target)
            speed = float(skill.get("speed", 600.0))
            range_ = float(skill.get("range", 160.0))
            width = float(skill.get("width", 20.0))
            delay = float(skill.get("delay", 0.0))
            if shape == "boomerang":
                proj = Projectile(
                    hero.x, hero.y, dx, dy, speed, range_, width, deepcopy(skill), hero, hero.team,
                    delay=delay, boomerang=True, origin=(hero.x, hero.y), max_range=range_,
                )
                self.projectiles.append(proj)
            else:
                self.projectiles.append(Projectile(
                    hero.x, hero.y, dx, dy, speed, range_, width, deepcopy(skill), hero, hero.team, delay=delay,
                ))
            return True

        if shape == "zone":
            if target is not None:
                cx, cy = target.x, target.y
            else:
                dx, dy = self._toward_enemy_core(hero)
                reach = float(skill.get("cast_range", 150.0) or 150.0)
                cx, cy = hero.x + dx * reach, hero.y + dy * reach
            zone = Zone(
                "circle", cx, cy, float(skill.get("radius", 60.0)), hero.team, hero,
                deepcopy(skill), float(skill.get("delay", 0.35)),
                float(skill.get("zone_duration", 0.0)),
            )
            self.zones.append(zone)
            return True

        if shape == "line_zone":
            dx, dy = self._aim_direction(hero, target)
            zone = Zone(
                "line", hero.x, hero.y, 0.0, hero.team, hero, deepcopy(skill),
                float(skill.get("delay", 0.25)), float(skill.get("zone_duration", 2.0)),
                dx=dx, dy=dy, length=float(skill.get("length", 160.0)), width=float(skill.get("width", 32.0)),
            )
            self.zones.append(zone)
            return True

        if shape == "dash":
            if skill.get("dash_mode") == "away":
                if target is not None:
                    dx, dy = normalize(hero.x - target.x, hero.y - target.y)
                else:
                    dx, dy = self._toward_own_core(hero)
            else:
                dx, dy = self._aim_direction(hero, target)
            self._dash_hero(hero, dx, dy, float(skill.get("distance", 100.0)), float(skill.get("width", 42.0)), skill)
            if skill.get("speed_buff_pct", 0) > 0:
                self._apply_speed_buff(hero, skill["speed_buff_pct"], skill.get("speed_buff_duration", 1.0))
            self.add_fx(hero.x, hero.y, 18, (170, 225, 255), 0.25)
            return True

        if shape == "mirror_dash":
            dx, dy = self._aim_direction(hero, target)
            oldx, oldy = hero.x, hero.y
            self._dash_hero(hero, dx, dy, float(skill.get("distance", 95.0)), 20.0, {})
            hero.mirror_pos = (oldx, oldy)
            hero.mirror_until = self.time + float(skill.get("recast_window", 3.0))
            self.add_fx(oldx, oldy, 16, (200, 220, 255), 0.3)
            self._apply_shield(hero, 50.0, 2.0)
            return True

        if shape == "self_aoe":
            if skill.get("self_heal", 0) > 0:
                hero.hp = min(hero.max_hp, hero.hp + skill["self_heal"])
                self.add_fx(hero.x, hero.y, 30, (170, 255, 220), 0.4)
            if skill.get("shield", 0) > 0:
                self._apply_shield(hero, skill["shield"], skill.get("shield_duration", 2.0))
            if skill.get("speed_buff_pct", 0) > 0:
                self._apply_speed_buff(hero, skill["speed_buff_pct"], skill.get("speed_buff_duration", 1.0))
            self.pending.append(PendingEffect("self_aoe", hero, hero.team, 0.0, 0.0, deepcopy(skill), float(skill.get("delay", 0.3))))
            return True

        if shape == "self_buff":
            if skill.get("shield", 0) > 0 or skill.get("heal", 0) > 0 or skill.get("speed_buff_pct", 0) > 0:
                self._team_aura(hero, skill, include_team=bool(skill.get("team_share", False)))
            elif skill.get("radius", 0) > 0 and skill.get("zone_duration", 0) > 0:
                # shield only for self while a separate zone (护律) is created below
                if skill.get("shield", 0) > 0:
                    self._apply_shield(hero, skill["shield"], skill.get("shield_duration", 2.0))
            if skill.get("shield", 0) > 0 and not skill.get("team_share", False) and (skill.get("heal", 0) <= 0 and skill.get("speed_buff_pct", 0) <= 0):
                self._apply_shield(hero, skill["shield"], skill.get("shield_duration", 2.0))
            if skill.get("zone_duration", 0) > 0 and (skill.get("zone_slow", 0) > 0 or skill.get("zone_silence", False) or skill.get("zone_damage", 0) > 0):
                z = Zone(
                    "circle", hero.x, hero.y, float(skill.get("radius", 80.0)), hero.team, hero,
                    deepcopy(skill), float(skill.get("delay", 0.2)), float(skill.get("zone_duration", 1.0)),
                )
                self.zones.append(z)
            self.add_fx(hero.x, hero.y, 24, (150, 235, 220), 0.35)
            return True

        if shape == "single":
            assert target is not None
            dmg = float(skill.get("damage", 60.0))
            bonus = float(skill.get("execute_bonus", 0.0))
            if bonus > 0:
                dmg *= 1.0 + bonus * (1.0 - target.hp_ratio())
            if skill.get("dash_to_target"):
                tx, ty = target.x, target.y
                stop_distance = target.radius + hero.radius + 8.0
                dx, dy = normalize(tx - hero.x, ty - hero.y)
                for _ in range(60):
                    d = dist(hero.x, hero.y, tx, ty)
                    if d <= stop_distance:
                        break
                    nx, ny = hero.x + dx * 6.0, hero.y + dy * 6.0
                    if not is_walkable(nx, ny):
                        break
                    hero.x, hero.y = nx, ny
            self.add_beam(hero.x, hero.y, target.x, target.y, (235, 235, 255), 0.16)
            self.deal_damage(target, dmg, hero.team, hero)
            if skill.get("backstep", 0) > 0:
                dx, dy = normalize(hero.x - target.x, hero.y - target.y)
                self._dash_hero(hero, dx, dy, float(skill["backstep"]), 8.0, {})
                self._apply_speed_buff(hero, 0.15, 0.8)
            return True

        return False

    # ---------------------------------------------------------- unit updates
    def _attack_with_unit(self, unit: Unit, target: Unit) -> None:
        if unit.attack_cd > 0 or not target.alive:
            return
        unit.attack_cd = unit.attack_interval
        color = (115, 190, 255) if unit.team == 0 else (255, 125, 115) if unit.team == 1 else (230, 200, 120)
        self.add_beam(unit.x, unit.y, target.x, target.y, color, 0.11)
        self.deal_damage(target, unit.attack_damage, unit.team if unit.team in (0, 1) else -1, unit)

    def hero_basic_attack(self, hero: Hero) -> bool:
        if not hero.alive or hero.attack_cd > 0:
            return False
        target = self.hero_target(hero, hero.attack_range)
        if target is None:
            return False
        hero.attack_cd = hero.attack_interval
        self.cue("basic")
        color = (220, 240, 255) if hero.team == 0 else (255, 205, 195)
        self.add_beam(hero.x, hero.y, target.x, target.y, color, 0.12)
        damage = hero.attack_damage
        if hero.key == "cen" and dist(hero.x, hero.y, target.x, target.y) > 140.0:
            damage *= 1.15
        if hero.key == "ya" and target.kind == "hero" and target.hp_ratio() < 0.4:
            damage *= 1.20
        self.deal_damage(target, damage, hero.team, hero)
        if hero.key == "pan" and self.time >= hero.passive_ready_at and target.alive:
            hero.passive_ready_at = self.time + 8.0
            self.add_fx(target.x, target.y, 26, (255, 210, 130), 0.35, "余震")
            self.deal_damage(target, target.max_hp * 0.06, hero.team, hero)
            self._apply_slow(target, 0.25, 1.0)
        if hero.key == "zheng":
            for i in range(3):
                hero.skill_cd[i] = max(0.0, hero.skill_cd[i] - 0.35)
        return True

    def update_towers(self) -> None:
        for team in (0, 1):
            for tower in self.towers[team].values():
                if not tower.alive:
                    continue
                target = self._tower_target(tower)
                if target is not None:
                    self._attack_with_unit(tower, target)

    def _spawn_wave(self) -> None:
        self.wave_number += 1
        for team in (0, 1):
            for lane in ("top", "bottom"):
                path = lane_path(team, lane)
                total = path_length(path)
                for i in range(3):
                    s = 20.0 + i * 15.0
                    x, y = point_at(path, s)
                    unit = Unit(
                        team, "minion", "小兵", x, y, MINION_HP, radius=7.0,
                        attack_damage=MINION_DAMAGE, attack_range=MINION_RANGE,
                        attack_interval=MINION_INTERVAL, move_speed=MINION_SPEED,
                    )
                    unit.lane_path = path
                    unit.lane_progress = s
                    unit.lane_total = total
                    self.units.append(unit)

    def _maybe_spawn_camps(self) -> None:
        for i, slot in enumerate(self.camp_slots):
            unit = slot["unit"]
            if (unit is None or not unit.alive) and self.time >= slot["respawn_at"]:
                x, y = slot["pos"]
                camp = Unit(-1, "camp", "小野怪", x, y, CAMP_HP, radius=16.0, attack_damage=CAMP_DAMAGE, attack_range=CAMP_RANGE, attack_interval=CAMP_INTERVAL)
                camp.camp_slot = i
                self.units.append(camp)
                slot["unit"] = camp

    def _spawn_boss(self, idx: int) -> None:
        x, y = BOSS_POSITION
        hp = BOSS_HP[idx]
        dmg = BOSS_DAMAGE[idx]
        boss = Unit(-1, "boss", "中央 Boss", x, y, hp, radius=25.0, attack_damage=dmg, attack_range=BOSS_RANGE, attack_interval=BOSS_INTERVAL)
        self.units.append(boss)
        self.boss = boss
        self.add_particles(x, y, (255, 198, 106), 20, speed=190.0, ttl=0.8, size=3.4)
        self.add_particles(x, y, (255, 242, 210), 8, speed=120.0, ttl=0.55, size=2.4, gravity=-16.0)
        self.add_shake(6.0)
        self.cue("boss_spawn")
        spawn_time = self.boss_spawn_times[idx] if idx < len(self.boss_spawn_times) else self.time
        self.add_log(f"{int(spawn_time // 60)}:{int(spawn_time % 60):02d} 中央 Boss 已出现，击杀后全队每人 +1 升级点")
        self.add_announcement("中央 Boss 降临 · 击杀后全队 +1 升级点", 3.2)

    def _maybe_spawn_boss(self) -> None:
        while self.next_boss_idx < len(self.boss_spawn_times) and self.time >= self.boss_spawn_times[self.next_boss_idx]:
            idx = self.next_boss_idx
            self.next_boss_idx += 1
            if self.boss is not None and self.boss.alive:
                self.boss.alive = False
                self.add_log("旧 Boss 消失，第二只 Boss 降临")
            self._spawn_boss(idx)

    def _move_unit(self, unit: Unit, dx: float, dy: float, dt: float) -> None:
        if not unit.alive or dt <= 0:
            return
        speed = unit.move_speed
        if unit.slow_until > self.time:
            speed *= max(0.1, 1.0 - unit.slow_pct)
        if unit.speed_buff_until > self.time:
            speed *= 1.0 + unit.speed_buff_pct
        if unit.root_until > self.time:
            return
        move_x, move_y = dx * speed * dt, dy * speed * dt
        nx, ny = collided_move(unit.x, unit.y, move_x, move_y)
        unit.x, unit.y = nx, ny

    def _move_toward(self, unit: Unit, tx: float, ty: float, dt: float, stop: float = 4.0) -> None:
        dx, dy = tx - unit.x, ty - unit.y
        if math.hypot(dx, dy) <= stop:
            return
        ndx, ndy = normalize(dx, dy)
        self._move_unit(unit, ndx, ndy, dt)

    def update_minions(self, dt: float) -> None:
        for u in self.units:
            if u.kind != "minion" or not u.alive:
                continue
            target = self._minion_target(u)
            if target is not None:
                self._attack_with_unit(u, target)
                continue
            # Advance along the lane path.
            speed = MINION_SPEED
            if u.slow_until > self.time:
                speed *= max(0.15, 1.0 - u.slow_pct)
            if u.root_until > self.time:
                continue
            u.lane_progress = min(u.lane_total, u.lane_progress + speed * dt)
            u.x, u.y = point_at(u.lane_path, u.lane_progress)

    def update_neutrals(self, dt: float) -> None:
        for u in self.units:
            if not u.alive or u.kind not in ("camp", "boss"):
                continue
            target = self._neutral_target(u)
            if target is not None:
                self._attack_with_unit(u, target)

    def respawn_hero(self, hero: Hero) -> None:
        hero.alive = True
        hero.hp = hero.max_hp
        hero.shield = 0.0
        hero.slow_until = -1.0
        hero.root_until = -1.0
        hero.silence_until = -1.0
        hero.speed_buff_until = -1.0
        hero.mirror_pos = None
        hero.mirror_until = 0.0
        hero.attack_cd = 0.0
        sx, sy = SPAWN_POSITIONS[hero.team]
        hero.x, hero.y = nearest_walkable(sx, sy, 40.0)
        hero.ai_path = []
        hero.ai_goal = None
        self.add_fx(hero.x, hero.y, 28, (165, 235, 255), 0.5, "重生")
        self.add_particles(hero.x, hero.y, (165, 235, 255), 12, speed=130.0, ttl=0.6, size=2.5, gravity=-28.0)
        self.cue("respawn")

    def update_hero_passives(self, dt: float) -> None:
        for h in self.heroes:
            h.gold += PASSIVE_GOLD_RATE * (BLITZ_GOLD_MULT if self.blitz else 1.0) * dt
            self.auto_buy(h)
        for h in self.heroes:
            if not h.alive:
                continue
            # Out-of-combat regeneration and a strong healing aura at the base.
            if self.time - h.last_combat_time >= 4.0:
                h.hp = min(h.max_hp, h.hp + h.max_hp * 0.02 * dt)
            if dist(h.x, h.y, BASE_CENTERS[h.team][0], BASE_CENTERS[h.team][1]) <= BASE_HEAL_RADIUS:
                h.hp = min(h.max_hp, h.hp + h.max_hp * 0.12 * dt)

    def update_runes(self, dt: float) -> None:
        for rune in self.runes:
            if self.time < rune["respawn_at"]:
                continue
            rx, ry = rune["pos"]
            for h in self.heroes:
                if not h.alive or dist(h.x, h.y, rx, ry) > RUNE_PICKUP_RADIUS:
                    continue
                h.hp = min(h.max_hp, h.hp + h.max_hp * RUNE_HEAL_PCT)
                self._apply_speed_buff(h, RUNE_SPEED_BUFF_PCT, RUNE_SPEED_BUFF_DURATION)
                self.add_particles(rx, ry, (140, 255, 215), 12, speed=100.0, ttl=0.6, size=2.8, gravity=-18.0)
                self.add_fx(rx, ry, 30, (140, 255, 215), 0.45, "回复符")
                self.cue("heal")
                rune["respawn_at"] = self.time + RUNE_RESPAWN
                if h is self.human:
                    self.add_log(f"{h.name} 拾取回复符：回复 {int(RUNE_HEAL_PCT * 100)}% 最大生命并短暂加速")
                    self.add_announcement("回复符 · 生命回复 + 短暂加速", 2.4)
                break

    # -------------------------------------------------------------- effect tick
    def _apply_projectile_hit(self, p: Projectile, target: Unit) -> None:
        data = p.data
        if data.get("damage", 0.0) > 0:
            self.deal_damage(target, data.get("damage", 0.0), p.team, p.owner)
        if data.get("slow", 0.0) > 0:
            self._apply_slow(target, data["slow"], data.get("slow_duration", 1.0))
        if data.get("root_duration", 0.0) > 0:
            self._apply_root(target, data["root_duration"])
        if data.get("pull_first_hero", 0.0) > 0 and target.kind == "hero" and not p.pulled_first:
            p.pulled_first = True
            if p.owner is not None and p.owner.alive:
                dx, dy = normalize(p.owner.x - target.x, p.owner.y - target.y)
                self._displace(target, dx, dy, data["pull_first_hero"])
        if data.get("knockback", 0.0) > 0:
            self._displace(target, p.dx, p.dy, data["knockback"])

    def update_projectiles(self, dt: float) -> None:
        for p in self.projectiles:
            if p.dead:
                continue
            if p.delay > 0:
                p.delay -= dt
                if p.delay > 0:
                    continue
            step = p.speed * dt
            steps = max(1, int(math.ceil(step / 5.0)))
            per = step / steps
            for _ in range(steps):
                if p.dead:
                    break
                nx, ny = p.x + p.dx * per, p.y + p.dy * per
                if not is_walkable(nx, ny):
                    p.dead = True
                    break
                p.x, p.y = nx, ny
                if p.boomerang:
                    p.travelled += per
                else:
                    p.remaining -= per
                # Collision check against all enemy units.
                for u in self.all_units():
                    if u.team == p.team or u.id in p.hit_ids or not self.is_targetable(u):
                        continue
                    if seg_distance(u.x, u.y, p.x - p.dx * per, p.y - p.dy * per, p.x, p.y) <= p.width * 0.5 + u.radius:
                        p.hit_ids.add(u.id)
                        self._apply_projectile_hit(p, u)
                        if p.dead:
                            break
                if p.boomerang and not p.returning and p.travelled >= p.max_range:
                    p.returning = True
                    p.dx, p.dy = -p.dx, -p.dy
                    p.travelled = 0.0
                    p.hit_ids = set()
                    p.pulled_first = False
                    p.max_range = p.max_range * 0.48
                elif p.boomerang and p.returning and p.travelled >= p.max_range:
                    p.dead = True
                    break
                elif not p.boomerang and p.remaining <= 0:
                    p.dead = True
                    break
        self.projectiles = [p for p in self.projectiles if not p.dead]

    def _resolve_pending(self, pe: PendingEffect) -> None:
        hero = pe.caster
        if not hero.alive:
            return
        data = pe.data
        if pe.kind == "cone":
            center_x, center_y = hero.x, hero.y
            target_angle = math.atan2(pe.dy, pe.dx)
            half = math.radians(data.get("angle", 90.0)) * 0.5
            rng = float(data.get("range", 150.0))
            for u in list(self.all_units()):
                if u.team == hero.team or not self.is_targetable(u):
                    continue
                vx, vy = u.x - center_x, u.y - center_y
                d = math.hypot(vx, vy)
                if d > rng + u.radius or d < 1e-6:
                    continue
                ang = math.atan2(vy, vx)
                diff = abs((ang - target_angle + math.pi) % (2 * math.pi) - math.pi)
                if diff <= half:
                    if data.get("damage", 0) > 0:
                        self.deal_damage(u, data["damage"], hero.team, hero)
                    if data.get("slow", 0) > 0:
                        self._apply_slow(u, data["slow"], data.get("slow_duration", 1.0))
                    if data.get("root_duration", 0) > 0:
                        self._apply_root(u, data["root_duration"])
            self.add_fx(center_x + pe.dx * rng * 0.45, center_y + pe.dy * rng * 0.45, rng * 0.5, (170, 225, 255), 0.25)
        elif pe.kind == "self_aoe":
            cx, cy = hero.x, hero.y
            radius = float(data.get("radius", 75.0))
            for u in list(self.all_units()):
                if u.team == hero.team or not self.is_targetable(u):
                    continue
                if dist(cx, cy, u.x, u.y) <= radius + u.radius * 0.25:
                    if data.get("damage", 0) > 0:
                        self.deal_damage(u, data["damage"], hero.team, hero)
                    if data.get("slow", 0) > 0:
                        self._apply_slow(u, data["slow"], data.get("slow_duration", 1.0))
                    if data.get("root_duration", 0) > 0:
                        self._apply_root(u, data["root_duration"])
                    if data.get("knockback", 0) > 0:
                        dx, dy = normalize(u.x - cx, u.y - cy)
                        self._displace(u, dx, dy, float(data["knockback"]))
            self.add_fx(cx, cy, radius, (255, 175, 110), 0.35)

    def update_effects(self, dt: float) -> None:
        # Pending cone / self AOE bursts
        for pe in self.pending:
            pe.delay -= dt
        resolve = [pe for pe in self.pending if pe.delay <= 0]
        self.pending = [pe for pe in self.pending if pe.delay > 0]
        for pe in resolve:
            self._resolve_pending(pe)
        self.update_projectiles(dt)
        self._update_zones(dt)
        for b in self.beams:
            b.ttl -= dt
        self.beams = [b for b in self.beams if b.ttl > 0]
        for f in self.fx:
            f.ttl -= dt
        self.fx = [f for f in self.fx if f.ttl > 0]
        for particle in self.particles:
            particle.x += particle.vx * dt
            particle.y += particle.vy * dt
            particle.vy += particle.gravity * dt
            particle.vx *= max(0.0, 1.0 - 2.6 * dt)
            particle.vy *= max(0.0, 1.0 - 1.2 * dt)
            particle.ttl -= dt
        self.particles = [p for p in self.particles if p.ttl > 0]
        for floater in self.floaters:
            floater.y += floater.vy * dt
            floater.ttl -= dt
        self.floaters = [f for f in self.floaters if f.ttl > 0]
        self.shake = max(0.0, self.shake - 28.0 * dt)

    def _zone_contains(self, z: Zone, u: Unit) -> bool:
        if z.shape == "circle":
            return dist(z.x, z.y, u.x, u.y) <= z.radius + u.radius * 0.25
        return seg_distance(u.x, u.y, z.x, z.y, z.x + z.dx * z.length, z.y + z.dy * z.length) <= z.width * 0.5 + u.radius * 0.25

    def _update_zones(self, dt: float) -> None:
        for z in self.zones:
            if z.dead:
                continue
            z.age += dt
            data = z.data
            if not z.active:
                if z.age < z.delay:
                    continue
                z.active = True
                z.tick_timer = 0.0
                if z.shape == "circle":
                    if data.get("zone_trigger_once"):
                        pass
                    else:
                        self._apply_zone_burst(z)
                        # If there is no lingering zone, this was a one-shot.
                        if z.duration <= 0:
                            z.dead = True
                            continue
                elif z.shape == "line":
                    pass
            z.active_age += dt
            # Continuous / tick effects only run on lingering zones.
            if z.shape == "circle" and data.get("zone_trigger_once"):
                for u in list(self.all_units()):
                    if not self.is_targetable(u) or u.team == z.team or u.kind != "hero":
                        continue
                    if self._zone_contains(z, u):
                        self.deal_damage(u, data.get("zone_trigger_damage", 0.0), z.team, z.owner)
                        self._apply_root(u, data.get("zone_trigger_root", 0.0))
                        z.triggered = True
                        z.dead = True
                        self.add_fx(u.x, u.y, 34, (225, 190, 100), 0.3)
                        break
                if not z.dead and z.active_age >= z.duration:
                    z.dead = True
                continue
            # Root pulse once after a delay (缓时).
            if data.get("zone_root_after", 0.0) > 0 and not z.root_done and z.active_age >= data["zone_root_after"]:
                z.root_done = True
                for u in list(self.all_units()):
                    if u.team != z.team and self.is_targetable(u) and self._zone_contains(z, u):
                        self._apply_root(u, data.get("zone_root_duration", 0.5))
            for u in list(self.all_units()):
                if u.team == z.team or not self.is_targetable(u):
                    continue
                if not self._zone_contains(z, u):
                    continue
                if data.get("zone_slow", 0.0) > 0:
                    # Short refresh; leaving the zone lets the slow fall off.
                    self._apply_slow(u, data["zone_slow"], 0.25)
                if data.get("zone_silence"):
                    u.silence_until = max(u.silence_until, self.time + 0.18)
                if data.get("zone_pull", 0.0) > 0 and not u.is_structure:
                    dx, dy = normalize(z.x - u.x, z.y - u.y)
                    self._displace(u, dx, dy, data["zone_pull"] * dt)
            z.tick_timer -= dt
            if z.tick_timer <= 0:
                z.tick_timer = max(0.15, data.get("zone_tick_interval", 0.5))
                if data.get("zone_damage", 0.0) > 0:
                    for u in list(self.all_units()):
                        if u.team != z.team and self.is_targetable(u) and self._zone_contains(z, u):
                            self.deal_damage(u, data["zone_damage"], z.team, z.owner)
            if z.active_age >= z.duration:
                z.dead = True
        self.zones = [z for z in self.zones if not z.dead]

    # --------------------------------------------------------------- game tick
    def _process_human_input(self, dt: float, inp: dict | None) -> None:
        hero = self.human
        if hero is None or not hero.alive or inp is None:
            return
        mx, my = inp.get("move", (0.0, 0.0))
        qx, qy = quantize8(mx, my)
        if qx or qy:
            self._move_unit(hero, qx, qy, dt)
        if inp.get("basic"):
            self.hero_basic_attack(hero)
        for idx in inp.get("skills", ()):
            if idx in (0, 1, 2):
                self.cast_skill(hero, idx)

    def update(self, dt: float, human_input: dict | None = None) -> None:
        if self.over:
            return
        dt = max(0.0, min(float(dt), 0.06))
        self.time += dt
        # Waves, camps, bosses.
        while self.time >= self.next_wave and self.next_wave < self.match_duration:
            self._spawn_wave()
            self.next_wave += WAVE_INTERVAL
        self._maybe_spawn_camps()
        self._maybe_spawn_boss()
        # Cooldowns and respawns.
        for u in self.heroes + self.units:
            if u.attack_cd > 0:
                u.attack_cd = max(0.0, u.attack_cd - dt)
        for h in self.heroes:
            for i in range(3):
                if h.skill_cd[i] > 0:
                    h.skill_cd[i] = max(0.0, h.skill_cd[i] - dt)
            if not h.alive and self.time >= h.respawn_at:
                self.respawn_hero(h)
        # Player input.
        self._process_human_input(dt, human_input)
        # Bots (imported lazily to keep the simulation module independent).
        from .bot import update_bot
        for h in self.heroes:
            if h.alive and not h.human:
                update_bot(self, h, dt)
        # Units.
        self.update_towers()
        self.update_minions(dt)
        self.update_neutrals(dt)
        self.update_effects(dt)
        self.update_hero_passives(dt)
        self.update_runes(dt)
        # End conditions.
        if not self.over and self.time >= self.match_duration:
            self.settle_timeout()

    def settle_timeout(self) -> None:
        if self.over:
            return
        blue_core = self.cores[0]
        red_core = self.cores[1]
        b = blue_core.hp_ratio()
        r = red_core.hp_ratio()
        if abs(b - r) > 1e-9:
            self.finish(0 if b > r else 1, "timeout")
            return
        b_t = sum(t.hp_ratio() for t in self.towers[0].values())
        r_t = sum(t.hp_ratio() for t in self.towers[1].values())
        if abs(b_t - r_t) > 1e-9:
            self.finish(0 if b_t > r_t else 1, "timeout")
            return
        self.finish(None, "draw")

    def finish(self, winner: int | None, reason: str) -> None:
        if self.over:
            return
        self.over = True
        self.winner = winner
        self.reason = reason
        if winner is None:
            self.cue("draw")
            self.add_log("对局结束：平局")
        else:
            self.cue("victory" if winner == 0 else "defeat")
            what = "摧毁核心" if reason == "core" else f"{int(self.match_duration // 60)}:{int(self.match_duration % 60):02d} 结算"
            self.add_log(f"{'蓝' if winner == 0 else '红'}方胜利（{what}）")
