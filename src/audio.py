"""Small resilient sound manager for Xianting.

The WAV clips in ``assets/audio/`` are original, procedurally generated files
(see ``scripts/build_audio.py``).  pygame.mixer is optional: on a host without
an audio device the game stays fully playable and simply runs silently.
"""

from __future__ import annotations

import os
import time
from pathlib import Path

import pygame

ROOT = Path(__file__).resolve().parents[1]
AUDIO_DIR = ROOT / "assets" / "audio"

# game cue -> sound file.  Shape-named cast cues fold onto a small set of
# voicings so every one of the thirty skills reads clearly without 30 files.
ALIASES = {
    "cast_boomerang": "cast_line",
    "cast_self_aoe": "cast_zone",
    "cast_self_buff": "cast_buff",
    "cast_mirror_dash": "cast_dash",
    "cast_line_zone": "cast_zone",
    "cast_single": "cast_other",
    "cast_other": "cast_other",
    "skill_upgrade": "upgrade",
}

VOLUMES = {
    "ui_move": 0.38,
    "ui_confirm": 0.52,
    "ui_back": 0.45,
    "pause": 0.42,
    "basic": 0.32,
    "cast_cone": 0.42,
    "cast_line": 0.40,
    "cast_zone": 0.38,
    "cast_dash": 0.44,
    "cast_buff": 0.36,
    "cast_other": 0.38,
    "hit_minion": 0.26,
    "hit_hero": 0.46,
    "hit_structure": 0.40,
    "hit_shield": 0.38,
    "hero_down": 0.52,
    "kill_confirm": 0.45,
    "respawn": 0.42,
    "level_up": 0.42,
    "upgrade": 0.45,
    "shield": 0.34,
    "heal": 0.36,
    "camp_clear": 0.45,
    "boss_spawn": 0.58,
    "boss_down": 0.58,
    "tower_fall": 0.55,
    "core_down": 0.62,
    "victory": 0.62,
    "defeat": 0.58,
    "draw": 0.46,
    "buy": 0.36,
}

# Long enough to prevent a team-fight's many simultaneous hits from clipping
# the mix, short enough that repeated attacks still feel connected.
THROTTLE = {
    "basic": 0.055,
    "cast_cone": 0.055,
    "cast_line": 0.055,
    "cast_zone": 0.07,
    "cast_dash": 0.06,
    "cast_buff": 0.08,
    "hit_minion": 0.035,
    "hit_hero": 0.045,
    "hit_structure": 0.07,
    "hit_shield": 0.05,
    "ui_move": 0.03,
}


class AudioManager:
    """Loads the game's short WAV cues once and plays throttled channels."""

    def __init__(self) -> None:
        self.enabled = False
        self.error = ""
        self.sounds: dict[str, pygame.mixer.Sound] = {}
        self._last: dict[str, float] = {}
        self.played = 0
        if os.environ.get("GIZLET_DISABLE_AUDIO") == "1":
            self.error = "disabled by GIZLET_DISABLE_AUDIO"
            return
        try:
            if pygame.mixer.get_init() is None:
                pygame.mixer.init(frequency=22050, size=-16, channels=1, buffer=512)
            pygame.mixer.set_num_channels(24)
            for path in sorted(AUDIO_DIR.glob("*.wav")):
                self.sounds[path.stem] = pygame.mixer.Sound(str(path))
            self.enabled = bool(self.sounds)
        except Exception as exc:  # missing device, web autoplay restriction, ...
            self.error = f"{type(exc).__name__}: {exc}"
            self.enabled = False

    def play(self, cue: str) -> None:
        if not self.enabled:
            return
        name = ALIASES.get(cue, cue)
        sound = self.sounds.get(name)
        if sound is None:
            return
        now = time.monotonic()
        if now - self._last.get(name, -1e9) < THROTTLE.get(name, 0.0):
            return
        self._last[name] = now
        try:
            channel = sound.play()
            self.played += 1
            if channel is not None:
                channel.set_volume(VOLUMES.get(name, 0.4))
        except Exception:
            # Audio must never break the frame loop.
            pass

    def stop(self) -> None:
        if self.enabled:
            try:
                pygame.mixer.stop()
            except Exception:
                pass

    def close(self) -> None:
        self.stop()
        if self.enabled:
            try:
                pygame.mixer.quit()
            except Exception:
                pass
        self.enabled = False
