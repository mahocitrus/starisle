from __future__ import annotations

import importlib.util
import unittest
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class SmokeTests(unittest.TestCase):
    def test_assets_exist(self) -> None:
        self.assertTrue((ROOT / "assets" / "fonts" / "NotoSansSC-Variable.ttf").is_file())
        self.assertTrue((ROOT / "assets" / "fonts" / "OFL.txt").is_file())
        self.assertTrue((ROOT / "gizlet.toml").is_file())

    def test_pygame_is_available(self) -> None:
        self.assertIsNotNone(importlib.util.find_spec("pygame"))

    def test_audio_assets_are_complete_pcm(self) -> None:
        expected = {
            "ui_move", "ui_confirm", "ui_back", "pause", "basic",
            "cast_cone", "cast_line", "cast_zone", "cast_dash", "cast_buff", "cast_other",
            "hit_minion", "hit_hero", "hit_structure", "hit_shield", "hero_down",
            "kill_confirm", "respawn", "level_up", "upgrade", "shield", "heal",
            "camp_clear", "boss_spawn", "boss_down", "tower_fall", "core_down",
            "victory", "defeat", "draw", "buy",
        }
        audio_dir = ROOT / "assets" / "audio"
        found = {path.stem for path in audio_dir.glob("*.wav")}
        self.assertEqual(found, expected)
        for name in expected:
            with wave.open(str(audio_dir / f"{name}.wav"), "rb") as clip:
                self.assertEqual(clip.getnchannels(), 1, name)
                self.assertEqual(clip.getsampwidth(), 2, name)
                self.assertEqual(clip.getframerate(), 22050, name)
                self.assertGreater(clip.getnframes(), 0, name)


if __name__ == "__main__":
    unittest.main()
