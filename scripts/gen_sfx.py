#!/usr/bin/env python3
"""
Generates 100% original low-bit 8-bit/16-bit chiptune WAV sound effects
for Xianting (MIT/CC0, zero external dependencies).
Output: crates/client/assets/sfx/*.wav (22050 Hz, 16-bit PCM mono, bit-crushed).
"""
import math
import os
import struct
import wave

SR = 22050
OUT_DIR = "crates/client/assets/sfx"
os.makedirs(OUT_DIR, exist_ok=True)


def quantize_lowbit(v: float, levels: int = 24) -> float:
    """Deliberate retro low-bit quantization (~5-bit DAC crunch)."""
    v = max(-1.0, min(1.0, v))
    return round(v * levels) / levels


def square(phase: float, duty: float = 0.5) -> float:
    return 1.0 if (phase % 1.0) < duty else -1.0


def triangle(phase: float) -> float:
    p = phase % 1.0
    return 4.0 * p - 1.0 if p < 0.5 else 3.0 - 4.0 * p


def make_lfsr_noise(n_samples: int, step_samples: int = 4) -> list[float]:
    """NES-style 15-bit LFSR stepped noise."""
    lfsr = 0x7FFF
    out = []
    cur = 1.0
    for i in range(n_samples):
        if i % max(1, step_samples) == 0:
            bit = (lfsr ^ (lfsr >> 1)) & 1
            lfsr = (lfsr >> 1) | (bit << 14)
            cur = 1.0 if (lfsr & 1) else -1.0
        out.append(cur)
    return out


def save_wav(name: str, samples: list[float], gain: float = 0.65):
    path = os.path.join(OUT_DIR, name)
    # Apply tiny 3ms fade-out to avoid DC click
    fade = min(len(samples), int(SR * 0.004))
    for i in range(fade):
        samples[-(i + 1)] *= i / fade
    with wave.open(path, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        frames = bytearray()
        for s in samples:
            q = quantize_lowbit(s * gain, levels=28)
            val = int(max(-32767, min(32767, q * 32767)))
            frames += struct.pack("<h", val)
        wf.writeframes(frames)
    return os.path.getsize(path)


def synth_sweep(dur: float, f0: float, f1: float, wave_fn, env_pow: float = 1.4) -> list[float]:
    n = int(SR * dur)
    out = []
    phase = 0.0
    for i in range(n):
        t = i / n
        freq = f0 * ((f1 / f0) ** t) if f0 > 0 and f1 > 0 else f0 + (f1 - f0) * t
        phase += freq / SR
        env = (1.0 - t) ** env_pow
        out.append(wave_fn(phase) * env)
    return out


def synth_notes(notes: list[tuple[float, float]], duty: float = 0.25, decay: float = 1.1) -> list[float]:
    out = []
    phase = 0.0
    for freq, dur in notes:
        n = int(SR * dur)
        for i in range(n):
            t = i / n
            if freq > 0:
                phase += freq / SR
                env = min(1.0, t * 25.0) * ((1.0 - t * 0.72) ** decay)
                out.append(square(phase, duty) * env)
            else:
                out.append(0.0)
    return out


def main():
    total_bytes = 0

    # 1. UI move blip
    total_bytes += save_wav("ui_move.wav", synth_sweep(0.045, 620, 880, lambda p: square(p, 0.25), 1.5), 0.45)

    # 2. UI confirm 2-note chime
    total_bytes += save_wav("ui_confirm.wav", synth_notes([(523.25, 0.055), (783.99, 0.095)], 0.25), 0.50)

    # 3. Melee attack slash + low thump
    n = int(SR * 0.095)
    noise = make_lfsr_noise(n, 3)
    s_melee = []
    ph = 0.0
    for i in range(n):
        t = i / n
        ph += (270.0 * (0.35 ** t)) / SR
        env = (1.0 - t) ** 1.6
        s_melee.append((triangle(ph) * 0.65 + noise[i] * 0.45 * (1.0 - t)) * env)
    total_bytes += save_wav("attack_melee.wav", s_melee, 0.55)

    # 4. Ranged attack pew
    total_bytes += save_wav("attack_ranged.wav", synth_sweep(0.085, 960, 390, lambda p: square(p, 0.125), 1.6), 0.48)

    # 5. Skill cast energetic sweep
    n = int(SR * 0.18)
    s_skill = []
    ph = 0.0
    for i in range(n):
        t = i / n
        freq = (330.0 + 520.0 * (t ** 0.75)) * (1.0 + 0.03 * math.sin(t * 36.0))
        ph += freq / SR
        env = min(1.0, t * 18.0) * ((1.0 - t) ** 1.2)
        s_skill.append((square(ph, 0.25) * 0.7 + triangle(ph * 0.5) * 0.35) * env)
    total_bytes += save_wav("skill_cast.wav", s_skill, 0.55)

    # 6. Hit impact
    n = int(SR * 0.07)
    noise = make_lfsr_noise(n, 5)
    s_hit = []
    ph = 0.0
    for i in range(n):
        t = i / n
        ph += (190.0 * (0.35 ** t)) / SR
        env = (1.0 - t) ** 1.8
        s_hit.append((square(ph, 0.5) * 0.5 + noise[i] * 0.6) * env)
    total_bytes += save_wav("hit.wav", s_hit, 0.52)

    # 7. Explosion boom
    n = int(SR * 0.28)
    noise = make_lfsr_noise(n, 9)
    s_exp = []
    ph = 0.0
    for i in range(n):
        t = i / n
        ph += (135.0 * (0.25 ** t)) / SR
        env = (1.0 - t) ** 1.4
        s_exp.append((noise[i] * 0.65 + triangle(ph) * 0.55) * env)
    total_bytes += save_wav("explosion.wav", s_exp, 0.65)

    # 8. Level up 4-note arpeggio
    total_bytes += save_wav("level_up.wav", synth_notes([
        (523.25, 0.075), (659.25, 0.075), (783.99, 0.075), (1046.50, 0.16)
    ], 0.25), 0.58)

    # 9. Skill upgrade chime
    total_bytes += save_wav("upgrade.wav", synth_notes([
        (659.25, 0.065), (830.61, 0.065), (987.77, 0.12)
    ], 0.25), 0.55)

    # 10. Hero kill sting
    total_bytes += save_wav("kill.wav", synth_notes([
        (783.99, 0.07), (987.77, 0.07), (1174.66, 0.17)
    ], 0.5), 0.60)

    # 11. Tower destroyed rumble + chord
    n = int(SR * 0.36)
    noise = make_lfsr_noise(n, 11)
    s_tw = []
    p1 = p2 = 0.0
    for i in range(n):
        t = i / n
        p1 += 196.0 / SR
        p2 += 293.66 / SR
        env = (1.0 - t) ** 1.15
        s_tw.append((noise[i] * 0.45 * (1.0 - t) + square(p1, 0.5) * 0.35 + square(p2, 0.25) * 0.30) * env)
    total_bytes += save_wav("tower_down.wav", s_tw, 0.65)

    # 12. Boss spawn warning horn
    n = int(SR * 0.46)
    s_boss = []
    p1 = p2 = 0.0
    for i in range(n):
        t = i / n
        f = 146.83 if t < 0.45 else 110.0
        p1 += f / SR
        p2 += (f * 1.008) / SR
        env = min(1.0, t * 14.0) * ((1.0 - t * 0.65) ** 1.1)
        s_boss.append((square(p1, 0.5) * 0.5 + square(p2, 0.25) * 0.45) * env)
    total_bytes += save_wav("boss_spawn.wav", s_boss, 0.60)

    # 13. Victory fanfare
    total_bytes += save_wav("victory.wav", synth_notes([
        (523.25, 0.09), (659.25, 0.09), (783.99, 0.09), (1046.50, 0.15), (783.99, 0.08), (1046.50, 0.24)
    ], 0.25), 0.60)

    # 14. Defeat cadence
    total_bytes += save_wav("defeat.wav", synth_notes([
        (392.00, 0.12), (349.23, 0.12), (329.63, 0.12), (261.63, 0.24)
    ], 0.5), 0.55)

    print(f"Generated 14 retro low-bit WAV SFX -> {OUT_DIR} ({total_bytes / 1024:.1f} KB total)")


if __name__ == "__main__":
    main()
