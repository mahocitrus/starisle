"""Hero data, passives and skill-upgrade definitions.

Most upgrade steps still use one shared three-step, two-choice template.  Each
hero's third skill (the signature skill) has two authored tier-3
transformations in SIGNATURE_UPGRADES; filling in the remaining trees is a
continuing content pass.  Every hero also has a small always-on rule in
PASSIVES.
"""

from __future__ import annotations

from copy import deepcopy

ROLE_LABEL = {"tank": "坦克", "damage": "输出", "support": "辅助"}
ROLE_ORDER = ("tank", "damage", "support")

# Each option modifies a skill's effective fields multiplicatively.  The two
# choices at every tier are deliberately understandable without a manual.
UPGRADE_TIERS = (
    (
        {
            "id": "power",
            "name": "强攻",
            "desc": "伤害／治疗／护盾 +18%，射程／范围 +8%",
            "damage_mult": 1.18,
            "heal_mult": 1.18,
            "range_mult": 1.08,
        },
        {
            "id": "tempo",
            "name": "疾奏",
            "desc": "冷却 −18%，控制与增益持续时间 +15%",
            "cooldown_mult": 0.82,
            "duration_mult": 1.15,
        },
    ),
    (
        {
            "id": "wide",
            "name": "广域",
            "desc": "射程／范围 +18%，控制与增益持续时间 +15%",
            "range_mult": 1.18,
            "duration_mult": 1.15,
        },
        {
            "id": "focus",
            "name": "凝神",
            "desc": "伤害／治疗／护盾 +18%，冷却 −12%",
            "damage_mult": 1.18,
            "heal_mult": 1.18,
            "cooldown_mult": 0.88,
        },
    ),
    (
        {
            "id": "radiance",
            "name": "散华·质变",
            "desc": "射程／范围 +25%，控制与增益持续时间 +25%，冷却 −8%",
            "range_mult": 1.25,
            "duration_mult": 1.25,
            "cooldown_mult": 0.92,
        },
        {
            "id": "mastery",
            "name": "极意·质变",
            "desc": "伤害／治疗／护盾 +30%，冷却 −15%",
            "damage_mult": 1.30,
            "heal_mult": 1.30,
            "cooldown_mult": 0.85,
        },
    ),
)

GENERIC_UPGRADE_IDS = frozenset(opt["id"] for tier in UPGRADE_TIERS for opt in tier)

# Signature-skill tier-3 transformations.  Every hero's third skill (破阵,
# 缓时, ... 静场) gets two authored advances instead of the shared tier-3
# template.  They use the same multiplier grammar as UPGRADE_TIERS plus optional
# field_mults / set_fields for fields that are unique to that skill.
SIGNATURE_SKILL_IDX = {
    "pan": 2, "heng": 2, "zheng": 2, "jing": 2, "ya": 2,
    "lan": 2, "zhuo": 2, "cen": 2, "luo": 2, "che": 2,
}
SIGNATURE_UPGRADES = {
    ("pan", 2): (
        {"id": "pan_break_army", "name": "破军", "desc": "冲撞更宽更痛，击退距离 +50%。",
         "damage_mult": 1.30, "range_mult": 1.20, "field_mults": {"knockback_first": 1.5}},
        {"id": "pan_mobile_array", "name": "游阵", "desc": "冷却 −32%，冲撞距离略短、击退减弱，适合频繁位移。",
         "cooldown_mult": 0.68, "range_mult": 0.90, "damage_mult": 0.85,
         "field_mults": {"knockback_first": 0.35}},
    ),
    ("heng", 2): (
        {"id": "heng_stop_clock", "name": "停钟", "desc": "钟场更大更久，定身更快到来。",
         "range_mult": 1.15, "duration_mult": 1.20, "cooldown_mult": 0.95,
         "field_mults": {"zone_root_after": 0.75}},
        {"id": "heng_walk_clock", "name": "走时", "desc": "冷却 −30%，减速更强，但定身更晚。",
         "range_mult": 1.15, "cooldown_mult": 0.70, "field_mults": {"zone_slow": 1.35, "zone_root_after": 1.30}},
    ),
    ("zheng", 2): (
        {"id": "zheng_shadowless", "name": "无影", "desc": "冷却 −34%，冲刺距离更远，加速更久。",
         "cooldown_mult": 0.66, "range_mult": 1.15, "duration_mult": 1.25},
        {"id": "zheng_sever", "name": "断弦", "desc": "冲刺伤害 +40%，更宽并击退沿途敌人。",
         "damage_mult": 1.40, "range_mult": 1.20, "cooldown_mult": 1.0,
         "set_fields": {"knockback_first": 55.0}},
    ),
    ("jing", 2): (
        {"id": "jing_flower_rain", "name": "繁花", "desc": "镜花范围 +35%，伤害 +25%，冷却略短。",
         "range_mult": 1.35, "damage_mult": 1.25, "cooldown_mult": 0.95},
        {"id": "jing_light_back", "name": "回光", "desc": "护盾 +55%，持续时间 +25%，冷却 −15%。",
         "heal_mult": 1.55, "duration_mult": 1.25, "cooldown_mult": 0.85, "damage_mult": 0.90},
    ),
    ("ya", 2): (
        {"id": "ya_swarm", "name": "群鸦", "desc": "归巢射程与伤害 +15%，冷却 −10%。",
         "range_mult": 1.15, "damage_mult": 1.15, "cooldown_mult": 0.90},
        {"id": "ya_fatal", "name": "绝命", "desc": "对残血的额外伤害 +50%，冷却 −15%，基础伤害略低。",
         "field_mults": {"execute_bonus": 1.5}, "cooldown_mult": 0.85, "damage_mult": 0.95},
    ),
    ("lan", 2): (
        {"id": "lan_eye", "name": "风暴眼", "desc": "风穴更大更久，牵引与持续伤害更强。",
         "range_mult": 1.15, "duration_mult": 1.20,
         "field_mults": {"zone_pull": 1.6, "zone_damage": 1.5, "zone_slow": 1.4}},
        {"id": "lan_roam", "name": "游风", "desc": "风穴伤害 +45%，冷却 −20%，但不再牵引。",
         "damage_mult": 1.0, "range_mult": 1.1, "cooldown_mult": 0.80,
         "set_fields": {"zone_pull": 0.0}, "field_mults": {"zone_damage": 1.45}},
    ),
    ("zhuo", 2): (
        {"id": "zhuo_double_curtain", "name": "连幕", "desc": "焰幕范围 +25%，伤害 +25%，冷却 −10%。",
         "range_mult": 1.25, "damage_mult": 1.25, "cooldown_mult": 0.90},
        {"id": "zhuo_fire_dance", "name": "火舞", "desc": "冷却 −32%，加速更强更久，但击退减弱。",
         "cooldown_mult": 0.68, "damage_mult": 0.90, "duration_mult": 1.25,
         "field_mults": {"speed_buff_pct": 1.5, "knockback": 0.35}},
    ),
    ("cen", 2): (
        {"id": "cen_chase_star", "name": "逐星", "desc": "回弦步伤害 +35%，射程 +15%，后撤更远。",
         "damage_mult": 1.35, "range_mult": 1.15, "field_mults": {"backstep": 1.25}},
        {"id": "cen_wind_back", "name": "回风", "desc": "冷却 −30%，后撤距离 +50%，伤害略降。",
         "cooldown_mult": 0.70, "damage_mult": 0.90, "field_mults": {"backstep": 1.50}},
    ),
    ("luo", 2): (
        {"id": "luo_full_ensemble", "name": "齐奏", "desc": "合奏范围与护盾 +25%，加速更久。",
         "range_mult": 1.25, "heal_mult": 1.25, "duration_mult": 1.20, "cooldown_mult": 0.92},
        {"id": "luo_quick_ensemble", "name": "迅奏", "desc": "冷却 −30%，加速更强，但护盾略低。",
         "cooldown_mult": 0.70, "heal_mult": 0.90, "duration_mult": 1.10,
         "field_mults": {"speed_buff_pct": 1.35}},
    ),
    ("che", 2): (
        {"id": "che_long_hush", "name": "长寂", "desc": "静场范围 +25%，持续 +40%，冷却 −10%。",
         "range_mult": 1.25, "duration_mult": 1.40, "cooldown_mult": 0.90},
        {"id": "che_echo_hush", "name": "回响", "desc": "冷却 −30%，减速更强，范围略小。",
         "cooldown_mult": 0.70, "range_mult": 0.95, "damage_mult": 1.0,
         "field_mults": {"zone_slow": 1.5}},
    ),
}
# Damage/heal fields and range-like fields.  Keeping the mapping in one place
# makes the generic upgrade template apply to every shape without special cases.
_DAMAGE_FIELDS = ("damage", "zone_damage", "zone_trigger_damage", "self_heal")
_HEAL_FIELDS = ("heal", "shield", "ally_heal")
_RANGE_FIELDS = ("cast_range", "range", "radius", "distance", "width", "length")
_DURATION_FIELDS = (
    "slow_duration",
    "root_duration",
    "zone_root_duration",
    "shield_duration",
    "speed_buff_duration",
    "zone_duration",
    "zone_trigger_root",
    "recast_window",
)


def _skill(
    name: str,
    shape: str,
    ai: str,
    cooldown: float,
    **kwargs,
) -> dict:
    data = {"name": name, "shape": shape, "ai": ai, "cooldown": float(cooldown)}
    data.update(kwargs)
    return data


HEROES: dict[str, dict] = {
    "pan": {
        "name": "磐",
        "title": "鼓卫",
        "glyph": "磐",
        "color": "#D69B52",
        "accent": "#FFE6B0",
        "role": "tank",
        "role_detail": "前排／开团",
        "max_hp": 1900,
        "attack_damage": 72,
        "attack_range": 58,
        "attack_interval": 1.20,
        "move_speed": 84,
        "positions": ["top", "bottom"],
        "jungle": False,
        "difficulty": "低",
        "skills": [
            _skill(
                "震鼓", "cone", "attack", 6.0, cast_range=155, range=160,
                angle=85, delay=0.25, damage=80, slow=0.30, slow_duration=1.5,
            ),
            _skill(
                "护律", "self_buff", "defend", 10.0, cast_range=0, radius=82,
                delay=0.2, shield=160, shield_duration=3.0,
                zone_duration=1.6, zone_slow=0.30,
            ),
            _skill(
                "破阵", "dash", "attack", 10.0, dash_mode="toward",
                cast_range=150, distance=120, width=44, damage=66,
                knockback_first=65, stop_on_first_hero=True, delay=0.08,
            ),
        ],
    },
    "heng": {
        "name": "衡",
        "title": "钟摆",
        "glyph": "衡",
        "color": "#58A69D",
        "accent": "#B8F3E5",
        "role": "tank",
        "role_detail": "前排／位移控制",
        "max_hp": 1750,
        "attack_damage": 68,
        "attack_range": 66,
        "attack_interval": 1.15,
        "move_speed": 86,
        "positions": ["jungle", "top", "bottom"],
        "jungle": True,
        "difficulty": "中",
        "skills": [
            _skill(
                "摆锤", "cone", "attack", 6.0, cast_range=150, range=150,
                angle=100, delay=0.25, damage=80, slow=0.30, slow_duration=1.5,
            ),
            _skill(
                "勾摆", "line", "attack", 9.0, cast_range=175, range=165,
                width=26, speed=600, delay=0.12, damage=64,
                pull_first_hero=70,
            ),
            _skill(
                "缓时", "zone", "attack", 11.0, cast_range=175, radius=78,
                delay=0.35, zone_duration=2.5, zone_slow=0.30,
                zone_root_after=1.2, zone_root_duration=0.6,
            ),
        ],
    },
    "zheng": {
        "name": "铮",
        "title": "弦刃",
        "glyph": "铮",
        "color": "#54BCE8",
        "accent": "#C9F2FF",
        "role": "damage",
        "role_detail": "战士／刺杀",
        "max_hp": 1320,
        "attack_damage": 64,
        "attack_range": 60,
        "attack_interval": 0.95,
        "move_speed": 93,
        "positions": ["jungle", "top", "bottom"],
        "jungle": True,
        "difficulty": "中",
        "skills": [
            _skill(
                "振弦", "line", "attack", 5.5, cast_range=170, range=170,
                width=20, speed=600, delay=0.10, damage=82,
            ),
            _skill(
                "回弦", "boomerang", "attack", 7.0, cast_range=160, range=150,
                width=24, speed=560, delay=0.10, damage=62,
            ),
            _skill(
                "掠音", "dash", "attack", 9.0, dash_mode="toward",
                cast_range=140, distance=100, width=42, damage=64,
                speed_buff_pct=0.15, speed_buff_duration=1.0, delay=0.06,
            ),
        ],
    },
    "jing": {
        "name": "镜",
        "title": "回响",
        "glyph": "镜",
        "color": "#BFD9F2",
        "accent": "#F2FBFF",
        "role": "damage",
        "role_detail": "游击／刺客",
        "max_hp": 1200,
        "attack_damage": 58,
        "attack_range": 58,
        "attack_interval": 0.90,
        "move_speed": 95,
        "positions": ["jungle", "top", "bottom"],
        "jungle": True,
        "difficulty": "高",
        "skills": [
            _skill(
                "折光", "cone", "attack", 5.5, cast_range=145, range=140,
                angle=95, delay=0.20, damage=74,
            ),
            _skill(
                "镜界", "mirror_dash", "attack", 8.0, cast_range=150,
                distance=95, recast_window=3.0, delay=0.0,
            ),
            _skill(
                "镜花", "self_aoe", "attack", 9.0, cast_range=0, radius=72,
                delay=0.35, damage=68, shield=70, shield_duration=2.0,
            ),
        ],
    },
    "ya": {
        "name": "鸦",
        "title": "剪影",
        "glyph": "鸦",
        "color": "#9B72D1",
        "accent": "#E7D9FF",
        "role": "damage",
        "role_detail": "刺客／收割",
        "max_hp": 1120,
        "attack_damage": 68,
        "attack_range": 56,
        "attack_interval": 0.85,
        "move_speed": 96,
        "positions": ["jungle", "top", "bottom"],
        "jungle": True,
        "difficulty": "高",
        "skills": [
            _skill(
                "分羽", "cone", "attack", 5.5, cast_range=135, range=135,
                angle=88, delay=0.15, damage=54, hits=2, hit_interval=0.22,
            ),
            _skill(
                "潜影", "dash", "escape", 8.0, dash_mode="away",
                cast_range=0, distance=95, speed_buff_pct=0.20,
                speed_buff_duration=1.2, delay=0.0,
            ),
            _skill(
                "归巢", "single", "attack", 9.0, cast_range=155, damage=82,
                dash_to_target=True, execute_bonus=0.60,
            ),
        ],
    },
    "lan": {
        "name": "岚",
        "title": "笛游",
        "glyph": "岚",
        "color": "#6CD3C5",
        "accent": "#D7FFF6",
        "role": "damage",
        "role_detail": "消耗／机动",
        "max_hp": 1080,
        "attack_damage": 54,
        "attack_range": 175,
        "attack_interval": 1.00,
        "move_speed": 92,
        "positions": ["top", "bottom", "jungle"],
        "jungle": True,
        "difficulty": "中",
        "skills": [
            _skill(
                "穿音", "line", "attack", 5.0, cast_range=190, range=195,
                width=18, speed=640, delay=0.10, damage=76,
            ),
            _skill(
                "踏风", "dash", "escape", 8.0, dash_mode="away",
                cast_range=0, distance=100, speed_buff_pct=0.25,
                speed_buff_duration=1.2, delay=0.0,
            ),
            _skill(
                "风穴", "zone", "attack", 11.0, cast_range=185, radius=76,
                delay=0.35, zone_duration=2.0, zone_slow=0.10,
                zone_pull=28, zone_damage=8, zone_tick_interval=0.4,
            ),
        ],
    },
    "zhuo": {
        "name": "灼",
        "title": "火铃",
        "glyph": "灼",
        "color": "#F18B57",
        "accent": "#FFE0BF",
        "role": "damage",
        "role_detail": "范围／控场",
        "max_hp": 1050,
        "attack_damage": 58,
        "attack_range": 165,
        "attack_interval": 1.10,
        "move_speed": 90,
        "positions": ["top", "bottom"],
        "jungle": False,
        "difficulty": "中",
        "skills": [
            _skill(
                "掷铃", "zone", "attack", 7.5, cast_range=175, radius=62,
                delay=0.50, damage=74, zone_duration=1.6,
                zone_damage=6, zone_tick_interval=0.5,
            ),
            _skill(
                "火引", "line", "attack", 6.5, cast_range=180, range=180,
                width=22, speed=300, delay=0.10, damage=64,
                slow=0.25, slow_duration=1.5,
            ),
            _skill(
                "焰幕", "self_aoe", "defend", 10.0, cast_range=0, radius=82,
                delay=0.35, damage=64, knockback=60,
                speed_buff_pct=0.25, speed_buff_duration=1.5,
            ),
        ],
    },
    "cen": {
        "name": "岑",
        "title": "弦弓",
        "glyph": "岑",
        "color": "#C6B665",
        "accent": "#FFF2C0",
        "role": "damage",
        "role_detail": "射手／打野",
        "max_hp": 1000,
        "attack_damage": 68,
        "attack_range": 220,
        "attack_interval": 1.25,
        "move_speed": 89,
        "positions": ["jungle", "top", "bottom"],
        "jungle": True,
        "difficulty": "中高",
        "skills": [
            _skill(
                "贯弦", "line", "attack", 5.5, cast_range=235, range=240,
                width=18, speed=760, delay=0.10, damage=88,
            ),
            _skill(
                "弦阱", "zone", "attack", 8.0, cast_range=170, radius=52,
                delay=0.80, zone_duration=4.0, zone_trigger_once=True,
                zone_trigger_damage=46, zone_trigger_root=1.0,
            ),
            _skill(
                "回弦步", "single", "attack", 8.0, cast_range=155, damage=66,
                backstep=80,
            ),
        ],
    },
    "luo": {
        "name": "络",
        "title": "织谱",
        "glyph": "络",
        "color": "#E369B3",
        "accent": "#FFD8EF",
        "role": "support",
        "role_detail": "区域控制／辅助",
        "max_hp": 930,
        "attack_damage": 48,
        "attack_range": 170,
        "attack_interval": 1.00,
        "move_speed": 91,
        "positions": ["top", "bottom"],
        "jungle": False,
        "difficulty": "中",
        "skills": [
            _skill(
                "铺谱", "line_zone", "attack", 8.0, cast_range=170, length=165,
                width=36, delay=0.25, zone_duration=3.0, zone_damage=8,
                zone_tick_interval=0.5, zone_slow=0.25,
            ),
            _skill(
                "织网", "zone", "attack", 9.0, cast_range=170, radius=60,
                delay=0.50, root_duration=0.8,
            ),
            _skill(
                "合奏", "self_buff", "defend", 11.0, cast_range=0, radius=95,
                shield=80, shield_duration=2.0, speed_buff_pct=0.15,
                speed_buff_duration=2.0, team_share=True,
            ),
        ],
    },
    "che": {
        "name": "澈",
        "title": "铃使",
        "glyph": "澈",
        "color": "#BDECDD",
        "accent": "#FFFFFF",
        "role": "support",
        "role_detail": "续航／控制",
        "max_hp": 880,
        "attack_damage": 45,
        "attack_range": 160,
        "attack_interval": 1.00,
        "move_speed": 92,
        "positions": ["top", "bottom"],
        "jungle": False,
        "difficulty": "低",
        "skills": [
            _skill(
                "清铃", "self_aoe", "attack", 6.0, cast_range=0, radius=78,
                delay=0.30, damage=56, self_heal=45,
            ),
            _skill(
                "续音", "self_buff", "defend", 10.0, cast_range=0, radius=90,
                heal=70, shield=60, shield_duration=2.0, team_share=True,
            ),
            _skill(
                "静场", "zone", "attack", 12.0, cast_range=170, radius=68,
                delay=0.35, zone_duration=2.0, zone_silence=True,
                zone_slow=0.25,
            ),
        ],
    },
}

HERO_ORDER = list(HEROES)

# Each hero has one small always-on identity rule.  They are intentionally
# compact so the three active skills and the item shop stay the main build
# choices; their numbers are also shown on the hero-choice screen.
PASSIVES = {
    "pan": {"name": "余震", "desc": "每 8 秒，下一次普攻额外造成目标最大生命 6% 的伤害，并减速 25% 1 秒。"},
    "heng": {"name": "回摆", "desc": "受到英雄伤害后，获得 15% 移速，持续 1.5 秒（4 秒冷却）。"},
    "zheng": {"name": "疾弦", "desc": "普攻命中时，使所有技能的剩余冷却缩短 0.35 秒。"},
    "jing": {"name": "镜护", "desc": "施放或返回镜界时，获得 50 点护盾，持续 2 秒。"},
    "ya": {"name": "猎羽", "desc": "普攻对生命低于 40% 的敌方英雄额外造成 20% 伤害。"},
    "lan": {"name": "风息", "desc": "每次成功施放技能后，获得 12% 移速，持续 1 秒。"},
    "zhuo": {"name": "焰心", "desc": "造成的所有伤害提高 8%。"},
    "cen": {"name": "远弦", "desc": "普攻目标距离超过 140 时，额外造成 15% 伤害。"},
    "luo": {"name": "合鸣", "desc": "你的治疗与护盾效果提高 20%。"},
    "che": {"name": "清音", "desc": "施放治疗或护盾时，同时解除范围内队友的减速。"},
}

# v0.9 first/second-skill tier-3 pass: one authored option per ordinary skill,
# paired with the shared "极意·质变" option so every skill has a real choice.
_GENERIC_TIER3 = UPGRADE_TIERS[2][1]
SIGNATURE_UPGRADES.update({
    ("pan", 0): (
        {"id": "pan_anchor_note", "name": "定音", "desc": "震鼓伤害 +25%、范围 +12%，减速更强更久。",
         "damage_mult": 1.25, "range_mult": 1.12, "duration_mult": 1.15,
         "field_mults": {"slow": 1.30}, "cooldown_mult": 0.95},
        _GENERIC_TIER3,
    ),
    ("pan", 1): (
        {"id": "pan_guard_array", "name": "守阵", "desc": "护律范围与护盾 +20% 以上，持续更久。",
         "range_mult": 1.20, "heal_mult": 1.25, "duration_mult": 1.20, "cooldown_mult": 0.92},
        _GENERIC_TIER3,
    ),
    ("heng", 0): (
        {"id": "heng_ring_swing", "name": "环摆", "desc": "摆锤更快、伤害 +25%、范围略大、减速更强。",
         "damage_mult": 1.25, "range_mult": 1.12, "cooldown_mult": 0.85,
         "field_mults": {"slow": 1.25}},
        _GENERIC_TIER3,
    ),
    ("heng", 1): (
        {"id": "heng_bind_swing", "name": "缚摆", "desc": "勾摆更远更痛，拉近更远并附加 1 秒减速。",
         "damage_mult": 1.20, "range_mult": 1.10, "cooldown_mult": 0.95,
         "field_mults": {"pull_first_hero": 1.25},
         "set_fields": {"slow": 0.25, "slow_duration": 1.0}},
        _GENERIC_TIER3,
    ),
    ("zheng", 0): (
        {"id": "zheng_echo_string", "name": "回响爆弦", "desc": "振弦伤害 +30%、范围 +10%，命中减速 1 秒。",
         "damage_mult": 1.30, "range_mult": 1.10, "cooldown_mult": 0.95,
         "set_fields": {"slow": 0.25, "slow_duration": 1.0}},
        _GENERIC_TIER3,
    ),
    ("zheng", 1): (
        {"id": "zheng_lock_string", "name": "锁弦", "desc": "回弦伤害 +20%、范围 +15%，命中短暂定身 0.6 秒。",
         "damage_mult": 1.20, "range_mult": 1.15, "cooldown_mult": 0.95,
         "set_fields": {"root_duration": 0.6, "slow": 0.20, "slow_duration": 0.8}},
        _GENERIC_TIER3,
    ),
    ("jing", 0): (
        {"id": "jing_split_mirror", "name": "裂镜", "desc": "折光伤害 +25%、范围 +10%，冷却 −12%。",
         "damage_mult": 1.25, "range_mult": 1.10, "cooldown_mult": 0.88},
        _GENERIC_TIER3,
    ),
    ("jing", 1): (
        {"id": "jing_lingering_mirror", "name": "驻镜", "desc": "镜界冷却 −25%，冲刺更远，镜像存留 +30%。",
         "cooldown_mult": 0.75, "range_mult": 1.15, "duration_mult": 1.30},
        _GENERIC_TIER3,
    ),
    ("ya", 0): (
        {"id": "ya_three_feathers", "name": "群羽", "desc": "分羽追加第三次斩击，每击伤害 +20%。",
         "damage_mult": 1.20, "range_mult": 1.15, "cooldown_mult": 0.95,
         "set_fields": {"hits": 3, "hit_interval": 0.18}},
        _GENERIC_TIER3,
    ),
    ("ya", 1): (
        {"id": "ya_return_feather", "name": "回羽", "desc": "潜影冷却 −22%，瞬步更远，加速更久。",
         "cooldown_mult": 0.78, "range_mult": 1.15, "duration_mult": 1.25},
        _GENERIC_TIER3,
    ),
    ("lan", 0): (
        {"id": "lan_returning_hole", "name": "回旋孔", "desc": "穿音伤害 +20%、范围 +12%，命中减速 1 秒。",
         "damage_mult": 1.20, "range_mult": 1.12, "cooldown_mult": 0.90,
         "set_fields": {"slow": 0.20, "slow_duration": 1.0}},
        _GENERIC_TIER3,
    ),
    ("lan", 1): (
        {"id": "lan_wind_eye", "name": "风眼", "desc": "踏风冷却 −25%，冲刺更远，加速更强更久。",
         "cooldown_mult": 0.75, "range_mult": 1.15, "duration_mult": 1.25,
         "field_mults": {"speed_buff_pct": 1.20}},
        _GENERIC_TIER3,
    ),
    ("zhuo", 0): (
        {"id": "zhuo_chain_bell", "name": "连环铃", "desc": "掷铃伤害 +15%、范围 +15%，灼烧区更久更强。",
         "damage_mult": 1.15, "range_mult": 1.15, "duration_mult": 1.20, "cooldown_mult": 0.95,
         "field_mults": {"zone_damage": 1.25}},
        _GENERIC_TIER3,
    ),
    ("zhuo", 1): (
        {"id": "zhuo_after_burn", "name": "余引", "desc": "火引伤害 +20%、范围 +10%，减速更强更久。",
         "damage_mult": 1.20, "range_mult": 1.10, "duration_mult": 1.25,
         "cooldown_mult": 0.95, "field_mults": {"slow": 1.40}},
        _GENERIC_TIER3,
    ),
    ("cen", 0): (
        {"id": "cen_pierce_star", "name": "穿星", "desc": "贯弦伤害 +25%、范围 +15%，冷却 −8%。",
         "damage_mult": 1.25, "range_mult": 1.15, "cooldown_mult": 0.92},
        _GENERIC_TIER3,
    ),
    ("cen", 1): (
        {"id": "cen_trap_array", "name": "阱阵", "desc": "弦阱范围 +20%，触发伤害与定身更强，冷却 −10%。",
         "range_mult": 1.20, "cooldown_mult": 0.90,
         "field_mults": {"zone_trigger_damage": 1.25, "zone_trigger_root": 1.25}},
        _GENERIC_TIER3,
    ),
    ("luo", 0): (
        {"id": "luo_long_score", "name": "长谱", "desc": "铺谱范围 +20%、持续 +20%，伤害更高，冷却 −10%。",
         "range_mult": 1.20, "duration_mult": 1.20, "cooldown_mult": 0.90,
         "field_mults": {"zone_damage": 1.25}},
        _GENERIC_TIER3,
    ),
    ("luo", 1): (
        {"id": "luo_tangled_web", "name": "缠网", "desc": "织网范围 +15%，定身更久，冷却 −10%。",
         "range_mult": 1.15, "duration_mult": 1.30, "cooldown_mult": 0.90},
        _GENERIC_TIER3,
    ),
    ("che", 0): (
        {"id": "che_bell_array", "name": "铃阵", "desc": "清铃范围 +25%，伤害与自疗提升，冷却略短。",
         "range_mult": 1.25, "damage_mult": 1.15, "heal_mult": 1.20, "cooldown_mult": 0.95},
        _GENERIC_TIER3,
    ),
    ("che", 1): (
        {"id": "che_long_note", "name": "长音", "desc": "续音范围 +15%，治疗与护盾 +25%，持续更久。",
         "range_mult": 1.15, "heal_mult": 1.25, "duration_mult": 1.20, "cooldown_mult": 0.95},
        _GENERIC_TIER3,
    ),
})

DEFAULT_SKILL_KEYS = tuple(_DAMAGE_FIELDS) + tuple(_HEAL_FIELDS) + tuple(_RANGE_FIELDS) + tuple(_DURATION_FIELDS)


def upgrade_options(hero_key: str | None, skill_idx: int | None, rank: int) -> tuple[dict, dict]:
    """Return the two options for a skill's next upgrade (rank 0..2)."""
    if rank == 2 and hero_key is not None and skill_idx is not None and (hero_key, skill_idx) in SIGNATURE_UPGRADES:
        return SIGNATURE_UPGRADES[(hero_key, skill_idx)]
    return UPGRADE_TIERS[rank]


def effective_skill(hero_key: str, skill_idx: int, ranks: list[int], choices: list[list[int]]) -> dict:
    """Apply a hero's installed ranks and option choices to a base skill."""
    data = deepcopy(HEROES[hero_key]["skills"][skill_idx])
    rank = ranks[skill_idx]
    picked = choices[skill_idx]
    for step in range(rank):
        opt = upgrade_options(hero_key, skill_idx, step)[picked[step]]
        dmg = opt.get("damage_mult", 1.0)
        heal = opt.get("heal_mult", 1.0)
        rng = opt.get("range_mult", 1.0)
        dur = opt.get("duration_mult", 1.0)
        cd = opt.get("cooldown_mult", 1.0)
        for field in _DAMAGE_FIELDS:
            if field in data:
                data[field] = data[field] * dmg
        for field in _HEAL_FIELDS:
            if field in data:
                data[field] = data[field] * heal
        for field in _RANGE_FIELDS:
            if field in data:
                data[field] = data[field] * rng
        for field in _DURATION_FIELDS:
            if field in data:
                data[field] = data[field] * dur
        for field, mult in opt.get("field_mults", {}).items():
            if field in data:
                data[field] = data[field] * mult
        for field, value in opt.get("set_fields", {}).items():
            data[field] = value
        data["cooldown"] = data["cooldown"] * cd
    data["rank"] = rank
    return data


def skill_option_text(hero_key: str, skill_idx: int, rank: int, option_idx: int) -> str:
    """A short UI sentence for the shared option template."""
    return upgrade_options(hero_key, skill_idx, rank)[option_idx]["desc"]
