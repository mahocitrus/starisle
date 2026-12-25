#!/usr/bin/env python3
"""
Generates 100% original 16-bit pixel-art sprite atlas & seamless terrain tiles
for Xianting (MIT/CC0, zero external assets).
Outputs:
  - crates/client/assets/pixel_atlas.png (256x256, RGBA, crisp 1px dark-ink outlines)
  - crates/client/assets/pixel_tiles.png (128x64, RGBA, 4 seamless 32x32 tiles)

Atlas Layout (256x256):
  Row 0 (y=0..24):   Heroes 0..4 (Pan, Jing, Cen, Jin, Lan)  — each 24x24 at x = idx*24
  Row 1 (y=24..48):  Heroes 5..9 (Mo, Xiao, Li, Shuo, Kui)   — each 24x24 at x = (idx-5)*24
  Row 2 (y=48..64):  Minions (16x16 each):
                     x=0:  Blue Melee,   x=16: Blue Ranged, x=32: Blue Cannon
                     x=48: Red Melee,    x=64: Red Ranged,  x=80: Red Cannon
                     x=96: Turret Blue,  x=112: Turret Red, x=128: BombBot Blue, x=144: BombBot Red
  Row 3 (y=64..96):  Neutral Monsters:
                     x=0..20 (20x20):   Stone Golem
                     x=24..44 (20x20):  River Spirit Top (Cyan)
                     x=48..68 (20x20):  River Spirit Bot (Emerald/Gold)
                     x=80..112 (32x32): Ancient Boss
  Row 4 (y=104..144): Structures:
                     x=0..32 (32x40):   Blue Tower
                     x=32..64 (32x40):  Red Tower
                     x=64..104 (40x40): Blue Core
                     x=104..144 (40x40): Red Core
"""
import os
from PIL import Image

OUT_ATLAS = "crates/client/assets/pixel_atlas.png"
OUT_TILES = "crates/client/assets/pixel_tiles.png"
os.makedirs("crates/client/assets", exist_ok=True)

INK = (20, 24, 34, 255)
SKIN = (244, 212, 182, 255)
SKIN_SH = (208, 168, 138, 255)
WHITE = (246, 250, 255, 255)
GOLD = (248, 206, 84, 255)
GOLD_SH = (196, 142, 42, 255)
STEEL = (176, 192, 208, 255)
STEEL_SH = (108, 122, 140, 255)
WOOD = (152, 102, 58, 255)
WOOD_SH = (98, 62, 34, 255)


def darken(c, f=0.68):
    return (int(c[0] * f), int(c[1] * f), int(c[2] * f), c[3])


def lighten(c, f=1.25):
    return (min(255, int(c[0] * f)), min(255, int(c[1] * f)), min(255, int(c[2] * f)), c[3])


def add_outline(img: Image.Image, outline=INK) -> Image.Image:
    w, h = img.size
    px = img.load()
    out = img.copy()
    opx = out.load()
    for y in range(h):
        for x in range(w):
            if px[x, y][3] == 0:
                for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                    nx, ny = x + dx, y + dy
                    if 0 <= nx < w and 0 <= ny < h and px[nx, ny][3] > 0:
                        opx[x, y] = outline
                        break
    return out


def rect(px, x0, y0, w, h, col):
    for y in range(y0, y0 + h):
        for x in range(x0, x0 + w):
            px[x, y] = col


def draw_hero_24(idx: int, prim, acc, hair, weapon_kind: str) -> Image.Image:
    im = Image.new("RGBA", (24, 24), (0, 0, 0, 0))
    px = im.load()
    p_sh = darken(prim, 0.65)
    p_hi = lighten(prim, 1.22)
    a_sh = darken(acc, 0.70)

    # Legs / boots (y=18..22)
    rect(px, 8, 18, 3, 4, darken(p_sh, 0.7))
    rect(px, 13, 18, 3, 4, darken(p_sh, 0.7))
    rect(px, 8, 20, 3, 2, (46, 40, 44, 255))
    rect(px, 13, 20, 3, 2, (46, 40, 44, 255))

    # Torso / tunic / armor (y=11..18)
    rect(px, 7, 11, 10, 7, prim)
    rect(px, 7, 16, 10, 2, p_sh)
    rect(px, 14, 11, 3, 7, p_sh)
    rect(px, 8, 11, 3, 3, p_hi)
    # Sash / belt
    rect(px, 7, 15, 10, 1, acc)
    rect(px, 11, 15, 2, 2, GOLD)

    # Pauldrons / shoulders
    rect(px, 5, 11, 2, 4, acc)
    rect(px, 17, 11, 2, 4, a_sh)

    # Head (y=4..11)
    rect(px, 8, 5, 8, 6, SKIN)
    rect(px, 14, 6, 2, 5, SKIN_SH)
    # Eyes
    px[10, 8] = INK
    px[13, 8] = INK
    # Hair / helm
    rect(px, 7, 3, 10, 3, hair)
    rect(px, 7, 5, 2, 3, hair)
    rect(px, 15, 5, 2, 2, darken(hair, 0.75))
    # Head ornament / plume
    rect(px, 10, 2, 4, 2, acc)

    # Distinct weapon & silhouette per hero
    if weapon_kind == "shield":  # Pan
        rect(px, 17, 9, 5, 10, acc)
        rect(px, 18, 10, 3, 8, prim)
        rect(px, 19, 12, 1, 4, GOLD)
    elif weapon_kind == "twin_blades":  # Jing
        for k in range(6):
            px[4 - (k // 2), 14 - k] = acc
            px[19 + (k // 2), 14 - k] = acc
            px[5 - (k // 2), 14 - k] = WHITE
            px[18 + (k // 2), 14 - k] = WHITE
    elif weapon_kind == "bow":  # Cen
        for dy in (-4, -3, -2, -1, 0, 1, 2, 3, 4):
            bx = 19 + (1 if abs(dy) <= 2 else 0)
            px[bx, 13 + dy] = WOOD if abs(dy) <= 2 else GOLD
        for dy in range(-3, 4):
            px[18, 13 + dy] = WHITE
    elif weapon_kind == "hammer":  # Jin
        for dy in range(10):
            px[19, 7 + dy] = WOOD_SH
        rect(px, 16, 4, 6, 5, STEEL_SH)
        rect(px, 17, 5, 4, 3, (255, 120, 44, 255))
        rect(px, 18, 6, 2, 1, GOLD)
    elif weapon_kind == "fan":  # Lan
        for dy in range(5):
            for dx in range(dy + 2):
                if 17 + dx < 23 and 8 + dy < 23:
                    px[17 + dx, 8 + dy] = acc if (dx + dy) % 2 == 0 else WHITE
        # Flowing wind ribbon
        for k in range(5):
            px[3 + k, 8 + (k % 2)] = acc
    elif weapon_kind == "brush":  # Mo
        for k in range(11):
            px[19, 6 + k] = WOOD
        rect(px, 18, 3, 3, 4, WHITE)
        rect(px, 18, 3, 3, 2, (36, 42, 62, 255))
    elif weapon_kind == "hook":  # Xiao
        # Wide shadow hat
        rect(px, 4, 4, 16, 2, darken(prim, 0.55))
        rect(px, 6, 2, 12, 2, prim)
        # Hooked chain sickle
        for k in range(6):
            px[19, 10 + k] = STEEL_SH
        rect(px, 18, 7, 4, 2, acc)
        px[21, 9] = WHITE
    elif weapon_kind == "ice_staff":  # Li
        for k in range(12):
            px[19, 6 + k] = STEEL
        rect(px, 18, 3, 3, 3, acc)
        px[19, 4] = WHITE
        # Frost crown
        px[9, 2] = WHITE
        px[14, 2] = WHITE
    elif weapon_kind == "lance":  # Shuo
        # Tall plume
        rect(px, 11, 1, 2, 3, (238, 68, 68, 255))
        # Long gilded spear
        for k in range(16):
            px[20, 3 + k] = GOLD_SH if k > 4 else WHITE
        px[19, 4] = GOLD
        px[21, 4] = GOLD
    elif weapon_kind == "wrench":  # Kui
        # Brass goggles
        rect(px, 9, 7, 2, 2, GOLD)
        rect(px, 13, 7, 2, 2, GOLD)
        # Wrench
        for k in range(9):
            px[19, 9 + k] = STEEL
        rect(px, 17, 7, 5, 2, STEEL_SH)
        px[19, 7] = (0, 0, 0, 0)

    return add_outline(im)


def draw_minion_16(team_col, acc, kind: str) -> Image.Image:
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = im.load()
    sh = darken(team_col, 0.65)
    if kind == "melee":
        rect(px, 5, 4, 6, 4, SKIN)
        rect(px, 5, 3, 6, 2, team_col)
        px[7, 6] = INK
        px[9, 6] = INK
        rect(px, 4, 8, 8, 5, team_col)
        rect(px, 4, 11, 8, 2, sh)
        rect(px, 5, 13, 2, 2, INK)
        rect(px, 9, 13, 2, 2, INK)
        # Small sword
        rect(px, 12, 6, 2, 6, STEEL)
        px[12, 5] = WHITE
    elif kind == "ranged":
        # Hooded mage
        rect(px, 5, 3, 6, 5, team_col)
        rect(px, 6, 5, 4, 3, SKIN)
        px[7, 6] = INK
        px[9, 6] = INK
        rect(px, 4, 8, 8, 6, sh)
        rect(px, 6, 9, 4, 4, acc)
        # Orb staff
        rect(px, 12, 5, 1, 9, WOOD)
        rect(px, 11, 3, 3, 3, acc)
        px[12, 4] = WHITE
    else:  # cannon / siege cart
        rect(px, 3, 7, 10, 5, WOOD)
        rect(px, 4, 8, 8, 3, team_col)
        rect(px, 8, 4, 6, 4, STEEL_SH)
        rect(px, 9, 5, 4, 2, STEEL)
        px[13, 5] = acc
        # Wheels
        rect(px, 4, 11, 3, 3, WOOD_SH)
        rect(px, 9, 11, 3, 3, WOOD_SH)
        px[5, 12] = GOLD
        px[10, 12] = GOLD
    return add_outline(im)


def draw_summon_16(team_col, is_turret: bool) -> Image.Image:
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = im.load()
    if is_turret:
        rect(px, 3, 11, 10, 3, STEEL_SH)
        rect(px, 5, 6, 6, 6, team_col)
        rect(px, 6, 4, 4, 3, GOLD)
        rect(px, 10, 6, 4, 2, STEEL)
        px[13, 6] = WHITE
    else:  # BombBot
        rect(px, 4, 5, 8, 7, team_col)
        rect(px, 5, 6, 6, 5, darken(team_col, 0.72))
        px[6, 8] = GOLD
        px[9, 8] = GOLD
        # Fuse
        px[8, 3] = WOOD
        px[8, 2] = (255, 120, 44, 255)
        px[9, 2] = GOLD
        # Tiny wheels
        rect(px, 5, 12, 2, 2, INK)
        rect(px, 9, 12, 2, 2, INK)
    return add_outline(im)


def draw_golem_20() -> Image.Image:
    im = Image.new("RGBA", (20, 20), (0, 0, 0, 0))
    px = im.load()
    rock = (138, 132, 122, 255)
    rock_sh = (92, 88, 82, 255)
    moss = (86, 152, 62, 255)
    rect(px, 5, 4, 10, 11, rock)
    rect(px, 3, 7, 3, 8, rock_sh)
    rect(px, 14, 7, 3, 8, rock_sh)
    rect(px, 6, 15, 3, 3, rock_sh)
    rect(px, 11, 15, 3, 3, rock_sh)
    rect(px, 5, 4, 10, 3, moss)
    # Glowing amber eyes
    rect(px, 7, 8, 2, 2, GOLD)
    rect(px, 11, 8, 2, 2, GOLD)
    return add_outline(im)


def draw_spirit_20(body, glow) -> Image.Image:
    im = Image.new("RGBA", (20, 20), (0, 0, 0, 0))
    px = im.load()
    rect(px, 6, 5, 8, 8, body)
    rect(px, 5, 7, 10, 5, body)
    rect(px, 7, 6, 6, 4, glow)
    rect(px, 7, 13, 6, 3, darken(body, 0.75))
    rect(px, 9, 16, 2, 2, glow)
    px[8, 9] = WHITE
    px[11, 9] = WHITE
    return add_outline(im)


def draw_boss_32() -> Image.Image:
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    px = im.load()
    obs = (72, 52, 98, 255)
    obs_sh = (44, 30, 64, 255)
    vio = (188, 96, 248, 255)
    # Horns
    rect(px, 6, 3, 3, 5, vio)
    rect(px, 23, 3, 3, 5, vio)
    rect(px, 8, 6, 3, 3, obs)
    rect(px, 21, 6, 3, 3, obs)
    # Armored torso & shoulders
    rect(px, 8, 8, 16, 16, obs)
    rect(px, 4, 11, 5, 12, obs_sh)
    rect(px, 23, 11, 5, 12, obs_sh)
    rect(px, 9, 24, 5, 5, obs_sh)
    rect(px, 18, 24, 5, 5, obs_sh)
    # Glowing core & eyes
    rect(px, 12, 15, 8, 6, vio)
    rect(px, 14, 17, 4, 2, WHITE)
    rect(px, 11, 11, 3, 2, GOLD)
    rect(px, 18, 11, 3, 2, GOLD)
    return add_outline(im)


def draw_tower_32x40(team_col, acc) -> Image.Image:
    im = Image.new("RGBA", (32, 40), (0, 0, 0, 0))
    px = im.load()
    stone = (158, 162, 172, 255)
    stone_sh = (104, 108, 120, 255)
    # Stepped stone base
    rect(px, 5, 31, 22, 7, stone_sh)
    rect(px, 7, 29, 18, 4, stone)
    # Tower body
    rect(px, 9, 15, 14, 15, stone)
    rect(px, 18, 15, 5, 15, stone_sh)
    # Team banner
    rect(px, 13, 19, 6, 9, team_col)
    rect(px, 15, 21, 2, 5, acc)
    # Pagoda eaves
    rect(px, 4, 13, 24, 3, team_col)
    rect(px, 6, 11, 20, 2, darken(team_col, 0.72))
    # Glowing crystal lantern top
    rect(px, 12, 4, 8, 7, team_col)
    rect(px, 14, 5, 4, 5, acc)
    rect(px, 15, 6, 2, 3, WHITE)
    return add_outline(im)


def draw_core_40(team_col, acc) -> Image.Image:
    im = Image.new("RGBA", (40, 40), (0, 0, 0, 0))
    px = im.load()
    stone = (150, 156, 168, 255)
    stone_sh = (96, 102, 116, 255)
    # Octagonal altar base
    rect(px, 6, 24, 28, 12, stone_sh)
    rect(px, 9, 21, 22, 10, stone)
    rect(px, 12, 24, 16, 5, darken(team_col, 0.55))
    # Faceted floating crystal
    for dy in range(-12, 11):
        half = max(1, 9 - abs(dy) * 9 // 13)
        y = 16 + dy
        for x in range(20 - half, 20 + half):
            c = team_col
            if x < 20 - half // 2:
                c = acc
            elif x > 20 + half // 2:
                c = darken(team_col, 0.65)
            px[x, y] = c
    rect(px, 18, 11, 3, 7, WHITE)
    return add_outline(im)


def build_tiles() -> Image.Image:
    im = Image.new("RGBA", (128, 64), (0, 0, 0, 0))
    px = im.load()

    # Tile 0 (0..32, 0..32): Sunlit pixel meadow grass
    g0 = (108, 166, 44, 255)
    g1 = (98, 154, 38, 255)
    g2 = (122, 182, 54, 255)
    for y in range(32):
        for x in range(32):
            v = ((x * 7 + y * 13) ^ (x * 3 - y * 5)) & 15
            px[x, y] = g1 if v < 4 else (g2 if v == 15 else g0)
    # Tiny crisp pixel grass blades & wildflowers
    for bx, by in ((4, 6), (18, 11), (26, 22), (10, 26)):
        px[bx, by] = g2
        px[bx, by - 1] = g2
        px[bx + 1, by] = g1
    px[22, 5] = (248, 232, 126, 255)
    px[7, 19] = (242, 246, 255, 255)

    # Tile 1 (32..64, 0..32): Deep mossy jungle floor
    j0 = (70, 118, 44, 255)
    j1 = (58, 102, 36, 255)
    j2 = (84, 138, 52, 255)
    for y in range(32):
        for x in range(32):
            v = ((x * 11 + y * 5) ^ (x * 7 + y * 3)) & 15
            px[32 + x, y] = j1 if v < 5 else (j2 if v == 14 else j0)
    for bx, by in ((6, 8), (21, 16), (12, 25)):
        px[32 + bx, by] = j2
        px[32 + bx + 1, by] = j2

    # Tile 2 (64..96, 0..32): Pixel cobblestone lane
    c0 = (182, 170, 132, 255)
    c1 = (164, 152, 116, 255)
    c2 = (200, 188, 148, 255)
    grout = (128, 118, 88, 255)
    for y in range(32):
        for x in range(32):
            row = y // 8
            off = (row % 2) * 8
            lx = (x + off) % 16
            ly = y % 8
            if lx == 0 or ly == 0:
                px[64 + x, y] = grout
            elif ly == 1 and lx < 14:
                px[64 + x, y] = c2
            elif lx > 13 or ly == 7:
                px[64 + x, y] = c1
            else:
                px[64 + x, y] = c0

    # Tile 3 (96..128, 0..32): Sparkling pixel water
    w0 = (44, 132, 188, 255)
    w1 = (56, 154, 212, 255)
    w2 = (146, 224, 250, 255)
    for y in range(32):
        for x in range(32):
            px[96 + x, y] = w1 if ((x + y * 2) % 9 == 0) else w0
    for rx, ry in ((4, 6), (18, 14), (8, 24), (22, 28)):
        for dx in range(5):
            px[96 + (rx + dx) % 32, ry] = w2

    return im


def main():
    atlas = Image.new("RGBA", (256, 256), (0, 0, 0, 0))

    heroes = [
        ((56, 198, 154, 255), (248, 212, 98, 255), (56, 72, 82, 255), "shield"),      # 0 Pan
        ((74, 168, 246, 255), (176, 244, 255, 255), (36, 48, 72, 255), "twin_blades"), # 1 Jing
        ((232, 132, 68, 255), (252, 222, 124, 255), (96, 62, 42, 255), "bow"),         # 2 Cen
        ((216, 76, 48, 255),  (255, 194, 78, 255),  (62, 34, 30, 255), "hammer"),      # 3 Jin
        ((72, 212, 178, 255), (192, 255, 236, 255), (42, 74, 78, 255), "fan"),         # 4 Lan
        ((96, 114, 168, 255), (236, 232, 216, 255), (28, 32, 46, 255), "brush"),       # 5 Mo
        ((152, 76, 214, 255), (228, 164, 255, 255), (42, 28, 56, 255), "hook"),        # 6 Xiao
        ((94, 188, 248, 255), (218, 248, 255, 255), (212, 234, 248, 255), "ice_staff"),# 7 Li
        ((218, 158, 56, 255), (255, 232, 140, 255), (84, 52, 28, 255), "lance"),       # 8 Shuo
        ((178, 138, 82, 255), (252, 208, 92, 255),  (92, 64, 42, 255), "wrench"),      # 9 Kui
    ]
    for i, (prim, acc, hair, wk) in enumerate(heroes):
        sp = draw_hero_24(i, prim, acc, hair, wk)
        atlas.paste(sp, ((i % 5) * 24, (i // 5) * 24))

    blue = (64, 168, 248, 255)
    blue_acc = (176, 234, 255, 255)
    red = (232, 76, 76, 255)
    red_acc = (255, 194, 126, 255)

    for k, kind in enumerate(("melee", "ranged", "cannon")):
        atlas.paste(draw_minion_16(blue, blue_acc, kind), (k * 16, 48))
        atlas.paste(draw_minion_16(red, red_acc, kind), (48 + k * 16, 48))

    atlas.paste(draw_summon_16(blue, True), (96, 48))
    atlas.paste(draw_summon_16(red, True), (112, 48))
    atlas.paste(draw_summon_16(blue, False), (128, 48))
    atlas.paste(draw_summon_16(red, False), (144, 48))

    atlas.paste(draw_golem_20(), (0, 64))
    atlas.paste(draw_spirit_20((64, 198, 238, 255), (188, 248, 255, 255)), (24, 64))
    atlas.paste(draw_spirit_20((76, 214, 146, 255), (218, 255, 178, 255)), (48, 64))
    atlas.paste(draw_boss_32(), (80, 64))

    atlas.paste(draw_tower_32x40(blue, blue_acc), (0, 104))
    atlas.paste(draw_tower_32x40(red, red_acc), (32, 104))
    atlas.paste(draw_core_40(blue, blue_acc), (64, 104))
    atlas.paste(draw_core_40(red, red_acc), (104, 104))

    atlas.save(OUT_ATLAS)
    tiles = build_tiles()
    tiles.save(OUT_TILES)
    print(f"Generated pixel atlas -> {OUT_ATLAS} ({os.path.getsize(OUT_ATLAS)/1024:.1f} KB)")
    print(f"Generated pixel tiles -> {OUT_TILES} ({os.path.getsize(OUT_TILES)/1024:.1f} KB)")


if __name__ == "__main__":
    main()
