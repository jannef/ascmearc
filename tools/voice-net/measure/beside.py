"""A version beside the recording it copies, both on the same times: how far it is from it, and whether it moves as much.

Levels in 18 third octaves from 0.3 to 16 kHz, each 5 ms; what is 55 dB under the recording's loudest counts as that.
distance  dB: rms over the bands and four moments of a piece of 20 ms, the mean over pieces that come within 45 dB of the loudest
movement  dB: how far the levels go in 10 ms, against the recording's
The two belong together. The distance alone rewards blur: the mean of a man's other takes comes nearer to a line of his (2.4) than another
real take does (2.8), but it stands stiller. So a distance counts only with a movement within BAR, and only of a single draw: `scores` takes
draws and gives the mean of their own scores, never the score of their mean, which nobody hears.
The two must lie on the same times: 20 ms late is already 2.9 dB. (prove.py: smearing over 30 ms or more is refused in 10 of 10 recordings.)
BAR is one man's: his takes of a line, each laid on another's sounds (106 pairs, 5 to 95 %). By sound such a pair lies 2.9 to 4.9 dB apart, so
the distance orders versions of one performance and says nothing of a second one. Soft bursts, filled closures, and louder hisses hardly
change it (0.03 to 0.3 dB): their own measures hear them."""
import numpy as np

from sound import RATE, db

CENTRES = 1000 * 2.0 ** (np.arange(-5, 13) / 3)
HOP, WIDE, PIECE = RATE // 200, 557, 4  # 5 ms; 11.6 ms; 20 ms
BAR = (-1.1, 0.6)


def levels(x):
    at = np.arange(0, len(x), HOP)
    windows = np.lib.stride_tricks.sliding_window_view(np.pad(x, (WIDE // 2, WIDE)), WIDE)[at] * np.hanning(WIDE)
    power, f = np.abs(np.fft.rfft(windows, 2048, axis=1)) ** 2, np.fft.rfftfreq(2048, 1 / RATE)
    return db(np.array([power[:, (f >= c * 2 ** (-1 / 6)) & (f < c * 2 ** (1 / 6))].mean(1) for c in CENTRES]).T)


def pieces(sound, recording):
    """The distance of each piece that counts, and the version's movement; both sounds as sound.py gives them."""
    n = min(len(sound.x), len(recording.x))
    x, real = sound.x[:n], recording.x[:n]
    x = x * np.sqrt((real**2).mean() / (x**2).mean())
    x, real = levels(x), levels(real)
    floor = real.max() - 55
    x, real = np.maximum(x, floor), np.maximum(real, floor)
    n = len(real) // PIECE * PIECE
    off = np.sqrt(((x - real)[:n].reshape(-1, PIECE, len(CENTRES)) ** 2).mean((1, 2)))
    counts = real[:n].reshape(-1, PIECE, len(CENTRES)).max((1, 2)) > floor + 10
    here = np.repeat(counts, PIECE)[:-2]
    go = lambda y: np.sqrt(((y[2:n] - y[: n - 2])[here] ** 2).mean())
    return off[counts], float(20 * np.log10(go(x) / go(real)))


def scores(draws, recording):
    """The mean of each draw's own distance and movement, and whether the distance counts."""
    found = [pieces(d, recording) for d in draws]
    distance, movement = np.mean([d.mean() for d, _ in found]), np.mean([m for _, m in found])
    return float(distance), float(movement), BAR[0] <= movement <= BAR[1]
