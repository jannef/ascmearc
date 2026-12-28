"""Edges and holes: how fast each band's level goes up and down, and how deep it falls between two sounds.

The level is of 2 ms, each half ms. A voice's own pulses go up and down as fast as any click, so an edge is counted against the loudest
of the whole 14 ms (a period at 70 Hz) on its other side: up is the level less the loudest from 16 to 2 ms before, down the same mirrored.
fast   dB a ms over those 2 ms. The window sets the fastest that can be seen: prove.py tells it for each band by a sound that begins at once
to     dB beside the sound's usual loudness: the edge's upper end. Under -40 it is not counted; what is under -80 counts as -80
A file that ends, or begins, while its sound goes on has an edge there too.
A hole is a dip of the level of 10 ms, 15 dB or more under both of its sides within 150 ms:
bottom dB beside the sound's usual loudness;  under: dB beside its softer side"""
import numpy as np
from scipy.ndimage import maximum_filter1d, minimum_filter1d

from sound import RATE, SOUNDING, band, course, db

BANDS = ((100, 1000), (1000, 3000), (3000, 6000), (6000, 11000), (11000, 18000))
NAMES = [f"kHz {a / 1000:g}-{b / 1000:g}" for a, b in BANDS]
HOP, GAP, LONG = RATE // 2000, 4, 28  # half a ms; in hops: 2 ms, 14 ms
FLOOR, LOUD, LEAST = -80.0, -40.0, 3.0


def rises(level):
    """dB a ms of each hop over the loudest of the 14 ms that end 2 ms before it."""
    top = maximum_filter1d(np.pad(level, (LONG + GAP, 0), mode="edge"), LONG)  # centred
    past = top[LONG // 2 : LONG // 2 + len(level)]
    return (level - past) / (GAP * HOP * 1000 / RATE)


def find(sound):
    """Edges and holes, each with its band's number."""
    edges, holes = [], []
    for k, (low, high) in enumerate(BANDS):
        if high > sound.top * 1.02:
            continue
        x = band(np.pad(sound.x, RATE // 100), low, high)[RATE // 100 : -RATE // 100]
        level = np.maximum(db(course(x, 4 * HOP, HOP) / SOUNDING**2), FLOOR)
        for way, fast in (("up", rises(level)), ("down", rises(level[::-1])[::-1])):
            last = -99
            for i in np.where((fast >= LEAST) & (fast >= maximum_filter1d(fast, 81)))[0]:
                to = level[max(i - 10, 0) : i + 11].max()
                if to >= LOUD and i - last > 40:
                    edges.append(dict(at=i / 2000, band=k, way=way, fast=float(fast[i]), to=float(to)))
                    last = i
        slow, last = np.maximum(db(course(x, 20 * HOP, 4 * HOP) / SOUNDING**2), FLOOR), -99
        for i in np.where(slow <= minimum_filter1d(slow, 11))[0]:
            side = min(slow[max(i - 75, 0) : i + 1].max(), slow[i : i + 76].max())
            if side >= LOUD and side - slow[i] >= 15 and i - last > 10:
                holes.append(dict(at=i / 500, band=k, bottom=float(slow[i]), under=float(side - slow[i])))
                last = i
    return edges, holes


def fastest(found, seconds, band_, way, every=10.0):
    """What is passed once in `every` seconds: one singer's figure; LEAST where so many were not found."""
    fast = sorted((e["fast"] for e in found if e["band"] == band_ and e["way"] == way), reverse=True)
    n = int(seconds / every)
    return fast[n] if n < len(fast) else LEAST


def deepest(found, seconds, band_, every=10.0):
    """The same of holes' bottoms."""
    low = sorted(h["bottom"] for h in found if h["band"] == band_)
    n = int(seconds / every)
    return low[n] if n < len(low) else 0.0
