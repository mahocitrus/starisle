"""Source for the Xianting Store cover (store/cover.png, 1920x1080, opaque).

Run from anywhere with the project's virtual environment:

    .venv\\Scripts\\python.exe store\\cover-source.py

An original procedural key illustration drawn with Pillow: the golden 弦
resonance gong hangs at the centre of a twin-lane lens made from a blue and a
red string that meet in lantern gold.  Six hero emblems ride the strings like
lanterns (磐, 岚, 岑 on the blue half; 铮, 鸦, 衡 on the red half), with a large
gold 弦庭 title lockup above.  Everything is drawn from original geometry and
the project's own Noto Sans SC font; no third-party artwork is used.  Rendered
at 2x (3840x2160) and downsampled with Lanczos for clean edges.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
FONT_PATH = ROOT / "assets" / "fonts" / "NotoSansSC-Variable.ttf"
OUT_PATH = HERE / "cover.png"

W, H = 1920, 1080
S = 2
NW, NH = W * S, H * S

# Palette
NIGHT = "#09121A"
TEAL_DEEP = "#13232E"
TEAL = "#1B3A46"
GOLD = "#F2C15A"
GOLD_LIGHT = "#FFE8A6"
GOLD_PALE = "#FFF5D2"
BLUE = "#64B8FF"
RED = "#FF8278"
INK = "#071219"

# Layout anchors (all in 1920x1080 design space)
CX, CY = 960.0, 646.0
ORB_R = 196.0          # outer radius of the golden rim
ORB_RIM = 171.0        # inner edge of the gold rim
ORB_FACE = 163.0       # face disc radius
HALO_IN = 222.0
HALO_OUT = 244.0
ORBIT_R = 266.0

# Lens strings: two Bezier arcs sharing the same end points.
LENS_L = (84.0, 646.0)
LENS_R = (1836.0, 646.0)
LENS_TOP_CTRL = ((535.0, 318.0), (1385.0, 318.0))
LENS_BOT_CTRL = ((535.0, 1062.0), (1385.0, 1062.0))

# Featured heroes: glyph, emblem colour, centre, radius.
HEROES_LEFT = (
    ("磐", "#D69B52", 330.0, 512.0, 84.0),
    ("岚", "#6CD3C5", 216.0, 724.0, 64.0),
    ("岑", "#C6B665", 480.0, 840.0, 68.0),
)
HEROES_RIGHT = (
    ("铮", "#54BCE8", 1590.0, 512.0, 84.0),
    ("鸦", "#9B72D1", 1704.0, 724.0, 64.0),
    ("衡", "#58A69D", 1440.0, 840.0, 68.0),
)


# --------------------------------------------------------------------------- colour / geometry helpers
def rgb(value) -> tuple[int, int, int]:
    if isinstance(value, tuple):
        return value[:3]
    value = value.lstrip("#")
    return tuple(int(value[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t: float) -> tuple[int, int, int]:
    a, b = rgb(a), rgb(b)
    t = max(0.0, min(1.0, t))
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def sample_stops(stops, t: float) -> tuple[int, int, int]:
    t = max(0.0, min(1.0, t))
    if t <= stops[0][0]:
        return rgb(stops[0][1])
    for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
        if t <= p1:
            u = (t - p0) / (p1 - p0) if p1 > p0 else 0.0
            return mix(c0, c1, u)
    return rgb(stops[-1][1])


def p(v: float) -> int:
    return round(v * S)


_FONT_CACHE: dict[tuple[int, int], ImageFont.FreeTypeFont] = {}


def font(size: float, weight: int = 900) -> ImageFont.FreeTypeFont:
    key = (round(size * S), weight)
    if key not in _FONT_CACHE:
        f = ImageFont.truetype(str(FONT_PATH), key[0])
        f.set_variation_by_axes([weight])
        _FONT_CACHE[key] = f
    return _FONT_CACHE[key]


def radial_rgb(w: int, h: int, stops, centre, radii, grid=(384, 216)) -> Image.Image:
    """Smooth elliptical radial gradient, computed on a small grid and bicubic-upscaled."""
    gw, gh = grid
    cx, cy = centre
    rx, ry = radii
    small = Image.new("RGB", (gw, gh))
    px = small.load()
    for j in range(gh):
        y = (j + 0.5) / gh * h
        for i in range(gw):
            x = (i + 0.5) / gw * w
            t = math.hypot((x - cx) / rx, (y - cy) / ry)
            px[i, j] = sample_stops(stops, t)
    return small.resize((w, h), Image.Resampling.BICUBIC)


def radial_alpha(w: int, h: int, centre, radii, fn, grid=(320, 180)) -> Image.Image:
    """L mask from a radial alpha profile fn(t)."""
    gw, gh = grid
    cx, cy = centre
    rx, ry = radii
    small = Image.new("L", (gw, gh))
    px = small.load()
    for j in range(gh):
        y = (j + 0.5) / gh * h
        for i in range(gw):
            x = (i + 0.5) / gw * w
            t = math.hypot((x - cx) / rx, (y - cy) / ry)
            px[i, j] = max(0, min(255, round(255 * fn(t))))
    return small.resize((w, h), Image.Resampling.BICUBIC)


def vgrad(size: tuple[int, int], y0: float, y1: float, stops) -> Image.Image:
    """RGB image of size `size`, vertically interpolating stops from y0 to y1 (hi-res px)."""
    width, height = size
    strip = Image.new("RGB", (1, height))
    strip.putdata([sample_stops(stops, (y - y0) / (y1 - y0)) if y1 != y0 else rgb(stops[0][1])
                   for y in range(height)])
    return strip.resize((width, height), Image.Resampling.BILINEAR)


def hgrad(size: tuple[int, int], x0: float, x1: float, stops) -> Image.Image:
    width, height = size
    strip = Image.new("RGB", (width, 1))
    strip.putdata([sample_stops(stops, (x - x0) / (x1 - x0)) if x1 != x0 else rgb(stops[0][1])
                   for x in range(width)])
    return strip.resize((width, height), Image.Resampling.BILINEAR)


def disc_mask(tile: int, centre: tuple[float, float], r: float, fill: int = 255) -> Image.Image:
    m = Image.new("L", (tile, tile), 0)
    d = ImageDraw.Draw(m)
    cx, cy = centre
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=fill)
    return m


def comp_mask(canvas: Image.Image, mask: Image.Image, colour, alpha: float = 1.0) -> None:
    if alpha != 1.0:
        mask = mask.point(lambda v: int(v * alpha))
    layer = Image.new("RGBA", canvas.size, rgb(colour) + (0,))
    layer.putalpha(mask)
    canvas.alpha_composite(layer)


def comp_mask_rgb(canvas: Image.Image, mask: Image.Image, colour_img: Image.Image, alpha: float = 1.0) -> None:
    if alpha != 1.0:
        mask = mask.point(lambda v: int(v * alpha))
    layer = colour_img.convert("RGBA")
    layer.putalpha(mask)
    canvas.alpha_composite(layer)


def glow(canvas: Image.Image, mask: Image.Image, colour, blur_1x: float, alpha: float = 1.0,
         offset=(0, 0)) -> None:
    m = mask.filter(ImageFilter.GaussianBlur(blur_1x * S))
    if offset != (0, 0):
        m = ImageChops.offset(m, p(offset[0]), p(offset[1]))
    comp_mask(canvas, m, colour, alpha)


def fade_layer(layer: Image.Image, factor: float) -> Image.Image:
    if factor >= 0.999:
        return layer
    a = layer.getchannel("A").point(lambda v: int(v * factor))
    out = layer.copy()
    out.putalpha(a)
    return out


def bezier(p0, p1, p2, p3, steps: int = 320):
    pts = []
    for i in range(steps + 1):
        t = i / steps
        u = 1 - t
        x = u ** 3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t ** 3 * p3[0]
        y = u ** 3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t ** 3 * p3[1]
        pts.append((x, y))
    return pts


def curve_mask(pts, half_width_fn, size: tuple[int, int], steps_per_seg: int = 1) -> Image.Image:
    m = Image.new("L", size, 0)
    d = ImageDraw.Draw(m)
    n = len(pts)
    for i, (x, y) in enumerate(pts):
        w = p(half_width_fn(i / (n - 1))) + 0.6
        d.ellipse([x * S - w, y * S - w, x * S + w, y * S + w], fill=255)
    return m


def curve_colour_layer(pts, half_width_fn, colour_fn, size: tuple[int, int]) -> Image.Image:
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    n = len(pts)
    for i, (x, y) in enumerate(pts):
        t = i / (n - 1)
        w = p(half_width_fn(t)) + 0.6
        d.ellipse([x * S - w, y * S - w, x * S + w, y * S + w], fill=rgb(colour_fn(t)) + (255,))
    return layer


def sparkle(canvas: Image.Image, x: float, y: float, radius: float, colour, alpha: int = 220,
            thin: float = 0.14) -> None:
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    cx, cy = p(x), p(y)
    r = radius * S
    col = rgb(colour) + (alpha,)
    for ang in (0, 90):
        a = math.radians(ang)
        dx, dy = math.cos(a), math.sin(a)
        nx, ny = -dy, dx
        wa = r * thin
        d.polygon([(cx + dx * r, cy + dy * r), (cx + nx * wa, cy + ny * wa),
                   (cx - dx * r, cy - dy * r), (cx - nx * wa, cy - ny * wa)], fill=col)
    d.ellipse([cx - r * 0.10, cy - r * 0.10, cx + r * 0.10, cy + r * 0.10], fill=col)
    canvas.alpha_composite(layer)


def tracked_mask(text: str, size_px: float, weight: int, tracking: float, centre) -> Image.Image:
    """Ink-centred mask of tracked text. `tracking` is extra space between glyphs (hi-res px)."""
    f = font(size_px, weight)
    advances = [f.getlength(ch) for ch in text]
    total = sum(advances) + tracking * S * (len(text) - 1)
    tmp = Image.new("L", (NW, NH), 0)
    d = ImageDraw.Draw(tmp)
    x = (NW - total) / 2
    base = NH / 2
    for ch, adv in zip(text, advances):
        if ch.strip():
            d.text((x, base), ch, font=f, fill=255, anchor="ls")
        x += adv + tracking * S
    box = tmp.getbbox()
    if box is None:
        raise RuntimeError("empty text mask")
    dx = round(p(centre[0]) - (box[0] + box[2]) / 2)
    dy = round(p(centre[1]) - (box[1] + box[3]) / 2)
    out = Image.new("L", (NW, NH), 0)
    out.paste(tmp, (dx, dy))
    return out


def tracked_width(text: str, size_px: float, weight: int, tracking: float) -> float:
    f = font(size_px, weight)
    return (sum(f.getlength(ch) for ch in text) + tracking * S * (len(text) - 1)) / S


# --------------------------------------------------------------------------- background
def make_background() -> Image.Image:
    rng = random.Random(112358)
    stops = [
        (0.00, "#1B4453"),
        (0.22, "#153A48"),
        (0.45, "#102D39"),
        (0.64, "#0C212C"),
        (0.82, "#081821"),
        (1.00, "#040B12"),
    ]
    canvas = radial_rgb(NW, NH, stops, (960, 610), (1150, 800), grid=(384, 216)).convert("RGBA")

    # Painterly low-frequency washes (two octaves), deterministic.
    for cells, strength, colour in ((9, 0.55, "#3C8E99"), (19, 0.40, "#2A6C7C"), (39, 0.22, "#143A4B")):
        gw, gh = cells, max(4, round(cells * H / W))
        noise = Image.new("L", (gw, gh))
        noise.putdata([rng.randrange(0, 256) for _ in range(gw * gh)])
        noise = noise.resize((NW, NH), Image.Resampling.BICUBIC)
        alpha = noise.point(lambda v, st=strength: max(0.0, (v - 112) / 143) * 120 * st)
        layer = Image.new("RGBA", (NW, NH), rgb(colour) + (0,))
        layer.putalpha(alpha)
        canvas.alpha_composite(layer)

    # Deepen the top and corners slightly so the title sits on richer, darker teal.
    gradient = Image.new("RGBA", (NW, NH), (3, 10, 16, 0))
    alpha = Image.new("L", (1, 400))
    alpha.putdata([int(110 * max(0.0, 1 - i / 399) ** 1.7) for i in range(400)])
    alpha = alpha.resize((NW, NH), Image.Resampling.BILINEAR)
    gradient.putalpha(alpha)
    canvas.alpha_composite(gradient)

    # Faint giant astrolabe rings behind everything, centred on the gong.
    rings = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rings)
    for r, width, alpha_v, dash in ((332, 1.7, 54, 0), (398, 1.4, 42, 0), (486, 2.0, 36, 1),
                                    (590, 1.5, 30, 0), (712, 2.1, 24, 1), (850, 1.6, 18, 0)):
        if not dash:
            rd.ellipse([p(CX - r), p(CY - r), p(CX + r), p(CY + r)],
                       outline=rgb(GOLD) + (alpha_v,), width=max(1, p(width)))
        else:
            seg = 72
            for k in range(seg):
                if k % 4 == 3:
                    continue
                a0 = k * 360 / seg
                rd.arc([p(CX - r), p(CY - r), p(CX + r), p(CY + r)], start=a0, end=a0 + 360 / seg - 1.2,
                       fill=rgb(GOLD) + (alpha_v,), width=max(1, p(width)))
    # Short radiant tick marks below the gong (a compass rose that stays out of the title).
    for k in range(-8, 9):
        a = math.radians(90 + k * 9.0)
        r0, r1 = 330, 338 + (14 if k % 4 == 0 else 0)
        rd.line([(p(CX + r0 * math.cos(a)), p(CY + r0 * math.sin(a))),
                 (p(CX + r1 * math.cos(a)), p(CY + r1 * math.sin(a)))],
                fill=rgb(GOLD) + (66,), width=max(1, p(1.4)))
    canvas.alpha_composite(rings)

    # Subtle diagonal light shafts from the upper-left and upper-right.
    rays = Image.new("L", (NW, NH), 0)
    rd2 = ImageDraw.Draw(rays)
    rd2.polygon([(p(260), p(-40)), (p(410), p(-40)), (p(860), p(1120)), (p(520), p(1120))], fill=26)
    rd2.polygon([(p(1460), p(-40)), (p(1610), p(-40)), (p(1420), p(1120)), (p(1120), p(1120))], fill=20)
    rays = rays.filter(ImageFilter.GaussianBlur(60 * S))
    canvas.alpha_composite(Image.merge("RGBA", (*[Image.new("L", (NW, NH), c) for c in (120, 200, 215)], rays)))

    # Stars: scattered, denser toward the top, excluded from the very centre.
    stars = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stars)
    for _ in range(300):
        x = rng.uniform(14, W - 14)
        y = rng.uniform(12, H - 20)
        if math.hypot(x - CX, y - CY) < 300:
            continue
        r = rng.choice((0.6, 0.7, 0.8, 0.9, 1.0, 1.2, 1.6, 2.1))
        col = rng.choice((GOLD_LIGHT, "#BDDDE6", "#E8F4FF", GOLD, "#8FD0DC"))
        al = rng.randrange(35, 150)
        sd.ellipse([p(x - r), p(y - r), p(x + r), p(y + r)], fill=rgb(col) + (al,))
    canvas.alpha_composite(stars)
    return canvas


# --------------------------------------------------------------------------- emblem tiles
def draw_emblem(canvas: Image.Image, cx: float, cy: float, r: float, colour_hex: str, glyph: str,
                phase: float = 0.0) -> None:
    pad = 44
    tile_1x = 2 * (r + pad)
    T = round(tile_1x * S)
    tc = (T / 2, T / 2)
    tile = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    colour = rgb(colour_hex)

    # Hero-coloured halo behind the medallion.
    halo = disc_mask(T, tc, r * S + 2).filter(ImageFilter.GaussianBlur(15 * S))
    halo = halo.point(lambda v: int(v * 0.62))
    layer = Image.new("RGBA", (T, T), colour + (0,))
    layer.putalpha(halo)
    tile.alpha_composite(layer)

    # Ground shadow.
    shadow = disc_mask(T, tc, (r + 6) * S).filter(ImageFilter.GaussianBlur(8 * S))
    shadow = ImageChops.offset(shadow, 0, p(11))
    shadow = shadow.point(lambda v: int(v * 0.72))
    layer = Image.new("RGBA", (T, T), (2, 7, 11, 0))
    layer.putalpha(shadow)
    tile.alpha_composite(layer)

    # Fine gold orbit ring (arc-broken for a crafted, instrument-like detail).
    ring_layer = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    rd = ImageDraw.Draw(ring_layer)
    rr = (r + 16) * S
    rd.ellipse([tc[0] - rr, tc[1] - rr, tc[0] + rr, tc[1] + rr], outline=rgb(GOLD) + (46,),
               width=max(1, p(1.3)))
    for a0, a1 in ((198 + phase, 258 + phase), (24 + phase, 84 + phase)):
        rr2 = (r + 16) * S
        rd.arc([tc[0] - rr2, tc[1] - rr2, tc[0] + rr2, tc[1] + rr2], start=a0, end=a1,
               fill=rgb(GOLD_LIGHT) + (150,), width=max(1, p(2.2)))
    tile.alpha_composite(ring_layer)
    # Small diamond stud on the gold orbit ring.
    stud = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stud)
    sa = math.radians(222 + phase)
    sx, sy = tc[0] + (r + 16) * S * math.cos(sa), tc[1] + (r + 16) * S * math.sin(sa)
    s_rad = max(3.2, r * 0.055) * S
    sd.polygon([(sx, sy - s_rad), (sx + s_rad * 0.78, sy), (sx, sy + s_rad), (sx - s_rad * 0.78, sy)],
               fill=rgb(GOLD_LIGHT) + (230,))
    tile.alpha_composite(stud)

    # Outer dark keyline, then a brighter hero-coloured bevelled ring.
    comp_mask(tile, disc_mask(T, tc, (r + 5.2) * S), "#05121A", 0.96)
    comp_mask(tile, disc_mask(T, tc, (r + 3.0) * S), mix(colour, "#FFFFFF", 0.28), 0.95)

    # Main disc with a soft vertical gradient.
    main = disc_mask(T, tc, r * S)
    grad = vgrad((T, T), tc[1] - r * S, tc[1] + r * S, [
        (0.00, mix(colour, "#FFFFFF", 0.22)),
        (0.32, mix(colour, "#FFFFFF", 0.06)),
        (0.62, colour),
        (1.00, mix(colour, "#06121C", 0.22)),
    ])
    comp_mask_rgb(tile, main, grad)

    # Soft upper-left highlight and lower-right shade, both clipped to the disc.
    hl = Image.new("L", (T, T), 0)
    hd = ImageDraw.Draw(hl)
    hd.ellipse([tc[0] - r * 0.95, tc[1] - r * 1.02, tc[0] + r * 0.25, tc[1] + r * 0.15], fill=110)
    hl = ImageChops.multiply(hl.filter(ImageFilter.GaussianBlur(r * 0.20 * S)), main)
    comp_mask(tile, hl, "#FFFFFF", 0.34)
    sh = Image.new("L", (T, T), 0)
    shd = ImageDraw.Draw(sh)
    shd.ellipse([tc[0] - r * 0.15, tc[1] + r * 0.38, tc[0] + r * 1.2, tc[1] + r * 1.2], fill=110)
    sh = ImageChops.multiply(sh.filter(ImageFilter.GaussianBlur(r * 0.20 * S)), main)
    comp_mask(tile, sh, "#06121C", 0.30)

    # Crisp top-left arc highlight, very much like the in-game emblems.
    arc = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    ad = ImageDraw.Draw(arc)
    off = r * 0.10 * S
    ad.arc([tc[0] - r * S + off, tc[1] - r * S + off, tc[0] + r * S - off, tc[1] + r * S - off],
           start=206, end=302, fill=(255, 255, 255, 150), width=max(2, p(max(2.2, r * 0.052))))
    tile.alpha_composite(arc)

    # Thin inner line to contain the glyph.
    inner = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    idr = ImageDraw.Draw(inner)
    ir = r * 0.86 * S
    idr.ellipse([tc[0] - ir, tc[1] - ir, tc[0] + ir, tc[1] + ir], outline=rgb(INK) + (46,),
                width=max(1, p(max(1.2, r * 0.02))))
    tile.alpha_composite(inner)

    # The glyph: dark navy ink, heavy weight, optically centred.
    glyph_size = r * 1.00
    gf = font(glyph_size, 850)
    gm = Image.new("L", (T, T), 0)
    gd = ImageDraw.Draw(gm)
    gd.text((tc[0], tc[1] + p(1)), glyph, font=gf, fill=255, anchor="mm",
            stroke_width=p(max(0.45, r * 0.004)), stroke_fill=255)
    gb = gm.getbbox()
    shift_x = round(tc[0] - (gb[0] + gb[2]) / 2)
    shift_y = round(tc[1] + p(1) - (gb[1] + gb[3]) / 2)
    gm = ImageChops.offset(gm, shift_x, shift_y)
    # Soft ink shadow so the letter sits on the coloured disc.
    gsh = gm.filter(ImageFilter.GaussianBlur(1.8 * S))
    gsh = ImageChops.offset(gsh, p(1), p(2.5))
    comp_mask(tile, gsh, "#031018", 0.30)
    comp_mask(tile, gm, INK, 1.0)

    # A tiny specular glint at the top-left edge.
    glint = Image.new("L", (T, T), 0)
    gd2 = ImageDraw.Draw(glint)
    gx, gy = tc[0] + r * S * math.cos(math.radians(232)), tc[1] + r * S * math.sin(math.radians(232))
    gr = max(2.0, r * 0.055) * S
    gd2.ellipse([gx - gr, gy - gr, gx + gr, gy + gr], fill=210)
    glint = glint.filter(ImageFilter.GaussianBlur(1.0 * S))
    comp_mask(tile, glint, "#FFFFFF", 0.65)

    dest = (round(cx * S - tc[0]), round(cy * S - tc[1]))
    canvas.alpha_composite(tile, dest)


# --------------------------------------------------------------------------- orb tile
def draw_orb(canvas: Image.Image) -> None:
    pad = 52
    tile_1x = 2 * (ORB_R + pad)
    T = round(tile_1x * S)
    tc = (T / 2, T / 2)
    R = ORB_R
    rim_in = ORB_RIM
    face_r = ORB_FACE

    # Shadow under the gong.
    shadow = disc_mask(T, tc, (R + 8) * S).filter(ImageFilter.GaussianBlur(15 * S))
    shadow = ImageChops.offset(shadow, 0, p(14))
    shadow = shadow.point(lambda v: int(v * 0.84))
    layer = Image.new("RGBA", (T, T), (1, 5, 9, 0))
    layer.putalpha(shadow)
    tile = layer

    # Outer gold rim.
    rim_mask = ImageChops.subtract(disc_mask(T, tc, R * S), disc_mask(T, tc, rim_in * S))
    rim_grad = vgrad((T, T), tc[1] - R * S, tc[1] + R * S, [
        (0.0, "#FFF7D6"), (0.10, "#FFE6A5"), (0.30, "#F8CB69"),
        (0.54, "#E3AA4C"), (0.78, "#BB7C30"), (0.92, "#D99E45"), (1.0, "#F0BE5C"),
    ])
    comp_mask_rgb(tile, rim_mask, rim_grad)

    # Rim sheen (top-left) and shade (bottom-right).
    sheen = Image.new("L", (T, T), 0)
    sd = ImageDraw.Draw(sheen)
    sd.arc([tc[0] - R * S + S, tc[1] - R * S + S, tc[0] + R * S - S, tc[1] + R * S - S],
           start=188, end=304, fill=255, width=p(9))
    sheen = ImageChops.multiply(sheen, rim_mask)
    comp_mask(tile, sheen.filter(ImageFilter.GaussianBlur(2.4 * S)), "#FFFCE9", 0.88)

    shade_cut = disc_mask(T, tc, (R + 2) * S)
    hole = Image.new("L", (T, T), 0)
    hd = ImageDraw.Draw(hole)
    hd.ellipse([tc[0] - R * S + p(20), tc[1] - R * S + p(20),
                tc[0] + R * S + p(20), tc[1] + R * S + p(20)], fill=255)
    shade_mask = ImageChops.multiply(ImageChops.multiply(rim_mask, hole), shade_cut)
    comp_mask(tile, shade_mask.filter(ImageFilter.GaussianBlur(5 * S)), "#2D1B08", 0.52)

    # Dark groove + bright inner lip.
    groove = ImageChops.subtract(disc_mask(T, tc, (rim_in + 4) * S), disc_mask(T, tc, (rim_in - 9) * S))
    comp_mask(tile, groove, "#2E1C09", 0.97)
    lip = ImageChops.subtract(disc_mask(T, tc, (rim_in - 8) * S), disc_mask(T, tc, (rim_in - 11) * S))
    comp_mask(tile, lip, "#FFE6A8", 0.52)

    # Rim ticks and four diamond studs.
    ticks = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    td = ImageDraw.Draw(ticks)
    for k in range(36):
        if k % 9 == 0:
            continue
        a = math.radians(k * 10.0 + 5.0)
        r0, r1 = rim_in + 6.0, R - 5.5
        td.line([(tc[0] + p(r0 * math.cos(a)), tc[1] + p(r0 * math.sin(a))),
                 (tc[0] + p(r1 * math.cos(a)), tc[1] + p(r1 * math.sin(a)))],
                fill=rgb("#5B3B13") + (128,), width=max(1, p(2.1)))
    tile.alpha_composite(ticks)
    for k in range(4):
        a = math.radians(45 + k * 90)
        sx, sy = tc[0] + p((R - 12.0) * math.cos(a)), tc[1] + p((R - 12.0) * math.sin(a))
        stud_layer = Image.new("RGBA", (T, T), (0, 0, 0, 0))
        stud_d = ImageDraw.Draw(stud_layer)
        rr = p(8.6)
        pts = [(sx, sy - rr), (sx + rr * 0.78, sy), (sx, sy + rr), (sx - rr * 0.78, sy)]
        stud_d.polygon(pts, fill=rgb("#FFEFB8") + (238,))
        stud_d.line(pts + [pts[0]], fill=rgb("#6A4617") + (195,), width=max(1, p(1.5)))
        tile.alpha_composite(stud_layer)

    # Face: deep teal glass dish with a warmer centre.
    face_mask = disc_mask(T, tc, face_r * S)
    face_stops = [(0.0, "#2A6072"), (0.35, "#1B4858"), (0.68, "#113240"),
                  (0.9, "#0A202C"), (1.0, "#071721")]
    gw = 192
    small = Image.new("RGB", (gw, gw))
    px = small.load()
    for j in range(gw):
        for i in range(gw):
            dx = (i + 0.5) / gw * 2 - 1
            dy = (j + 0.5) / gw * 2 - 1
            # slightly off-centre light source at upper-left
            t = math.hypot(dx + 0.10, dy + 0.16) / 1.12
            px[i, j] = sample_stops(face_stops, t)
    face_grad = small.resize((T, T), Image.Resampling.BICUBIC)
    comp_mask_rgb(tile, face_mask, face_grad)

    # Glassy highlight + bottom shade on the face.
    hl = Image.new("L", (T, T), 0)
    dd = ImageDraw.Draw(hl)
    dd.ellipse([tc[0] - face_r * 0.9 * S, tc[1] - face_r * 1.02 * S,
                tc[0] + face_r * 0.25 * S, tc[1] + face_r * 0.05 * S], fill=110)
    hl = ImageChops.multiply(hl.filter(ImageFilter.GaussianBlur(face_r * 0.2 * S)), face_mask)
    comp_mask(tile, hl, "#A7E2EC", 0.24)
    sh = Image.new("L", (T, T), 0)
    dd2 = ImageDraw.Draw(sh)
    dd2.ellipse([tc[0] - face_r * 0.2 * S, tc[1] + face_r * 0.42 * S,
                 tc[0] + face_r * 1.2 * S, tc[1] + face_r * 1.2 * S], fill=120)
    sh = ImageChops.multiply(sh.filter(ImageFilter.GaussianBlur(face_r * 0.18 * S)), face_mask)
    comp_mask(tile, sh, "#020B12", 0.5)

    # Engraved rings on the face.
    engr = Image.new("RGBA", (T, T), (0, 0, 0, 0))
    ed = ImageDraw.Draw(engr)
    for rr, al, wd in ((face_r - 13, 80, 1.6), (face_r - 25, 48, 1.3), (face_r - 42, 30, 1.2)):
        ed.ellipse([tc[0] - p(rr), tc[1] - p(rr), tc[0] + p(rr), tc[1] + p(rr)],
                   outline=rgb(GOLD) + (al,), width=max(1, p(wd)))
    for k in range(24):
        a = math.radians(k * 15.0)
        r0, r1 = face_r - 38, face_r - 30
        ed.line([(tc[0] + p(r0 * math.cos(a)), tc[1] + p(r0 * math.sin(a))),
                 (tc[0] + p(r1 * math.cos(a)), tc[1] + p(r1 * math.sin(a)))],
                fill=rgb(GOLD) + (46,), width=max(1, p(1.2)))
    engr.putalpha(ImageChops.multiply(engr.getchannel("A"), face_mask))
    tile.alpha_composite(engr)

    # Warm centre glow behind the glyph.
    glow_c = disc_mask(T, tc, face_r * 0.72 * S).filter(ImageFilter.GaussianBlur(30 * S))
    glow_c = ImageChops.multiply(glow_c, face_mask)
    comp_mask(tile, glow_c, "#F2C15A", 0.20)

    # The glyph 弦 in luminous lantern gold, with a dark keyline and warm halo.
    glyph_size = 240.0
    gf = font(glyph_size, 900)
    stroke_px = 5.0
    g_fill = Image.new("L", (T, T), 0)
    gd = ImageDraw.Draw(g_fill)
    gd.text((tc[0], tc[1] + p(1)), "弦", font=gf, fill=255, anchor="mm")
    g_out = Image.new("L", (T, T), 0)
    gd2 = ImageDraw.Draw(g_out)
    gd2.text((tc[0], tc[1] + p(1)), "弦", font=gf, fill=255, anchor="mm",
             stroke_width=p(stroke_px), stroke_fill=255)
    # recenter both masks on the ink box of the stroked glyph
    gb = g_out.getbbox()
    dx = round(tc[0] - (gb[0] + gb[2]) / 2)
    dy = round(tc[1] - (gb[1] + gb[3]) / 2)
    g_fill = ImageChops.offset(g_fill, dx, dy)
    g_out = ImageChops.offset(g_out, dx, dy)

    # halo
    halo = g_out.filter(ImageFilter.GaussianBlur(13 * S))
    comp_mask(tile, ImageChops.multiply(halo, disc_mask(T, tc, (face_r - 5) * S)), "#F2C15A", 0.62)
    # dark keyline
    comp_mask(tile, g_out, "#1A1107", 0.95)
    # shadow to the lower-right adds depth
    gshadow = ImageChops.offset(g_out, p(2.5), p(5.0)).filter(ImageFilter.GaussianBlur(2.2 * S))
    comp_mask(tile, gshadow, "#051018", 0.55)
    # gold gradient fill
    g_grad = vgrad((T, T), gb[1] - p(1), gb[3] + p(1), [
        (0.0, "#FFF5D2"), (0.22, "#FFE39A"), (0.55, "#F5C25C"),
        (0.82, "#E0A343"), (1.0, "#F6D078"),
    ])
    comp_mask_rgb(tile, g_fill, g_grad)
    # tiny top-left highlight stripe on the glyph
    spec = Image.new("L", (T, T), 0)
    spd = ImageDraw.Draw(spec)
    spd.ellipse([tc[0] - p(110), tc[1] - p(124), tc[0] + p(40), tc[1] - p(70)], fill=120)
    spec = ImageChops.multiply(spec.filter(ImageFilter.GaussianBlur(7 * S)), g_fill)
    comp_mask(tile, spec, "#FFFFFF", 0.42)

    canvas.alpha_composite(tile, (round(CX * S - tc[0]), round(CY * S - tc[1])))


# --------------------------------------------------------------------------- layout pieces
def draw_strings(canvas: Image.Image, rng: random.Random) -> None:
    top_pts = bezier(LENS_L, LENS_TOP_CTRL[0], LENS_TOP_CTRL[1], LENS_R, 360)
    bot_pts = bezier(LENS_L, LENS_BOT_CTRL[0], LENS_BOT_CTRL[1], LENS_R, 360)

    lane_stops = [
        (0.00, "#54AFFC"), (0.20, "#64BAFF"), (0.34, "#80CCFF"),
        (0.43, "#C4DFE4"), (0.495, "#F8D47F"), (0.50, "#F8D177"),
        (0.505, "#F8D47F"), (0.57, "#F2C9A5"), (0.67, "#FFA593"),
        (0.82, "#FF8D82"), (1.00, "#FF7A70"),
    ]

    def top_w(t: float) -> float:
        return 5.0 * (0.22 + 0.78 * math.sin(math.pi * t) ** 0.5)

    def bot_w(t: float) -> float:
        return 6.2 * (0.22 + 0.78 * math.sin(math.pi * t) ** 0.5)

    def lane_colour(t: float):
        return sample_stops(lane_stops, t)

    for pts, wfn, blur_wide, blur_tight, glow_alpha in (
        (top_pts, top_w, 22, 7, 0.50),
        (bot_pts, bot_w, 26, 8, 0.60),
    ):
        m = curve_mask(pts, wfn, (NW, NH))
        blurred = m.filter(ImageFilter.GaussianBlur(blur_wide * S)).point(lambda v: int(v * glow_alpha))
        grad_h = hgrad((NW, NH), p(LENS_L[0]), p(LENS_R[0]), lane_stops)
        comp_mask_rgb(canvas, blurred, grad_h)
        blurred2 = m.filter(ImageFilter.GaussianBlur(blur_tight * S)).point(lambda v: int(v * 0.45))
        comp_mask(canvas, blurred2, "#FFF1CC", 1.0)
        canvas.alpha_composite(curve_colour_layer(pts, wfn, lane_colour, (NW, NH)))
        # bright hairline core
        core = curve_mask(pts, lambda t, w=wfn: max(0.55, w(t) * 0.30 * math.sin(math.pi * t) ** 0.4),
                          (NW, NH))
        comp_mask(canvas, core.filter(ImageFilter.GaussianBlur(0.7 * S)), "#FFF9E8", 0.72)

        # fine companion string, echoing a second strand of the same note
        comp_pts = [(x, y + (9.0 if pts is top_pts else 11.0)) for x, y in pts]
        cm = curve_mask(comp_pts, lambda t, w=wfn: max(0.45, w(t) * 0.26 * math.sin(math.pi * t) ** 0.5),
                        (NW, NH))
        clayer = curve_colour_layer(comp_pts, lambda t, w=wfn: max(0.45, w(t) * 0.26 * math.sin(math.pi * t) ** 0.5),
                                    lane_colour, (NW, NH))
        canvas.alpha_composite(fade_layer(clayer, 0.50))

        # little lantern beats spaced along the visible part of the main string
        for k in range(3, 18):
            t = k / 20
            if 0.40 < t < 0.60:
                continue
            i = round(t * (len(pts) - 1))
            x, y = pts[i]
            rr = 1.8 if pts is top_pts else 2.3
            al = 90 if pts is top_pts else 125
            col = lane_colour(t)
            dot = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
            dd = ImageDraw.Draw(dot)
            dd.ellipse([p(x - rr), p(y - rr), p(x + rr), p(y + rr)], fill=rgb(mix(col, "#FFFFFF", 0.45)) + (al,))
            canvas.alpha_composite(dot)

    # End beads where both strings are pinned at the far left and right.
    for bx, by in (LENS_L, LENS_R):
        gl = Image.new("L", (NW, NH), 0)
        gd = ImageDraw.Draw(gl)
        gd.ellipse([p(bx - 11), p(by - 11), p(bx + 11), p(by + 11)], fill=220)
        comp_mask(canvas, gl.filter(ImageFilter.GaussianBlur(14 * S)), "#FFE8A6", 0.9)
        bead = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
        bd = ImageDraw.Draw(bead)
        pts = [(p(bx), p(by - 17)), (p(bx + 12), p(by)), (p(bx), p(by + 17)), (p(bx - 12), p(by))]
        bd.polygon(pts, fill=rgb("#FFEDB0") + (255,))
        bd.line(pts + [pts[0]], fill=rgb("#875819") + (210,), width=max(1, p(2.4)))
        bd.polygon([(p(bx), p(by - 8)), (p(bx + 5.5), p(by)), (p(bx), p(by + 8)), (p(bx - 5.5), p(by))],
                   fill=rgb("#FFFBE8") + (240,))
        canvas.alpha_composite(bead)


def draw_halo(canvas: Image.Image) -> None:
    layer = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    # inner fine ring
    d.ellipse([p(CX - HALO_IN), p(CY - HALO_IN), p(CX + HALO_IN), p(CY + HALO_IN)],
              outline=rgb(GOLD) + (118,), width=max(1, p(2.0)))
    # outer dotted ring
    seg = 96
    for k in range(seg):
        if k % 3 == 2:
            continue
        a0 = k * 360 / seg
        d.arc([p(CX - HALO_OUT), p(CY - HALO_OUT), p(CX + HALO_OUT), p(CY + HALO_OUT)],
              start=a0, end=a0 + 360 / seg - 0.9, fill=rgb(GOLD) + (78,), width=max(1, p(1.7)))
    # tick marks just outside the dotted ring
    for k in range(72):
        a = math.radians(k * 5.0 + 2.5)
        long = k % 6 == 0
        r0, r1 = HALO_OUT + 4.0, HALO_OUT + (11.0 if long else 7.0)
        if abs(math.sin(a)) < 0.16:
            continue
        d.line([(p(CX + r0 * math.cos(a)), p(CY + r0 * math.sin(a))),
                (p(CX + r1 * math.cos(a)), p(CY + r1 * math.sin(a)))],
               fill=rgb(GOLD_LIGHT) + (98,), width=max(1, p(1.5)))
    # cardinal diamonds
    for k in range(4):
        a = k * math.pi / 2
        sx, sy = CX + HALO_OUT * math.cos(a), CY + HALO_OUT * math.sin(a)
        rr = 7.0
        pts = [(p(sx), p(sy - rr)), (p(sx + rr * 0.8), p(sy)), (p(sx), p(sy + rr)), (p(sx - rr * 0.8), p(sy))]
        d.polygon(pts, fill=rgb("#FFE9A8") + (218,))
        d.line(pts + [pts[0]], fill=rgb("#77501C") + (190,), width=max(1, p(1.3)))
    canvas.alpha_composite(layer)


def draw_orbit_arcs(canvas: Image.Image) -> None:
    def hw(t: float) -> float:
        return 5.3 * (0.26 + 0.74 * math.sin(math.pi * t) ** 0.52)

    specs = (
        (132.0, 228.0, "#64B8FF", [(0.0, "#4FA9F5"), (0.5, "#86CFFF"), (1.0, "#5DB4FF")]),
        (-48.0, 48.0, "#FF8278", [(0.0, "#FF7B71"), (0.5, "#FFA99A"), (1.0, "#FF8278")]),
    )
    for a0, a1, glow_col, stops in specs:
        steps = 220
        pts = []
        for i in range(steps + 1):
            a = math.radians(a0 + (a1 - a0) * i / steps)
            pts.append((CX + ORBIT_R * math.cos(a), CY + ORBIT_R * math.sin(a)))
        m = curve_mask(pts, hw, (NW, NH))
        comp_mask(canvas, m.filter(ImageFilter.GaussianBlur(16 * S)), glow_col, 0.62)
        comp_mask(canvas, m.filter(ImageFilter.GaussianBlur(5 * S)), glow_col, 0.5)
        canvas.alpha_composite(curve_colour_layer(pts, hw, lambda t, st=stops: sample_stops(st, t), (NW, NH)))
        core = curve_mask(pts, lambda t: max(0.55, 2.2 * math.sin(math.pi * t) ** 0.4), (NW, NH))
        comp_mask(canvas, core.filter(ImageFilter.GaussianBlur(0.8 * S)), "#F3FBFF", 0.52)
        # diamond end beads
        for deg in (a0, a1):
            a = math.radians(deg)
            bx, by = CX + ORBIT_R * math.cos(a), CY + ORBIT_R * math.sin(a)
            bead = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
            bd = ImageDraw.Draw(bead)
            rr = 8.5
            pts2 = [(p(bx), p(by - rr)), (p(bx + rr * 0.78), p(by)), (p(bx), p(by + rr)), (p(bx - rr * 0.78), p(by))]
            bd.polygon(pts2, fill=rgb("#FFF0BE") + (240,))
            bd.line(pts2 + [pts2[0]], fill=rgb("#7A521B") + (200,), width=max(1, p(1.5)))
            canvas.alpha_composite(bead)
            glint = Image.new("L", (NW, NH), 0)
            gd = ImageDraw.Draw(glint)
            gd.ellipse([p(bx - 6), p(by - 6), p(bx + 6), p(by + 6)], fill=200)
            comp_mask(canvas, glint.filter(ImageFilter.GaussianBlur(8 * S)), "#FFEFC0", 0.55)


def draw_title(canvas: Image.Image) -> None:
    # Dark warm bloom behind the title for separation.
    b = Image.new("L", (NW, NH), 0)
    bd = ImageDraw.Draw(b)
    bd.ellipse([p(540), p(78), p(1380), p(330)], fill=140)
    canvas.alpha_composite(Image.merge("RGBA", (*[Image.new("L", (NW, NH), c) for c in (3, 11, 17)],
                                       b.filter(ImageFilter.GaussianBlur(55 * S)))))

    # Kicker: 双 线 共 鸣 with short flanking rules.
    kicker = "双线共鸣"
    k_size, k_track, k_wt = 36.0, 15.0, 700
    km = tracked_mask(kicker, k_size, k_wt, k_track, (960, 52))
    comp_mask(canvas, km.filter(ImageFilter.GaussianBlur(8 * S)), GOLD, 0.34)
    comp_mask(canvas, km, "#EACB89", 0.96)
    kw = tracked_width(kicker, k_size, k_wt, k_track)
    rule = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rule)
    for sign in (-1, 1):
        x_in = 960 + sign * (kw / 2 + 28)
        x_out = 960 + sign * (kw / 2 + 152)
        rd.line([(p(x_in), p(52)), (p(x_out), p(52))], fill=rgb(GOLD) + (120,), width=max(1, p(1.8)))
        rr = 4.2
        rd.polygon([(p(x_in), p(52 - rr)), (p(x_in + rr * 0.8), p(52)), (p(x_in), p(52 + rr)),
                    (p(x_in - rr * 0.8), p(52))], fill=rgb(GOLD_LIGHT) + (185,))
        rd.ellipse([p(x_out - 2.4), p(52 - 2.4), p(x_out + 2.4), p(52 + 2.4)], fill=rgb(GOLD) + (160,))
    canvas.alpha_composite(rule)

    # Title: 弦庭 in heavy gold gradient type.
    title_size, title_track = 252.0, 32.0
    title_y = 204.0
    tm = tracked_mask("弦庭", title_size, 900, title_track, (960, title_y))
    stroke = Image.new("L", (NW, NH), 0)
    sd = ImageDraw.Draw(stroke)
    # Draw an outer keyline by dilating the title mask via a max-filter blur trick.
    sd.bitmap((0, 0), tm, fill=255)
    dil = stroke.filter(ImageFilter.MaxFilter(17))
    dil = dil.filter(ImageFilter.GaussianBlur(1.2 * S))
    comp_mask(canvas, dil, "#1A1108", 0.95)

    # Warm glow around the title.
    tg = tm.filter(ImageFilter.GaussianBlur(26 * S))
    comp_mask(canvas, tg, "#F2B54A", 0.34)

    # Drop shadow: soft, offset down.
    sh = ImageChops.offset(tm, 0, p(13)).filter(ImageFilter.GaussianBlur(10 * S))
    comp_mask(canvas, sh, "#041018", 0.72)

    # Gold gradient fill.
    grad = vgrad((NW, NH), p(title_y - 122), p(title_y + 124), [
        (0.00, "#FFF7DB"), (0.16, "#FFE9A9"), (0.40, "#F8CF70"),
        (0.62, "#EFB653"), (0.82, "#CE8D36"), (1.00, "#E7AF50"),
    ])
    comp_mask_rgb(canvas, tm, grad)

    # Metallic glint: a soft diagonal light band inside the letters.
    band = Image.new("L", (NW, NH), 0)
    bnd = ImageDraw.Draw(band)
    bnd.polygon([(p(660), p(92)), (p(790), p(92)), (p(1160), p(330)), (p(1030), p(330))], fill=90)
    band = band.filter(ImageFilter.GaussianBlur(22 * S))
    band = ImageChops.multiply(band, tm)
    comp_mask(canvas, band, "#FFFDF2", 0.34)

    # Thin lit top edge for a bevel feel.
    top_edge = ImageChops.subtract(tm, ImageChops.offset(tm, 0, p(3)))
    comp_mask(canvas, top_edge, "#FFFCEB", 0.55)

    # Subtitle: X I A N T I N G, flanked by fine rules ending in diamonds.
    sub = "XIANTING"
    sub_size, sub_track, sub_wt = 32.0, 22.0, 600
    sub_y = 350.0
    sm = tracked_mask(sub, sub_size, sub_wt, sub_track, (960, sub_y))
    comp_mask(canvas, sm.filter(ImageFilter.GaussianBlur(7 * S)), GOLD, 0.30)
    comp_mask(canvas, sm, "#EFD9AE", 0.95)
    sw = tracked_width(sub, sub_size, sub_wt, sub_track)
    subrule = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    srd = ImageDraw.Draw(subrule)
    for sign in (-1, 1):
        x_in = 960 + sign * (sw / 2 + 26)
        x_out = 960 + sign * (sw / 2 + 170)
        srd.line([(p(x_in), p(sub_y)), (p(x_out), p(sub_y))], fill=rgb(GOLD) + (105,), width=max(1, p(1.6)))
        rr = 4.0
        srd.polygon([(p(x_in), p(sub_y - rr)), (p(x_in + rr * 0.8), p(sub_y)), (p(x_in), p(sub_y + rr)),
                     (p(x_in - rr * 0.8), p(sub_y))], fill=rgb(GOLD_LIGHT) + (175,))
    canvas.alpha_composite(subrule)

    # Bottom tagline.
    tag = "3 V 3  ·  十位英雄  ·  十五分钟"
    tag_y = 1023.0
    gm = tracked_mask(tag, 34.0, 600, 3.0, (960, tag_y))
    comp_mask(canvas, gm.filter(ImageFilter.GaussianBlur(8 * S)), GOLD, 0.30)
    comp_mask(canvas, gm, "#DCC79D", 0.92)
    # flourish rules + diamonds around the bottom tagline
    gw = tracked_width(tag, 34.0, 600, 3.0)
    fr = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    fd = ImageDraw.Draw(fr)
    for sign in (-1, 1):
        x_in = 960 + sign * (gw / 2 + 26)
        x_out = 960 + sign * (gw / 2 + 132)
        fd.line([(p(x_in), p(tag_y)), (p(x_out), p(tag_y))], fill=rgb(GOLD) + (95,), width=max(1, p(1.5)))
    canvas.alpha_composite(fr)


def draw_atmosphere(canvas: Image.Image, rng: random.Random) -> None:
    # Team-coloured mists behind each hero cluster.
    for side, cx_side, colour in (("left", 300.0, BLUE), ("right", 1620.0, RED)):
        a = radial_alpha(NW, NH, (cx_side, 700.0), (460.0, 360.0),
                         lambda t: max(0.0, 1 - t) ** 2.0 * 0.30, grid=(192, 108))
        comp_mask(canvas, a, colour, 1.0)

    # Warm bloom around the gong.
    bloom = radial_alpha(NW, NH, (CX, CY), (600.0, 520.0),
                         lambda t: max(0.0, 1 - t) ** 2.4 * 0.55, grid=(192, 108))
    comp_mask(canvas, bloom, "#F2B754", 1.0)

    # A soft sunburst of alternating gold rays radiates from behind the gong,
    # giving the centre a dramatic "boss resonance" silhouette without noise.
    lw, lh = W // 2, H // 2
    ls = lw / W
    rays = Image.new("L", (lw, lh), 0)
    rdraw = ImageDraw.Draw(rays)
    ray_n = 48
    for k in range(ray_n):
        a = k * math.tau / ray_n + 0.041
        half = math.radians(1.25 if k % 2 else 2.15)
        r0, r1 = 236.0, 760.0
        pts = []
        for rr, aa in ((r0, a - half), (r1, a - half), (r1, a + half), (r0, a + half)):
            pts.append(((CX + rr * math.cos(aa)) * ls, (CY + rr * math.sin(aa)) * ls))
        rdraw.polygon(pts, fill=48 if k % 2 else 24)
    rays = rays.resize((NW, NH), Image.Resampling.BICUBIC)
    rays = rays.filter(ImageFilter.GaussianBlur(3.0 * S))

    def ray_fade(t: float) -> float:
        if t < 0.27:
            return 0.0
        rise = min(1.0, (t - 0.27) / 0.10)
        return rise * max(0.0, 1.0 - (t - 0.37) / 0.63) ** 1.6

    fade = radial_alpha(NW, NH, (CX, CY), (780.0, 780.0), ray_fade, grid=(256, 144))
    comp_mask(canvas, ImageChops.multiply(rays, fade), "#F5C869", 0.90)

    # Floating gold motes close to the gong and strings.
    motes = Image.new("RGBA", (NW, NH), (0, 0, 0, 0))
    md = ImageDraw.Draw(motes)
    for _ in range(110):
        a = rng.uniform(0, math.tau)
        r = rng.uniform(275, 430)
        x, y = CX + r * math.cos(a), CY + r * math.sin(a) * 0.78
        if y < 392 or y > 1000:
            continue
        if 720 < x < 1200 and y < 380:
            continue
        rr = rng.uniform(0.8, 2.8)
        al = rng.randrange(50, 170)
        col = rng.choice((GOLD_LIGHT, "#FFF5D2", GOLD, "#FFE0A0"))
        md.ellipse([p(x - rr), p(y - rr), p(x + rr), p(y + rr)], fill=rgb(col) + (al,))
    canvas.alpha_composite(motes)


def finish(canvas: Image.Image) -> Image.Image:
    art = canvas.convert("RGB").resize((W, H), Image.Resampling.LANCZOS)
    art = art.convert("RGBA")

    # Final vignette: darken corners and lower edge a touch.
    vig = Image.new("L", (320, 180))
    for j in range(180):
        for i in range(320):
            x, y = (i + 0.5) / 320 * W, (j + 0.5) / 180 * H
            t = math.hypot((x - 960) / 960, (y - 610) / 720) / 1.25
            a = max(0.0, min(1.0, (t - 0.62) / 0.50)) ** 1.5 * 142
            vig.putpixel((i, j), round(a))
    vig = vig.resize((W, H), Image.Resampling.BICUBIC)
    layer = Image.new("RGBA", (W, H), (3, 8, 13, 0))
    layer.putalpha(vig)
    art.alpha_composite(layer)

    base = art.convert("RGB")
    # Deterministic fine film grain, applied very gently as a soft-light blend.
    rng = random.Random(777)
    noise = Image.frombytes("L", (W, H), rng.randbytes(W * H))
    noise_rgb = Image.merge("RGB", (noise, noise, noise))
    softened = ImageChops.soft_light(base, noise_rgb)
    final = Image.blend(base, softened, 0.16)
    return final


def build() -> Image.Image:
    rng = random.Random(20261225)

    canvas = make_background()
    draw_atmosphere(canvas, rng)

    # Title goes above the sky bloom but underneath nothing else that overlaps it.
    draw_strings(canvas, rng)
    draw_halo(canvas)
    draw_orbit_arcs(canvas)

    phase = 0.0
    for glyph, colour, cx, cy, r in HEROES_LEFT + HEROES_RIGHT:
        draw_emblem(canvas, cx, cy, r, colour, glyph, phase=phase)
        phase += 37.0

    draw_orb(canvas)
    draw_title(canvas)

    # A few designed glints: near the orb rim, over the upper-left string, at lower right.
    sparkle(canvas, 1198, 452, 19, "#FFF3C8", 232)
    sparkle(canvas, 700, 456, 12, "#FFE9AE", 195)
    sparkle(canvas, 1250, 836, 10, "#FFEDB8", 180)
    sparkle(canvas, 260, 570, 9, "#DFF5FF", 180)
    sparkle(canvas, 1670, 588, 9, "#FFE4DF", 170)

    return finish(canvas)


def main() -> None:
    art = build()
    art.save(OUT_PATH, "PNG", optimize=True)
    print(f"wrote {OUT_PATH} ({art.size[0]}x{art.size[1]}, {OUT_PATH.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
