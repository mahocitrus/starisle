"""Source for the Xianting Store icon (store/icon.png, 512x512, opaque).

Run from anywhere with the project's virtual environment:

    .venv\\Scripts\\python.exe store\\icon-source.py

Everything is drawn procedurally with Pillow from original geometry and the
project's own Noto Sans SC font.  No third-party artwork is used.  The design
is a sovereign gold "resonance" medallion bearing the character 弦, orbited by
a blue string and a red string, on a deep teal night field.
"""

from __future__ import annotations

import math
import random
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
FONT_PATH = ROOT / "assets" / "fonts" / "NotoSansSC-Variable.ttf"
OUT_PATH = HERE / "icon.png"

SIZE = 512          # final export, in pixels
S = 3               # supersampling factor (rendered at 1536, then downsampled)
N = SIZE * S
CX, CY = SIZE / 2, SIZE / 2

# Palette: the game's navy/teal night, lantern gold and the two team colours.
NIGHT = "#09121A"
TEAL_DEEP = "#13232E"
TEAL = "#1B3A46"
GOLD = "#F2C15A"
GOLD_LIGHT = "#FFE8A6"
GOLD_PALE = "#FFF5D2"
GOLD_DARK = "#8C5C22"
BRONZE = "#543710"
BLUE = "#64B8FF"
RED = "#FF8278"
INK = "#08161F"

# Medallion geometry in 512-space.
BADGE_R = 184.0
RIM_INNER = 160.0
STRING_R = 224.0


# --------------------------------------------------------------------------- helpers
def rgb(value: str | tuple[int, int, int]) -> tuple[int, int, int]:
    if isinstance(value, tuple):
        return value[:3]
    value = value.lstrip("#")
    return tuple(int(value[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t: float) -> tuple[int, int, int]:
    a, b = rgb(a), rgb(b)
    t = max(0.0, min(1.0, t))
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def sample_stops(stops, t: float) -> tuple[int, int, int]:
    """stops = [(position, colour), ...], sorted by position."""
    t = max(0.0, min(1.0, t))
    if t <= stops[0][0]:
        return rgb(stops[0][1])
    for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
        if t <= p1:
            u = (t - p0) / (p1 - p0) if p1 > p0 else 0.0
            return mix(c0, c1, u)
    return rgb(stops[-1][1])


def font(size: float, weight: int = 900) -> ImageFont.FreeTypeFont:
    """Noto Sans SC variable font, at supersampled pixel size."""
    f = ImageFont.truetype(str(FONT_PATH), round(size * S))
    f.set_variation_by_axes([weight])
    return f


def p(v: float) -> int:
    return round(v * S)


def radial_rgb(size_px: int, stops, centre, radius: float, aspect: float = 1.0,
               grid: int = 256) -> Image.Image:
    """Smooth radial gradient made on a small grid and upscaled."""
    cx, cy = centre
    w = h = grid
    out = Image.new("RGB", (w, h))
    px = out.load()
    for j in range(h):
        y = (j + 0.5) * size_px / h
        for i in range(w):
            x = (i + 0.5) * size_px / w
            t = math.hypot((x - cx) / aspect, y - cy) / radius
            px[i, j] = sample_stops(stops, t)
    return out.resize((size_px, size_px), Image.Resampling.BICUBIC)


def vertical_gradient(width: int, height: int, y0: float, y1: float, stops) -> Image.Image:
    """RGB image of size width x height varying by y between y0 and y1 (hi-res px)."""
    strip = Image.new("RGB", (1, height))
    data = []
    for y in range(height):
        t = (y - y0) / (y1 - y0) if y1 != y0 else 0.0
        data.append(sample_stops(stops, t))
    strip.putdata(data)
    return strip.resize((width, height), Image.Resampling.BILINEAR)


def mask_disc(r: float, fill: int = 255, bbox_scale: float = 1.0) -> Image.Image:
    """L mask (hi-res) with an antialiased-by-supersampling filled circle."""
    mask = Image.new("L", (N, N), 0)
    d = ImageDraw.Draw(mask)
    d.ellipse([p(CX - r), p(CY - r), p(CX + r), p(CY + r)], fill=fill)
    return mask


def composite_mask(canvas: Image.Image, mask: Image.Image, colour, alpha: float = 1.0):
    """Composite a flat colour through an L mask (alpha-composited, not replaced)."""
    if alpha != 1.0:
        mask = mask.point(lambda v: int(v * alpha))
    layer = Image.new("RGBA", canvas.size, rgb(colour) + (0,))
    layer.putalpha(mask)
    canvas.alpha_composite(layer)


def composite_mask_rgb(canvas: Image.Image, mask: Image.Image, colour_image: Image.Image,
                       alpha: float = 1.0):
    """Composite an RGB colour image through an L mask."""
    if alpha != 1.0:
        mask = mask.point(lambda v: int(v * alpha))
    layer = colour_image.convert("RGBA")
    layer.putalpha(mask)
    canvas.alpha_composite(layer)


def add_glow(canvas: Image.Image, mask: Image.Image, colour, blur_px: float, alpha: float = 1.0):
    """Blurred additive-looking halo from a mask (blur_px given in 512-space)."""
    blurred = mask.filter(ImageFilter.GaussianBlur(blur_px * S))
    composite_mask(canvas, blurred, colour, alpha)


def orbit_mask(radius: float, a0: float, a1: float, half_width_fn, steps: int = 360) -> Image.Image:
    """L mask for a tapered circular arc; angles in degrees, screen coordinates."""
    mask = Image.new("L", (N, N), 0)
    d = ImageDraw.Draw(mask)
    for i in range(steps + 1):
        t = i / steps
        a = math.radians(a0 + (a1 - a0) * t)
        x = CX + radius * math.cos(a)
        y = CY + radius * math.sin(a)
        w = half_width_fn(t)
        d.ellipse([p(x - w), p(y - w), p(x + w), p(y + w)], fill=255)
    return mask


def orbit_layer(radius: float, a0: float, a1: float, half_width_fn, colour_at, steps: int = 360,
                size: int = N) -> Image.Image:
    """Opaque gradient-coloured arc drawn sample by sample on a transparent RGBA layer."""
    layer = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for i in range(steps + 1):
        t = i / steps
        a = math.radians(a0 + (a1 - a0) * t)
        x = CX + radius * math.cos(a)
        y = CY + radius * math.sin(a)
        w = half_width_fn(t)
        col = rgb(colour_at(t))
        d.ellipse([p(x - w), p(y - w), p(x + w), p(y + w)], fill=col + (255,))
    return layer


def text_mask(ch: str, size: float, weight: int, centre, stroke: float = 0.0) -> Image.Image:
    """L mask of one glyph centred at (cx, cy), optically centred on its ink box."""
    f = font(size, weight)
    tmp = Image.new("L", (N, N), 0)
    d = ImageDraw.Draw(tmp)
    d.text((p(centre[0]), p(centre[1])), ch, font=f, fill=255, anchor="mm",
           stroke_width=p(stroke) if stroke else 0, stroke_fill=255)
    box = tmp.getbbox()
    if box is None:
        raise RuntimeError(f"glyph {ch!r} rendered empty")
    # Centre by ink box rather than by font metrics.
    ink_cx = (box[0] + box[2]) / 2
    ink_cy = (box[1] + box[3]) / 2
    dx = round(p(centre[0]) - ink_cx)
    dy = round(p(centre[1]) - ink_cy)
    shifted = Image.new("L", (N, N), 0)
    shifted.paste(tmp, (dx, dy))
    return shifted


def sparkle(canvas: Image.Image, x: float, y: float, radius: float, colour, alpha: int = 220,
            thin: float = 0.16):
    """Small four-point star drawn as two crossed tapered needles, supersampled."""
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    cx, cy = p(x), p(y)
    r = radius * S
    col = rgb(colour) + (alpha,)
    for ang in (0, 90):
        a = math.radians(ang)
        dx, dy = math.cos(a), math.sin(a)
        nx, ny = -dy, dx
        tip1 = (cx + dx * r, cy + dy * r)
        tip2 = (cx - dx * r, cy - dy * r)
        wa = r * thin
        d.polygon([
            tip1,
            (cx + nx * wa, cy + ny * wa),
            tip2,
            (cx - nx * wa, cy - ny * wa),
        ], fill=col)
    # bright centre dot
    d.ellipse([cx - r * 0.10, cy - r * 0.10, cx + r * 0.10, cy + r * 0.10], fill=col)
    canvas.alpha_composite(layer)


# --------------------------------------------------------------------------- build
def build() -> Image.Image:
    rng = random.Random(20261225)

    # 1. Deep night field: a soft teal bloom behind the medallion, falling to navy at the corners.
    stops = [
        (0.00, "#1E4A59"),
        (0.24, "#173E4D"),
        (0.48, "#102B38"),
        (0.70, "#0B1C27"),
        (0.88, "#07131C"),
        (1.00, "#040A11"),
    ]
    canvas = radial_rgb(N, stops, (CX, CY - 6), 360, grid=192).convert("RGBA")

    # Painterly low-frequency mottling: two octaves of smoothly upscaled noise.
    for cells, strength, colour in ((13, 0.42, "#3C8C96"), (29, 0.26, "#1A4E60")):
        noise = Image.new("L", (cells, cells))
        noise.putdata([rng.randrange(0, 256) for _ in range(cells * cells)])
        noise = noise.resize((N, N), Image.Resampling.BICUBIC)
        # keep only the upper half of values so the wash stays subtle
        alpha = noise.point(lambda v, s=strength: max(0.0, (v - 118) / 137) * 110 * s)
        layer = Image.new("RGBA", (N, N), rgb(colour) + (0,))
        layer.putalpha(alpha)
        canvas.alpha_composite(layer)

    # 2. Faint astrolabe circles in the background, centred on the badge.
    rings = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rings)
    for r, width, alpha in ((STRING_R + 22, 1.6, 74), (STRING_R + 39, 1.2, 46)):
        rd.ellipse([p(CX - r), p(CY - r), p(CX + r), p(CY + r)], outline=rgb(GOLD) + (alpha,),
                   width=max(1, p(width)))
    # small radial ticks on the outermost circle
    for k in range(48):
        a = math.radians(k * 7.5 + 3.75)
        r0, r1 = STRING_R + 36, STRING_R + 43
        rd.line([(p(CX + r0 * math.cos(a)), p(CY + r0 * math.sin(a))),
                 (p(CX + r1 * math.cos(a)), p(CY + r1 * math.sin(a)))],
                fill=rgb(GOLD) + (58,), width=max(1, p(1.2)))
    canvas.alpha_composite(rings)

    # 3. Dust of stars, kept away from the badge face.
    stars = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stars)
    for _ in range(120):
        x, y = rng.uniform(6, SIZE - 6), rng.uniform(6, SIZE - 6)
        if math.hypot(x - CX, y - CY) < BADGE_R + 12:
            continue
        r = rng.choice((0.7, 0.8, 1.0, 1.2, 1.5))
        col = rng.choice((GOLD_LIGHT, "#B6E6F0", "#EAF6FF", GOLD))
        a = rng.randrange(40, 160)
        sd.ellipse([p(x - r), p(y - r), p(x + r), p(y + r)], fill=rgb(col) + (a,))
    canvas.alpha_composite(stars)

    # 4. Warm bloom behind the medallion.
    bloom = Image.new("L", (N, N), 0)
    bd = ImageDraw.Draw(bloom)
    bd.ellipse([p(CX - 215), p(CY - 215), p(CX + 215), p(CY + 215)], fill=95)
    canvas.alpha_composite(
        Image.merge("RGBA", (*[Image.new("L", (N, N), c) for c in rgb(GOLD)],
                             bloom.filter(ImageFilter.GaussianBlur(38 * S))))
    )

    # 5. Twin strings orbiting the badge: blue sweeps lower-left -> top, red sweeps top-right -> bottom.
    def halfw(t: float) -> float:
        return 9.2 * (0.34 + 0.66 * (math.sin(math.pi * t) ** 0.55))

    blue_spec = dict(radius=STRING_R, a0=142, a1=300)
    red_spec = dict(radius=STRING_R, a0=-38, a1=120)

    blue_stops = [(0.0, "#4AA6F2"), (0.35, "#64B8FF"), (0.65, "#9BD7FF"), (1.0, "#64B8FF")]
    red_stops = [(0.0, "#FF7C72"), (0.35, "#FF8D82"), (0.65, "#FFB4A0"), (1.0, "#FF8278")]

    for spec, colour, stops_c in ((blue_spec, BLUE, blue_stops), (red_spec, RED, red_stops)):
        m = orbit_mask(spec["radius"], spec["a0"], spec["a1"], halfw)
        add_glow(canvas, m, colour, 17, 0.80)
        add_glow(canvas, m, colour, 5, 0.60)
        canvas.alpha_composite(orbit_layer(spec["radius"], spec["a0"], spec["a1"], halfw,
                                           lambda t, st=stops_c: sample_stops(st, t)))
        # narrow pale core highlight riding the string
        hi = orbit_mask(spec["radius"], spec["a0"] + 14, spec["a1"] - 14,
                        lambda t: max(0.6, 2.5 * math.sin(math.pi * t) ** 0.5), steps=300)
        composite_mask(canvas, hi.filter(ImageFilter.GaussianBlur(0.7 * S)), "#EFFAFF", 0.55)

    # 6. Badge shadow, then the medallion itself.
    shadow = mask_disc(BADGE_R + 7, 190)
    shadow = shadow.filter(ImageFilter.GaussianBlur(13 * S))
    shadow_layer = Image.new("RGBA", (N, N), (1, 6, 10, 0))
    shadow_layer.putalpha(shadow)
    canvas.alpha_composite(ImageChops.offset(shadow_layer, 0, p(11)))

    # Outer bevel rim (BADGE_R..RIM_INNER) filled with a vertical gold gradient.
    rim_mask = ImageChops.subtract(mask_disc(BADGE_R), mask_disc(RIM_INNER))
    y_top, y_bot = CY - BADGE_R, CY + BADGE_R
    rim_grad = vertical_gradient(N, N, y_top, y_bot, [
        (0.0, "#FFF6D4"), (0.12, "#FFE5A2"), (0.34, "#F7C965"),
        (0.58, "#E0A545"), (0.82, "#B7792E"), (1.0, "#ECB957"),
    ])
    composite_mask_rgb(canvas, rim_mask, rim_grad)

    # Upper-left sheen and lower-right shade on the rim, built from blurred crescent masks.
    sheen = Image.new("L", (N, N), 0)
    sd2 = ImageDraw.Draw(sheen)
    sd2.arc([p(CX - BADGE_R + 1), p(CY - BADGE_R + 1), p(CX + BADGE_R - 1), p(CY + BADGE_R - 1)],
            start=188, end=306, fill=255, width=p(7))
    sheen_mask = ImageChops.multiply(sheen, rim_mask)
    composite_mask(canvas, sheen_mask.filter(ImageFilter.GaussianBlur(2.2 * S)), "#FFF9E2", 0.85)
    # (keep it simple: a soft blurred dark crescent at lower-right via an offset inner disc)
    inner_hole = Image.new("L", (N, N), 0)
    hd = ImageDraw.Draw(inner_hole)
    hd.ellipse([p(CX - 200) + p(18), p(CY - 200) + p(18), p(CX + 200) + p(18), p(CY + 200) + p(18)], fill=255)
    shade_mask = ImageChops.multiply(rim_mask, inner_hole)
    composite_mask(canvas, shade_mask.filter(ImageFilter.GaussianBlur(5 * S)), "#3A2208", 0.42)

    # Dark groove framing the face.
    groove = ImageChops.subtract(mask_disc(RIM_INNER + 3), mask_disc(RIM_INNER - 8))
    composite_mask(canvas, groove, "#3C270D", 0.95)
    composite_mask(canvas, ImageChops.subtract(mask_disc(RIM_INNER - 7), mask_disc(RIM_INNER - 10)),
                   "#FFE29C", 0.45)

    # Outer crisp outline, top highlight ring and bottom bounce.
    outline = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    od = ImageDraw.Draw(outline)
    od.ellipse([p(CX - BADGE_R - 1.5), p(CY - BADGE_R - 1.5), p(CX + BADGE_R + 1.5), p(CY + BADGE_R + 1.5)],
               outline=(5, 12, 17, 215), width=p(2.6))
    canvas.alpha_composite(outline)

    # Rim notches: 24 fine tick marks, plus four larger compass studs.
    ticks = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    td = ImageDraw.Draw(ticks)
    for k in range(24):
        if k % 6 == 0:
            continue
        a = math.radians(k * 15.0 + 7.5)
        r0, r1 = RIM_INNER + 5.5, BADGE_R - 5.0
        td.line([(p(CX + r0 * math.cos(a)), p(CY + r0 * math.sin(a))),
                 (p(CX + r1 * math.cos(a)), p(CY + r1 * math.sin(a)))],
                fill=rgb("#5D3D14") + (140,), width=p(2.0))
    canvas.alpha_composite(ticks)
    for k in range(4):
        a = math.radians(45 + k * 90)
        sx, sy = CX + 172.0 * math.cos(a), CY + 172.0 * math.sin(a)
        s_layer = Image.new("RGBA", (N, N), (0, 0, 0, 0))
        sld = ImageDraw.Draw(s_layer)
        r = 7.5
        pts = [(p(sx), p(sy - r)), (p(sx + r * 0.78), p(sy)), (p(sx), p(sy + r)), (p(sx - r * 0.78), p(sy))]
        sld.polygon(pts, fill=rgb("#FFEFB8") + (235,))
        sld.line(pts + [pts[0]], fill=rgb("#6A4617") + (190,), width=max(1, p(1.4)))
        canvas.alpha_composite(s_layer)

    # Face: warm hammered-gold lantern dish.
    face_mask = mask_disc(RIM_INNER - 9)
    face_grad = vertical_gradient(N, N, CY - 152, CY + 152, [
        (0.0, "#FFF1BC"), (0.18, "#FBDD8F"), (0.45, "#F2C15A"),
        (0.72, "#DFA545"), (1.0, "#BE8231"),
    ])
    composite_mask_rgb(canvas, face_mask, face_grad)
    # Large soft highlight at upper left and soft shade at lower right.
    hl = Image.new("L", (N, N), 0)
    hd2 = ImageDraw.Draw(hl)
    hd2.ellipse([p(CX - 132), p(CY - 150), p(CX + 38), p(CY + 8)], fill=115)
    composite_mask(canvas, ImageChops.multiply(face_mask, hl.filter(ImageFilter.GaussianBlur(26 * S))),
                   "#FFFCEA", 0.72)
    sh = Image.new("L", (N, N), 0)
    shd = ImageDraw.Draw(sh)
    shd.ellipse([p(CX - 30), p(CY + 60), p(CX + 190), p(CY + 185)], fill=135)
    composite_mask(canvas, ImageChops.multiply(face_mask, sh.filter(ImageFilter.GaussianBlur(25 * S))),
                   "#8A551E", 0.55)
    # Hairline inset rings on the face.
    rings2 = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    r2 = ImageDraw.Draw(rings2)
    for r, a, wd in ((139, 70, 1.6), (128, 40, 1.3)):
        r2.ellipse([p(CX - r), p(CY - r), p(CX + r), p(CY + r)],
                   outline=rgb("#8E5A20") + (a,), width=max(1, p(wd)))
    rings2.putalpha(ImageChops.multiply(rings2.getchannel("A"), face_mask))
    canvas.alpha_composite(rings2)

    # 7. The character 弦, letterpress-dark on lit gold.
    glyph = text_mask("弦", 240, 900, (CX, CY - 1), stroke=2.6)
    glyph_shadow = ImageChops.offset(glyph.filter(ImageFilter.GaussianBlur(1.6 * S)), 0, p(4))
    composite_mask(canvas, glyph_shadow, "#6B4215", 0.42)
    glyph_grad = vertical_gradient(N, N, CY - 118, CY + 122, [
        (0.0, "#12303F"), (0.40, "#0B202C"), (1.0, "#050F17"),
    ])
    composite_mask_rgb(canvas, glyph, glyph_grad)
    # A faint warm bounce along the lower inside of the strokes for a letterpress feel.
    edge_hi = ImageChops.subtract(ImageChops.offset(glyph, 0, -p(2)), glyph)
    composite_mask(canvas, edge_hi.filter(ImageFilter.GaussianBlur(1.0 * S)), "#3B6270", 0.40)

    # 8. String end-beads (small lenticular diamonds) with a glint.
    for spec in (blue_spec, red_spec):
        for a_deg, is_start in ((spec["a0"], True), (spec["a1"], False)):
            a = math.radians(a_deg)
            bx, by = CX + STRING_R * math.cos(a), CY + STRING_R * math.sin(a)
            bead_glow = Image.new("L", (N, N), 0)
            bg = ImageDraw.Draw(bead_glow)
            bg.ellipse([p(bx - 7), p(by - 7), p(bx + 7), p(by + 7)], fill=220)
            composite_mask(canvas, bead_glow.filter(ImageFilter.GaussianBlur(7 * S)), GOLD_LIGHT, 0.85)
            bead = Image.new("RGBA", (N, N), (0, 0, 0, 0))
            bd2 = ImageDraw.Draw(bead)
            pts = [(p(bx), p(by - 8)), (p(bx + 6), p(by)), (p(bx), p(by + 8)), (p(bx - 6), p(by))]
            bd2.polygon(pts, fill=rgb("#FFE9A8") + (255,))
            bd2.line(pts + [pts[0]], fill=rgb("#8A5A20") + (190,), width=max(1, p(1.3)))
            bd2.ellipse([p(bx - 2), p(by - 2), p(bx + 2), p(by + 2)], fill=rgb("#FFFDF0") + (255,))
            canvas.alpha_composite(bead)

    # 9. A handful of lantern motes and two crisp glints.
    motes = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    md = ImageDraw.Draw(motes)
    for _ in range(44):
        ang = rng.uniform(0, math.tau)
        rad = rng.uniform(198, 252)
        x, y = CX + rad * math.cos(ang), CY + rad * math.sin(ang)
        if not (10 < x < SIZE - 10 and 10 < y < SIZE - 10):
            continue
        r = rng.uniform(1.0, 2.6)
        al = rng.randrange(60, 165)
        md.ellipse([p(x - r), p(y - r), p(x + r), p(y + r)], fill=rgb(GOLD_LIGHT) + (al,))
    canvas.alpha_composite(motes)
    sparkle(canvas, 376, 104, 15, "#FFF3C4", 235)
    sparkle(canvas, 132, 392, 9, "#FFE8A6", 200)

    # 10. Vignette toward the corners for a full-bleed, finished edge.
    grid = 160
    vig_small = Image.new("L", (grid, grid))
    for j in range(grid):
        for i in range(grid):
            x = (i + 0.5) / grid * SIZE
            y = (j + 0.5) / grid * SIZE
            d = math.hypot(x - CX, y - CY) / (SIZE * 0.72)
            t = max(0.0, min(1.0, (d - 0.56) / 0.50))
            vig_small.putpixel((i, j), round(130 * t ** 1.7))
    vig = vig_small.resize((N, N), Image.Resampling.BICUBIC)
    canvas.alpha_composite(Image.merge("RGBA", (*[Image.new("L", (N, N), c) for c in (2, 7, 12)],
                                       vig.filter(ImageFilter.GaussianBlur(30 * S)))))

    return canvas.convert("RGB")


def main() -> None:
    art = build()
    out = art.resize((SIZE, SIZE), Image.Resampling.LANCZOS)
    # Guarantee a fully opaque RGB export (no transparency, no rounded corners).
    out = out.convert("RGB")
    out.save(OUT_PATH, "PNG", optimize=True)
    print(f"wrote {OUT_PATH} ({out.size[0]}x{out.size[1]}, {OUT_PATH.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
