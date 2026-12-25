#!/usr/bin/env python3
"""Builds a compact unified bilingual TrueType font (ASCII + all Chinese UI glyphs
used in Xianting's Rust sources) from permissive-licensed fonts only:
  - ASCII 32..126: DejaVu Sans (Bitstream Vera license + Public Domain, renamed to XiantingUI)
  - CJK / symbols: Droid Sans Fallback (Apache License 2.0)

Writes:
  - crates/client/assets/zh_font.ttf
  - crates/client/assets/zh_chars.txt

Re-run whenever new Chinese UI strings are added so the embedded font and
raylib's glyph atlas stay 100% in sync.
"""
import glob
import os
import tempfile

from fontTools import merge, subset
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS_DIR = os.path.join(ROOT, "crates", "client", "assets")
OUT_TTF = os.path.join(ASSETS_DIR, "zh_font.ttf")
OUT_CHARS = os.path.join(ASSETS_DIR, "zh_chars.txt")

LATIN_CANDIDATES = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
]

CJK_CANDIDATES = [
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
]


def find_first(candidates: list[str], label: str) -> str:
    for path in candidates:
        if os.path.isfile(path):
            return path
    raise SystemExit(f"No {label} font found in {candidates}")


def collect_non_ascii_chars() -> list[str]:
    patterns = [
        os.path.join(ROOT, "crates", "client", "src", "*.rs"),
        os.path.join(ROOT, "crates", "sim", "src", "*.rs"),
    ]
    chars: set[str] = set()
    for pat in patterns:
        for path in glob.glob(pat):
            with open(path, "r", encoding="utf-8") as f:
                for ch in f.read():
                    if ord(ch) > 127 and not ch.isspace():
                        chars.add(ch)
    return sorted(chars, key=ord)


def subset_to_file(src_path: str, text: str, dst_path: str) -> None:
    options = subset.Options()
    options.layout_features = []
    options.hinting = False
    options.desubroutinize = True
    options.drop_tables += ["GPOS", "GSUB", "GDEF", "kern", "vhea", "vmtx", "DSIG", "FFTM", "MATH"]
    font = subset.load_font(src_path, options)
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(text=text)
    subsetter.subset(font)
    subset.save_font(font, dst_path, options)


def rename_merged_font(font: TTFont) -> None:
    """Renames font metadata to XiantingUI so modified glyphs comply with the
    Bitstream Vera rename requirement (no 'Bitstream' or 'Vera' in font names)."""
    name_table = font["name"]
    replacements = {
        1: "XiantingUI",
        2: "Regular",
        3: "XiantingUI-Regular-Subset",
        4: "XiantingUI Regular",
        6: "XiantingUI-Regular",
        16: "XiantingUI",
        17: "Regular",
    }
    for rec in list(name_table.names):
        if rec.nameID in replacements:
            name_table.setName(
                replacements[rec.nameID],
                rec.nameID,
                rec.platformID,
                rec.platEncID,
                rec.langID,
            )


def main() -> None:
    os.makedirs(ASSETS_DIR, exist_ok=True)
    latin_src = find_first(LATIN_CANDIDATES, "Latin (DejaVuSans)")
    cjk_src = find_first(CJK_CANDIDATES, "CJK (DroidSansFallbackFull)")
    non_ascii = collect_non_ascii_chars()

    with open(OUT_CHARS, "w", encoding="utf-8", newline="\n") as f:
        f.write("".join(non_ascii))

    ascii_text = "".join(chr(c) for c in range(32, 127))
    cjk_text = "".join(non_ascii)

    with tempfile.TemporaryDirectory() as tmp:
        latin_sub = os.path.join(tmp, "latin.ttf")
        cjk_sub = os.path.join(tmp, "cjk.ttf")
        subset_to_file(latin_src, ascii_text, latin_sub)
        subset_to_file(cjk_src, cjk_text, cjk_sub)

        f_lat = TTFont(latin_sub)
        f_cjk = TTFont(cjk_sub)
        upm_l = f_lat["head"].unitsPerEm
        upm_c = f_cjk["head"].unitsPerEm
        if upm_c != upm_l:
            scale_upem(f_cjk, upm_l)
            f_cjk.save(cjk_sub)

        merger = merge.Merger()
        merged = merger.merge([latin_sub, cjk_sub])
        rename_merged_font(merged)
        merged.save(OUT_TTF)

    size_kb = os.path.getsize(OUT_TTF) / 1024.0
    print(
        f"Built permissive-licensed bilingual font -> {OUT_TTF} ({size_kb:.1f} KB, "
        f"95 ASCII from DejaVuSans + {len(non_ascii)} CJK from DroidSansFallbackFull, renamed to XiantingUI)"
    )


if __name__ == "__main__":
    main()
