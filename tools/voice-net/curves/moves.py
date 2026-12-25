"""How a performance moves: a few numbers for every note and join, and how far two crowds of them lie apart.

The curves are 100 frames a second: key (semitones, the take's tuning taken out), level and bright (dB from the
take's middle); the notes are on, off (frames), and key.
"""

import numpy as np

HELD = 70  # frames: shorter notes are not asked for their vibrato and drift

NAMES = {
    "vibrato rate": "Hz", "vibrato depth": "cents", "vibrato start": "s", "first pitch": "cents", "overshoot": "cents",
    "dip before a step": "cents", "slide": "ms", "level at a join": "dB", "pitch drift": "cents", "level drift": "dB",
    "brightness drift": "dB", "level swing": "dB", "brightness swing": "dB", "tremble": "cents",
}


def mean(x, n):
    """A running mean of n frames, the ends held."""
    n |= 1
    pad = np.pad(x, n // 2, mode="edge")
    return np.convolve(pad, np.ones(n) / n, "valid")


def vibrato(x):
    """Rate (Hz) and depth (cents either way) of a held note's swing, and the depth's course."""
    fast = mean(x, 3) - mean(x, 25)
    fast = fast[8:-8]
    if len(fast) < 50:
        return None
    power = np.abs(np.fft.rfft(fast * np.hanning(len(fast)), 4096)) ** 2
    hertz = np.fft.rfftfreq(4096, 0.01)
    inside = (hertz > 3.5) & (hertz < 9)
    return hertz[inside][power[inside].argmax()], 100 * np.sqrt(2) * fast.std(), 100 * np.sqrt(2 * mean(fast**2, 25))


def of(notes, curves):
    """{measure: [values]} of one breath."""
    out = {name: [] for name in NAMES}
    key, level, bright = curves.T
    notes = [(int(round(a)), min(int(round(b)), len(key)), k) for a, b, k in notes]
    middles = []
    for j, (on, off, k) in enumerate(notes):
        a, b = on + (15 if off - on > 40 else (off - on) // 3), off - (8 if off - on > 40 else (off - on) // 4)
        x = 100 * (key[a:b] - k)
        middles.append(np.median(x) if len(x) > 3 else np.nan)
        if off - on < HELD or b - a < 45:
            continue
        found = vibrato(key[a:b])
        if found:
            rate, depth, course = found
            out["vibrato depth"].append(depth)
            if depth > 15:
                out["vibrato rate"].append(rate)
                far = np.flatnonzero(course > 0.6 * np.median(course[len(course) // 2 :]))
                out["vibrato start"].append((a + 8 + far[0] - on) / 100 if len(far) else np.nan)
        for name, curve, scale in (("pitch drift", key, 100), ("level drift", level, 1), ("brightness drift", bright, 1)):
            out[name].append(scale * mean(curve[a:b], 35).std())
        for name, curve in (("level swing", level), ("brightness swing", bright)):
            y = mean(curve[a:b], 3) - mean(curve[a:b], 25)
            out[name].append(np.sqrt(2) * y[8:-8].std())
        y = 100 * (key[a:b] - mean(key[a:b], 5))
        out["tremble"].append(y[2:-2].std())
    on, _, k = notes[0]
    if on + 8 < len(key) and not np.isnan(middles[0]):
        out["first pitch"].append(np.clip(100 * (np.median(key[on + 1 : on + 6]) - k) - middles[0], -300, 300))
    for j in range(1, len(notes)):
        (a0, _, k0), (on, off, k1) = notes[j - 1], notes[j]
        step = 100 * (k1 - k0)
        if step == 0 or np.isnan(middles[j - 1]) or np.isnan(middles[j]) or on - notes[j - 1][1] > 3:
            continue
        low, high = max(a0 + (on - a0) // 2, on - 25), min(on + (off - on) // 2 + 1, on + 30)
        from_, to = 100 * k0 + middles[j - 1], 100 * k1 + middles[j]
        if abs(to - from_) < 40:
            continue
        gone = (100 * key[low:high] - from_) / (to - from_)
        early = np.flatnonzero(gone[: on - low + 8] < 0.15)
        if not len(early):
            continue
        early = early[-1]
        done = np.flatnonzero(gone[early:] > 0.85)
        if not len(done):
            continue
        done = early + done[0]
        size = abs(to - from_)
        out["slide"].append(10.0 * (done - early))
        out["overshoot"].append(np.clip((gone[done : done + 20].max() - 1) * size, -50, 200))
        out["dip before a step"].append(np.clip(-gone[max(0, early - 15) : early + 1].min() * size, -50, 200))
        around = level[low:high]
        out["level at a join"].append(min(np.median(level[max(low - 15, 0) : low + 5]), np.median(level[high - 5 : high + 15])) - around.min())
    return out


def gather(breaths):
    """The measures of many breaths together."""
    all_ = {name: [] for name in NAMES}
    for one in breaths:
        for name, values in one.items():
            all_[name] += [v for v in values if np.isfinite(v)]
    return {name: np.array(v) for name, v in all_.items()}


def apart(a, b):
    """The area between two crowds' distributions."""
    grid = np.linspace(0, 1, 201)
    return np.abs(np.quantile(a, grid) - np.quantile(b, grid)).mean()


def distances(ours, real):
    """How far ours is from the real ones in each measure, over the real ones' own spread."""
    out = {}
    for name in NAMES:
        if len(real[name]) >= 8:
            out[name] = apart(ours[name], real[name]) / max(real[name].std(), 1e-6) if len(ours[name]) >= 5 else 3.0
    return out
