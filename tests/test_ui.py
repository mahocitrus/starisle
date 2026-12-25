from __future__ import annotations

import os
import unittest

os.environ.setdefault("SDL_VIDEODRIVER", "dummy")
os.environ.setdefault("SDL_AUDIODRIVER", "dummy")

import pygame

from src.app import App, InputFrame
from src.draft import Draft
from src.game import Game
from src.heroes import HERO_ORDER


def frame(pressed=(), click=None, move=(0.0, 0.0), held=()):
    return InputFrame(move, set(held), set(pressed), [], click, move)


class HeadlessUITests(unittest.TestCase):
    @classmethod
    def tearDownClass(cls):
        pygame.quit()

    def test_title_drafts_and_all_draw_routes(self):
        app = App()
        app.scene = "title"
        app.draw()
        app.start_draft()
        app.draw()
        self.assertEqual(app.scene, "draft")
        # Draft screen after some actions.
        app.draft.apply("zheng")
        app.draft.bot_step()
        app.draw()
        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=1)
        app.draw()
        self.assertIsNotNone(app.game)
        # Upgrade overlay route.
        h = app.game.human
        h.upgrade_points = 1
        app._open_upgrade_overlay_if_needed()
        self.assertIsNotNone(app.upgrade_options)
        app.draw()
        app.upgrade_options = None
        # Result route.
        g = Game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=None, seed=1)
        g.time = 100.0
        g.finish(0, "core")
        app.game = g
        app.draw()

    def test_full_draft_click_to_choose_to_game(self):
        app = App()
        app.start_draft()
        guard = 0
        while app.scene == "draft" and guard < 60:
            guard += 1
            self.assertIsNotNone(app.draft)
            d = app.draft
            if d.is_human_turn():
                avail_idx = next(i for i, k in enumerate(HERO_ORDER) if k in d.available)
                click = app._draft_card_rects()[avail_idx].center
                before = d.step
                app.handle_input(frame(click=click), 0.016)
                self.assertEqual(d.step, before + 1)
            else:
                app.bot_timer = 0.0
                app.handle_input(frame(), 0.016)
        self.assertEqual(app.scene, "choose", f"guard={guard}")
        self.assertEqual(len(app.draft.blue_picks), 3)
        self.assertEqual(len(app.draft.red_picks), 3)
        app.draw()
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.scene, "game")
        self.assertIsNotNone(app.game)
        self.assertEqual(app.game.human.slot, app.choose_selected)

    def test_upgrade_overlay_pauses_then_applies(self):
        app = App()
        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=0)
        g = app.game
        h = g.human
        h.upgrade_points = 1
        app._open_upgrade_overlay_if_needed()
        self.assertIsNotNone(app.upgrade_options)
        self.assertEqual(len(app.upgrade_options), 6)
        t_before = g.time
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertIsNone(app.upgrade_options)
        self.assertEqual(h.skill_ranks[0], 1)
        self.assertEqual(h.upgrade_points, 0)
        self.assertEqual(g.time, t_before)
        # The next frame, the game is running again.
        app.handle_input(frame(), 0.016)
        self.assertGreater(g.time, t_before)

    def test_pause_overlay_freezes_then_resumes_or_returns(self):
        app = App()
        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=0)
        g = app.game
        app.handle_input(frame(pressed={"START"}), 0.016)
        self.assertTrue(app.pause_open)
        self.assertEqual(g.time, 0.0)
        app.draw()
        app.handle_input(frame(pressed={"START"}), 0.016)
        self.assertFalse(app.pause_open)
        app.handle_input(frame(), 0.016)
        self.assertGreater(g.time, 0.0)
        # Open the menu again, move to "返回标题", confirm.
        app.handle_input(frame(pressed={"START"}), 0.016)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["down"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.pause_selected, 1)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.scene, "title")
        self.assertFalse(app.pause_open)

    def test_result_buttons_and_window_scaling(self):
        app = App()
        g = Game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=None, seed=1)
        g.finish(1, "core")
        app.scene = "game"
        app.game = g
        app.draw()
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.scene, "draft")
        app.scene = "game"
        app.game = g
        app.handle_input(frame(pressed={"B"}), 0.016)
        self.assertEqual(app.scene, "title")
        # Render at the smallest supported handheld size.
        app.window = pygame.display.set_mode((640, 480), pygame.RESIZABLE)
        app.scene = "title"
        app.draw()
        app.present()
        self.assertEqual(app.view_rect.size, (640, 480))
        app.start_draft()
        app.draw()
        app.present()

    def test_direction_edge_and_click_mapping(self):
        app = App()
        # Polling reads the real keyboard; all-up gives no direction edge.
        inp = app.poll_input(0.016)
        self.assertNotIn("A", inp.pressed)
        # Mouse click mapping is converted to canvas coordinates.
        app.view_rect = pygame.Rect(0, 0, 960, 720)
        app.pending_click = (400.0, 300.0)
        inp2 = app.poll_input(0.016)
        self.assertEqual(inp2.click, (400.0, 300.0))


if __name__ == "__main__":
    unittest.main()
