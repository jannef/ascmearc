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


def obstruent(held):
    """Whether it shuts the voice off or hisses: no hum, l, r, or glide."""
    return held.row["mouth"][2][2] >= 25 or "breath" in held.row


def near(held, t, into, out, after, stays=False):
    into = min(into * held.pace, held.at - after)
    if stays:
        t = t.clamp(max=held.to)
    away = torch.where(t < held.at, (held.at - t) / max(into, 1e-4), torch.where(t > held.to, (t - held.to) / max(out * held.pace, 1e-4), 0 * t))
    return smooth(1 - away)


def shut(held, t, stays=False):
    """How much of its loss there is. As sung (`ends.py`): the voice is 3 dB down 25 ms before the lips or the
    tongue have closed, some 15 as the consonant begins, and gone 30 ms in; it comes back quicker."""
    close, open_ = (0.055, 0.025) if obstruent(held) else (max(2 * held.row["shut"], 0.03),) * 2
    pace = min(held.pace, 1.0)
    came = smooth((t - held.at) / (close * pace) + 0.27)
    if stays:
        return came
    return torch.minimum(came, smooth((held.to - t) / (open_ * pace) + 0.4))


def hiss(held, t):
    """How much of its hiss there is: soon there, and level; or a burst as it lets go."""
    burst = held.row.get("burst", 0.0) * min(held.pace, 1.0)
    since, left = t - held.at, held.to - t
    if burst:
        # A last one lets go at its end, and its breath goes on.
        return torch.where((left < burst / 3) & (left > -2 * burst / 3), smooth(left / burst + 2 / 3), 0 * t)
    long = held.to - held.at
    rise, fall = min(0.035, long / 3), min(0.1 if held.final else held.row.get("ends", 0.025), long / 2)
    return smooth(since / rise) * smooth(left / fall + (0.3 if held.final else 0.0))


def beaten(held, t, dice):
    """dB lost to the tongue's beats: so many a second, how deep, how uneven, and what share of each is shut."""
    rate, depth, uneven, closed = (*held.row.get("beats", (0, 0, 0)), 0.43)[:4]
    long = held.to - held.at
    if not rate or long <= 0:
        return 0 * t
    count = max(math.floor(rate * long), 1)
    at = (t - held.at - long / 2) * max(rate, 1 / long) + count / 2
    beat = at.floor().clamp(0, count - 1)
    one = torch.tensor(1 + uneven * dice.uniform(-1, 1, count), dtype=t.dtype, device=t.device)[beat.long()]
    up = ((at - beat - 0.5) / closed + 0.5).clamp(0, 1)
    return torch.where((t >= held.at) & (t < held.to), depth * held.pace * one * torch.sin(math.pi * up) ** 2, 0 * t)


def bend(p, held, t, short=1.0, seed=1):
    """`p`'s numbers [frames, ...] with the consonants in them; and beside the five formants' the nose, the dip,
    the voice's share and the breath's. `short`: how much shorter this throat is than the table's."""
    dice = np.random.default_rng(seed)
    vowel, pitch = p["freq"], p["f0"]
    freq = list(p["freq"].unbind(-1))
    lost = [0 * t for _ in range(5)]
    q = dict(p, first=vowel[:, 0])
    open_ = 0 * t
    nose, dip = [torch.full_like(t, x) for x in (270.0, -99.0, 100.0)], [torch.full_like(t, x) for x in (1000.0, 1000.0)]
    clear, beats, voice, breath = 0 * t, 0 * t, 1 + 0 * t, 0 * t
    after = -10.0
    for h in held:
        row = h.row
        # After a breath's last sound the voice takes 0.1 s to fade: with a voice in it the mouth stays as it is, or "Bangen" ends in an ə.
        stays = h is held[-1] and h.final and not obstruent(h)
        come = near(h, t, row["into"], row["out"], after, stays)
        gone = shut(h, t, stays)
        after = h.at
        clear = torch.maximum(clear, come)
        for k, (place, lean, loss) in enumerate(row["mouth"]):
            place = place * short
            freq[k] = freq[k] + come * (place + lean * (vowel[:, k] - place) - freq[k])
            lost[k] = lost[k] + gone * (loss - lost[k])
        open_ = open_ + gone * (float("nose" in row) - open_)
        if "nose" in row:
            here = gone > 0
            nose = [torch.where(here, x * m, old) for x, m, old in zip(row["nose"], (short, 1, 1), nose)]
            dip = [torch.where(here, x * m, old) for x, m, old in zip(row["dip"], (short, 1), dip)]
        beats = beats + beaten(h, t, dice)
        db, share = row.get("breath", (0, 0))
        if h.final and obstruent(h):
            # The folds have parted: a last b, d, z, or v soon has no voice (sung, and in German always).
            voice = voice * (1 - smooth((t - h.at) / (0.4 * (h.to - h.at))))
        voice = voice * (1 - gone * share)
        breath = breath + gone * share * 10 ** (db / 20)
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


OUT = (-20.0, 230.0)  # dB from the vowel of the breath that leaves as the folds part at a breath's end, and dB a second it falls


def leaving(laid, t):
    """The breath at a breath's end, 0 to 1 and falling: the folds part rather than stop."""
    last = laid.held[-1] if laid.held and laid.held[-1].final else None
    end = laid.end - 0.012 if last and "burst" in last.row else laid.end
    return smooth((t - end) / 0.05 + 0.8) * 10 ** (-OUT[1] * (t - end).clamp(min=0) / 20)


def soften(p, laid, t):
    """The folds open more and close less sharply before they part (Klatt and Klatt 1990: at an utterance's end
    "in virtually all cases")."""
    parted = next((h.at for h in laid.held if h.final and obstruent(h)), laid.end)
    soft = smooth((t - parted) / 0.09 + 0.9)
    return dict(p, tilt=p["tilt"] + 12 * soft, open=p["open"] + soft * (0.8 - p["open"]).clamp(min=0) * 0.6)


def render(p, laid, begin, rate=44100, hop=220, many=4, short=1.0, usual=0.0, seed=1, parts=False, touch=None):
    """The sound of the numbers `p` (a frame every `hop` samples from `begin` seconds on) with a breath's consonants.
    `usual`: dB of the vowel the table's hisses were set beside, at no gain (`beside`). `touch`: what `touch.py`
    learned, a function that may move the bent mouth's numbers and gives the hisses' dB, at the seconds given."""
    held = laid.held
    device = p["f0"].device
    count = len(p["f0"]) * hop
    p = {k: stretch(v, many) for k, v in p.items()}
    fine = hop // many
    t = begin + torch.arange(len(p["f0"]), device=device) * fine / rate
    p = soften(p, laid, t)
    dice = torch.Generator(device).manual_seed(seed)
    q = bend(p, held, t, short, seed)
    more = 0 * t
    if touch:
        q, more = touch(q, t)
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
    samples = begin + torch.arange(count, device=device) / rate
    for h in held:
        place, lean, db, width = h.row.get("noise", (0, 0, 0, 0))
        if not width:
            continue
        a, b = max(int((h.at - begin) * rate), 0), min(int((h.to + 0.06 - begin) * rate), count)
        # Against the vowel it leads into; at a breath's end, the one it comes from.
        near_ = [vowel[(t > lo) & (t < hi)] for lo, hi in ((h.to + 0.05, h.to + 0.25), (h.at - 0.25, h.at - 0.05))]
        beside = max(float(x.median()) if len(x) else -200.0 for x in near_)
        # A hiss grows by `share` of a dB with a dB of its vowel, off the vowels' `middle` loudness.
        share, middle = h.row.get("follows", (1.0, 0.0))
        beside = middle + share * (beside - middle)
        second = float(p["freq"][min(int((h.to - begin) * rate / fine), len(t) - 1), 1])
        hertz = place * short + lean * (second - place * short)
        db -= 6.0 if h.final and "burst" in h.row else 0.0
        x = band_noise(b - a, hertz, width, rate, dice, device) * hiss(h, samples[a:b]) * 10 ** ((db + beside - usual) / 20)
        if h.row["mouth"][0][2] < 40:  # the folds beat under it, and on its hiss
            x = x * torch.where(phase[a:b].float() % 1 < draw(p["open"])[a:b], 1.0, 0.5)
        rush[a:b] += x
    rush = rush * 10 ** (draw(more) / 20)
    if not math.isfinite(laid.end):
        return tone + air + rush
    # What leaves at the end, in the mouth as it relaxes.
    flow = leaving(laid, samples)
    relaxed = q if held and held[-1].final and "nose" in held[-1].row else dict(q, level=p["level"])
    out = singer.filtered(noise() * flow, tract(grid, relaxed, rate).abs(), fine)
    end = int((laid.end - begin) * rate)
    core = vowel[(t > laid.notes[-1][0]) & (t < laid.end - 0.1)]
    here = slice(max(end - 400, 0), end + 1600)
    share = (flow[here].square().mean() / out[here].square().mean().clamp(min=1e-12)).sqrt()
    out = out * share * 10 ** ((float(core.median()) + OUT[0]) / 20)
    return (tone, air, rush, out, vowel) if parts else tone + air + rush + out


def throat(formants):
    """How much shorter a throat is than the table's: `formants` {vowel: its six places}."""
    each = [math.log2(own / theirs) for v, row in ALTO.items() for own, theirs in zip(formants[v][2:5], row)]
    return 2 ** (sum(each) / len(each))
