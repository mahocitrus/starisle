from __future__ import annotations

import math
import unittest

from src.bot import _bot_wants_skill, _goal_for_bot
from src.draft import DRAFT_ORDER, Draft
from src.game import (
    BLITZ_COOLDOWN_MULT,
    BLITZ_DURATION,
    BLITZ_GOLD_MULT,
    BLITZ_STRUCTURE_HP_MULT,
    BOSS_HP,
    BOSS_SPAWN_TIMES,
    CAMP_RESPAWN,
    GEAR,
    GEAR_BY_ID,
    GEAR_UPGRADES,
    MATCH_DURATION,
    MAX_LEVEL,
    PASSIVE_GOLD_RATE,
    RUNE_HEAL_PCT,
    RUNE_POSITIONS,
    RUNE_RESPAWN,
    RUNE_SPEED_BUFF_DURATION,
    RUNE_SPEED_BUFF_PCT,
    TOWER_AGGRO_SECONDS,
    XP_NEXT,
    Game,
    Unit,
    assign_roles,
)
from src.geometry import (
    BASE_CENTERS,
    BOT_LANE,
    CENTER,
    CAMP_POSITIONS,
    START_POSITIONS,
    TOP_LANE,
    lane_path,
    quantize8,
    is_walkable,
)
from src.heroes import (
    HERO_ORDER,
    HEROES,
    PASSIVES,
    GENERIC_UPGRADE_IDS,
    SIGNATURE_SKILL_IDX,
    SIGNATURE_UPGRADES,
    UPGRADE_TIERS,
    effective_skill,
    upgrade_options,
)


def new_game(blue=("pan", "zheng", "che"), red=("heng", "ya", "cen"), human_slot=0, seed=1, time=1.0, **kwargs):
    g = Game(list(blue), list(red), human_slot=human_slot, seed=seed, **kwargs)
    g.time = time
    return g


class DraftTests(unittest.TestCase):
    def test_sequence_consumes_full_pool(self):
        d = Draft(seed=123)
        seq = []
        while not d.done:
            if d.is_human_turn():
                seq.append((0, DRAFT_ORDER[d.step][1]))
                d.apply(d.available[0])
            else:
                team, kind = DRAFT_ORDER[d.step]
                seq.append((team, kind))
                d.bot_step()
        self.assertEqual(tuple(seq), DRAFT_ORDER)
        self.assertEqual(len(d.actions), 10)
        self.assertEqual(len(d.blue_bans), 2)
        self.assertEqual(len(d.red_bans), 2)
        self.assertEqual(len(d.blue_picks), 3)
        self.assertEqual(len(d.red_picks), 3)
        self.assertEqual(len(d.available), 0)
        used = d.blue_bans + d.red_bans + d.blue_picks + d.red_picks
        self.assertEqual(sorted(used), sorted(HERO_ORDER))
        self.assertEqual([a.team for a in d.actions if a.kind == "pick"], [1, 0, 1, 0, 1, 0])

    def test_cannot_reuse_banned_or_picked_hero(self):
        d = Draft(seed=1)
        d.apply("pan")
        with self.assertRaises(ValueError):
            d.apply("pan")

    def test_roles_can_fill_all_three_slots(self):
        roles = assign_roles(["pan", "zheng", "che"], human_slot=1)
        self.assertEqual(sorted(roles), ["bottom", "jungle", "top"])
        self.assertEqual(roles[1], "jungle")
        roles2 = assign_roles(["ying" if False else "pan", "luo", "che"], human_slot=None)
        self.assertEqual(sorted(roles2), ["bottom", "jungle", "top"])


class HeroDataTests(unittest.TestCase):
    def test_canonical_base_max_hp_values(self):
        expected = {
            "pan": 1900, "heng": 1750, "zheng": 1320, "jing": 1200, "ya": 1120,
            "lan": 1080, "zhuo": 1050, "cen": 1000, "luo": 930, "che": 880,
        }
        self.assertEqual(set(HEROES), set(expected))
        for key, hp in expected.items():
            self.assertEqual(HEROES[key]["max_hp"], hp)
            self.assertEqual(len(HEROES[key]["skills"]), 3)

    def test_upgrade_template_has_three_steps_of_two_options(self):
        self.assertEqual(len(UPGRADE_TIERS), 3)
        for tier in UPGRADE_TIERS:
            self.assertEqual(len(tier), 2)
            self.assertTrue(all("desc" in o and "name" in o for o in tier))

    def test_upgrade_changes_numbers_but_not_max_hp(self):
        base = effective_skill("pan", 0, [0, 0, 0], [[], [], []])
        better = effective_skill("pan", 0, [1, 0, 0], [[0], [], []])
        self.assertGreater(better["damage"], base["damage"])
        self.assertGreater(better["range"], base["range"])
        self.assertEqual(HEROES["pan"]["max_hp"], 1900)
        base2 = effective_skill("lan", 1, [0, 0, 0], [[], [], []])
        quick = effective_skill("lan", 1, [0, 1, 0], [[], [1], []])
        self.assertLess(quick["cooldown"], base2["cooldown"])
        self.assertEqual(quick["distance"], base2["distance"])
        wide = effective_skill("lan", 1, [0, 1, 0], [[], [0], []])
        self.assertGreater(wide["distance"], base2["distance"])

    def test_six_junglers_marked(self):
        junglers = {k for k, h in HEROES.items() if h["jungle"]}
        self.assertEqual(junglers, {"heng", "zheng", "jing", "ya", "lan", "cen"})

    def test_every_skill_has_a_hero_specific_tier_three_option(self):
        self.assertEqual(set(SIGNATURE_SKILL_IDX), set(HEROES))
        for key in HERO_ORDER:
            for idx in range(3):
                opts = upgrade_options(key, idx, 2)
                self.assertEqual(len(opts), 2, (key, idx))
                self.assertEqual(opts, SIGNATURE_UPGRADES[(key, idx)])
                unique = [o for o in opts if o["id"] not in GENERIC_UPGRADE_IDS]
                if idx == SIGNATURE_SKILL_IDX[key]:
                    self.assertEqual(len(unique), 2, (key, idx))
                else:
                    self.assertEqual(len(unique), 1, (key, idx))
                    self.assertIn(opts[1]["id"], GENERIC_UPGRADE_IDS)
                self.assertTrue(all(o["name"] and o["desc"] for o in unique))

    def test_signature_options_change_their_skill_fields(self):
        base = effective_skill("pan", 2, [0, 0, 0], [[], [], []])
        armored = effective_skill("pan", 2, [0, 0, 3], [[], [], [0, 0, 0]])
        mobile = effective_skill("pan", 2, [0, 0, 3], [[], [], [0, 0, 1]])
        self.assertGreater(armored["damage"], base["damage"])
        self.assertGreater(armored["knockback_first"], mobile["knockback_first"])
        self.assertLess(mobile["cooldown"], armored["cooldown"])
        self.assertGreater(mobile["distance"], base["distance"])

    def test_available_upgrades_offer_signature_names_at_tier_three(self):
        g = new_game(human_slot=0)
        h = g.human
        self.assertEqual(h.key, "pan")
        h.skill_ranks[2] = 2
        h.upgrade_points = 1
        names = [o["name"] for o in g.available_upgrades(h) if o["skill_idx"] == 2]
        self.assertEqual(names, ["破军", "游阵"])
        self.assertTrue(all(o["transforms"] for o in g.available_upgrades(h) if o["skill_idx"] == 2))
        self.assertTrue(all(o["signature"] for o in g.available_upgrades(h) if o["skill_idx"] == 2))

    def test_first_skill_has_one_exclusive_and_one_shared_tier_three(self):
        g = new_game(human_slot=0)
        h = g.human
        h.skill_ranks[0] = 2
        h.upgrade_points = 1
        opts = [o for o in g.available_upgrades(h) if o["skill_idx"] == 0]
        self.assertEqual([o["name"] for o in opts], ["定音", "极意·质变"])
        self.assertEqual([bool(o["signature"]) for o in opts], [True, False])

    def test_authored_tier_three_can_change_behavior_fields(self):
        base = effective_skill("ya", 0, [0, 0, 0], [[], [], []])
        evolved = effective_skill("ya", 0, [3, 0, 0], [[0, 0, 0], [], []])
        self.assertEqual(base["hits"], 2)
        self.assertEqual(evolved["hits"], 3)
        root = effective_skill("zheng", 1, [0, 3, 0], [[], [0, 0, 0], []])
        self.assertGreater(root["root_duration"], 0.0)


class GeometryTests(unittest.TestCase):
    def test_key_positions_are_walkable(self):
        for p in [
            *TOP_LANE,
            *BOT_LANE,
            *BASE_CENTERS.values(),
            *CAMP_POSITIONS,
            CENTER,
            *START_POSITIONS[0].values(),
            *START_POSITIONS[1].values(),
        ]:
            self.assertTrue(is_walkable(*p), p)

    def test_eight_direction_quantization(self):
        self.assertAlmostEqual(quantize8(1, 0)[0], 1.0)
        x, y = quantize8(1, 0.1)
        self.assertAlmostEqual(x, 1.0)
        self.assertAlmostEqual(y, 0.0)
        x, y = quantize8(0.6, 0.9)
        self.assertAlmostEqual(abs(x), abs(y))
        self.assertEqual(quantize8(0, 0), (0.0, 0.0))

    def test_navigation_connects_bases(self):
        g = new_game(human_slot=None)
        path = g.nav.find_path(BASE_CENTERS[0], BASE_CENTERS[1])
        self.assertGreater(len(path), 4)
        self.assertLess(math.dist(path[-1], BASE_CENTERS[1]), 20)

    def test_both_lanes_run_from_own_base_to_enemy_base(self):
        for team in (0, 1):
            for lane in ("top", "bottom"):
                path = lane_path(team, lane)
                # The road mesh sits a few units inside the base centre, by a
                # fixed blueprint offset that grows with MAP_SCALE.
                self.assertLess(math.dist(path[0], BASE_CENTERS[team]), 10.0, (team, lane))
                self.assertLess(math.dist(path[-1], BASE_CENTERS[1 - team]), 10.0, (team, lane))


class TargetingTests(unittest.TestCase):
    def _isolated(self):
        g = new_game(human_slot=None)
        h = g.blue_heroes[0]
        h.x, h.y = CENTER
        # Park real red heroes outside every range we query here.
        for r in g.red_heroes:
            r.x, r.y = 10.0, 10.0
        return g, h

    def test_heroes_first_then_highest_max_hp(self):
        g, h = self._isolated()
        r = g.red_heroes
        r[0].x, r[0].y = CENTER[0] + 20.0, CENTER[1]  # 衡, 1750
        r[1].x, r[1].y = CENTER[0] + 32.0, CENTER[1]  # 鸦, 1120
        r[2].x, r[2].y = CENTER[0] + 45.0, CENTER[1]  # 岑, 1000
        boss = Unit(-1, "boss", "测试野怪", CENTER[0] + 10.0, CENTER[1], 99999.0, radius=20.0)
        g.units.append(boss)
        # Even with a 99999-HP non-hero in range, an enemy hero is preferred.
        self.assertIs(g.hero_target(h, 80.0), r[0])
        for u in r:
            u.x, u.y = 10.0, 10.0
        # With no hero in range, the highest max HP non-hero wins.
        self.assertIs(g.hero_target(h, 80.0), boss)

    def test_nearest_tie_break_for_same_max_hp(self):
        g, h = self._isolated()
        near = Unit(1, "minion", "近", CENTER[0] + 45.0, CENTER[1], 300.0, radius=4.0)
        far = Unit(1, "minion", "远", CENTER[0] + 65.0, CENTER[1], 300.0, radius=4.0)
        g.units.extend([near, far])
        self.assertIs(g.hero_target(h, 100.0), near)

    def test_lower_hp_ratio_tie_break(self):
        g, h = self._isolated()
        left = Unit(1, "minion", "左", CENTER[0] - 50.0, CENTER[1], 300.0, radius=4.0)
        right = Unit(1, "minion", "右", CENTER[0] + 50.0, CENTER[1], 300.0, radius=4.0)
        left.hp = 150.0
        right.hp = 250.0
        g.units.extend([left, right])
        self.assertIs(g.hero_target(h, 100.0), left)

    def test_hero_target_ignores_protected_core(self):
        g, h = self._isolated()
        h.x, h.y = g.cores[1].x - 20.0, g.cores[1].y
        for t in g.towers[1].values():
            t.x, t.y = 10.0, 10.0
        self.assertFalse(g.core_open(1))
        self.assertIsNone(g.hero_target(h, 120.0))
        g.towers[1]["top"].alive = False
        self.assertIsNone(g.hero_target(h, 120.0))
        g.towers[1]["bottom"].alive = False
        self.assertTrue(g.core_open(1))
        self.assertIs(g.hero_target(h, 120.0), g.cores[1])


class StructureAndRuleTests(unittest.TestCase):
    def test_core_needs_both_towers_down(self):
        g = new_game(human_slot=None)
        core = g.cores[1]
        hero = g.blue_heroes[0]
        start = core.hp
        g.deal_damage(core, 500.0, 0, hero)
        self.assertEqual(core.hp, start)
        g.deal_damage(g.towers[1]["top"], 5000.0, 0, hero)
        self.assertEqual(core.hp, start)
        self.assertFalse(g.core_open(1))
        g.deal_damage(g.towers[1]["bottom"], 5000.0, 0, hero)
        self.assertTrue(g.core_open(1))
        g.deal_damage(core, 500.0, 0, hero)
        self.assertEqual(core.hp, start - 500.0)

    def test_timeout_uses_core_then_tower_durability(self):
        g = new_game(human_slot=None)
        g.cores[0].hp = g.cores[0].max_hp * 0.6
        g.cores[1].hp = g.cores[1].max_hp * 0.4
        g.settle_timeout()
        self.assertEqual((g.over, g.winner, g.reason), (True, 0, "timeout"))
        g2 = new_game(human_slot=None)
        g2.towers[0]["top"].hp = 0.9 * g2.towers[0]["top"].max_hp
        g2.towers[1]["top"].hp = 0.1 * g2.towers[1]["top"].max_hp
        # Equal core durability; the team with more total tower durability wins.
        g2.settle_timeout()
        self.assertEqual((g2.winner, g2.reason), (0, "timeout"))
        g3 = new_game(human_slot=None)
        g3.settle_timeout()
        self.assertEqual((g3.over, g3.winner, g3.reason), (True, None, "draw"))

    def test_match_hard_cap(self):
        g = new_game(human_slot=None, time=MATCH_DURATION - 0.01)
        g.next_wave = MATCH_DURATION + 1
        g.next_boss_idx = 2
        g.update(0.05)
        self.assertTrue(g.over)
        self.assertEqual(g.reason, "draw")

    def test_hero_levels_points_and_upgrade_application(self):
        g = new_game(human_slot=0)
        h = g.human
        self.assertEqual(h.level, 1)
        g.gain_xp(h, XP_NEXT[0])
        self.assertEqual(h.level, 2)
        self.assertEqual(h.upgrade_points, 1)
        old_max = h.max_hp
        self.assertEqual(h.max_hp, round(1900 * 1.07))
        self.assertAlmostEqual(h.hp, h.max_hp)
        opts = g.available_upgrades(h)
        self.assertEqual(len(opts), 6)
        self.assertTrue(g.apply_upgrade(h, 0, 0))
        self.assertEqual(h.skill_ranks, [1, 0, 0])
        self.assertEqual(h.upgrade_points, 0)
        self.assertFalse(g.apply_upgrade(h, 0, 0))
        self.assertEqual(h.max_hp, old_max)
        self.assertEqual(h.skill(0)["rank"], 1)

    def test_bots_spend_points_and_human_does_not(self):
        gb = new_game(human_slot=None)
        bot = gb.blue_heroes[0]
        gb.gain_xp(bot, XP_NEXT[0])
        self.assertEqual(bot.level, 2)
        self.assertEqual(bot.upgrade_points, 0)
        self.assertEqual(sum(bot.skill_ranks), 1)
        gh = new_game(human_slot=0)
        gh.gain_xp(gh.human, XP_NEXT[0])
        self.assertEqual(gh.human.upgrade_points, 1)
        self.assertEqual(sum(gh.human.skill_ranks), 0)

    def test_reaching_level_six(self):
        g = new_game(human_slot=None)
        bot = g.blue_heroes[0]
        g.gain_xp(bot, sum(XP_NEXT) + 99999.0)
        self.assertEqual(bot.level, MAX_LEVEL)
        self.assertEqual(bot.xp, 0.0)
        self.assertEqual(sum(bot.skill_ranks), 5)

    def test_boss_schedule_replacement_and_points(self):
        g = new_game(human_slot=0, time=BOSS_SPAWN_TIMES[0])
        g._maybe_spawn_boss()
        b1 = g.boss
        self.assertIsNotNone(b1)
        self.assertEqual(b1.max_hp, BOSS_HP[0])
        self.assertEqual(b1.kind, "boss")
        h = g.human
        before = h.upgrade_points
        blue_rank_before = sum(sum(x.skill_ranks) for x in g.blue_heroes[1:])
        g.deal_damage(b1, b1.hp + 100.0, 0, h)
        self.assertFalse(b1.alive)
        self.assertEqual(h.upgrade_points, before + 1)
        # The two automated teammates received a point and immediately spent it.
        blue_rank_after = sum(sum(x.skill_ranks) for x in g.blue_heroes[1:])
        self.assertEqual(blue_rank_after, blue_rank_before + 2)

        g2 = new_game(human_slot=None, time=BOSS_SPAWN_TIMES[0])
        g2._maybe_spawn_boss()
        first = g2.boss
        first.hp = 50.0
        g2.time = BOSS_SPAWN_TIMES[1]
        g2._maybe_spawn_boss()
        self.assertFalse(first.alive)
        self.assertIsNot(g2.boss, first)
        self.assertEqual(g2.boss.hp, BOSS_HP[1])
        self.assertEqual(sum(1 for u in g2.units if u.kind == "boss" and u.alive), 1)

    def test_camp_respawn_timer(self):
        g = new_game(human_slot=None, time=21.0)
        g._maybe_spawn_camps()
        self.assertEqual(len([u for u in g.units if u.kind == "camp" and u.alive]), 2)
        camp = next(u for u in g.units if u.kind == "camp" and u.alive)
        g.deal_damage(camp, camp.hp + 10.0, 0, g.blue_heroes[0])
        self.assertFalse(camp.alive)
        self.assertAlmostEqual(g.camp_slots[camp.camp_slot]["respawn_at"], g.time + CAMP_RESPAWN)
        g.time = g.camp_slots[camp.camp_slot]["respawn_at"] + 0.1
        g._maybe_spawn_camps()
        self.assertTrue(g.camp_slots[camp.camp_slot]["unit"].alive)


class SkillSmokeTests(unittest.TestCase):
    def test_all_thirty_base_skills_cast(self):
        for key in HERO_ORDER:
            others = [k for k in HERO_ORDER if k != key]
            blue = [key] + others[:2]
            red = others[2:5]
            g = new_game(blue=blue, red=red, human_slot=None, seed=2, time=1.0)
            hero = g.blue_heroes[0]
            hero.x, hero.y = CENTER
            for i, r in enumerate(g.red_heroes):
                r.x, r.y = CENTER[0] + 22.0 + i * 13.0, CENTER[1]
                r.max_hp = 5000.0
                r.hp = 5000.0
            for idx in range(3):
                hero.skill_cd = [0.0, 0.0, 0.0]
                ok = g.cast_skill(hero, idx)
                self.assertTrue(ok, f"{key} skill {idx} did not cast")
                for _ in range(4):
                    g.update(0.05)
        # No exception = pass.

    def test_bot_wants_skill_is_safe_for_every_hero(self):
        for key in HERO_ORDER:
            others = [k for k in HERO_ORDER if k != key]
            g = new_game(blue=[key] + others[:2], red=others[2:5], human_slot=None, seed=3, time=1.0)
            hero = g.blue_heroes[0]
            for idx in range(3):
                _bot_wants_skill(g, hero, idx)


class PlayerInputTests(unittest.TestCase):
    def test_human_move_basic_and_skill_input_path(self):
        g = new_game(human_slot=0)
        h = g.human
        h.x, h.y = CENTER
        target = g.red_heroes[0]
        target.x, target.y = CENTER[0] + 25.0, CENTER[1]
        target.max_hp = 5000.0
        target.hp = 5000.0
        for other in g.red_heroes[1:]:
            other.x, other.y = 10.0, 10.0
        x0, y0 = h.x, h.y
        g.update(0.05, {"move": (1.0, 0.2), "basic": True, "skills": [0]})
        self.assertGreater(h.x, x0)
        self.assertEqual(h.y, y0)  # small vertical component snaps to pure right
        self.assertGreater(h.attack_cd, 0.0)
        self.assertGreater(h.skill_cd[0], 0.0)
        for _ in range(8):
            g.update(0.05, {"move": (0.0, 0.0), "basic": False, "skills": []})
        self.assertLess(target.hp, 5000.0)


class FullMatchTests(unittest.TestCase):
    def test_full_bot_match_finishes_with_valid_reason(self):
        g = Game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=None, seed=1)
        while not g.over and g.time < MATCH_DURATION:
            g.update(0.05)
        self.assertTrue(g.over)
        self.assertLessEqual(g.time, MATCH_DURATION + 0.01)
        self.assertIn(g.reason, ("core", "timeout", "draw"))
        if g.reason == "core":
            self.assertIn(g.winner, (0, 1))
        self.assertGreater(g.wave_number, 5)
        self.assertGreater(max(h.level for h in g.heroes), 1)
        if g.time >= BOSS_SPAWN_TIMES[0]:
            self.assertGreater(g.next_boss_idx, 0)
        self.assertTrue(any(not t.alive for t in g.towers[0].values()) or any(not t.alive for t in g.towers[1].values()))


class EconomyAndFeedbackTests(unittest.TestCase):
    def test_last_hit_gold_and_assist_gold(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        mate = g.blue_heroes[1]
        mate.x, mate.y = h.x, h.y
        h.gold = 0.0
        mate.gold = 0.0
        minion = Unit(1, "minion", "测试兵", h.x + 20.0, h.y, 30.0, radius=4.0)
        g.units.append(minion)
        g.deal_damage(minion, 100.0, 0, h)
        self.assertFalse(minion.alive)
        self.assertAlmostEqual(h.gold, 26.0)
        self.assertAlmostEqual(mate.gold, 4.0)

    def test_items_auto_buy_and_change_stats(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        self.assertEqual(h.role, "damage")
        old_attack = h.attack_damage
        old_speed = h.move_speed
        h.gold = 340.0
        self.assertTrue(g.buy_gear(h, "edge"))
        self.assertEqual(h.items, ["edge"])
        self.assertAlmostEqual(h.attack_damage, old_attack + 14.0)
        h.gold = 400.0
        self.assertTrue(g.buy_gear(h, "echo"))
        self.assertEqual(h.items[-1], "echo")
        self.assertAlmostEqual(h.gear_cdr, 0.10)
        base_cd = h.skill(0)["cooldown"]
        self.assertTrue(g.cast_skill(h, 0))
        self.assertAlmostEqual(h.skill_cd[0], base_cd * 0.90, places=5)
        h.gold = 780.0
        self.assertTrue(g.buy_gear(h, "haste"))
        self.assertTrue(g.buy_gear(h, "leech"))
        self.assertEqual(h.items, ["edge", "echo", "haste", "leech"])
        self.assertAlmostEqual(h.move_speed, old_speed * 1.08)
        self.assertAlmostEqual(h.gear_vamp, 0.08)
        target = g.red_heroes[0]
        target.x, target.y = h.x + 20.0, h.y
        target.max_hp = target.hp = 5000.0
        h.hp = h.max_hp - 100.0
        before = h.hp
        g.deal_damage(target, 100.0, 0, h)
        self.assertAlmostEqual(h.hp - before, 8.0, places=5)

    def test_level_up_keeps_gear_bonuses(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        h.gold = 340.0
        self.assertTrue(g.buy_gear(h, "edge"))
        self.assertFalse(g.buy_gear(h, "edge"))
        self.assertEqual(h.items, ["edge"])
        gear_attack = h.attack_damage - h.base_attack_damage
        g.gain_xp(h, XP_NEXT[0])
        self.assertEqual(h.level, 2)
        expected = h.base_attack_damage * 1.05 + gear_attack
        self.assertAlmostEqual(h.attack_damage, expected, places=4)

    def test_bots_still_auto_buy(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        bot = g.blue_heroes[1]
        self.assertNotEqual(bot.role, "")
        bot.gold = 340.0
        g.auto_buy(bot)
        self.assertTrue(bot.items)
        self.assertAlmostEqual(bot.gold, 0.0)

    def test_hit_feedback_and_skill_cues(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        target = g.red_heroes[0]
        target.x, target.y = h.x + 20.0, h.y
        target.max_hp = target.hp = 5000.0
        g.cues.clear()
        g.particles.clear()
        g.floaters.clear()
        g.deal_damage(target, 120.0, 0, h)
        self.assertIn("hit_hero", g.cues)
        self.assertTrue(g.particles)
        self.assertTrue(g.floaters)
        self.assertEqual(g.floaters[-1].text, "120")
        g.cues.clear()
        h.attack_cd = 0.0
        self.assertTrue(g.hero_basic_attack(h))
        self.assertIn("basic", g.cues)
        g.cues.clear()
        h.skill_cd = [0.0, 0.0, 0.0]
        self.assertTrue(g.cast_skill(h, 0))
        self.assertIn("cast_line", g.cues)

    def test_camp_clear_buffs_nearby_team(self):
        g = new_game(human_slot=0, time=10.0)
        h = g.human
        mate = g.blue_heroes[1]
        mate.x, mate.y = h.x + 80.0, h.y
        camp = Unit(-1, "camp", "小野怪", h.x + 20.0, h.y, 30.0, radius=16.0)
        g.units.append(camp)
        g.deal_damage(camp, 100.0, 0, h)
        self.assertFalse(camp.alive)
        self.assertGreater(h.speed_buff_until, g.time)
        self.assertAlmostEqual(h.speed_buff_pct, 0.12)
        self.assertAlmostEqual(mate.speed_buff_pct, 0.12)
        self.assertIn("camp_clear", g.cues)

    def test_tower_retaliates_against_a_diving_hero(self):
        g = new_game(human_slot=None, time=50.0)
        tower = g.towers[1]["top"]
        attacker = g.blue_heroes[0]
        victim = g.red_heroes[0]
        attacker.x, attacker.y = tower.x - 30.0, tower.y
        victim.x, victim.y = tower.x + 10.0, tower.y
        minion = Unit(0, "minion", "测试兵", tower.x - 20.0, tower.y + 15.0, 500.0, radius=5.0)
        g.units.append(minion)
        self.assertIs(g._tower_target(tower), minion)
        g.deal_damage(victim, 20.0, 0, attacker)
        self.assertIs(g._tower_target(tower), attacker)
        g.time += TOWER_AGGRO_SECONDS + 0.1
        self.assertIs(g._tower_target(tower), minion)

    def test_bot_returns_to_defend_exposed_core(self):
        g = new_game(human_slot=None, time=120.0)
        for tower in g.towers[0].values():
            tower.alive = False
        hero = g.blue_heroes[0]
        hero.x, hero.y = CENTER
        invader = g.red_heroes[0]
        invader.x, invader.y = g.cores[0].x + 80.0, g.cores[0].y
        goal, mode = _goal_for_bot(g, hero)
        self.assertEqual(mode, "defend")
        self.assertEqual(goal, (invader.x, invader.y))
class PassiveTests(unittest.TestCase):
    def _game(self, key: str):
        others = [k for k in HERO_ORDER if k != key]
        return new_game(blue=(key,) + tuple(others[:2]), red=tuple(others[2:5]), human_slot=0)

    def _near_target(self, g, hero, distance: float = 25.0):
        target = g.red_heroes[0]
        hero.x, hero.y = CENTER
        target.x, target.y = CENTER[0] + distance, CENTER[1]
        target.max_hp = target.hp = 5000.0
        for other in g.red_heroes[1:]:
            other.x, other.y = 10.0, 10.0
        return target

    def test_every_hero_has_passive_text(self):
        self.assertEqual(set(PASSIVES), set(HEROES))
        for key in HERO_ORDER:
            self.assertTrue(PASSIVES[key]["name"], key)
            self.assertTrue(PASSIVES[key]["desc"], key)

    def test_pan_basic_attack_has_extra_burst_and_slow(self):
        g = self._game("pan")
        hero = g.human
        target = self._near_target(g, hero)
        hero.attack_cd = 0.0
        self.assertTrue(g.hero_basic_attack(hero))
        self.assertLess(target.hp, 5000.0 - hero.attack_damage)
        self.assertGreater(target.slow_until, g.time)
        self.assertGreater(hero.passive_ready_at, g.time)

    def test_heng_gets_speed_after_hero_damage(self):
        g = self._game("heng")
        hero = g.human
        attacker = g.red_heroes[0]
        g.deal_damage(hero, 20.0, 1, attacker)
        self.assertAlmostEqual(hero.speed_buff_pct, 0.15)
        self.assertGreater(hero.speed_buff_until, g.time)
        self.assertGreater(hero.passive_ready_at, g.time)

    def test_zheng_basic_attack_reduces_skill_cooldowns(self):
        g = self._game("zheng")
        hero = g.human
        self._near_target(g, hero, 20.0)
        hero.attack_cd = 0.0
        hero.skill_cd = [5.0, 5.0, 5.0]
        self.assertTrue(g.hero_basic_attack(hero))
        self.assertEqual(hero.skill_cd, [4.65, 4.65, 4.65])

    def test_jing_mirror_cast_grants_shield(self):
        g = self._game("jing")
        hero = g.human
        self.assertTrue(g.cast_skill(hero, 1))
        self.assertAlmostEqual(hero.alive_shield(g.time), 50.0)
        self.assertTrue(g.cast_skill(hero, 1))
        self.assertAlmostEqual(hero.alive_shield(g.time), 50.0)

    def test_ya_executes_low_health_heroes_with_basic_attack(self):
        g = self._game("ya")
        hero = g.human
        target = self._near_target(g, hero)
        target.max_hp = 1000.0
        target.hp = 300.0
        hero.attack_cd = 0.0
        self.assertTrue(g.hero_basic_attack(hero))
        self.assertAlmostEqual(300.0 - target.hp, hero.attack_damage * 1.20)

    def test_lan_gets_speed_after_casting(self):
        g = self._game("lan")
        hero = g.human
        self.assertTrue(g.cast_skill(hero, 0))
        self.assertAlmostEqual(hero.speed_buff_pct, 0.12)
        self.assertGreater(hero.speed_buff_until, g.time)

    def test_zhuo_deals_bonus_damage(self):
        g = self._game("zhuo")
        hero = g.human
        target = self._near_target(g, hero)
        g.deal_damage(target, 100.0, 0, hero)
        self.assertAlmostEqual(5000.0 - target.hp, 108.0)

    def test_cen_long_range_basic_attack_is_stronger(self):
        g = self._game("cen")
        hero = g.human
        target = self._near_target(g, hero, 160.0)
        hero.attack_cd = 0.0
        self.assertTrue(g.hero_basic_attack(hero))
        self.assertAlmostEqual(5000.0 - target.hp, hero.attack_damage * 1.15)

    def test_luo_aura_heals_and_shields_twenty_percent_more(self):
        g = self._game("luo")
        hero = g.human
        self.assertTrue(g.cast_skill(hero, 2))
        self.assertAlmostEqual(hero.alive_shield(g.time), 80.0 * 1.20)

    def test_che_aura_cleanses_slow_from_allies(self):
        g = self._game("che")
        hero = g.human
        mate = g.blue_heroes[1]
        mate.x, mate.y = hero.x + 20.0, hero.y
        mate.slow_until = g.time + 4.0
        mate.slow_pct = 0.3
        self.assertTrue(g.cast_skill(hero, 1))
        self.assertEqual(mate.slow_until, -1.0)
        self.assertEqual(mate.slow_pct, 0.0)
        self.assertGreater(mate.alive_shield(g.time), 0.0)


class DifficultyAndPracticeTests(unittest.TestCase):
    def test_difficulty_scales_only_enemy_hero_stats(self):
        standard = new_game()
        novice = new_game(difficulty="novice")
        veteran = new_game(difficulty="veteran")
        self.assertEqual(standard.difficulty, "standard")
        self.assertEqual(novice.difficulty, "novice")
        self.assertAlmostEqual(novice.red_heroes[0].max_hp, standard.red_heroes[0].max_hp * 0.88)
        self.assertAlmostEqual(veteran.red_heroes[0].max_hp, standard.red_heroes[0].max_hp * 1.12)
        self.assertAlmostEqual(novice.red_heroes[0].attack_damage, standard.red_heroes[0].attack_damage * 0.86)
        self.assertAlmostEqual(veteran.red_heroes[0].attack_damage, standard.red_heroes[0].attack_damage * 1.12)
        self.assertEqual(novice.blue_heroes[0].max_hp, standard.blue_heroes[0].max_hp)
        self.assertEqual(veteran.blue_heroes[0].attack_damage, standard.blue_heroes[0].attack_damage)

    def test_unknown_difficulty_falls_back_to_standard(self):
        self.assertEqual(new_game(difficulty="impossible").difficulty, "standard")

    def test_practice_protects_blue_structures_but_red_ones_are_damageable(self):
        practice = new_game(practice=True)
        blue_tower = practice.towers[0]["top"]
        blue_core = practice.cores[0]
        before = blue_tower.hp
        self.assertEqual(practice.deal_damage(blue_tower, 500.0, 1), 0.0)
        self.assertEqual(blue_tower.hp, before)
        self.assertEqual(practice.deal_damage(blue_core, 500.0, 1), 0.0)
        red_tower = practice.towers[1]["top"]
        red_before = red_tower.hp
        self.assertGreater(practice.deal_damage(red_tower, 100.0, 0), 0.0)
        self.assertLess(red_tower.hp, red_before)

    def test_standard_matches_still_damage_blue_structures(self):
        standard = new_game()
        blue_tower = standard.towers[0]["top"]
        before = blue_tower.hp
        self.assertGreater(standard.deal_damage(blue_tower, 100.0, 1), 0.0)
        self.assertLess(blue_tower.hp, before)


class BlitzModeTests(unittest.TestCase):
    def test_blitz_shortens_match_and_boss_timers(self):
        g = new_game(blitz=True)
        self.assertTrue(g.blitz)
        self.assertEqual(g.match_duration, BLITZ_DURATION)
        self.assertEqual(g.boss_spawn_times, (150.0, 300.0))
        self.assertEqual(new_game().match_duration, MATCH_DURATION)
        self.assertEqual(new_game().boss_spawn_times, (300.0, 600.0))

    def test_blitz_gives_faster_gold_and_weaker_structures_but_also_faster_skills(self):
        standard = new_game()
        blitz = new_game(blitz=True)
        self.assertAlmostEqual(
            blitz.towers[0]["top"].max_hp,
            standard.towers[0]["top"].max_hp * BLITZ_STRUCTURE_HP_MULT,
        )
        self.assertAlmostEqual(blitz.cores[0].max_hp, standard.cores[0].max_hp * BLITZ_STRUCTURE_HP_MULT)
        h = blitz.human
        h.gold = 0.0
        blitz.update_hero_passives(1.0)
        self.assertAlmostEqual(h.gold, PASSIVE_GOLD_RATE * BLITZ_GOLD_MULT)
        h.skill_cd[0] = 0.0
        self.assertTrue(blitz.cast_skill(h, 0))
        self.assertAlmostEqual(h.skill_cd[0], h.skill(0)["cooldown"] * BLITZ_COOLDOWN_MULT, places=4)
        std_h = standard.human
        std_h.skill_cd[0] = 0.0
        self.assertTrue(standard.cast_skill(std_h, 0))
        self.assertAlmostEqual(std_h.skill_cd[0], std_h.skill(0)["cooldown"], places=4)

    def test_blitz_timeout_uses_its_own_duration(self):
        g = new_game(blitz=True)
        g.time = BLITZ_DURATION - 0.01
        g.next_wave = BLITZ_DURATION + 1.0
        g.next_boss_idx = len(g.boss_spawn_times)
        g.update(0.02)
        self.assertTrue(g.over)
        self.assertEqual(g.reason, "draw")


class RuneTests(unittest.TestCase):
    def test_runes_start_active_on_walkable_river_positions(self):
        g = new_game()
        self.assertEqual(len(g.runes), 2)
        self.assertEqual({rune["pos"] for rune in g.runes}, set(RUNE_POSITIONS))
        for rune in g.runes:
            self.assertTrue(is_walkable(*rune["pos"]))
            self.assertEqual(rune["respawn_at"], 0.0)

    def test_rune_heals_grants_speed_and_respawns(self):
        g = new_game(time=10.0)
        h = g.human
        h.x, h.y = RUNE_POSITIONS[0]
        h.hp = h.max_hp * 0.5
        before = h.hp
        g.update_runes(0.016)
        self.assertAlmostEqual(h.hp, before + h.max_hp * RUNE_HEAL_PCT)
        self.assertAlmostEqual(h.speed_buff_pct, RUNE_SPEED_BUFF_PCT)
        self.assertGreater(h.speed_buff_until, g.time)
        self.assertAlmostEqual(h.speed_buff_until, g.time + RUNE_SPEED_BUFF_DURATION)
        self.assertAlmostEqual(g.runes[0]["respawn_at"], g.time + RUNE_RESPAWN)
        h.hp = before
        g.update_runes(0.016)
        self.assertAlmostEqual(h.hp, before)
        g.time = g.runes[0]["respawn_at"] + 0.01
        g.update_runes(0.016)
        self.assertGreater(h.hp, before)


class GearUpgradeTests(unittest.TestCase):
    def test_all_six_base_items_can_upgrade_once_and_apply_deltas(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        h.gold = 100000.0
        bases = ("edge", "echo", "bulwark", "haste", "leech", "resonance")
        for base in bases:
            self.assertTrue(g.buy_gear(h, base))
        old_attack = h.attack_damage
        old_hp = h.max_hp
        old_speed = h.move_speed
        for base in bases:
            self.assertTrue(g.upgrade_gear(h, base), base)
        self.assertEqual(h.items, [f"{base}_plus" for base in bases])
        self.assertAlmostEqual(h.attack_damage - old_attack, (30 - 14) + 8 + (28 - 16))
        self.assertAlmostEqual(h.max_hp - old_hp, (480 - 240) + (260 - 120))
        self.assertAlmostEqual(h.move_speed, old_speed * (1.14 / 1.08))
        self.assertAlmostEqual(h.gear_cdr, 0.18)
        self.assertAlmostEqual(h.gear_vamp, 0.14)
        for base in bases:
            self.assertFalse(g.upgrade_gear(h, base))
        self.assertEqual(len(h.items), 6)

    def test_upgrade_requires_owned_base_and_enough_gold(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        h.gold = 340.0
        self.assertTrue(g.buy_gear(h, "edge"))
        h.gold = 519.0
        self.assertFalse(g.upgrade_gear(h, "edge"))
        self.assertEqual(h.items, ["edge"])
        h.gold = 520.0
        self.assertTrue(g.upgrade_gear(h, "edge"))
        self.assertEqual(h.items, ["edge_plus"])
        self.assertAlmostEqual(h.gold, 0.0)
        self.assertFalse(g.upgrade_gear(h, "echo"))

    def test_bots_upgrade_their_gear_when_rich(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        bot = g.blue_heroes[1]
        bot.gold = 100000.0
        g.auto_buy(bot)
        self.assertEqual(len(bot.items), 6)
        self.assertTrue(all(item.endswith("_plus") for item in bot.items), bot.items)

    def test_each_base_item_has_two_distinct_branches(self):
        self.assertEqual(set(GEAR_UPGRADES), {gear["id"] for gear in GEAR})
        seen: set[str] = set()
        for base, branches in GEAR_UPGRADES.items():
            self.assertEqual(len(branches), 2, base)
            self.assertNotEqual(branches[0]["id"], branches[1]["id"])
            self.assertNotEqual(branches[0]["desc"], branches[1]["desc"])
            for branch in branches:
                self.assertEqual(branch["base"], base)
                self.assertIn(branch["id"], GEAR_BY_ID)
                self.assertNotIn(branch["id"], seen)
                self.assertGreater(branch["cost"], 0)
                seen.add(branch["id"])
        # Bot choices are deterministic but spread across slots and roles.
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        self.assertEqual({g._bot_upgrade_choice(bot, "edge") for bot in g.blue_heroes}, {0, 1})

    def test_second_branch_trades_raw_power_for_utility_and_is_exclusive(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0)
        h = g.human
        h.gold = 100000.0
        self.assertTrue(g.buy_gear(h, "edge"))
        self.assertTrue(g.buy_gear(h, "echo"))
        old_attack = h.attack_damage
        old_speed = h.move_speed
        self.assertTrue(g.upgrade_gear(h, "edge", 1))
        self.assertEqual(h.items, ["edge_vamp_plus", "echo"])
        self.assertAlmostEqual(h.attack_damage, old_attack + (20.0 - 14.0))
        self.assertAlmostEqual(h.gear_vamp, 0.06)
        self.assertFalse(g.upgrade_gear(h, "edge", 0))
        self.assertFalse(g.upgrade_gear(h, "edge", 2))
        self.assertTrue(g.upgrade_gear(h, "echo", 1))
        self.assertEqual(h.items, ["edge_vamp_plus", "echo_swift_plus"])
        self.assertAlmostEqual(h.gear_cdr, 0.12)
        self.assertAlmostEqual(h.move_speed, old_speed * 1.06)


class BountyAndAssistTests(unittest.TestCase):
    def test_shutdown_bounty_and_assist_are_awarded(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0, time=60.0)
        h = g.human
        mate = g.blue_heroes[1]
        victim = g.red_heroes[0]
        h.x, h.y = CENTER
        mate.x, mate.y = CENTER[0] + 20.0, CENTER[1]
        victim.x, victim.y = CENTER[0] + 30.0, CENTER[1]
        victim.kill_streak = 4
        h.gold = 0.0
        g.handle_death(victim, 0, h)
        self.assertEqual(h.kills, 1)
        self.assertEqual(h.kill_streak, 1)
        self.assertEqual(victim.kill_streak, 0)
        self.assertEqual(mate.assists, 1)
        self.assertAlmostEqual(h.gold, 120.0 + 100.0)  # 4-streak shutdown bounty
        self.assertIn("终结", g.announce)
        self.assertGreater(g.announce_until, g.time)

    def test_streaks_show_announcements_and_reset_on_death(self):
        g = new_game(blue=("lan", "zheng", "pan"), human_slot=0, time=60.0)
        h = g.human
        h.x, h.y = CENTER
        for index in (0, 1):
            victim = g.red_heroes[index]
            victim.x, victim.y = CENTER[0] + 20.0, CENTER[1]
            if index == 1:
                h.kill_streak = 2  # next kill reaches three
            g.handle_death(victim, 0, h)
        self.assertEqual(h.kill_streak, 3)
        self.assertIn("连杀", g.announce)
        self.assertEqual(g.red_heroes[1].kill_streak, 0)
        g.handle_death(h, 1, g.red_heroes[2])
        self.assertEqual(h.kill_streak, 0)


class AnnouncementTests(unittest.TestCase):
    def test_hero_kill_sets_center_announcement(self):
        g = new_game()
        victim = g.red_heroes[0]
        g.time = 12.0
        g.handle_death(victim, 0, g.human)
        self.assertIn("击败", g.announce)
        self.assertGreater(g.announce_until, g.time)

    def test_tower_and_boss_events_set_center_announcements(self):
        g = new_game()
        g.time = 60.0
        g.handle_death(g.towers[1]["top"], 0, g.human)
        self.assertIn("门塔", g.announce)
        g.time = 300.0
        g._maybe_spawn_boss()
        self.assertIn("Boss", g.announce)
        self.assertGreater(g.announce_until, g.time)


if __name__ == "__main__":
    unittest.main()
