"""Deliberately small bot brain for the v0.1 bot-match prototype."""

from __future__ import annotations

import math

from .geometry import BASE_CENTERS, BOSS_POSITION, CORE_POSITIONS, dist, lane_path, nearest_progress_on_path, normalize, path_length, point_at


def _enemies_near(game, hero, radius: float):
    return [
        u for u in game.all_units()
        if u.team != hero.team and game.is_targetable(u)
        and dist(hero.x, hero.y, u.x, u.y) <= radius + u.radius
    ]


def _bot_wants_skill(game, hero, idx: int) -> bool:
    if hero.skill_cd[idx] > 0 or hero.silence_until > game.time:
        return False
    skill = hero.skill(idx)
    shape = skill["shape"]
    ai = skill.get("ai", "attack")
    hp = hero.hp_ratio()
    if shape in ("cone", "line", "boomerang", "zone", "line_zone", "single"):
        target = game.hero_target(hero, float(skill.get("cast_range", 0.0)))
        return target is not None
    if shape == "self_aoe":
        radius = float(skill.get("radius", 70.0))
        if _enemies_near(game, hero, radius + 6.0):
            return True
        return ai == "defend" and hp < 0.7
    if shape == "self_buff":
        radius = float(skill.get("radius", 80.0))
        if hp < 0.8 or _enemies_near(game, hero, radius + 20.0):
            return True
        return False
    if shape == "dash":
        if ai == "escape" or skill.get("dash_mode") == "away":
            return hp < 0.52
        target = game.hero_target(hero, float(skill.get("cast_range", 140.0)))
        return target is not None
    if shape == "mirror_dash":
        if hero.mirror_until > game.time and hero.mirror_pos is not None:
            return hp < 0.45
        target = game.hero_target(hero, float(skill.get("cast_range", 150.0)))
        return target is not None
    return False


def _goal_for_bot(game, hero):
    """Return (goal_xy, mode).  Modes just make repath comparisons useful."""
    enemy_team = 1 - hero.team
    hp = hero.hp_ratio()
    base_x, base_y = BASE_CENTERS[hero.team]
    if hp < 0.28 and dist(hero.x, hero.y, base_x, base_y) > 48.0:
        return (base_x, base_y), "retreat"
    own_core = game.cores[hero.team]
    if game.core_open(hero.team):
        threats = [
            u for u in game.all_units()
            if u.team != hero.team and u.kind in ("hero", "minion")
            and dist(u.x, u.y, own_core.x, own_core.y) <= 520.0
        ]
        if threats:
            # Core is exposed: come home instead of racing the enemy to theirs.
            # Prefer enemy heroes, then whichever threat is closest to the core.
            threat = min(threats, key=lambda u: (0 if u.kind == "hero" else 1, dist(u.x, u.y, own_core.x, own_core.y)))
            return (threat.x, threat.y), "defend"
    # Both teams converge on the central boss when it is alive.
    if game.boss is not None and game.boss.alive and hp > 0.24:
        return (BOSS_POSITION[0], BOSS_POSITION[1]), "boss"
    # A low-HP player goes home regardless of the boss.
    if hp < 0.28:
        return (base_x, base_y), "retreat"
    if not game.core_open(enemy_team):
        if hero.lane_role == "jungle":
            # Clear the nearest live camp; after both are down, gank a lane.
            camps = [
                u for u in game.units
                if u.alive and u.kind == "camp" and getattr(u, "camp_slot", None) is not None
            ]
            if camps:
                c = min(camps, key=lambda u: dist(hero.x, hero.y, u.x, u.y))
                return (c.x, c.y), "camp"
            # A stand-in for a gank: go to the top-lane midpoint and fight whoever is nearby.
            lane = "top" if int(game.time) % 2 == 0 else "bottom"
            path = lane_path(hero.team, lane)
            total = path_length(path)
            return point_at(path, total * 0.58), "gank"
        lane = hero.lane_role if hero.lane_role in ("top", "bottom") else "top"
        # If this lane's tower is gone but the other lane's tower still guards
        # the core, rotate to the other lane instead of idling at an invulnerable core.
        if not game.towers[enemy_team][lane].alive:
            other = "bottom" if lane == "top" else "top"
            if game.towers[enemy_team][other].alive:
                lane = other
        path = lane_path(hero.team, lane)
        total = path_length(path)
        progress = nearest_progress_on_path((hero.x, hero.y), path)
        goal_progress = min(total, progress + 105.0)
        return point_at(path, goal_progress), "lane"
    # Both enemy towers are down: push the exposed core.
    core = game.enemy_core(hero.team)
    return (core.x, core.y), "core"


def _follow_goal(game, hero, goal, mode: str, dt: float, stop_moving: bool) -> None:
    if stop_moving:
        return
    now = game.time
    goal_moved = hero.ai_goal is None or dist(goal[0], goal[1], hero.ai_goal[0], hero.ai_goal[1]) > 34.0
    if goal_moved or not hero.ai_path or now - hero.ai_path_time >= 0.8:
        raw = game.nav.find_path((hero.x, hero.y), goal, allow_goal_snap=True)
        # Drop the start cell and any cell we are already standing on.
        hero.ai_path = [p for p in raw if dist(hero.x, hero.y, p[0], p[1]) > 9.0]
        if not hero.ai_path:
            hero.ai_path = [goal]
        hero.ai_goal = goal
        hero.ai_path_mode = mode
        hero.ai_path_time = now
    while hero.ai_path and dist(hero.x, hero.y, hero.ai_path[0][0], hero.ai_path[0][1]) <= 9.0:
        hero.ai_path.pop(0)
    if hero.ai_path:
        tx, ty = hero.ai_path[0]
        dx, dy = normalize(tx - hero.x, ty - hero.y)
        if dx or dy:
            game._move_unit(hero, dx, dy, dt)
    else:
        dx, dy = normalize(goal[0] - hero.x, goal[1] - hero.y)
        if dx or dy:
            game._move_unit(hero, dx, dy, dt)


def update_bot(game, hero, dt: float) -> None:
    """One small brain: attack, use skills, then walk toward a role goal."""
    if not hero.alive:
        return
    if hero.upgrade_points > 0:
        game.auto_spend(hero)

    target_in_attack = game.hero_target(hero, hero.attack_range)
    if target_in_attack is not None:
        game.hero_basic_attack(hero)
    for idx in range(3):
        # Don't waste a self-heal at full health, etc.; _bot_wants_skill decides.
        if _bot_wants_skill(game, hero, idx):
            game.cast_skill(hero, idx)

    goal, mode = _goal_for_bot(game, hero)
    hp = hero.hp_ratio()
    # In a fight, stop to attack while the highest-priority target is in basic
    # attack range.  Retreating and boss/routing movement keep going.
    stop = target_in_attack is not None and mode not in ("retreat", "boss", "core")
    if mode == "retreat":
        # Once at the fountain, wait for the regen tick rather than jittering.
        base_x, base_y = BASE_CENTERS[hero.team]
        if dist(hero.x, hero.y, base_x, base_y) < 35.0:
            stop = True
    _follow_goal(game, hero, goal, mode, dt, stop)
