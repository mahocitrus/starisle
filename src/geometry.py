"""Fixed map geometry, movement helpers and a small A* navigator.

The blueprint's 640 x 480 layout is enlarged by MAP_SCALE (3.0) to give the
arena the room of a full MOBA map: world coordinates are 1920 x 1440.  Terrain
dimensions scale with the layout, while unit sizes, combat ranges stay the
same, so the extra space is real playable room rather than a cosmetic zoom.
"""

from __future__ import annotations

import heapq
import math
from typing import Callable, Iterable

MAP_SCALE = 3.0
WORLD_W = int(640 * MAP_SCALE)
WORLD_H = int(480 * MAP_SCALE)

_TOP_LANE_BASE = [
    (58, 240), (95, 205), (165, 142), (240, 108), (320, 92),
    (400, 108), (475, 142), (545, 205), (582, 240),
]
TOP_LANE = [(x * MAP_SCALE, y * MAP_SCALE) for x, y in _TOP_LANE_BASE]
BOT_LANE = [(WORLD_W - x, WORLD_H - y) for x, y in TOP_LANE]

BASE_CENTERS = {0: (56.0 * MAP_SCALE, 240.0 * MAP_SCALE), 1: (584.0 * MAP_SCALE, 240.0 * MAP_SCALE)}
SPAWN_POSITIONS = {0: (38.0 * MAP_SCALE, 240.0 * MAP_SCALE), 1: (602.0 * MAP_SCALE, 240.0 * MAP_SCALE)}
CORE_POSITIONS = dict(BASE_CENTERS)
TOWER_POSITIONS = {
    0: {"top": (174.0 * MAP_SCALE, 138.0 * MAP_SCALE), "bottom": (174.0 * MAP_SCALE, 342.0 * MAP_SCALE)},
    1: {"top": (466.0 * MAP_SCALE, 138.0 * MAP_SCALE), "bottom": (466.0 * MAP_SCALE, 342.0 * MAP_SCALE)},
}
CAMP_POSITIONS = [(232.0 * MAP_SCALE, 205.0 * MAP_SCALE), (408.0 * MAP_SCALE, 275.0 * MAP_SCALE)]
BOSS_POSITION = (320.0 * MAP_SCALE, 240.0 * MAP_SCALE)
CENTER = BOSS_POSITION
START_POSITIONS = {
    0: {"top": TOP_LANE[1], "bottom": BOT_LANE[1], "jungle": (78.0 * MAP_SCALE, 226.0 * MAP_SCALE)},
    1: {"top": TOP_LANE[-2], "bottom": BOT_LANE[-2], "jungle": (562.0 * MAP_SCALE, 254.0 * MAP_SCALE)},
}

LANE_HALF_WIDTH = 32.0 * MAP_SCALE
JUNGLE_RX = 145.0 * MAP_SCALE
JUNGLE_RY = 94.0 * MAP_SCALE
BASE_RX = 48.0 * MAP_SCALE
BASE_RY = 56.0 * MAP_SCALE
GATE_HALF_WIDTH = 21.0 * MAP_SCALE
BASE_HEAL_RADIUS = 66.0 * MAP_SCALE
GATE_SEGMENTS = [
    (232.0 * MAP_SCALE, 112.0 * MAP_SCALE, 232.0 * MAP_SCALE, 202.0 * MAP_SCALE),
    (400.0 * MAP_SCALE, 108.0 * MAP_SCALE, 400.0 * MAP_SCALE, 200.0 * MAP_SCALE),
    (240.0 * MAP_SCALE, 372.0 * MAP_SCALE, 240.0 * MAP_SCALE, 280.0 * MAP_SCALE),
    (408.0 * MAP_SCALE, 368.0 * MAP_SCALE, 408.0 * MAP_SCALE, 278.0 * MAP_SCALE),
]


def dist(ax: float, ay: float, bx: float, by: float) -> float:
    return math.hypot(ax - bx, ay - by)


def seg_distance(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    vx, vy = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    l2 = vx * vx + vy * vy
    if l2 <= 1e-9:
        return math.hypot(wx, wy)
    t = max(0.0, min(1.0, (wx * vx + wy * vy) / l2))
    return math.hypot(px - (ax + t * vx), py - (ay + t * vy))


def quantize8(dx: float, dy: float) -> tuple[float, float]:
    """Remove analog magnitude and snap a movement vector to 8 directions."""
    if abs(dx) + abs(dy) < 1e-6:
        return 0.0, 0.0
    angle = math.atan2(dy, dx)
    k = round(angle / (math.pi / 4.0))
    a = k * math.pi / 4.0
    return math.cos(a), math.sin(a)


def normalize(dx: float, dy: float) -> tuple[float, float]:
    length = math.hypot(dx, dy)
    if length < 1e-9:
        return 0.0, 0.0
    return dx / length, dy / length


def path_length(points: list[tuple[float, float]]) -> float:
    total = 0.0
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        total += math.hypot(bx - ax, by - ay)
    return total


def point_at(points: list[tuple[float, float]], distance: float) -> tuple[float, float]:
    if distance <= 0:
        return points[0]
    remaining = distance
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        seg = math.hypot(bx - ax, by - ay)
        if remaining <= seg or seg < 1e-9:
            t = 0.0 if seg < 1e-9 else remaining / seg
            return ax + (bx - ax) * t, ay + (by - ay) * t
        remaining -= seg
    return points[-1]


def nearest_progress_on_path(pos: tuple[float, float], points: list[tuple[float, float]]) -> float:
    px, py = pos
    best_d = 1e30
    best_progress = 0.0
    acc = 0.0
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        vx, vy = bx - ax, by - ay
        l2 = vx * vx + vy * vy
        seg = math.sqrt(l2)
        if seg < 1e-9:
            continue
        t = max(0.0, min(1.0, ((px - ax) * vx + (py - ay) * vy) / l2))
        qx, qy = ax + vx * t, ay + vy * t
        d = math.hypot(px - qx, py - qy)
        if d < best_d:
            best_d = d
            best_progress = acc + t * seg
        acc += seg
    return best_progress


def lane_path(team: int, lane: str) -> list[tuple[float, float]]:
    if lane == "top":
        # TOP_LANE is authored from the blue base to the red base.
        return list(TOP_LANE if team == 0 else reversed(TOP_LANE))
    # BOT_LANE is its point reflection, so it runs red base -> blue base.
    return list(reversed(BOT_LANE) if team == 0 else BOT_LANE)


def _in_ellipse(x: float, y: float, cx: float, cy: float, rx: float, ry: float) -> bool:
    if rx <= 0 or ry <= 0:
        return False
    return ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1.0


def _near_any_segment(x: float, y: float, points: Iterable[tuple[float, float]], tolerance: float) -> bool:
    pts = list(points)
    return any(seg_distance(x, y, ax, ay, bx, by) <= tolerance for (ax, ay), (bx, by) in zip(pts, pts[1:]))


def is_walkable(x: float, y: float, margin: float = 0.0) -> bool:
    """True when (x, y) is on the two-lane / jungle / gate floor."""
    if not (6 <= x <= WORLD_W - 6 and 6 <= y <= WORLD_H - 6):
        return False
    # bases
    for cx, cy in BASE_CENTERS.values():
        if _in_ellipse(x, y, cx, cy, BASE_RX - margin, BASE_RY - margin):
            return True
    # two curved lanes
    half = LANE_HALF_WIDTH - margin
    if half > 0 and (_near_any_segment(x, y, TOP_LANE, half) or _near_any_segment(x, y, BOT_LANE, half)):
        return True
    # central jungle
    if _in_ellipse(x, y, CENTER[0], CENTER[1], JUNGLE_RX - margin, JUNGLE_RY - margin):
        return True
    # four gates
    half_gate = GATE_HALF_WIDTH - margin * 0.5
    if half_gate > 0:
        for ax, ay, bx, by in GATE_SEGMENTS:
            if seg_distance(x, y, ax, ay, bx, by) <= half_gate:
                return True
    return False


def collided_move(x: float, y: float, dx: float, dy: float) -> tuple[float, float]:
    """Try a full move, then slide along each axis against walls."""
    nx, ny = x + dx, y + dy
    if is_walkable(nx, ny):
        return nx, ny
    if is_walkable(nx, y):
        return nx, y
    if is_walkable(x, ny):
        return x, ny
    return x, y


def nearest_walkable(x: float, y: float, max_radius: float = 64.0, step: float = 4.0) -> tuple[float, float]:
    if is_walkable(x, y):
        return x, y
    r = step
    while r <= max_radius:
        steps = max(8, int(2 * math.pi * r / step))
        for i in range(steps):
            a = 2 * math.pi * i / steps
            nx, ny = x + math.cos(a) * r, y + math.sin(a) * r
            if is_walkable(nx, ny):
                return nx, ny
        r += step
    return BASE_CENTERS[0] if x < WORLD_W / 2 else BASE_CENTERS[1]


class NavGrid:
    """8-connected grid navigation over the static walkable floor."""

    def __init__(self, cell: float = 8.0):
        self.cell = cell
        self.cols = int(math.ceil(WORLD_W / cell))
        self.rows = int(math.ceil(WORLD_H / cell))
        self.open = [[False] * self.cols for _ in range(self.rows)]
        for cy in range(self.rows):
            for cx in range(self.cols):
                x, y = self.cell_center(cx, cy)
                self.open[cy][cx] = is_walkable(x, y, margin=3.0)

    def cell_center(self, cx: int, cy: int) -> tuple[float, float]:
        return ((cx + 0.5) * self.cell, (cy + 0.5) * self.cell)

    def _cell_of(self, x: float, y: float) -> tuple[int, int]:
        return (
            max(0, min(self.cols - 1, int(x / self.cell))),
            max(0, min(self.rows - 1, int(y / self.cell))),
        )

    def _nearest_open(self, cell: tuple[int, int], limit: int = 12) -> tuple[int, int] | None:
        cx, cy = cell
        if self.open[cy][cx]:
            return cell
        best: tuple[int, int] | None = None
        best_d = 1e9
        for r in range(1, limit + 1):
            for yy in range(cy - r, cy + r + 1):
                for xx in range(cx - r, cx + r + 1):
                    if 0 <= xx < self.cols and 0 <= yy < self.rows and self.open[yy][xx]:
                        d = (xx - cx) ** 2 + (yy - cy) ** 2
                        if d < best_d:
                            best_d = d
                            best = (xx, yy)
            if best is not None:
                return best
        return None

    def find_path(
        self,
        start: tuple[float, float],
        goal: tuple[float, float],
        allow_goal_snap: bool = True,
    ) -> list[tuple[float, float]]:
        s = self._nearest_open(self._cell_of(*start))
        g = self._nearest_open(self._cell_of(*goal))
        if s is None or g is None:
            return [start, goal]
        if s == g:
            return [start, goal]
        open_heap: list[tuple[float, tuple[int, int]]] = [(0.0, s)]
        came: dict[tuple[int, int], tuple[int, int]] = {}
        gscore: dict[tuple[int, int], float] = {s: 0.0}
        closed: set[tuple[int, int]] = set()
        while open_heap:
            _, cur = heapq.heappop(open_heap)
            if cur in closed:
                continue
            if cur == g:
                cells = [cur]
                while cur in came:
                    cur = came[cur]
                    cells.append(cur)
                cells.reverse()
                pts = [start]
                for cx, cy in cells[1:]:
                    pts.append(self.cell_center(cx, cy))
                if is_walkable(*goal):
                    pts.append(goal)
                return pts
            closed.add(cur)
            cx, cy = cur
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    if dx == 0 and dy == 0:
                        continue
                    nx, ny = cx + dx, cy + dy
                    if not (0 <= nx < self.cols and 0 <= ny < self.rows) or not self.open[ny][nx]:
                        continue
                    if dx and dy:
                        if not self.open[cy][nx] or not self.open[ny][cx]:
                            continue
                    step_cost = 1.41421356 if dx and dy else 1.0
                    ng = gscore[cur] + step_cost
                    nei = (nx, ny)
                    if ng < gscore.get(nei, 1e30):
                        gscore[nei] = ng
                        came[nei] = cur
                        h = math.hypot(nx - g[0], ny - g[1])
                        heapq.heappush(open_heap, (ng + h, nei))
        return [start, goal]


def clamp(x: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, x))


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def smoothstep(t: float) -> float:
    t = clamp(t, 0.0, 1.0)
    return t * t * (3 - 2 * t)
