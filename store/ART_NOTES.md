# Store art & About notes

Working notes for the parent on the v0.1.0 Gizlet Store listing. Everything here lives under `store/`; `gizlet.toml` and `ASSETS.md` were left for the parent to update.

## Exports

| File | Dimensions | Format | Size | SHA-256 |
| --- | --- | --- | --- | --- |
| `store/icon.png` | 512 × 512 (1:1) | PNG, RGB, opaque, full-bleed | 237,264 bytes | `7db6bdb445dc1e8315683a632ad9e09f30087be20433ebb659c4a4688794c017` |
| `store/cover.png` | 1920 × 1080 (16:9) | PNG, RGB, opaque, edge-to-edge | 3,151,481 bytes | `af000c0ee998484b65703ef54785e9dcaf38faa38adb26ce1cf042d6494b3387` |

Sources: `store/icon-source.py`, `store/cover-source.py`. Both are self-contained (Python standard library + Pillow 13.0.0 only), use fixed seeds, write only their own PNG, and reproduce the hashes above byte-for-byte. Render time is roughly 3 s for the icon and 12 s for the cover on this machine.

Regenerate from the project root:

```powershell
.\.venv\Scripts\python.exe store\icon-source.py
.\.venv\Scripts\python.exe store\cover-source.py
```

Pillow and these scripts are build-time tooling only; neither is a runtime dependency of the game.

## How the art was made

All geometry, gradients, glows, typography, grain, and noise are drawn procedurally with Pillow from original code in the two source scripts. No screenshots, stock images, generated images, or third-party artwork were used.

- **Icon** — drawn at 3× (1536 × 1536) and Lanczos-downsampled to 512 × 512. A deep teal night field with a hammered-gold medallion (rim, ticks, inset rings, warm highlights) bearing a heavy, letterpress-dark 「弦」. A tapered blue string and a tapered red string orbit the medallion on the diagonal, ending in gold diamond beads; faint astrolabe rings, stars, motes, and a corner vignette finish the square.
- **Cover** — drawn at 2× (3840 × 2160) and Lanczos-downsampled to 1920 × 1080, then given a deterministic vignette and a very light soft-light film grain. It is composed as a poster, not a screenshot: a large three-part gold title lockup (双线共鸣 / 弦庭 / XIANTING), a central gold-rimmed teal resonance gong with a luminous 「弦」, and a giant eye-shaped “lens” made from a blue string melting into gold and a red string melting into gold. Six hero emblems ride the strings like lanterns — 磐 · 岚 · 岑 on the blue left, 铮 · 鸦 · 衡 on the red right. Behind them: a dotted astrolabe halo, blue/red orbit arcs, a faint gold sunburst, stars, drifting motes, and soft blue/red team mists. A small bottom line reads `3 V 3 · 十位英雄 · 十五分钟`.
- **Emblem convention** — cover emblems copy the game's rule: a hero-coloured disc with a dark `#071219` single glyph (all ten hero colours exceed the game's luminance threshold, so all use dark ink), a light top-left arc highlight, dark keyline, and a fine gold orbit ring. The glyph weights/sizes were retuned after viewing so complex glyphs such as 磐 and 铮 do not clog.
- **Typography** — `assets/fonts/NotoSansSC-Variable.ttf` (already credited in `ASSETS.md`), varied by weight: 900 for 弦庭 and 弦, 850 for the hero emblems, 700 for the kicker, 600 for the Latin subtitle and footer. The font is rasterised into the PNGs; no font file is embedded.

## Design notes

- The icon uses only the project palette plus its own white highlights: deep teal field, lantern-gold medallion, team-blue string, team-red string, dark navy glyph. It is deliberately a different composition from the cover (single medallion with orbital strings) and has no transparent margins or rounded corners; the Launcher supplies rounding.
- The cover keeps all essential content inside the central safe area so a rounded Store card (simulated at 640 × 360 with 26 px corners) crops only background. Dominant colour remains deep teal, which pairs with the listing's existing `color = "#1B3A46"`.
- The cover features six of the ten heroes as emblems rather than character illustrations. That is intentional for this prototype's vector/single-glyph art language; it is key art, not final character illustration.

## Review performed

- Icon viewed at 512 × 512, 128 × 128, and 64 × 64. At 64 px the gold medallion, dark 「弦」, and the blue/red orbit accents still read.
- Cover viewed at 1920 × 1080, 640 × 360, 480 × 270, and as a 640 × 360 rounded-corner card. Full-resolution crops of the title, both hero clusters, and the central gong were checked for glyph crowding and edge artefacts. The title and all six emblem glyphs read at 640 × 360; the kicker, subtitle, and footer are secondary but legible. Earlier passes were refined for emblem glyph weight, string saturation/thickness, sunburst softness, and text spacing.
- Both exports confirmed as RGB PNGs with no alpha channel. Re-running both scripts gave identical SHA-256 hashes (deterministic).

## Limitations

- Raster text is baked in; a differently worded or localised cover would require editing the constants in `cover-source.py` and re-rendering (no SVG or layered file is shipped).
- The look is stylised vector/emblem poster art rather than painted character illustration; the font's open license is the only third-party asset involved.
- Regeneration needs Pillow 13 in the project virtual environment; it is not part of the game runtime.

## Source, licence & credits

`store/icon.png`, `store/cover.png`, their source scripts, and the About pages are original work created for the Xianting project and are covered by the project's MIT licence. They use no third-party art. The only third-party asset rasterised into the images is the project's Noto Sans SC font (SIL Open Font License 1.1; see `assets/fonts/OFL.txt`).

## Suggested addition to `ASSETS.md`

> - **Store art** — `store/icon.png` (512 × 512) and `store/cover.png` (1920 × 1080), generated procedurally for this project by `store/icon-source.py` and `store/cover-source.py` with Pillow from original geometry and the project's Noto Sans SC font. No third-party artwork; covered by the project licence. The rendered glyphs are from Noto Sans SC, SIL OFL 1.1 (see Fonts above).
> - **Store About pages** — `store/about.zh-CN.md`, `store/about.en.md` (project copy, not third-party assets).

## About pages

- `store/about.zh-CN.md`: 648 Han characters (about 330 English-equivalent words). Primary page.
- `store/about.en.md`: 398 whitespace-separated tokens including Markdown/table marks; 371 word tokens excluding punctuation-only tokens.
- Both cover what the game is, how a match unfolds, growth and auto-targeting, victory and 15:00 tie-breaks, four tips, the D-pad/A/B/X/Y controls, v0.1 scope/limitations (offline 3v3, bots only, shared generic upgrade template instead of the hero-specific 180-option tree, no online/accounts/audio/save interface, 2D vector art), and credits with the Noto Sans SC OFL 1.1 note. No build commands or repository structure.
