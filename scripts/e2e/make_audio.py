"""Writes a deterministic multitrack recording for the end-to-end project: 8 bars at 120 BPM in A minor.

Usage: python3 -I make_audio.py <directory>

Intro (bars 1-2): drums and bass. Verse (3-4): plus guitars and vocal. Chorus (5-8): everything louder,
with overhead crashes. Also writes reference.wav, a plain stereo sum, as a mix to compare against.
Only the standard library is used, so the files can be generated anywhere without assets in the repository.
"""
import math
import os
import random
import struct
import sys
import wave

RATE = 48000
BPM = 120
BEAT = 60 / BPM
BARS = 8
LENGTH = int(BARS * 4 * BEAT * RATE)
ROOTS = [55.0, 43.65, 65.41, 49.0]  # A1, F1, C2, G1: Am - F - C - G, one bar each


def bar_of(sample):
    return int(sample / RATE / (4 * BEAT))


def section_gain(sample):
    bar = bar_of(sample)
    return 0.0 if bar < 2 else (0.7 if bar < 4 else 1.0)


def buffer():
    return [0.0] * LENGTH


def add(buf, start, signal):
    for i, value in enumerate(signal):
        j = start + i
        if 0 <= j < LENGTH:
            buf[j] += value


def kick():
    out = buffer()
    for beat in range(BARS * 4):
        if beat % 4 in (0, 2) or (beat % 4 == 3 and bar_of(int(beat * BEAT * RATE)) >= 4):
            n = int(0.35 * RATE)
            phase, hit = 0.0, []
            for i in range(n):
                t = i / RATE
                phase += 2 * math.pi * (45 + 80 * math.exp(-t * 30)) / RATE
                hit.append(0.9 * math.sin(phase) * math.exp(-t * 9))
            add(out, int(beat * BEAT * RATE), hit)
    return out


def snare(rng):
    out = buffer()
    for beat in range(BARS * 4):
        if beat % 4 in (1, 3):
            n = int(0.25 * RATE)
            hit = [(0.5 * rng.uniform(-1, 1) + 0.4 * math.sin(2 * math.pi * 190 * i / RATE)) * math.exp(-i / RATE * 18)
                   for i in range(n)]
            add(out, int(beat * BEAT * RATE), hit)
    return out


def hats(rng):
    out = buffer()
    for eighth in range(BARS * 8):
        n = int(0.06 * RATE)
        last, hit = 0.0, []
        for i in range(n):
            noise = rng.uniform(-1, 1)
            hit.append(0.35 * (noise - last) * math.exp(-i / RATE * 60))  # first difference: high-passed noise
            last = noise
        add(out, int(eighth * BEAT / 2 * RATE), hit)
    return out


def overheads(drums, rng):
    left, right = buffer(), buffer()
    for i in range(LENGTH):
        left[i] = 0.3 * drums[i]
        right[i] = 0.3 * drums[i - 24] if i >= 24 else 0.0  # half a millisecond later on the right
    for bar in range(4, BARS):
        n = int(1.5 * RATE)
        last, crash = 0.0, []
        for i in range(n):
            noise = rng.uniform(-1, 1)
            crash.append(0.3 * (noise - last) * math.exp(-i / RATE * 2.5))
            last = noise
        start = int(bar * 4 * BEAT * RATE)
        add(left, start, crash)
        add(right, start, [v * 0.8 for v in crash])
    return left, right


def bass():
    out = buffer()
    for eighth in range(BARS * 8):
        start = int(eighth * BEAT / 2 * RATE)
        freq = ROOTS[bar_of(start) % 4]
        n = int(BEAT / 2 * RATE * 0.95)
        note = []
        for i in range(n):
            t = i / RATE
            saw = sum(math.sin(2 * math.pi * freq * k * t) / k for k in range(1, 6))
            note.append(0.35 * saw * math.exp(-t * 4))
        add(out, start, note)
    return out


def guitar(rng, detune):
    out = buffer()
    for beat in range(BARS * 4):
        start = int(beat * BEAT * RATE)
        gain = section_gain(start)
        if gain == 0:
            continue
        root = ROOTS[bar_of(start) % 4] * 4 * detune
        n = int(BEAT * RATE)
        chord = []
        for i in range(n):
            t = i / RATE
            tone = sum(math.sin(2 * math.pi * f * t) + 0.5 * math.sin(4 * math.pi * f * t) for f in (root, root * 1.5, root * 2))
            chord.append(gain * 0.12 * (tone + 0.3 * rng.uniform(-1, 1)) * math.exp(-t * 2.5))
        add(out, start, chord)
    return out


def bandpass(signal, freq, q):
    """A two-pole resonator (RBJ band-pass), for vowel formants."""
    w = 2 * math.pi * freq / RATE
    alpha = math.sin(w) / (2 * q)
    b0, b2, a0, a1, a2 = alpha, -alpha, 1 + alpha, -2 * math.cos(w), 1 - alpha
    x1 = x2 = y1 = y2 = 0.0
    out = []
    for x in signal:
        y = (b0 * x + b2 * x2 - a1 * y1 - a2 * y2) / a0
        out.append(y)
        x2, x1, y2, y1 = x1, x, y1, y
    return out


def vocal():
    melody = [220.0, 261.63, 246.94, 196.0]  # A3, C4, B3, G3: one note per bar
    raw = buffer()
    phase = 0.0
    for i in range(LENGTH):
        gain = section_gain(i)
        beat_pos = (i / RATE / BEAT) % 4
        if gain == 0 or beat_pos > 3.5:  # breathe at the end of each bar
            continue
        t = i / RATE
        freq = melody[bar_of(i) % 4] * (1 + 0.01 * math.sin(2 * math.pi * 5.5 * t))  # vibrato
        phase += freq / RATE
        raw[i] = gain * (2 * (phase % 1) - 1)
    formants = [bandpass(raw, 700, 6), bandpass(raw, 1220, 8), bandpass(raw, 2600, 10)]
    return [0.6 * (a + 0.6 * b + 0.3 * c) for a, b, c in zip(*formants)]


def write(path, channels):
    peak = max(max(abs(v) for v in ch) for ch in channels) or 1.0
    scale = min(1.0, 0.89 / peak)  # keep -1 dBFS of headroom
    with wave.open(path, "wb") as out:
        out.setnchannels(len(channels))
        out.setsampwidth(3)
        out.setframerate(RATE)
        frames = bytearray()
        for i in range(LENGTH):
            for ch in channels:
                value = int(max(-1.0, min(1.0, ch[i] * scale)) * 8388607)
                frames += struct.pack("<i", value)[:3]
        out.writeframes(bytes(frames))


def main():
    directory = sys.argv[1]
    os.makedirs(directory, exist_ok=True)
    rng = random.Random(7)
    parts = {"Kick": kick(), "Snare": snare(rng), "Hats": hats(rng)}
    drums = [a + b + c for a, b, c in zip(parts["Kick"], parts["Snare"], parts["Hats"])]
    oh_left, oh_right = overheads(drums, rng)
    parts.update({"Bass DI": bass(), "Gtr L": guitar(rng, 1.0), "Gtr R": guitar(rng, 1.003), "Lead Vox": vocal()})
    for name, signal in parts.items():
        write(os.path.join(directory, name + ".wav"), [signal])
    write(os.path.join(directory, "Overheads.wav"), [oh_left, oh_right])
    left = [k + s + h + ol + b + 0.8 * gl + 0.4 * gr + v for k, s, h, ol, b, gl, gr, v in zip(
        parts["Kick"], parts["Snare"], parts["Hats"], oh_left, parts["Bass DI"], parts["Gtr L"], parts["Gtr R"],
        parts["Lead Vox"])]
    right = [k + s + h + orr + b + 0.4 * gl + 0.8 * gr + v for k, s, h, orr, b, gl, gr, v in zip(
        parts["Kick"], parts["Snare"], parts["Hats"], oh_right, parts["Bass DI"], parts["Gtr L"], parts["Gtr R"],
        parts["Lead Vox"])]
    write(os.path.join(directory, "reference.wav"), [left, right])


if __name__ == "__main__":
    main()
