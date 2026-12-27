"""The cure of the tremble (README.md): in held notes the tone's filters go slowly, so that their unrest does not turn the partials.

    calm.py play CHECKPOINT MATERIAL FOLDER ...        ../instruments/voice.py's own words; CALM=0 plays as before
"""

import os
import sys
from pathlib import Path

import numpy as np
import torch
from torch.nn import functional as F

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "instruments"))
MS = 150
HOP, RATE = 220, 44100  # `../singer/measure.py`


def goes(key, level):
    """0 where a note is held to 1 where pitch or loudness go somewhere: over 0.3 to 0.6 semitones or 3 to 8 dB in 100 ms, 60 ms to either side too."""
    far = lambda x: F.pad((x[:, 20:] - x[:, :-20]).abs(), (10, 10), mode="replicate")
    way = torch.maximum((far(key) - 0.3) / 0.3, (far(level) - 3) / 5).clamp(0, 1)
    way = F.max_pool1d(way[:, None], 25, 1, 12)
    return F.avg_pool1d(F.pad(way, (6, 6), mode="replicate"), 13, 1)[:, 0]


def calm(net, kind, ms):
    """`net.filters` whose tone's phases (`phase`), or all of whose tone (`tone`), come of outputs smoothed over `ms` (under 0: in held notes, and over 15 elsewhere); the breath stays."""
    plain, trunk = type(net).filters, net.trunk

    def smoothed(x, ms):
        n = round(ms / 5)
        bell = torch.hann_window(2 * n + 1, periodic=False).cuda()
        y = F.pad(x.transpose(1, 2), (n, n), mode="replicate").transpose(0, 1)
        return F.conv1d(y, (bell / bell.sum())[None, None]).transpose(0, 1).transpose(1, 2)

    def slow(c, who):
        x = trunk(c, who)
        if ms > 0:
            return smoothed(x, ms)
        share = goes(12 * c[..., 0], 20 * c[..., 1])[..., None]
        return smoothed(x, 15) * share + smoothed(x, -ms) * (1 - share)

    def filters(c, f0, level, who):
        tone, air, puffs = plain(net, c, f0, level, who)
        del net.trunk
        object.__setattr__(net, "trunk", slow)
        try:
            quiet = plain(net, c, f0, level, who)[0]
        finally:
            object.__delattr__(net, "trunk")
            net.trunk = trunk
        return (quiet if kind == "tone" else torch.polar(tone.abs(), quiet.angle())), air, puffs

    return filters


def by_curve(take, shared):
    """The take with its pitch as `../instruments/takes.py` read it, which is what our patch gets in b; `voice.py`'s own reading by the partials' phases is
    unquiet in some recordings (README.md)."""
    key = np.load(Path(shared) / "curves" / f"{take['id']}.npz")["key"].astype(float)
    known = np.isfinite(key)
    at = np.arange(len(take["f0"])) * HOP / RATE * 100
    return take | {"f0": torch.tensor(440 * 2 ** ((np.interp(at, np.flatnonzero(known), key[known]) - 69) / 12), dtype=torch.float32)}


def load(checkpoint, plain=None):
    """`voice.load`, calmed."""
    import voice

    got = (plain or voice.load)(checkpoint)
    got[0].speed = got[2].get("speed", 0.0)  # its moving chance as slow as it learned it (`../singer/hybrid.py slowed`)
    ms = int(os.environ.get("CALM", MS))
    if ms:
        got[0].net.filters = calm(got[0].net, "tone", -ms)
    return got


if __name__ == "__main__":
    import voice

    was = voice.load
    voice.load = lambda checkpoint: load(checkpoint, was)
    torch.cuda.set_per_process_memory_fraction(0.42)  # a take of two and a half minutes, calmed, is 4 GB
    if shared := os.environ.get("CURVE"):
        given = voice.given
        voice.given = lambda take, *a: given(by_curve(take, shared), *a)
    voice.main()
