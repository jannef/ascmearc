"""The singer of `crates/ascmearc-synth` once more, frame by frame and in the frequency domain, so
that gradients flow through it. Every number is a tensor over time, 200 frames a second.

`source` is the glottal pulse's harmonics in closed form, `mouth` the response of all that follows
it, `render` the sound: a sum of harmonics whose complex amplitudes are drawn straight between the
frames, and noise through the same mouth.
"""
import math

import torch

FRAMES = 200
FORMANTS = 6


def source(harmonics, opening, roundness, f0, reach=48000.0, precise=True):
    """The Fourier coefficients of `osc::glottal`: x(2-3x) + r·2x(1-x)(1-2x) over the open share.

    Integrated by parts the polynomial leaves its derivatives' values at both ends. The step at the
    end is smoothed by a triangle one sample of 48 kHz either side (PolyBLEP): sinc squared.
    """
    n = harmonics
    # In half the bits only from the first partial on: under it the terms all but cancel.
    o, r, f0 = (x[..., None].double() if precise else x[..., None] for x in (opening, roundness, f0))
    w = 2 * math.pi * n * o
    turn = torch.exp(-1j * w)
    iw = 1j * w
    ends = [(0.0, -1.0), (2 + 2 * r, -4 + 2 * r), (-6 - 12 * r, -6 + 12 * r), (24 * r, 24 * r)]
    smooth = torch.sinc(n * f0 / reach) ** 2
    total = 0
    for k, (start, end) in enumerate(ends):
        part = (start - end * turn) / iw ** (k + 1)
        total = total + (part * smooth if k == 0 else part)
    return 2.5 * o * total


def warp(hertz, rate):
    return torch.tan(math.pi * torch.clamp(hertz / rate, max=0.45))


def analog(freq, corner, rate):
    """`s` of the trapezoidal state-variable filter at `freq` for a corner."""
    return 1j * torch.tan(math.pi * torch.clamp(freq / rate, max=0.4999)) / warp(corner, rate)


def low(s, k):
    return 1 / (s * s + k * s + 1)


def band(s, k):
    return s / (s * s + k * s + 1)


def fade(centre, rate):
    return torch.clamp((0.45 - centre / rate) / 0.10, 0.0, 1.0)


def tract(freq, p, rate):
    """`Throat::sing` and `Throat::lanes`: six resonances side by side, their signs in turn."""
    first = p["freq"][..., 0:1]
    out = 0
    for k in range(FORMANTS):
        centre, width = p["freq"][..., k : k + 1], p["width"][..., k : k + 1]
        s = analog(freq, centre, rate)
        peak = (low if k == 0 else band)(s, width / centre)
        gain = 10 ** (p["level"][..., k : k + 1] / 20) * width / first * fade(centre, rate)
        out = out + (-1) ** k * gain * peak
    return out


def tilt(freq, db, rate):
    """`Throat::fold`: a one-pole low-pass `db` down at 3 kHz. Under 0 dB, which the Rust singer does not have, the
    folds shut harder than its pulse: the same filter turned over, so much up at 3 kHz."""
    corner = 3000 / torch.sqrt(torch.clamp(10 ** (db.abs() / 10) - 1, min=1e-6))
    left = torch.exp(-2 * math.pi * corner / rate)
    down = (1 - left) / (1 - left * torch.exp(-2j * math.pi * freq / rate))
    return torch.where(db < 0, 1 / down, down)


def mouth(freq, p, rate):
    """All after the source and the breath: the layer's low-pass and high-pass, its bells, the tract."""
    root = math.sqrt(2)
    out = tract(freq, p, rate) * low(analog(freq, p["lowpass"][..., None], rate), root)
    if "highpass" in p:
        s = analog(freq, p["highpass"][..., None], rate)
        out = out * s * s * low(s, root)
    for k in range(p["dip"].shape[-2] if "dip" in p else 0):
        centre, db, q = (p["dip"][..., k, j : j + 1] for j in range(3))
        a = 10 ** (db / 40)
        out = out * (1 + (a * a - 1) / (q * a) * band(analog(freq, centre, rate), 1 / (q * a)))
    return out


def breath(freq, p, rate):
    """Its spectrum before the mouth, as the gain of white noise of a sine's power over 24 kHz."""
    s = analog(freq, p["air_centre"][..., None], rate)
    k = 1 / p.get("air_q", torch.tensor(0.5, device=freq.device))
    return 10 ** (p["air"][..., None] / 20) * k * band(s, k)


def harmonics(p, count, rate):
    """Complex amplitudes [frames, count]; those near half the rate fade out."""
    n = torch.arange(1, count + 1, device=p["f0"].device)
    freq = n * p["f0"][..., None]
    pulse = source(n, p["open"], p["round"], p["f0"]).to(torch.complex64)
    c = 2 * pulse * tilt(freq, p["tilt"][..., None], rate) * mouth(freq, p, rate)
    keep = torch.clamp((0.45 * rate - freq) / 1000, 0, 1)
    return c * keep * 10 ** (p["gain"][..., None] / 20)


def upsample(x, hop):
    """[frames, k] to [frames * hop, k], straight between the frames."""
    x = torch.cat([x, x[-1:]])
    share = torch.arange(hop, device=x.device, dtype=x.dtype).view(1, -1, 1) / hop
    return (x[:-1, None] * (1 - share) + x[1:, None] * share).reshape(-1, x.shape[-1])


def turns(f0, rate):
    """The phase in turns at every sample."""
    hop = rate // FRAMES
    return torch.cumsum(upsample(f0[:, None].double(), hop)[:, 0] / rate, 0)


def sum_harmonics(c, phase, hop, chunk=16):
    out = 0
    for at in range(0, c.shape[-1], chunk):
        part = c[:, at : at + chunk]
        n = torch.arange(at + 1, at + part.shape[-1] + 1, device=c.device)
        angle = (2 * math.pi * ((phase[:, None] * n) % 1.0)).float()
        a, b = upsample(part.real, hop), upsample(part.imag, hop)
        out = out + (a * torch.cos(angle) - b * torch.sin(angle)).sum(-1)
    return out


def puffs(phase, opening, share, shut=0.5):
    """`singer::puff`: the breath's swell within a cycle."""
    x = phase % 1.0
    inside = torch.sigmoid((opening - x) * 200)
    flow = 2 * torch.sin(math.pi * torch.clamp(x / opening, 0, 1)) ** 2
    plain = inside + shut * (1 - inside)
    return plain + share * (flow * inside - plain)


def filtered(x, gain, hop):
    """`x` through `gain` [frames, bins], the bins even from 0 to half the rate."""
    size = 2 * (gain.shape[-1] - 1)
    window = torch.hann_window(size, device=gain.device)
    spec = torch.stft(x, size, hop, window=window, return_complex=True)[:, : gain.shape[0]]
    spec = torch.cat([spec * gain.T, spec[:, -1:] * 0], 1)
    return torch.istft(spec, size, hop, window=window, length=x.shape[-1])


def white(length, rate, device, generator=None):
    """White noise of a sine's power over 24 kHz."""
    return torch.randn(length, device=device, generator=generator) * math.sqrt(0.5 * rate / 48000.0)


def render(p, rate=44100, count=None, noise=None, parts=False):
    """The sound of the numbers `p`; a frame every `rate // FRAMES` samples."""
    hop = rate // FRAMES
    if count is None:
        count = int(0.45 * rate / float(p["f0"].min()))
    phase = turns(p["f0"], rate)
    voiced = sum_harmonics(harmonics(p, count, rate), phase, hop)
    freq = torch.linspace(0, rate / 2, 513, device=phase.device)[None].clamp(min=20)
    if noise is None:
        noise = white(voiced.shape[0], rate, phase.device)
    air = filtered(noise, breath(freq, p, rate).abs() * 10 ** (p["gain"][:, None] / 20), hop)
    opening = upsample(p["open"][:, None], hop)[:, 0]
    share = upsample(p["puff"][:, None], hop)[:, 0]
    air = air * puffs(phase.float() % 1.0, opening, share)
    air = filtered(air, mouth(freq, p, rate).abs(), hop)
    return (voiced, air) if parts else voiced + air
