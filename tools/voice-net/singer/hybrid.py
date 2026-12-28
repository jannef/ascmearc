"""Networks that sing: from pitch, loudness, brightness, vowel and singer, 200 times a second, to sound.

Every rung shares one excitation (all partials of the pitch at one strength, and white noise that
swells within each cycle) and one renderer (both through filters that change 200 times a second,
multiplied in short transforms). They differ in who makes the filters:

- `plain`: today's singer (`singer.py`). The network turns its 37 numbers, as curves.
- `free`: its glottal pulse stays; the mouth is 80 free gains, minimum phase, and the noise 48.
- `full`: `free`, and after it a convolutional network that corrects both spectra, phases too,
  taught by listeners that tell real from made (`train.py`). After ESTVocoder (arXiv 2411.11258),
  Vocos (arXiv 2306.00814) and SawSing (arXiv 2208.04756); the code is our own.
"""
import functools
import math

import torch
from torch import nn

import measure
import singer
from ceiling import NAMES, SPACE, START, raw
from measure import HOP, RATE

SPAN = 1024
# The transforms' length for each rung: today's mouth needs no finer grid, and is dear on one.
SIZES = {"plain": 1024, "free": 2048, "full": 2048}
VOWELS = 5
CONTROLS = 4 + VOWELS


# Loudness is one thing everywhere: `material.curves`, the same as `../curves/measure.py`. The networks count it from
# here (the power of their first lessons was divided by the window's own, 384).
ZERO = 10 * math.log10(384)


def known(f0, level, bright, voiced):
    """Stops where the curves lie outside the lessons: a network answers there too, and nobody notices. The bounds are
    the least and most of 1949 training takes, without the outermost hundredth."""
    loud = (voiced > 0.5) & (level > level[voiced > 0.5].max() - 25)
    key = 69 + 12 * torch.log2(f0[loud] / 440)
    for name, value, low, high in (
        ("the middle of the loudness", level[loud].median(), 6, 38),
        ("the loudest", level[loud].max(), 12, 50),
        ("the middle of the brightness", bright[loud].median(), -42, 7),
        ("the lowest key", key.quantile(0.02), 41, 80),
        ("the highest key", key.quantile(0.98), 41, 80),
    ):
        if not low <= float(value) <= high:
            raise ValueError(f"{name} is {float(value):.1f}; the lessons hold {low} to {high}")


def controls(f0, level, bright, voiced, vowel):
    """[..., frames, CONTROLS]; `vowel` holds a share for each vowel, so that they can glide."""
    key = 12 * torch.log2(f0.clamp(min=40) / 440)
    return torch.cat([torch.stack([key / 12, (level - ZERO) / 20, bright / 10, voiced], -1), vowel], -1)


def up(x, length):
    """[B, T] or [B, T, k] to samples, straight between the frames, frame k at sample k * HOP."""
    wide = x if x.dim() == 3 else x[..., None]
    wide = torch.cat([wide, wide[:, -1:]], 1)
    share = torch.arange(HOP, device=x.device, dtype=wide.dtype).view(1, 1, -1, 1) / HOP
    out = wide[:, :-1, None] * (1 - share) + wide[:, 1:, None] * share
    out = out.reshape(x.shape[0], -1, wide.shape[-1])[:, :length]
    return out if x.dim() == 3 else out[..., 0]


def excite(f0, start):
    """The phase (turns) and the partials' plain sum: each a cosine of height 1, up to 0.45 of the rate."""
    length = f0.shape[1] * HOP
    phase = (torch.cumsum(up(f0.double(), length) / RATE, 1) + start[:, None].double()) % 1.0
    count = (0.45 * RATE / up(f0, length)).floor()
    half = (math.pi * phase).float()
    below = torch.sin(half)
    comb = torch.sin((2 * count + 1) * half) / (2 * below) - 0.5
    return phase.float(), torch.where(below.abs() < 1e-4, count, comb)


WINDOW = {}


def window(device):
    return WINDOW.setdefault(device, torch.hann_window(SPAN, device=device))


def spectrum(x, size):
    """[B, frames, bins]."""
    s = torch.stft(x, size, HOP, SPAN, window(x.device), return_complex=True, pad_mode="constant")
    return s.transpose(1, 2)[:, : math.ceil(x.shape[1] / HOP)]


def sound(s, length):
    s = torch.cat([s, s[:, -1:]], 1).transpose(1, 2)
    return torch.istft(s, 2 * (s.shape[1] - 1), HOP, SPAN, window(s.device), length=length)


def hertz(size, device):
    return torch.linspace(0, RATE / 2, size // 2 + 1, device=device).clamp(min=20)


def mel_share(knots, size, device, top=20000.0):
    """[bins, knots]: straight between `knots` points even on the mel scale."""
    at = torch.log(1 + hertz(size, device) / 700) / math.log(1 + top / 700) * (knots - 1)
    return (1 - (at.clamp(max=knots - 1)[:, None] - torch.arange(knots, device=device)).abs()).clamp(min=0)


def minimum_phase(log_gain):
    """The complex response of least delay with this log magnitude (its cepstrum folded forward)."""
    size = 2 * (log_gain.shape[-1] - 1)
    fold = torch.full((size,), 2.0, device=log_gain.device)
    fold[0] = fold[size // 2] = 1
    fold[size // 2 + 1 :] = 0
    return torch.exp(torch.fft.rfft(torch.fft.irfft(log_gain, size) * fold, size))


class Trunk(nn.Module):
    """Two recurrent layers, both ways; the singer's place is added to every frame."""

    def __init__(self, singers, nodes, out, who=16, chance=0):
        super().__init__()
        self.who = nn.Embedding(singers, who)
        nn.init.normal_(self.who.weight, std=0.3)
        self.into = nn.Sequential(nn.Linear(CONTROLS + chance + who, nodes), nn.GELU())
        self.run = nn.GRU(nodes, nodes // 2, 2, batch_first=True, bidirectional=True)
        self.out = nn.Linear(nodes, out)
        nn.init.normal_(self.out.weight, std=1e-3)
        nn.init.zeros_(self.out.bias)

    def forward(self, c, who):
        """`who`: [B, singers], shares of the singers' places, so that new ones lie between them."""
        place = (who @ self.who.weight)[:, None].expand(-1, c.shape[1], -1)
        return self.out(self.run(self.into(torch.cat([c, place], -1)))[0])


class Reach(nn.Module):
    """In `Trunk`'s place, without a memory: each frame hears 1.27 s to either side and nothing else. A recurrence can learn
    to let small things grow (`free-e2` did, and its slopes with it); this cannot, whatever it learns."""

    def __init__(self, singers, out, nodes=144, who=16, chance=0):
        super().__init__()
        self.who = nn.Embedding(singers, who)
        nn.init.normal_(self.who.weight, std=0.3)
        self.into = nn.Linear(CONTROLS + chance + who, nodes)
        self.near = nn.ModuleList(nn.Conv1d(nodes, nodes, 5, padding=2 * 2**k, dilation=2**k, groups=nodes) for k in range(7))
        self.norm = nn.ModuleList(nn.LayerNorm(nodes) for _ in self.near)
        self.mix = nn.ModuleList(nn.Sequential(nn.Linear(nodes, 2 * nodes), nn.GELU(), nn.Linear(2 * nodes, nodes)) for _ in self.near)
        self.out = nn.Linear(nodes, out)
        nn.init.normal_(self.out.weight, std=1e-3)
        nn.init.zeros_(self.out.bias)

    def forward(self, c, who):
        place = (who @ self.who.weight)[:, None].expand(-1, c.shape[1], -1)
        x = self.into(torch.cat([c, place], -1))
        for near, norm, mix in zip(self.near, self.norm, self.mix):
            x = x + mix(norm(near(x.transpose(1, 2)).transpose(1, 2)))
        return self.out(x)


class Plain(nn.Module):
    """Today's singer, its numbers turned by a network of 256 nodes."""

    def __init__(self, singers, nodes=128, chance=0, press=False, airy=False):
        """`press`: the folds may shut harder than in today's synth, up to 15 dB at 3 kHz; the first `plain` held its
        tilt at the bound in 93 % of men's frames. `airy`: the breath may be as good as white before the mouth; every
        `plain` before it held `air_q` at its widest in all frames."""
        super().__init__()
        self.space = SPACE | ({"tilt": (-15, 36, 0, 0)} if press else {}) | ({"air_q": (0.03, 3, 1, 1)} if airy else {})
        self.trunk = Trunk(singers, nodes, len(NAMES) + 1, chance=chance)
        self.register_buffer("start", torch.tensor([raw(n, START[n], self.space) for n in NAMES]))

    def numbers(self, c, f0, level, who):
        x = self.trunk(c, who)
        u = torch.sigmoid(x[..., :-1] + self.start)
        out = {n: (a * (b / a) ** v if log else a + (b - a) * v) for (n, (a, b, log, _)), v in zip(self.space.items(), u.unbind(-1))}
        p = {k: out[k] for k in ("open", "round", "tilt", "lowpass", "highpass", "air", "air_centre", "puff")}
        p["air_q"] = out["air_q"][..., None]
        p["f0"], p["gain"] = f0, level - ZERO - 25 + 10 * x[..., -1]
        p["freq"] = torch.stack([out[f"freq{k}"] for k in range(6)], -1)
        p["width"] = torch.stack([out[f"width{k}"] for k in range(6)], -1)
        p["level"] = torch.stack([out["open"] * 0] + [out[f"level{k}"] for k in range(1, 6)], -1)
        p["dip"] = torch.stack([torch.stack([out[f"dip{k}.{f}"] for f in ("freq", "gain", "q")], -1) for k in range(3)], -2)
        return p

    def filters(self, c, f0, level, who):
        p = self.numbers(c, f0, level, who)
        freq = hertz(SIZES["plain"], f0.device)[None, None]
        mouth = singer.mouth(freq, p, RATE)
        gain = 10 ** (p["gain"][..., None] / 20)
        n = freq / f0[..., None]
        pulse = 2 * singer.source(n.clamp(min=0.5), p["open"], p["round"], f0, precise=False)
        tone = pulse * singer.tilt(freq, p["tilt"][..., None], RATE) * mouth * gain
        # Under the first partial nothing sounds, and the closed form is not good for much.
        tone = tone * (n > 0.5)
        air = (singer.breath(freq, p, RATE) * gain).abs() * mouth
        return tone, air, lambda phase: singer.puffs(phase, up(p["open"], phase.shape[1]), up(p["puff"], phase.shape[1]))


class Free(nn.Module):
    """The glottal pulse kept, the mouth and the noise freed."""

    KNOTS, NOISE, OWN = 80, 48, 12
    EVERYDAY = 6, 3, 6  # what the outputs of the mouth, the noise, and the first partials hardly pass in everyday sounds

    def __init__(self, singers, nodes=256, chance=0, reach=False, ceiling=False):
        """`ceiling`: the outputs end softly a little over their everyday most (4.6, 1.3 and 4.7 in `free-e3`), so that no sound
        overflows. Without it a rare draw of the chance put them at 100 and more, and the sound was no number."""
        super().__init__()
        self.ceiling = ceiling
        self.past = None  # when learning: a list, to which each sound adds how far its outputs go past `EVERYDAY` at the farthest, so that a rare one is not averaged away
        self.size = 1.0  # when singing: a mouth so much larger than the singer's, all its resonances so much lower
        out = self.KNOTS + self.NOISE + self.OWN + 2 + 4
        self.trunk = Reach(singers, out, chance=chance) if reach else Trunk(singers, nodes, out, chance=chance)

    def filters(self, c, f0, level, who):
        x = self.trunk(c, who)
        mouth, noise, own, pulse, puff = x.split([self.KNOTS, self.NOISE, self.OWN, 2, 4], -1)
        if self.past is not None:
            self.past.append(sum(nn.functional.relu(x - most).amax((1, 2)).sum() for x, most in zip((mouth, noise, own), self.EVERYDAY)))
        if self.ceiling:
            mouth, noise, own = 4 * torch.tanh(mouth / 4), 3 * torch.tanh(noise / 3), 4 * torch.tanh(own / 4)
        size = SIZES["free"]
        freq = hertz(size, f0.device)
        slope = -torch.log(1 + freq / 1500)
        log = 5 * mouth @ self.larger(mel_share(self.KNOTS, size, f0.device)).T + slope + (level[..., None] - ZERO - 25) * math.log(10) / 20
        n = freq / f0[..., None]
        # The first partials' own strengths, which belong to the pulse and not to a frequency.
        at = (n - 1).clamp(0, self.OWN - 1)
        low = at.floor().long().clamp(max=self.OWN - 2)
        share = at - low
        each = torch.gather(own, -1, low) * (1 - share) + torch.gather(own, -1, low + 1) * share
        fade = ((self.OWN - n) / 4).clamp(0, 1)
        opening = 0.3 + 0.65 * torch.sigmoid(pulse[..., 0] + 0.2)
        shape = singer.source(n.clamp(min=0.5), opening, torch.tanh(pulse[..., 1]), f0, precise=False)
        tone = 2 * shape * minimum_phase(log) * torch.exp(2 * each * fade) * (n > 0.5)
        air = 5 * noise @ self.larger(mel_share(self.NOISE, size, f0.device)).T + (level[..., None] - ZERO - 45) * math.log(10) / 20
        swell = 0.5 * torch.tanh(puff)

        def puffs(phase):
            a = up(swell, phase.shape[1])
            turn = 2 * math.pi * phase
            return (1 + a[..., 0] * torch.cos(turn) + a[..., 1] * torch.sin(turn)
                    + a[..., 2] * torch.cos(2 * turn) + a[..., 3] * torch.sin(2 * turn)).clamp(min=0)

        return tone, torch.exp(air) + 0j, puffs

    def larger(self, share):
        if self.size == 1:
            return share
        at = (torch.arange(len(share), device=share.device) * self.size).clamp(max=len(share) - 1.001)
        low = at.long()
        return share[low] + (at - low)[:, None] * (share[low + 1] - share[low])


class Block(nn.Module):
    """ConvNeXt's block in one dimension."""

    def __init__(self, width):
        super().__init__()
        self.near = nn.Conv1d(width, width, 7, padding=3, groups=width)
        self.norm = nn.LayerNorm(width)
        self.mix = nn.Sequential(nn.Linear(width, 3 * width), nn.GELU(), nn.Linear(3 * width, width))
        self.scale = nn.Parameter(torch.full((width,), 0.1))

    def forward(self, x):
        return x + self.scale * self.mix(self.norm(self.near(x.transpose(1, 2)).transpose(1, 2)))


class Full(nn.Module):
    """`Free`, and a network that hears its two sounds and corrects them."""

    def __init__(self, singers, nodes=256, width=384, depth=8):
        super().__init__()
        self.free = Free(singers, nodes)
        bins = SIZES["full"] // 2 + 1
        self.bins = bins
        self.into = nn.Linear(2 * 128 + CONTROLS + 16, width)
        self.blocks = nn.ModuleList(Block(width) for _ in range(depth))
        self.norm = nn.LayerNorm(width)
        self.out = nn.Linear(width, 5 * bins)
        nn.init.normal_(self.out.weight, std=1e-3)
        nn.init.zeros_(self.out.bias)

    def finish(self, tone, air, c, level, who):
        share = mel_share(128, SIZES["full"], tone.device)
        norm = share / share.sum(0).clamp(min=1e-3)
        quiet = lambda s: torch.log(s.abs() @ norm + 1e-4) - (level[..., None] - ZERO) * math.log(10) / 20
        place = (who @ self.free.trunk.who.weight)[:, None].expand(-1, c.shape[1], -1)
        x = self.into(torch.cat([quiet(tone), quiet(air), c, place], -1))
        for block in self.blocks:
            x = block(x)
        a, b, d, re, im = self.out(self.norm(x)).split(self.bins, -1)
        # A gain and a turn for the tone, a gain for the noise, and a little of the tone's and the
        # noise's strength put anywhere: what neither can be turned into.
        near = (tone.abs() + air.abs()).detach()
        return tone * torch.exp(torch.complex(3 * torch.tanh(a), 3 * b)) + air * torch.exp(3 * torch.tanh(d)) + near * torch.complex(re, im)


USUAL, FREE, MORE = 4.7, 9.0, 3.0  # dB: `free`'s frames over the asked loudness; how much more passes; how much more yet, at the end
HELD = 3.1  # dB: the same on the women's held notes from C5 to E5, which `lifted` goes on from


def guarded(spec, level):
    """A rare draw, or curves far from the lessons, can make a frame any strength at all: here never more than 12 dB over the
    usual. In a song it touches silences alone, 40 dB under the singing, where the network does not go as low as asked."""
    n = spec.shape[1]
    asked = nn.functional.max_pool1d(level[:, None], 21, 1, 10)[:, 0]  # a frame's window hears its neighbours' loudness
    asked = nn.functional.pad(asked, (0, max(0, n - asked.shape[1])), mode="replicate")[:, :n]
    over = 10 * torch.log10(spec.abs().square().sum(-1) + 1e-20) - asked - USUAL - FREE
    cut = torch.where(over > 0, MORE * torch.tanh(over / MORE) - over, 0 * over)
    return spec * 10 ** (cut / 20)[..., None]


def lifted(spec, level, share, reach=25):
    """High up the network falls short of the asked loudness, by 0 to 9 dB as the vowel's mouth meets the few partials: here
    `share` of what is missing over a quarter of a second is made up, 12 dB at most. Never less, and nothing where `share` is 0."""
    if not share.any():
        return spec
    bell = torch.hann_window(2 * reach + 3, periodic=False, dtype=spec.real.dtype, device=spec.device)[1:-1][None, None]
    n = share.shape[1]
    mean = lambda x: nn.functional.conv1d((x[:, :n] * share)[:, None], bell, padding=reach)[:, 0]
    missing = 10 * torch.log10((mean(10 ** ((level + HELD) / 10)) + 1e-9) / (mean(spec.abs().square().sum(-1)) + 1e-9))
    gain = share * missing.clamp(0, 12)
    return spec * 10 ** (nn.functional.pad(gain, (0, spec.shape[1] - n), value=0.0) / 20)[..., None]


def at_key(f0, table):
    """What `table`, [key, value] from low to high, says at each frame's pitch: from one key to the next with no corner,
    and outside them as at the nearest."""
    keys, values = torch.tensor(table, dtype=f0.dtype, device=f0.device).T.contiguous()
    key = 69 + 12 * torch.log2(f0.clamp(min=20) / 440)
    above = torch.searchsorted(keys, key.contiguous(), right=True).clamp(1, len(keys) - 1)
    x = ((key - keys[above - 1]) / (keys[above] - keys[above - 1])).clamp(0, 1)
    return values[above - 1] + (values[above] - values[above - 1]) * (x * x * (3 - 2 * x))


class Voice(nn.Module):
    """One rung, from curves to sound."""

    def __init__(self, kind, singers, chance=0, press=False, still=0, airy=False, reach=False, ceiling=False, **size):
        """`chance`: so many noises among the controls, all white but the first `still`, which hold through the sound, for the network to make slow life of. The energy
        distance asks for as much difference between two draws as there is between ours and the recordings."""
        super().__init__()
        self.kind, self.chance, self.still, self.heat = kind, chance, still, 1.0
        self.wide = CONTROLS
        self.stray = 1.0  # as `heat`, for the noises that hold still: how far one sound may lie from the usual
        self.rest = 0.0  # where the usual voice stands among them: a number for each, chosen after the training
        self.slow = 0.0  # when singing: the chance smoothed over so many frames, as strong as before
        self.speed = 0.0  # learned so: Hz at which the moving chance has half its power left; slower it is as strong as white. 0: white (`slowed`)
        self.guard = False  # when singing: no frame much louder than it was asked to be
        self.breath = 0.0  # dB laid on the breath by hand, not learned
        self.colour = None  # when singing: a function of the tone's filter [B, frames, bins] and f0, a gain for tone and breath
        self.beyond = None  # when singing: `[reach]` of singers.toml, what is laid on by hand where the lessons grow few
        if chance:
            size["chance"] = chance
        if press:
            size["press"] = True
        if airy:
            size["airy"] = True
        if reach:
            size["reach"] = True
        if ceiling:
            size["ceiling"] = True
        self.net = {"plain": Plain, "free": Free, "full": Full}[kind](singers, **size)

    def controls(self, *curves):
        c = controls(*curves)
        if (lack := self.wide - c.shape[-1]) > 0:  # a voice that knows more vowels than it is asked for
            c = nn.functional.pad(c, (0, lack))
        if not self.chance:
            return c
        z = torch.randn(*c.shape[:-1], self.chance, device=c.device)
        if self.slow:
            reach = int(3 * self.slow)
            at = torch.arange(-reach, reach + 1, device=c.device)
            bell = torch.exp(-0.5 * (at / self.slow) ** 2)
            wide = torch.randn(z.shape[0], self.chance, z.shape[1] + 2 * reach, device=c.device)
            z = nn.functional.conv1d(wide.flatten(0, 1)[:, None], (bell / bell.norm())[None, None]).view(z.shape[0], self.chance, -1).transpose(1, 2)
        held = z[..., :1, : self.still]
        # The voice learned with the guard has met none beyond 2: several large ones at once make the leaps.
        z[..., : self.still] = self.rest + self.stray * (held.clamp(-2, 2) if self.guard else held)
        z = self.heat * z
        if self.speed:
            z = torch.cat([z[..., : self.still], slowed(z[..., self.still :], self.speed)], -1)
        if self.beyond:  # drawn as ever; only what moves is calmed, not where the voice stands
            z = torch.cat([z[..., : self.still], z[..., self.still :] * at_key(curves[0], self.beyond["calm"])[..., None]], -1)
        return torch.cat([c, z], -1)

    def forward(self, f0, level, bright, voiced, vowel, who, start=None, twice=False, apart=None):
        """The sound; with `twice`, a second one too, which differs only in what is drawn: breath, and life. With `apart`, a share for each frame and bin, each sound comes
        two times, alike to the ear: in the first what is learned from it leaves so much of the noise alone, the second is for the noise's own measure (`gaps.py`)."""
        length = f0.shape[1] * HOP
        if start is None:
            start = torch.rand(len(f0), device=f0.device)
        maker = self.net.free if self.kind == "full" else self.net
        size = SIZES[self.kind]
        phase, comb = excite(f0, start)
        comb = spectrum(comb, size)

        def drawn():
            c = self.controls(f0, level, bright, voiced, vowel)
            return c, *maker.filters(c, f0, level, who)

        same = None if self.chance else drawn()

        def once():
            c, mouth, air, puffs = same or drawn()
            noise = torch.randn(len(f0), length, device=f0.device) * math.sqrt(0.5 * RATE / 48000)
            tone, air = comb * mouth, spectrum(noise * puffs(phase), size) * air * 10 ** (self.breath / 20)
            if self.beyond:
                air = air * 10 ** (at_key(f0, self.beyond["breath"]) / 20)[..., None]
            if apart is not None:
                share = apart[:, : air.shape[1]]
                return sound(tone + air * (1 - share) + air.detach() * share, length), sound(tone + air, length)
            both = self.net.finish(tone, air, c, level, who) if self.kind == "full" else tone + air
            if self.colour:
                both = both * self.colour(mouth, f0)
            if self.beyond:
                both = lifted(both, level, at_key(f0, self.beyond["lift"]))
            return sound(guarded(both, level) if self.guard else both, length)

        return (once(), once()) if twice else once()


def slowed(z, speed):
    """[B, frames, n] of white chance without what is faster than people move: a bell that sums to one, so that what is slower keeps its strength. A partial that trembles
    faster is heard, on a low note, as noise between the partials."""
    wide = math.sqrt(math.log(2)) / (2 * math.pi * speed) * RATE / HOP
    at = torch.arange(-math.ceil(4 * wide), math.ceil(4 * wide) + 1, device=z.device, dtype=z.dtype)
    bell = torch.exp(-0.5 * (at / wide) ** 2)
    x = nn.functional.pad(z.transpose(1, 2).flatten(0, 1)[:, None], (len(at) // 2,) * 2, mode="replicate")
    return nn.functional.conv1d(x, (bell / bell.sum())[None, None]).view(z.shape[0], z.shape[2], -1).transpose(1, 2)


def moves(x, count=20, lags=(5, 10, 20, 40, 80)):
    """How the strength of `count` bands changes over 25 to 400 ms, in nepers: a list, one for each lag."""
    power = torch.stft(x, 1024, HOP, window=torch.hann_window(1024, device=x.device), return_complex=True).abs() ** 2
    bands = torch.log(measure.mel_bands(1024, count, device=x.device).T @ power + 1e-3) / 2
    return [bands[..., lag:] - bands[..., :-lag] for lag in lags]


def movement(ours, real, other, own=1.0):
    """The energy distance of the movement alone; `own` as in `distance`. `distance` hears every moment by itself: to it a voice that is
    different and one that keeps changing are the same, if they are as far off at each moment."""
    a, b, c = moves(ours), moves(real), moves(other)
    apart = lambda x, y: sum((p - q).abs().mean() for p, q in zip(x, y)) / len(x)
    return apart(a, b) + apart(c, b) - own * apart(a, c)


@functools.lru_cache(maxsize=None)
def half_bands(size, device):
    """A window's bins gathered into half bands of the ear (triangles half an ERB apart), [bands, bins], each band a mean. Under some 500 Hz a band is one partial's, high up it holds many bins, so no hertz counts alike any more."""
    ear = 21.4 * torch.log10(1 + torch.arange(size // 2 + 1, device=device) * RATE / size * 0.00437)
    at = torch.arange(0, float(ear[-1]) + 0.5, 0.5, device=device)
    share = (1 - (ear[None] - at[:, None]).abs() / 0.5).clamp(0, 1)
    share = share[share.sum(1) > 0]  # a short window has no bin for the lowest
    return share / share.sum(1, keepdim=True)


def distance(ours, real, other=None, sizes=(256, 512, 1024, 2048, 4096), own=1.0, bands=False):
    """The multi-resolution spectral distance: the logarithms' and the plain one.

    Alone it is least with 4 to 8 dB too little breath, for no two draws of a noise lie on each other. With
    `other`, the same voice by another draw, it is the energy distance (Gritsenko et al. 2020): both draws' to
    the recording, less their own from each other. That is least at the right breath.

    Counted whole, their own distance lets one draw run off unpunished: it cancels what the draw loses to the recording. `own`, a little
    under 1, brings it back (README.md, "Why nothing brings a runaway back"; so do weather's ensembles, Lang et al. 2024, arXiv 2412.15832).

    `bands`: by the ear's half bands and not bin by bin, so that a low note's first partial is heard (../brass/README.md, "By the ear's bands")."""
    total = 0
    for size in sizes:
        w = torch.hann_window(size, device=real.device)
        a, b, c = (None if x is None else torch.stft(x, size, size // 4, window=w, return_complex=True).abs() for x in (ours, real, other))
        if bands:
            a, b, c = (None if x is None else (half_bands(size, real.device) @ x.square() + 1e-12).sqrt() for x in (a, b, c))
        most = b.amax((1, 2), keepdim=True).clamp(min=1e-3)
        whole = (b / most).square().sum((1, 2)).sqrt().clamp(min=1e-3)

        def apart(x, y):
            x, y = x / most, y / most
            # The little number: two draws may be the same where nothing sounds, and a root has no slope at 0.
            far = ((x - y).square().sum((1, 2)) + 1e-8).sqrt() / whole
            return (torch.log(x + 1e-4) - torch.log(y + 1e-4)).abs().mean() + far.mean()

        total = total + (apart(a, b) if c is None else apart(a, b) + apart(c, b) - own * apart(a, c))
    return total / len(sizes)
