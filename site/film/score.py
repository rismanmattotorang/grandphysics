"""The sound of the film: slow chords with a plucked line, made from sine waves.

python3 site/film/score.py OUT.wav SECONDS
"""
import sys
import wave

import numpy as np

RATE = 44100
out, seconds = sys.argv[1], float(sys.argv[2])
n = int(RATE * seconds)
mix = np.zeros((n, 2))
rng = np.random.default_rng(7)


def note(at, midi, length, gain, attack, pan, partials):
    i = int(at * RATE)
    m = min(int(length * RATE), n - i)
    if m <= 0:
        return
    t = np.arange(m) / RATE
    f = 440 * 2 ** ((midi - 69) / 12)
    tone = sum(a * np.sin(2 * np.pi * f * k * t * (1 + 0.0004 * (k - 1)) + rng.uniform(0, 6.28)) * np.exp(-d * t) for k, a, d in partials)
    shape = np.minimum(1, t / attack) * np.minimum(1, (length - t) / min(1.5, length / 2))
    mix[i : i + m] += (gain * tone * shape)[:, None] * [np.cos(pan * np.pi / 2), np.sin(pan * np.pi / 2)]


PAD = [(1, 1, 0), (2, 0.35, 0), (3, 0.12, 0)]
PLUCK = [(1, 1, 2.2), (2, 0.5, 3.5), (3, 0.25, 5), (4, 0.12, 7)]
# D minor 9, B flat major 7, F add 9, C suspended: four bars of six seconds.
CHORDS = [(38, [57, 60, 64, 65]), (34, [57, 62, 65, 69]), (41, [57, 60, 67, 69]), (36, [55, 62, 65, 67])]
BAR, BEAT = 6.0, 0.375
for b in range(int(seconds / BAR) + 1):
    root, chord = CHORDS[b % 4]
    at = b * BAR
    note(at, root, BAR + 2, 0.11, 1.2, 0.5, PAD)
    for k, m in enumerate(chord):
        note(at, m, BAR + 2, 0.035, 2.0, 0.2 + 0.2 * k, PAD)
        note(at, m + 0.06, BAR + 2, 0.025, 2.0, 0.8 - 0.2 * k, PAD)
    if b >= 1:
        for k in range(int(BAR / BEAT)):
            if k % 8 in (0, 3, 5, 6) or (b % 2 and k % 8 == 2):
                note(at + k * BEAT, chord[(k * 3 + b) % 4] + 12, 1.8, 0.05, 0.004, 0.5 + 0.35 * np.sin(k + b), PLUCK)

# A short room: a few quiet echoes that cross the channels.
for delay, gain in [(0.031, 0.25), (0.067, 0.2), (0.113, 0.16), (0.5625, 0.22), (1.125, 0.1)]:
    d = int(delay * RATE)
    mix[d:] += gain * mix[:-d, ::-1]
fade = np.minimum(1, np.minimum(np.arange(n) / RATE / 1.5, (seconds - np.arange(n) / RATE) / 4))
mix *= fade[:, None]
mix *= 0.5 / np.abs(mix).max()
with wave.open(out, "wb") as f:
    f.setparams((2, 2, RATE, 0, "NONE", ""))
    f.writeframes((mix * 32767).astype("<i2").tobytes())
