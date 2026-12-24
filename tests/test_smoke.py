from __future__ import annotations

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class SmokeTests(unittest.TestCase):
    def test_assets_exist(self) -> None:
        self.assertTrue((ROOT / "assets" / "fonts" / "NotoSansSC-Variable.ttf").is_file())
        self.assertTrue((ROOT / "assets" / "fonts" / "OFL.txt").is_file())
        self.assertTrue((ROOT / "gizlet.toml").is_file())

    def test_pygame_is_available(self) -> None:
        self.assertIsNotNone(importlib.util.find_spec("pygame"))


if __name__ == "__main__":
    unittest.main()
