"""Browser entry point used by the Pyodide web build.

Pyodide has no worker or event loop of its own here: game.js calls ``step`` from
requestAnimationFrame, passing only the Gizlet buttons and left stick read
through gizlet-input.  The desktop entry in app.py and this module share the
same App, renderer and simulation.
"""

from __future__ import annotations

import json
import os
from typing import Any

_app: Any = None


def boot(width: int = 1024, height: int = 576) -> str:
    global _app
    from .app import App

    _app = App(web=True, web_size=(max(320, int(width)), max(240, int(height))))
    return "ok"


def resize(width: int, height: int) -> None:
    if _app is not None:
        _app.resize_web(int(width), int(height))


def step(bits: int, press_bits: int, left_x: float, left_y: float, active: bool, dt: float) -> None:
    if _app is None:
        return
    _app.web_frame(int(bits), int(press_bits), float(left_x), float(left_y), bool(active), float(dt))


def status() -> str:
    """Small state snapshot for the real browser tests and diagnostics."""
    if _app is None:
        return json.dumps({"scene": "booting"})
    app = _app
    payload: dict[str, Any] = {
        "scene": app.scene,
        "pause_open": bool(app.pause_open),
        "shop_open": bool(getattr(app, "shop_open", False)),
        "upgrade_overlay": app.upgrade_options is not None,
        "difficulty": getattr(app, "difficulty", "standard"),
        "practice_mode": bool(getattr(app, "practice_mode", False)),
        "blitz_mode": bool(getattr(app, "blitz_mode", False)),
        "web": True,
        "audio_enabled": bool(getattr(getattr(app, "audio", None), "enabled", False)),
        "audio_error": getattr(getattr(app, "audio", None), "error", ""),
        "audio_played": getattr(getattr(app, "audio", None), "played", 0),
    }
    if app.draft is not None:
        payload.update({
            "draft_step": app.draft.step,
            "draft_human": app.draft.is_human_turn(),
            "draft_done": app.draft.done,
            "blue_picks": list(app.draft.blue_picks),
        })
    if app.game is not None:
        game = app.game
        human = game.human
        payload.update({
            "game_time": round(game.time, 3),
            "game_over": bool(game.over),
            "winner": game.winner,
            "reason": game.reason,
            "game_difficulty": getattr(game, "difficulty", "standard"),
            "game_practice": bool(getattr(game, "practice", False)),
            "game_blitz": bool(getattr(game, "blitz", False)),
            "human_level": human.level if human is not None else None,
            "human_alive": human.alive if human is not None else None,
            "human_upgrade_points": human.upgrade_points if human is not None else None,
            "human_hp": round(human.hp, 1) if human is not None else None,
            "human_x": round(human.x, 2) if human is not None else None,
            "human_y": round(human.y, 2) if human is not None else None,
            "human_gold": round(human.gold, 1) if human is not None else None,
            "human_items": list(human.items) if human is not None else [],
        })
    return json.dumps(payload, ensure_ascii=False)


def test_finish(winner: int = 0) -> bool:
    """Let the browser test exercise the result buttons without waiting out a match."""
    if _app is None or _app.game is None or _app.game.over:
        return False
    _app.upgrade_options = None
    _app.game.finish(int(winner), "core")
    return True


def test_grant_gold(amount: float = 400.0) -> bool:
    """Let browser tests exercise the pause-menu shop without farming a lane."""
    if _app is None or _app.game is None or _app.game.human is None:
        return False
    _app.game.gain_gold(_app.game.human, float(amount))
    return True
