#!/usr/bin/env python3
"""Synthesize the original Xianting sound effects into assets/audio/*.wav.

The sounds are tiny mono 22.05 kHz PCM clips built from sine partials, filtered
noise and envelopes.  No third-party samples are used.  The script is
deterministic: re-running it reproduces the committed files byte-for-byte.
"""

from __future__ import annotations

import math
import random
import wave
from array import array
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "audio"
SR = 22050
TAU = math.tau


def voice(freq: float, dur: float, vol: float, *, attack: float = 0.006, decay: float = 3.0,
          release: float = 0.04, slide: float = 0.0, harmonic: float = 0.0) -> list[float]:
    n = max(1, int(dur * SR))
    out: list[float] = []
    phase = 0.0
    for i in range(n):
        t = i / SR
        f = max(20.0, freq + slide * (t / max(dur, 1e-6)))
        phase += TAU * f / SR
        env = min(1.0, t / max(attack, 1e-4)) * min(1.0, max(0.0, dur - t) / max(release, 1e-4))
        env *= math.exp(-decay * t)
        value = math.sin(phase) + harmonic * math.sin(phase * 2.0 + 0.3)
        out.append(value * env * vol)
    return out


def noise(dur: float, vol: float, *, decay: float = 8.0, attack: float = 0.003, release: float = 0.03,
          seed: int = 1, lowpass: float = 0.0) -> list[float]:
    rng = random.Random(seed)
    n = max(1, int(dur * SR))
    out: list[float] = []
    prev = 0.0
    for i in range(n):
        t = i / SR
        env = min(1.0, t / max(attack, 1e-4)) * min(1.0, max(0.0, dur - t) / max(release, 1e-4))
        env *= math.exp(-decay * t)
        raw = rng.uniform(-1.0, 1.0)
        if lowpass:
            raw = prev * lowpass + raw * (1.0 - lowpass)
            prev = raw
        out.append(raw * env * vol)
    return out


def mix(*parts: tuple[float, list[float]]) -> list[float]:
    end = max(int(offset * SR) + len(samples) for offset, samples in parts)
    out = [0.0] * end
    for offset, samples in parts:
        start = int(offset * SR)
        for i, value in enumerate(samples):
            out[start + i] += value
    return out


def save(name: str, samples: list[float]) -> None:
    peak = max((abs(v) for v in samples), default=1.0)
    scale = 0.92 / peak if peak > 0.92 else 1.0
    pcm = array("h")
    for value in samples:
        pcm.append(max(-32767, min(32767, int(round(value * scale * 32767)))))
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{name}.wav"
    with wave.open(str(path), "wb") as handle:
        handle.setnchannels(1)
        handle.setsampwidth(2)
        handle.setframerate(SR)
        handle.writeframes(pcm.tobytes())
    print(f"{path.name:22s} {len(pcm) / SR:5.2f}s {path.stat().st_size:6d} bytes")


def arp(*notes: float, step: float = 0.07, vol: float = 0.28, decay: float = 4.0) -> list[float]:
    parts = []
    for i, freq in enumerate(notes):
        parts.append((i * step, voice(freq, step * 2.4, vol, decay=decay, harmonic=0.22)))
    return mix(*parts)


def main() -> int:
    save("ui_move", voice(1040.0, 0.055, 0.22, decay=11.0))
    save("ui_confirm", arp(660.0, 990.0, 1320.0, step=0.05, vol=0.28))
    save("ui_back", voice(520.0, 0.16, 0.25, slide=-260.0, decay=5.0))
    save("pause", voice(196.0, 0.28, 0.24, decay=4.5, harmonic=0.25))

    save("basic", mix((0.0, noise(0.075, 0.30, decay=22.0, seed=11)), (0.0, voice(170.0, 0.075, 0.22, slide=-55.0, decay=20.0))))
    save("cast_cone", mix((0.0, noise(0.20, 0.27, decay=10.0, seed=21, lowpass=0.55)), (0.02, voice(160.0, 0.18, 0.20, slide=170.0, decay=8.0))))
    save("cast_line", mix((0.0, noise(0.13, 0.28, decay=16.0, seed=22)), (0.0, voice(880.0, 0.16, 0.23, slide=520.0, decay=12.0, harmonic=0.15))))
    save("cast_zone", mix((0.0, voice(150.0, 0.42, 0.25, decay=3.0, harmonic=0.35)), (0.0, noise(0.34, 0.16, decay=5.0, seed=23, lowpass=0.72)), (0.10, voice(392.0, 0.26, 0.14, decay=5.0))))
    save("cast_dash", mix((0.0, noise(0.19, 0.31, decay=12.0, seed=24, lowpass=0.35)), (0.02, voice(240.0, 0.18, 0.17, slide=280.0, decay=9.0))))
    save("cast_buff", arp(523.25, 659.25, 783.99, step=0.055, vol=0.25))
    save("cast_other", arp(440.0, 587.33, step=0.06, vol=0.24))
    save("hit_minion", mix((0.0, noise(0.05, 0.22, decay=28.0, seed=31)), (0.0, voice(620.0, 0.045, 0.14, decay=18.0))))
    save("hit_hero", mix((0.0, voice(138.0, 0.12, 0.32, slide=-48.0, decay=15.0, harmonic=0.25)), (0.0, noise(0.08, 0.24, decay=20.0, seed=32))))
    save("hit_structure", mix((0.0, voice(92.0, 0.16, 0.34, slide=-30.0, decay=10.0, harmonic=0.3)), (0.0, noise(0.12, 0.21, decay=13.0, seed=33, lowpass=0.6))))
    save("hit_shield", arp(1318.5, 1568.0, step=0.035, vol=0.18, decay=8.0))
    save("hero_down", arp(329.63, 246.94, 164.81, step=0.11, vol=0.28, decay=3.0))
    save("kill_confirm", arp(523.25, 783.99, 1046.5, step=0.06, vol=0.27))
    save("respawn", arp(392.0, 523.25, 659.25, 783.99, step=0.055, vol=0.24))
    save("level_up", arp(523.25, 659.25, 783.99, 1046.5, step=0.07, vol=0.29))
    save("upgrade", arp(880.0, 1174.66, 1567.98, 1975.53, step=0.055, vol=0.22))
    save("shield", mix((0.0, voice(987.77, 0.26, 0.23, decay=5.0, harmonic=0.30)), (0.04, voice(1479.98, 0.20, 0.12, decay=6.0))))
    save("heal", arp(587.33, 739.99, 880.0, step=0.075, vol=0.23, decay=3.5))
    save("camp_clear", arp(392.0, 523.25, 659.25, step=0.09, vol=0.23))
    save("boss_spawn", mix((0.0, voice(98.0, 0.68, 0.34, decay=2.2, harmonic=0.4)), (0.04, voice(146.83, 0.62, 0.20, decay=2.5)), (0.0, noise(0.2, 0.12, decay=10.0, seed=41, lowpass=0.75))))
    save("boss_down", mix((0.0, voice(82.41, 0.72, 0.34, slide=-35.0, decay=3.3, harmonic=0.35)), (0.03, noise(0.42, 0.24, decay=8.0, seed=42, lowpass=0.6)), (0.14, voice(523.25, 0.42, 0.13, decay=3.5))))
    save("tower_fall", mix((0.0, voice(72.0, 0.72, 0.35, slide=-28.0, decay=3.6, harmonic=0.4)), (0.0, noise(0.55, 0.32, decay=6.5, seed=43, lowpass=0.7)), (0.06, voice(196.0, 0.45, 0.15, slide=-80.0, decay=5.0))))
    save("core_down", mix((0.0, voice(61.74, 1.0, 0.36, slide=-23.0, decay=2.4, harmonic=0.45)), (0.0, noise(0.86, 0.32, decay=4.0, seed=44, lowpass=0.78)), (0.1, voice(392.0, 0.8, 0.14, slide=-120.0, decay=3.0))))
    save("victory", arp(523.25, 659.25, 783.99, 1046.5, step=0.16, vol=0.30, decay=2.0))
    save("defeat", arp(392.0, 329.63, 261.63, 196.0, step=0.18, vol=0.28, decay=2.2))
    save("draw", arp(392.0, 392.0, step=0.15, vol=0.24, decay=2.4))
    save("buy", arp(1318.51, 1760.0, step=0.05, vol=0.20, decay=9.0))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
