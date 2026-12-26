"""Is it the same voice? Band by band: how far the levels lie apart, and how strong what remains is when one is taken from the other.

    python compare.py FILES.torch OURS.y [EDGE]     EDGE: samples left out at either end (4096)
"""
import sys

import numpy as np

EDGE = int(sys.argv[3]) if len(sys.argv) > 3 else 4096
ours = np.fromfile(sys.argv[2], "<f4").astype(float)
theirs = np.fromfile(sys.argv[1], "<f4")[-len(ours):].astype(float)
ours, theirs = ours[EDGE:-EDGE], theirs[EDGE:-EDGE]
SIZE = 2048
window = np.hanning(SIZE + 1)[:-1]
power = lambda x: np.abs(np.fft.rfft(np.lib.stride_tricks.sliding_window_view(x, SIZE)[::512] * window)) ** 2
a, b, rest = power(ours), power(theirs), power(ours - theirs)
hertz = np.fft.rfftfreq(SIZE, 1 / 44100)
edges = np.geomspace(100, 20000, 24)
print("band, Hz        level apart, dB   worst moment, dB   what remains, dB under the voice")
for low, high in zip(edges, edges[1:]):
    in_ = (hertz >= low) & (hertz < high)
    x, y, z = (p[:, in_].sum(1) for p in (a, b, rest))
    loud = y > y.max() * 1e-5
    each = np.abs(10 * np.log10(x[loud] / y[loud]))
    print(f"{low:6.0f} to {high:6.0f}   {10 * np.log10(x.sum() / y.sum()):+.5f}          {each.max():.4f}             {10 * np.log10(y.sum() / z.sum()):.1f}")
gone = ours - theirs
at = int(np.abs(gone).argmax())
print(f"all: what remains is {10 * np.log10((theirs**2).sum() / (gone**2).sum()):.1f} dB under the voice; its highest {np.abs(gone).max():.1e} at {(at + EDGE) / 44100:.3f} s, where the voice is {np.abs(theirs[max(0, at - 500):at + 500]).max():.2e}")
