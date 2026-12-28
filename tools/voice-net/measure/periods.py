"""How each period of a held note differs from its neighbours, by band, and whether the hiss beats with the voice.

A note is noise.py's, bent to a steady pitch by its slow movement alone. A period is held against the mean of the four on each side, stronger
or softer and moved in time. Hiss gives each band its own strength and time, unsteady pulses all bands the same: what two bands share is the
pulses' and is taken off. The rest is hiss, or a change of form in one band alone: these two can't be told apart.
unsteady time       the period's sd, %: 0.4 reads 0.2 to 0.3, 1 reads 0.4 to 0.7, and a steady voice 0.02 to 0.2, by its hiss
tone over the rest  dB, by band
beat of the rest    by band: how deep its power swells once a period, 0 even, 1 a sine down to nothing, 2 a click. Under 6 kHz an unsteady
                    voice with next to no hiss reads up to 0.6 without one. Hiss 6 dB under the voice below 1 kHz too, which nobody has,
                    makes the time unsure and feigns a beat over 6 kHz"""
import numpy as np
from scipy.signal import butter, resample_poly, sosfiltfilt

import noise
from sound import RATE, db

BANDS = ((2500, 4000), (4000, 6000), (6000, 9000), (9000, 13000))
OTHER = (1, 2, 1, 2)  # the band each is held against
NAMES = [f"kHz {a / 1000:g}-{b / 1000:g}" for a, b in BANDS]
NEAR = 4
UNBIASED = 1 / (1 + 1 / (2 * NEAR))  # a period's own hiss, of what it differs from its neighbours' mean by


def against(z, period, rate):
    """Of each inner period: how much stronger it is, how many s later, its neighbours' mean, that one's slope a s, and the difference."""
    k = len(z) // period
    each = z[: k * period].reshape(k, period)
    total = np.cumsum(np.r_[np.zeros((1, period)), each], 0)
    i = np.arange(NEAR, k - NEAR)
    mean = (total[i + NEAR + 1] - total[i - NEAR] - each[i]) / (2 * NEAR)
    slope = np.gradient(np.concatenate([mean[:, -2:], mean, mean[:, :2]], 1), axis=1)[:, 2:-2] * rate
    rest = each[i] - mean
    return (rest * mean).sum(1) / (mean**2).sum(1), -(rest * slope).sum(1) / (slope**2).sum(1), mean, slope, rest


def shared(u, v):
    return np.mean((u - np.median(u)) * (v - np.median(v)))


def note(x, hertz):
    """x and its slow pitch at every sample; {name: value}, or None for fewer than 24 periods."""
    middle = np.median(hertz)
    period = 4 * int(round(RATE / middle))
    fine = resample_poly(x, 4, 1)
    phase = np.cumsum(np.interp(np.arange(len(fine)) / 4, np.arange(len(hertz)), hertz)) / (4 * RATE)
    n = int(phase[-1] * period)
    if n < 24 * period:
        return None
    y, rate = np.interp(np.arange(n) / period, phase, fine), middle * period
    only = lambda z, low, high: sosfiltfilt(butter(4, [low, high], "band", fs=rate, output="sos"), z)
    moved, at = np.zeros(n // period), np.arange(n) / period
    for _ in range(3):  # each period's own time, where the voice is strong and time is seen well
        late = against(only(y, 1000, 5000), period, rate)[1]
        own = np.zeros(n // period)
        own[NEAR : NEAR + len(late)] = np.clip(late - np.median(late), -0.03 / middle, 0.03 / middle)
        moved += own
        y = np.interp(at + np.interp(at, np.arange(len(own)) + 0.5, own) * middle, at, y)
    steps = np.diff(moved[NEAR + 1 : -NEAR - 1])
    out = {"unsteady time, %": 100 * middle * np.sqrt(np.mean(steps**2) / 2)}
    bands = [against(only(y, *b), period, rate) for b in BANDS]
    once = np.exp(2j * np.pi * np.arange(period) / period)
    for name, (strong, late, mean, slope, rest), other in zip(NAMES, bands, OTHER):
        strong2, late2 = bands[other][:2]
        both = (shared(strong, late2) + shared(strong2, late)) / 2
        pulses = shared(strong, strong2) * (mean**2).mean(0) + shared(late, late2) * (slope**2).mean(0) - 2 * both * (mean * slope).mean(0)
        whole = (rest**2).mean(0)
        hiss = (whole - pulses) * UNBIASED
        if hiss.mean() < 0.15 * whole.mean():  # all but nothing is left: no figure of it
            continue
        tone = max((mean**2).mean() - hiss.mean() / (2 * NEAR), 1e-15)
        out[f"tone over the rest, dB, {name}"] = db(tone / hiss.mean())
        out[f"beat of the rest, {name}"] = 2 * abs((hiss * once).sum()) / hiss.sum()
    return out


def find(sound):
    x, out = sound.x, []
    hertz = noise.track(x)
    for i, j in noise.notes(hertz):
        at = (np.arange(i, j) * noise.STEP + noise.LONG // 2) * 4
        a, b = at[0], at[-1]
        edge = min(a, len(x) - b, 2400)
        t = np.arange(a - edge, b + edge)
        f = noise.sure(x[t], np.interp(t, at, hertz[i:j]))[edge : len(t) - edge]
        if np.median(f) > 1 and BANDS[-1][1] <= sound.top:
            out += [dict(name=f"period: {k}", at=a / RATE, value=float(v)) for k, v in (note(x[a:b], f) or {}).items()]
    return out
