"""The ten-hero pick/ban sequence used by the prototype."""

from __future__ import annotations

import random
from dataclasses import dataclass

from .heroes import HEROES, HERO_ORDER


# Blue ban, red ban, blue ban, red ban, then alternating red/blue picks.
DRAFT_ORDER: tuple[tuple[int, str], ...] = (
    (0, "ban"), (1, "ban"), (0, "ban"), (1, "ban"),
    (1, "pick"), (0, "pick"), (1, "pick"), (0, "pick"),
    (1, "pick"), (0, "pick"),
)


@dataclass
class DraftAction:
    team: int
    kind: str
    hero_key: str

    @property
    def team_name(self) -> str:
        return "蓝方" if self.team == 0 else "红方"

    @property
    def label(self) -> str:
        return f"{self.team_name}·{'禁用' if self.kind == 'ban' else '选择'} {HEROES[self.hero_key]['name']}"


class Draft:
    def __init__(self, seed: int = 7):
        self.rng = random.Random(seed)
        self.available: list[str] = list(HERO_ORDER)
        self.actions: list[DraftAction] = []
        self.blue_picks: list[str] = []
        self.red_picks: list[str] = []
        self.blue_bans: list[str] = []
        self.red_bans: list[str] = []

    @property
    def step(self) -> int:
        return len(self.actions)

    @property
    def done(self) -> bool:
        return self.step >= len(DRAFT_ORDER)

    @property
    def current(self) -> tuple[int, str] | None:
        return None if self.done else DRAFT_ORDER[self.step]

    @property
    def current_label(self) -> str:
        if self.done:
            return "选人完成"
        team, kind = DRAFT_ORDER[self.step]
        return f"{'蓝方' if team == 0 else '红方'}{'禁用' if kind == 'ban' else '选择'}"

    def is_human_turn(self) -> bool:
        if self.done:
            return False
        return DRAFT_ORDER[self.step][0] == 0

    def hero_state(self, hero_key: str) -> str:
        """'available', 'blue_ban', 'red_ban', 'blue_pick', 'red_pick'."""
        if hero_key in self.blue_bans:
            return "blue_ban"
        if hero_key in self.red_bans:
            return "red_ban"
        if hero_key in self.blue_picks:
            return "blue_pick"
        if hero_key in self.red_picks:
            return "red_pick"
        return "available"

    def apply(self, hero_key: str) -> DraftAction:
        if self.done:
            raise ValueError("draft is already complete")
        if hero_key not in self.available:
            raise ValueError(f"hero is not available: {hero_key}")
        team, kind = DRAFT_ORDER[self.step]
        self.available.remove(hero_key)
        action = DraftAction(team, kind, hero_key)
        self.actions.append(action)
        target = self.blue_picks if team == 0 else self.red_picks
        bans = self.blue_bans if team == 0 else self.red_bans
        (target if kind == "pick" else bans).append(hero_key)
        return action

    def _bot_pick(self) -> str:
        # Prefer a frontline and a jungler if the red roster is missing one.
        team_picks = self.red_picks
        missing_tank = not any(HEROES[k]["role"] == "tank" for k in team_picks)
        missing_jungle = not any(HEROES[k]["jungle"] for k in team_picks)
        pool = list(self.available)
        if missing_tank:
            tanks = [k for k in pool if HEROES[k]["role"] == "tank"]
            if tanks:
                return self.rng.choice(tanks)
        if missing_jungle:
            junglers = [k for k in pool if HEROES[k]["jungle"]]
            if junglers:
                return self.rng.choice(junglers)
        supports = [k for k in pool if HEROES[k]["role"] == "support"]
        if supports and self.rng.random() < 0.45:
            return self.rng.choice(supports)
        return self.rng.choice(pool)

    def bot_step(self) -> DraftAction:
        if self.done:
            raise ValueError("draft is already complete")
        team, kind = DRAFT_ORDER[self.step]
        if team == 0:
            raise ValueError("not a bot turn")
        if kind == "ban":
            # Ban a random available hero; keep the bot's preferences light.
            hero_key = self.rng.choice(self.available)
        else:
            hero_key = self._bot_pick()
        return self.apply(hero_key)
