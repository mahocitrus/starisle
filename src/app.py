"""Minimal initial entry point; the playable prototype is built in later commits."""

from __future__ import annotations

import os

os.environ.setdefault("PYGAME_HIDE_SUPPORT_PROMPT", "1")

import pygame


def run() -> int:
    pygame.init()
    screen = pygame.display.set_mode((960, 720))
    pygame.display.set_caption("弦庭")
    clock = pygame.time.Clock()
    font = pygame.font.Font(None, 56)
    running = True
    while running:
        for event in pygame.event.get():
            if event.type == pygame.QUIT or (
                event.type == pygame.KEYDOWN and event.key == pygame.K_ESCAPE
            ):
                running = False
        screen.fill("#0B1721")
        text = font.render("弦庭", True, "#EAF4FA")
        screen.blit(text, text.get_rect(center=(480, 340)))
        pygame.display.flip()
        clock.tick(60)
    pygame.quit()
    return 0

