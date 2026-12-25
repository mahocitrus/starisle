#!/usr/bin/env python3
"""Capture the Store's 4:3 screenshots from the actual game renderer.

The script drives a real bot match (with a scripted player for one seat), pauses
at naturally reached states, renders the real App at 1024x768 and saves the
window surface.  It also picks a draft seed whose final teams match that match.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

os.environ.setdefault("SDL_VIDEODRIVER", "dummy")
os.environ.setdefault("SDL_AUDIODRIVER", "dummy")
os.environ.setdefault("PYGAME_HIDE_SUPPORT_PROMPT", "1")

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

import pygame

from src.app import App
from src.bot import _bot_wants_skill, _goal_for_bot
from src.draft import Draft
from src.game import Game
from src.geometry import BASE_CENTERS, dist, normalize, quantize8
from src.heroes import HERO_ORDER

OUT = ROOT / "store"
SIZE = (1024, 768)


def save_app(app: App, name: str) -> None:
    app.draw()
    app.present()
    path = OUT / name
    pygame.image.save(app.window, str(path))
    print(f"wrote {path} {app.window.get_size()}")


def blue_choice(d: Draft, blue_target: set[str], red_target: set[str]):
    team, kind = d.current
    if team != 0:
        return None
    if kind == "ban":
        return next((k for k in HERO_ORDER if k in d.available and k not in blue_target and k not in red_target), None)
    return next((k for k in HERO_ORDER if k in d.available and k in blue_target), None)


def find_draft(blue_target: set[str], red_target: set[str], stop_step: int):
    """Find a seed whose draft can yield those two teams, and stop at a human pick."""
    for seed in range(1, 4000):
        d = Draft(seed=seed)
        ok = True
        while not d.done and d.step < stop_step:
            team, kind = d.current
            if team == 1:
                d.bot_step()
                continue
            choice = blue_choice(d, blue_target, red_target)
            if choice is None:
                ok = False
                break
            d.apply(choice)
        if ok and d.step == stop_step and not d.done and d.is_human_turn():
            # Finish the draft in memory to ensure the seed can reach exactly these sets.
            while not d.done:
                team, kind = d.current
                if team == 1:
                    d.bot_step()
                else:
                    choice = blue_choice(d, blue_target, red_target)
                    if choice is None:
                        ok = False
                        break
                    d.apply(choice)
            if ok and set(d.blue_picks) == blue_target and set(d.red_picks) == red_target:
                return seed
    raise RuntimeError("no draft seed matched the requested final teams")


def build_draft_for_capture(seed: int, stop_step: int, blue_target: set[str], red_target: set[str]) -> Draft:
    d = Draft(seed=seed)
    while not d.done and d.step < stop_step:
        team, kind = d.current
        if team == 1:
            d.bot_step()
        else:
            # This matches the deterministic choice rule used in find_draft.
            choice = blue_choice(d, blue_target, red_target)
            if choice is None:
                raise RuntimeError("draft replay has no legal human choice")
            d.apply(choice)
    return d


class HumanDriver:
    """A tiny scripted input source for the player seat, for capture only."""

    def __init__(self, g: Game):
        self.g = g
        self.h = g.human
        assert self.h is not None
        self.goal = None
        self.mode = None
        self.waypoints: list[tuple[float, float]] = []
        self.repath_at = -1.0

    def input(self, dt: float) -> dict:
        g, h = self.g, self.h
        if not h.alive:
            return {"move": (0.0, 0.0), "basic": False, "skills": []}
        new_goal, new_mode = _goal_for_bot(g, h)
        if new_goal != self.goal or new_mode != self.mode or g.time >= self.repath_at or not self.waypoints:
            self.goal, self.mode = new_goal, new_mode
            raw = g.nav.find_path((h.x, h.y), self.goal, True)
            self.waypoints = [p for p in raw if dist(p[0], p[1], h.x, h.y) > 9.0]
            self.repath_at = g.time + 0.7
        while self.waypoints and dist(h.x, h.y, self.waypoints[0][0], self.waypoints[0][1]) < 10.0:
            self.waypoints.pop(0)
        if self.waypoints:
            wx, wy = self.waypoints[0]
            dx, dy = normalize(wx - h.x, wy - h.y)
        else:
            dx, dy = normalize(self.goal[0] - h.x, self.goal[1] - h.y)
        qx, qy = quantize8(dx, dy)
        t = g.hero_target(h, h.attack_range)
        stop = t is not None and self.mode not in ("retreat", "boss", "core")
        if stop:
            qx = qy = 0.0
        skills = [i for i in range(3) if _bot_wants_skill(g, h, i)]
        return {"move": (qx, qy), "basic": True, "skills": skills}


def choose_upgrade(g: Game) -> None:
    h = g.human
    guard = 0
    while h is not None and h.upgrade_points > 0 and not g.over and guard < 10:
        guard += 1
        opts = g.available_upgrades(h)
        if not opts:
            h.upgrade_points = 0
            break
        g.apply_upgrade(h, opts[0]["skill_idx"], opts[0]["option_idx"])


def drive_and_capture(app: App, blue: list[str], red: list[str], human_slot: int, seed: int = 4):
    """Auto-play one full bot match and capture natural gameplay states."""
    g = Game(blue, red, human_slot=human_slot, seed=seed)
    driver = HumanDriver(g)
    g.time = 1.0
    h = g.human
    captured = {"upgrade": False, "game": False}
    steps = 0
    snapshot_log = []
    while not g.over and steps < 28000:
        g.update(0.05, driver.input(0.05))
        steps += 1
        if g.over:
            break
        # The real UI pauses on every new upgrade point. Capture the first such
        # naturally reached overlay before the scripted choice consumes it.
        if h.upgrade_points > 0 and not captured["upgrade"]:
            app.scene = "game"
            app.game = g
            app.upgrade_options = g.available_upgrades(h)
            app.upgrade_selected = 0
            save_app(app, "screenshot-upgrade.png")
            app.upgrade_options = None
            captured["upgrade"] = True
            snapshot_log.append(("upgrade", round(g.time, 1), h.level, h.kills, h.deaths))
        choose_upgrade(g)
        if not captured["game"] and h.alive and h.hp_ratio() >= 0.35 and g.time >= 60.0:
            enemies = [e for e in g.red_heroes if e.alive and dist(h.x, h.y, e.x, e.y) < 240.0]
            effects = len(g.pending) + len(g.zones) + len(g.projectiles) + len(g.beams)
            visible_effects = len(g.pending) + len(g.zones) + len(g.projectiles)
            away_from_base = all(dist(h.x, h.y, *center) > 80.0 for center in BASE_CENTERS.values())
            if enemies and effects >= 3 and visible_effects >= 1 and away_from_base:
                app.scene = "game"
                app.game = g
                app.upgrade_options = None
                save_app(app, "screenshot-game.png")
                captured["game"] = True
                snapshot_log.append(("game", round(g.time, 1), h.level, h.kills, h.deaths, len(enemies), effects))
                print("game snapshot", g.time, "hpos", round(h.x), round(h.y), "enemies", len(enemies), "effects", effects)
    app.scene = "game"
    app.game = g
    app.upgrade_options = None
    save_app(app, "screenshot-result.png")
    print("result", g.over, g.winner, g.reason, round(g.time, 1), "upgrades", h.skill_ranks)
    print("snapshots", snapshot_log)
    return g


def main() -> int:
    OUT.mkdir(exist_ok=True)
    pygame.display.init()
    pygame.font.init()
    app = App()
    app.window = pygame.display.set_mode(SIZE, pygame.RESIZABLE)

    blue_target = {"lan", "zheng", "pan"}
    red_target = {"heng", "ya", "cen"}
    # A human pick at step 7 (after the first Blue pick) shows a rich history
    # plus a real remaining choice instead of the forced final hero.
    seed = find_draft(blue_target, red_target, stop_step=7)
    print("draft seed", seed)
    d = build_draft_for_capture(seed, stop_step=7, blue_target=blue_target, red_target=red_target)
    # Select the hero the replay strategy will pick next so the screenshot
    # highlights a legal choice rather than a banned card.
    next_pick = next(k for k in HERO_ORDER if k in d.available and k in blue_target)
    app.scene = "draft"
    app.draft = d
    app.draft_selected = HERO_ORDER.index(next_pick)
    app.bot_timer = 0.0
    save_app(app, "screenshot-draft.png")

    # Finish the same draft for the hero-choice screen and for the match roster.
    while not d.done:
        team, kind = d.current
        if team == 1:
            d.bot_step()
        else:
            choice = blue_choice(d, blue_target, red_target)
            if choice is None:
                raise RuntimeError("draft replay has no legal human choice")
            d.apply(choice)
    if set(d.blue_picks) != blue_target or set(d.red_picks) != red_target:
        raise RuntimeError(f"draft replay diverged: {d.blue_picks} / {d.red_picks}")
    app.scene = "choose"
    app.choose_selected = d.blue_picks.index("lan")
    save_app(app, "screenshot-choose.png")

    drive_and_capture(app, d.blue_picks, d.red_picks, d.blue_picks.index("lan"), seed=4)
    pygame.quit()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
