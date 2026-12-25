# Vendored Gizlet checker

Unmodified files from [`gizlet/skill`](https://github.com/gizlet/skill) at commit
`410690da2a494f1ee5da2aa7788f4df0f076fb70`, under `skills/gizlet-dev/`:

| File | SHA-256 |
| --- | --- |
| `gizlet-dev/scripts/check-project.py` | `64ca2889d016bcf88be2fb7d8f7ac8845b353f7c536f833f813b6cac4ebb9e16` |
| `gizlet-dev/scripts/asset_detect.py` | `bfc6d0941b1b24a11855d2ba638560fb1b2e39980bafe8c808766becde479a70` |
| `gizlet-dev/references/subcategories.toml` | `15e8437437be11c4c1e5d75867bc79519e4722b60a42a1dacd9c7287cca065c3` |

The files were fetched from
`https://cdn.jsdelivr.net/gh/gizlet/skill@410690da2a494f1ee5da2aa7788f4df0f076fb70/skills/gizlet-dev/...`.
They are MIT-licensed upstream; the upstream license text is included as
`gizlet-dev/LICENSE`.

`check-project.py` imports `asset_detect.py` from its own directory and reads
`../references/subcategories.toml` relative to itself. Keeping the upstream
layout and putting a tiny forwarding launcher at `scripts/vendor/check-project.py`
means the pinned checker stays byte-for-byte unmodified while the path used by
`scripts/dev.py check` still works. Python 3.11 or newer is required.

Run it with:

```sh
python scripts/vendor/check-project.py .
# Windows example: .\.venv\Scripts\python.exe scripts\vendor\check-project.py .
# or: python scripts/dev.py check
```
