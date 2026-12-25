from __future__ import annotations

import os
import unittest

os.environ.setdefault("SDL_VIDEODRIVER", "dummy")
os.environ.setdefault("SDL_AUDIODRIVER", "dummy")

import pygame

from src.app import App, InputFrame
from src.draft import Draft
from src.game import Game
from src.geometry import CENTER, WORLD_H, WORLD_W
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

    def test_choose_y_opens_hero_kit_and_cycles_candidates(self):
        app = App()
        app.draft = Draft()
        app.draft.blue_picks = ["lan", "zheng", "pan"]
        app.draft.red_picks = ["heng", "ya", "cen"]
        app.scene = "choose"
        app.choose_selected = 0
        app.handle_input(frame(pressed={"Y"}), 0.016)
        self.assertTrue(app.kit_open)
        app.draw()
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["right"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.choose_selected, 1)
        self.assertTrue(app.kit_open)
        app.handle_input(frame(pressed={"B"}), 0.016)
        self.assertFalse(app.kit_open)
        self.assertEqual(app.scene, "choose")

    def test_title_difficulty_and_practice_mode_carry_into_the_match(self):
        app = App()
        app.scene = "title"
        right = InputFrame((0.0, 0.0), set(), set(), ["right"], None, (0.0, 0.0))
        left = InputFrame((0.0, 0.0), set(), set(), ["left"], None, (0.0, 0.0))
        app.handle_input(right, 0.016)
        self.assertEqual(app.difficulty, "veteran")
        app.handle_input(left, 0.016)
        self.assertEqual(app.difficulty, "standard")
        app.handle_input(left, 0.016)
        self.assertEqual(app.difficulty, "novice")
        app.handle_input(frame(pressed={"X"}), 0.016)
        self.assertTrue(app.practice_mode)
        self.assertEqual(app.scene, "title")
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.scene, "draft")
        guard = 0
        while app.scene == "draft" and guard < 60:
            guard += 1
            d = app.draft
            if d.is_human_turn():
                avail_idx = next(i for i, k in enumerate(HERO_ORDER) if k in d.available)
                click = app._draft_card_rects()[avail_idx].center
                app.handle_input(frame(click=click), 0.016)
            else:
                app.bot_timer = 0.0
                app.handle_input(frame(), 0.016)
        self.assertEqual(app.scene, "choose")
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.scene, "game")
        self.assertEqual(app.game.difficulty, "novice")
        self.assertTrue(app.game.practice)
        tower = app.game.towers[0]["top"]
        before = tower.hp
        self.assertEqual(app.game.deal_damage(tower, 100.0, 1), 0.0)
        self.assertEqual(tower.hp, before)
        app.draw()

    def test_title_x_cycles_standard_training_and_blitz(self):
        app = App()
        app.scene = "title"
        app.handle_input(frame(pressed={"X"}), 0.016)
        self.assertTrue(app.practice_mode)
        self.assertFalse(app.blitz_mode)
        app.handle_input(frame(pressed={"X"}), 0.016)
        self.assertFalse(app.practice_mode)
        self.assertTrue(app.blitz_mode)
        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=0)
        self.assertTrue(app.game.blitz)
        self.assertFalse(app.game.practice)
        self.assertEqual(app.game.match_duration, 480.0)
        app.draw()
        app._restart_to_title()
        app.handle_input(frame(pressed={"X"}), 0.016)
        self.assertFalse(app.blitz_mode)
        self.assertFalse(app.practice_mode)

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
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["down"], None, (0.0, 0.0)), 0.016)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["down"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.pause_selected, 3)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.scene, "title")
        self.assertFalse(app.pause_open)

    def test_pause_sound_toggle_and_tutorial_pages(self):
        app = App()
        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=0)
        was_enabled = app.audio.enabled
        app.handle_input(frame(pressed={"START"}), 0.016)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["down"], None, (0.0, 0.0)), 0.016)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["down"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.pause_selected, 2)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.audio.enabled, not was_enabled)
        self.assertFalse(app.shop_open)
        self.assertEqual(app.game.time, 0.0)
        app.draw()
        app.handle_input(frame(pressed={"START"}), 0.016)
        self.assertFalse(app.pause_open)
        app.scene = "title"
        app.handle_input(frame(pressed={"Y"}), 0.016)
        self.assertTrue(app.tutorial_open)
        self.assertEqual(app.tutorial_page, 0)
        app.draw()
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.tutorial_page, 1)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["right"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.tutorial_page, 2)
        app.draw()
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertFalse(app.tutorial_open)
        self.assertTrue(app.tutorial_seen)
        self.assertEqual(app.scene, "title")

    def test_pause_shop_buys_gear_and_keeps_game_paused(self):
        app = App(web=True, web_size=(960, 540))
        app.start_game(["lan", "zheng", "pan"], ["heng", "ya", "cen"], human_slot=0)
        g = app.game
        h = g.human
        h.gold = 1000.0
        app.handle_input(frame(pressed={"START"}), 0.016)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["down"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.pause_selected, 1)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertTrue(app.shop_open)
        app.draw()
        self.assertEqual(app.shop_selected, 0)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(h.items, ["edge"])
        self.assertAlmostEqual(h.gold, 660.0)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["right"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.shop_selected, 1)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(h.items, ["edge", "echo"])
        self.assertAlmostEqual(h.gold, 260.0)
        self.assertEqual(g.time, 0.0)
        h.gold = 600.0
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["left"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.shop_selected, 0)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertEqual(app.shop_upgrade_base, "edge")
        app.draw()
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["right"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.shop_upgrade_choice, 1)
        app.handle_input(InputFrame((0.0, 0.0), set(), set(), ["left"], None, (0.0, 0.0)), 0.016)
        self.assertEqual(app.shop_upgrade_choice, 0)
        app.handle_input(frame(pressed={"A"}), 0.016)
        self.assertIsNone(app.shop_upgrade_base)
        self.assertEqual(h.items, ["edge_plus", "echo"])
        self.assertAlmostEqual(h.gold, 80.0)
        app.draw()
        app.handle_input(frame(pressed={"B"}), 0.016)
        self.assertTrue(app.pause_open)
        self.assertFalse(app.shop_open)
        app.handle_input(frame(pressed={"START"}), 0.016)
        self.assertFalse(app.pause_open)

    def test_training_checklist_tracks_basic_actions(self):
        app = App()
        app.start_game(["lan", "zheng", "pan"], ["heng", "ya", "cen"], human_slot=0, practice=True)
        g = app.game
        h = g.human
        self.assertEqual(set(app.training_tasks), {"move", "basic", "skill", "shop", "upgrade"})
        self.assertFalse(any(app.training_tasks.values()))
        h.x += 40.0
        h.attack_cd = 0.7
        h.skill_cd[0] = 3.0
        h.items = ["edge"]
        h.skill_ranks[0] = 1
        h.skill_choices[0] = [0]
        app._update_training_tasks()
        self.assertTrue(all(app.training_tasks.values()), app.training_tasks)
        app.draw()
        standard = App()
        standard.start_game(["lan", "zheng", "pan"], ["heng", "ya", "cen"], human_slot=0)
        self.assertEqual(standard.training_tasks, {})
        standard.draw()

    def test_result_x_toggles_full_scoreboard(self):
        app = App()
        g = Game(["lan", "zheng", "pan"], ["heng", "ya", "cen"], human_slot=0, seed=1)
        g.time = 123.0
        g.finish(0, "core")
        app.game = g
        app.scene = "game"
        app.result_page = 0
        app.draw()
        app.handle_input(frame(pressed={"X"}), 0.016)
        self.assertEqual(app.result_page, 1)
        app.draw()
        app.handle_input(frame(pressed={"X"}), 0.016)
        self.assertEqual(app.result_page, 0)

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

    def test_web_logical_input_and_inactive_pause(self):
        app = App(web=True, web_size=(800, 450))
        # gizlet-input button bits: up/down/left/right = 0..3, A/B/X/Y = 4..7, start = 13.
        held = app._web_input(1 << 4, 1 << 4, 0.0, 0.0, 0.016)
        self.assertEqual(held.held, {"A"})
        self.assertEqual(held.pressed, {"A"})
        # A quick tap can be released between two frames; pressBits still reports it.
        quick = app._web_input(0, 1 << 6, 0.0, 0.0, 0.016)
        self.assertEqual(quick.held, set())
        self.assertEqual(quick.pressed, {"X"})
        # Left-stick input is quantised to the eight directions.
        stick = app._web_input(0, 0, 0.8, 0.1, 0.016)
        self.assertAlmostEqual(stick.move[0], 1.0)
        self.assertAlmostEqual(stick.move[1], 0.0)
        # D-pad tap edges reach menus even when the button is released before the poll.
        right = app._web_input(0, 1 << 3, 0.0, 0.0, 0.016)
        self.assertIn("right", right.dirs)

        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=0)
        app.web_frame(0, 0, 0.0, 0.0, False, 0.016)
        self.assertTrue(app.pause_open)
        self.assertEqual(app.game.time, 0.0)
        # A resumes the normal pause overlay from the default Continue button.
        app.web_frame(0, 1 << 4, 0.0, 0.0, True, 0.016)
        self.assertFalse(app.pause_open)
        before = app.game.time
        app.web_frame(0, 0, 0.0, 0.0, True, 0.016)
        self.assertGreater(app.game.time, before)
        app.resize_web(720, 450)
        self.assertEqual(app.window.get_size(), (720, 450))

    def test_follow_camera_is_zoomed_and_clamped(self):
        app = App(web=True, web_size=(960, 540))
        app.start_game(["pan", "zheng", "che"], ["heng", "ya", "cen"], human_slot=0)
        game = app.game
        human = game.human
        human.x, human.y = CENTER
        camera = app._camera_view(game)
        self.assertIsNotNone(camera)
        left, top, view_w, view_h = camera
        self.assertLess(view_w, WORLD_W)
        self.assertLess(view_h, WORLD_H)
        # Keep the camera at the MOBA-like proportion (about a quarter of the
        # map width, similar to Honor of Kings' vision/map ratio).
        self.assertGreater(view_w / WORLD_W, 0.20)
        self.assertLess(view_w / WORLD_W, 0.26)
        self.assertAlmostEqual(left + view_w / 2.0, CENTER[0])
        self.assertAlmostEqual(top + view_h / 2.0, CENTER[1])
        human.x, human.y = 5.0, 5.0
        left, top, _, _ = app._camera_view(game)
        self.assertEqual((left, top), (0.0, 0.0))
        human.x, human.y = WORLD_W - 5.0, WORLD_H - 5.0
        left, top, view_w, view_h = app._camera_view(game)
        self.assertAlmostEqual(left + view_w, WORLD_W)
        self.assertAlmostEqual(top + view_h, WORLD_H)
        app.draw()

    def test_audio_manager_loads_original_clips(self):
        app = App(web=True, web_size=(640, 360))
        self.assertTrue(app.audio.enabled, app.audio.error)
        self.assertIn("ui_confirm", app.audio.sounds)
        self.assertIn("cast_line", app.audio.sounds)
        self.assertIn("hit_hero", app.audio.sounds)
        for cue in ("ui_move", "ui_confirm", "basic", "cast_line", "hit_hero", "victory"):
            app.audio.play(cue)
        app.audio.stop()


if __name__ == "__main__":
    unittest.main()
