"""Consonants over a voice that sings its vowels through: `crates/ascmearc-synth/src/phone.rs` once more, on
the numbers over time that `../singer/singer.py` sings, so that gradients flow.

The vowels run on underneath, whoever sings them; each consonant bends the mouth towards its own place, takes
its dB away, and lets go (Öhman 1967). A hiss stands against the loudness of the vowel beside it.
"""

import math

import numpy as np
import torch

import singer

CLEAR = (0.0, -8.0, -14.0, -20.0, -18.0)  # as phone.rs has it
# The five vowels' third to fifth formants of the mouth the table is written for (alto, vowels.toml).
ALTO = {"ah": (2800, 3500, 4950), "eh": (2700, 3300, 4950), "ee": (2700, 3700, 4950), "oh": (2830, 3500, 4950), "ooh": (2530, 3500, 4950)}


def smooth(x):
    x = x.clamp(0, 1)
    return x * x * (3 - 2 * x)


def near(held, t, into, out, after):
    into = min(into * held.pace, held.at - after)
    away = torch.where(t < held.at, (held.at - t) / max(into, 1e-4), torch.where(t > held.to, (t - held.to) / max(out * held.pace, 1e-4), 0 * t))
    return smooth(1 - away)


def hiss(held, t):
    """How much of its hiss there is: within its own time, or a burst as it lets go."""
    burst = held.row.get("burst", 0.0) * held.pace
    long, since, left = held.to - held.at, t - held.at, held.to - t
    inside = (since > 0) & (left > 0)
    if burst:
        return torch.where(inside & (left < burst), left / burst, 0 * t)
    return torch.where(inside, smooth(1.5 * since / long) * smooth(3 * left / long), 0 * t)


def beaten(held, t, dice):
    """dB lost to the tongue's beats."""
    rate, depth, uneven = held.row.get("beats", (0, 0, 0))
    long = held.to - held.at
    if not rate or long <= 0:
        return 0 * t
    count = max(math.floor(rate * long), 1)
    at = (t - held.at - long / 2) * max(rate, 1 / long) + count / 2
    beat = at.floor().clamp(0, count - 1)
    one = torch.tensor(1 + uneven * dice.uniform(-1, 1, count), dtype=t.dtype, device=t.device)[beat.long()]
    up = ((at - beat - 0.5) / 0.43 + 0.5).clamp(0, 1)
    return torch.where((t >= held.at) & (t < held.to), depth * held.pace * one * torch.sin(math.pi * up) ** 2, 0 * t)


def bend(p, held, t, short=1.0, seed=1):
    """`p`'s numbers [frames, ...] with the consonants in them; and beside the five formants' the nose, the dip,
    the voice's share and the breath's. `short`: how much shorter this throat is than the table's."""
    dice = np.random.default_rng(seed)
    vowel, pitch = p["freq"], p["f0"]
    freq = list(p["freq"].unbind(-1))
    lost = [0 * t for _ in range(5)]
    q = dict(p, first=vowel[:, 0])
    nose, dip, open_ = [270.0, -99.0, 100.0], [1000.0, 1000.0], 0 * t
    nose, dip = [torch.full_like(t, x) for x in nose], [torch.full_like(t, x) for x in dip]
    clear, beats, voice, breath = 0 * t, 0 * t, 1 + 0 * t, 0 * t
    after, quick = -10.0, math.inf
    for h in held:
        row = h.row
        come = near(h, t, row["into"], row["out"], after)
        shut = near(h, t, min(row["shut"], quick), row["shut"], after)
        after, quick = h.at, row["shut"]
        clear = torch.maximum(clear, come)
        for k, (place, lean, loss) in enumerate(row["mouth"]):
            place = place * short
            freq[k] = freq[k] + come * (place + lean * (vowel[:, k] - place) - freq[k])
            lost[k] = lost[k] + shut * (loss - lost[k])
        open_ = open_ + shut * (float("nose" in row) - open_)
        if "nose" in row:
            here = shut > 0
            nose = [torch.where(here, x * m, old) for x, m, old in zip(row["nose"], (short, 1, 1), nose)]
            dip = [torch.where(here, x * m, old) for x, m, old in zip(row["dip"], (short, 1), dip)]
        beats = beats + beaten(h, t, dice)
        db, share = row.get("breath", (0, 0))
        voice = voice * (1 - shut * share)
        breath = breath + shut * share * 10 ** (db / 20)
    freq[0] = torch.maximum(freq[0], torch.minimum(pitch, vowel[:, 0]))
    level = list(p["level"].unbind(-1))
    for k in range(5):
        level[k] = level[k] + clear * (CLEAR[k] - level[k]).clamp(min=0) - lost[k] - beats
    level[5] = level[5] - lost[4]
    return q | {"freq": torch.stack(freq, -1), "level": torch.stack(level, -1), "clear": clear, "voice": voice, "breath": breath,
                "nose": nose, "swallow": dip, "nasal": open_}


def tract(freq, p, rate):
    """All after the source: today's mouth, with the nose and the consonant's clearness."""
    out = 0
    for k in range(singer.FORMANTS):
        centre, width = p["freq"][..., k, None], p["width"][..., k, None]
        peak = (singer.low if k == 0 else singer.band)(singer.analog(freq, centre, rate), width / centre)
        gain = 10 ** (p["level"][..., k, None] / 20) * width / p["first"][..., None]
        out = out + (-1) ** k * gain * singer.fade(centre, rate) * peak
    hertz, db, width = (x[..., None] for x in p["nose"])
    hertz = torch.maximum(hertz, p["f0"][..., None])
    out = out + p["nasal"][..., None] * 10 ** (db / 20) * width / p["first"][..., None] * singer.low(singer.analog(freq, hertz, rate), width / hertz)
    place, width = (x[..., None] for x in p["swallow"])
    out = out * (1 - p["nasal"][..., None] * width / place * singer.band(singer.analog(freq, place, rate), width / place))
    root = math.sqrt(2)
    dark = singer.low(singer.analog(freq, p["lowpass"][..., None], rate), root)
    out = out * (dark + p["clear"][..., None] * (1 - dark))
    s = singer.analog(freq, p["highpass"][..., None], rate)
    out = out * s * s * singer.low(s, root)
    for k in range(p["dip"].shape[-2]):
        centre, db, q = (p["dip"][..., k, j, None] for j in range(3))
        a = 10 ** (db / 40)
        out = out * (1 + (a * a - 1) / (q * a) * singer.band(singer.analog(freq, centre, rate), 1 / (q * a)))
    return out


def stretch(x, many):
    """`many` frames for each, straight between them."""
    x = torch.cat([x, x[-1:]])
    share = (torch.arange(many, device=x.device, dtype=x.dtype) / many).view(1, many, *[1] * (x.dim() - 1))
    return (x[:-1, None] * (1 - share) + x[1:, None] * share).flatten(0, 1)


def band_noise(count, hertz, width, rate, dice, device):
    """White noise twice through a band, of strength 1."""
    x = torch.randn(count, device=device, generator=dice)
    freq = torch.linspace(0, rate / 2, count // 2 + 1, device=device).clamp(min=1)
    at = torch.tensor(float(hertz), device=device)
    x = torch.fft.irfft(torch.fft.rfft(x) * singer.band(singer.analog(freq, at, rate), torch.tensor(width / hertz, device=device)) ** 2, count)
    return x / x.square().mean().sqrt()


def strength(c, voiced=1.0):
    """dB of partials' amplitudes [frames, count]."""
    return 10 * torch.log10((c.abs() ** 2).sum(-1) / 2 * voiced + 1e-12)


def render(p, held, rate=44100, hop=220, many=4, short=1.0, usual=0.0, seed=1, parts=False):
    """The sound of the numbers `p` (a frame every `hop` samples) with `held` consonants. `usual`: dB of the vowel
    the table's hisses were set beside, at no gain (`beside`)."""
    device = p["f0"].device
    count = len(p["f0"]) * hop
    p = {k: stretch(v, many) for k, v in p.items()}
    fine = hop // many
    t = torch.arange(len(p["f0"]), device=device) * fine / rate
    dice = torch.Generator(device).manual_seed(seed)
    q = bend(p, held, t, short, seed)
    n = torch.arange(1, int(0.45 * rate / float(p["f0"].min())) + 1, device=device)
    freq = n * p["f0"][:, None]
    pulse = 2 * singer.source(n, p["open"], p["round"], p["f0"]).to(torch.complex64) * singer.tilt(freq, p["tilt"][:, None], rate)
    pulse = pulse * ((0.45 * rate - freq) / 1000).clamp(0, 1) * 10 ** (p["gain"][:, None] / 20)
    plain = dict(q, freq=p["freq"], level=p["level"], clear=0 * t, nasal=0 * t)
    vowel = strength(pulse * tract(freq, plain, rate))
    phase = torch.cumsum(singer.upsample(p["f0"][:, None].double(), fine)[:, 0] / rate, 0)
    tone = singer.sum_harmonics(pulse * tract(freq, q, rate) * q["voice"][:, None], phase, fine)
    grid = torch.linspace(0, rate / 2, 257, device=device)[None].clamp(min=20)
    draw = lambda x: singer.upsample(x[:, None], fine)[:, 0]
    # The voice's own breath, in puffs, and an h's in its place, both in the mouth as it stands.
    noise = lambda: singer.white(count, rate, device, dice)
    own = singer.filtered(noise(), singer.breath(grid, p, rate).abs(), fine) * draw(q["voice"])
    own = own * singer.puffs(phase.float() % 1, draw(p["open"]), draw(p["puff"]))
    aspirate = noise() * math.sqrt(2 / 3) * draw(q["breath"])
    air = singer.filtered((own + aspirate) * 10 ** (draw(p["gain"]) / 20), tract(grid, q, rate).abs(), fine)
    rush = torch.zeros(count, device=device)
    samples = torch.arange(count, device=device) / rate
    for h in held:
        place, lean, db, width = h.row.get("noise", (0, 0, 0, 0))
        if not width:
            continue
        a, b = max(int(h.at * rate) - 32, 0), min(int(h.to * rate) + 32, count)
        # Against the vowel it leads into; at a breath's end, the one it comes from.
        near_ = [vowel[(t > lo) & (t < hi)] for lo, hi in ((h.to + 0.05, h.to + 0.25), (h.at - 0.25, h.at - 0.05))]
        beside = max(float(x.median()) if len(x) else -200.0 for x in near_)
        second = float(p["freq"][min(int(h.to * rate / fine), len(t) - 1), 1])
        hertz = place * short + lean * (second - place * short)
        x = band_noise(b - a, hertz, width, rate, dice, device) * hiss(h, samples[a:b]) * 10 ** ((db + beside - usual) / 20)
        if h.row["mouth"][0][2] < 40:  # the folds beat under it, and on its hiss
            x = x * torch.where(phase[a:b].float() % 1 < draw(p["open"])[a:b], 1.0, 0.5)
        rush[a:b] += x
    return (tone, air, rush, vowel) if parts else tone + air + rush


def throat(formants):
    """How much shorter a throat is than the table's: `formants` {vowel: its six places}."""
    each = [math.log2(own / theirs) for v, row in ALTO.items() for own, theirs in zip(formants[v][2:5], row)]
    return 2 ** (sum(each) / len(each))
