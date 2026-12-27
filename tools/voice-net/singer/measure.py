"""What is measured in a recording: its pitch, cycle by cycle true, and the strength and phase of
every partial, by least squares; what the partials leave over is the noise."""
import math

import torch

from singer import FRAMES, sum_harmonics, turns, upsample

RATE = 44100
HOP = RATE // FRAMES


def frames(x, size, hop=HOP):
    """[count, size] pieces centred on every hop."""
    pad = torch.nn.functional.pad(x, (size // 2, size))
    return pad.unfold(0, size, hop)[: math.ceil(x.shape[0] / hop)]


def yin(x, low=60.0, high=1300.0, size=2048):
    """A first pitch: YIN's difference function (de Cheveigne and Kawahara, JASA 111(4), 2002), and
    the smoothest way through its valleys. Hertz, and how unlike itself the sound is (0 to 1)."""
    longest = int(RATE / low)
    pieces = frames(x, size + longest)
    head = pieces[:, :size]
    n = 2 ** math.ceil(math.log2(size + longest + size))
    cross = torch.fft.irfft(torch.fft.rfft(pieces, n) * torch.fft.rfft(head, n).conj(), n)[:, :longest]
    power = torch.cumsum(torch.nn.functional.pad(pieces.double() ** 2, (1, 0)), -1)
    power = (power[:, size : size + longest] - power[:, :longest]).float()
    d = (power[:, :1] + power - 2 * cross).clamp(min=0)
    lag = torch.arange(longest, device=x.device)
    d = d * lag / torch.cumsum(d, -1).clamp(min=1e-9)
    d[:, 0] = 1
    shortest = int(RATE / high)
    grid = RATE / (low * 2 ** (torch.arange(0, 12 * 8 * math.log2(high / low)) / 96)).to(x.device)
    left = grid.floor().long().clamp(max=longest - 2)
    cost = torch.minimum(d[:, left], d[:, left + 1]) + 0.02 * torch.log2(grid / shortest) / 5
    steps = torch.arange(len(grid), device=x.device)
    move = ((steps[:, None] - steps[None]).abs() * 0.02).clamp(max=1.0)
    # On the processor: one small step after the other.
    cost, move = cost.cpu(), move.cpu()
    total, back = cost[0], []
    for row in cost[1:]:
        best = (total[None] + move).min(-1)
        back.append(best.indices)
        total = best.values + row
    at = [int(total.argmin())]
    for step in reversed(back):
        at.append(int(step[at[-1]]))
    at = torch.tensor(at[::-1])
    return (RATE / grid.cpu()[at]).to(x.device), cost[torch.arange(len(at)), at].to(x.device)


def smooth(x, width):
    """A Hann-weighted running mean over `width` points along the first axis."""
    window = torch.hann_window(width + 2, periodic=False, device=x.device)[1:-1].to(x.real.dtype)
    window = window / window.sum()
    y = x.reshape(x.shape[0], -1).T[:, None]
    y = torch.nn.functional.pad(y, (width // 2, (width - 1) // 2), mode="replicate")
    if y.is_complex():
        out = torch.complex(*(torch.nn.functional.conv1d(p, window[None, None]) for p in (y.real, y.imag)))
    else:
        out = torch.nn.functional.conv1d(y, window[None, None])
    return out[:, 0].T.reshape(x.shape)


def refine(x, f0, rounds=4):
    """The pitch from the partials' own phases: how each turns against the pitch found so far."""
    for _ in range(rounds):
        phase = turns(f0, RATE)[: len(x)]
        wide = int(2.0 * RATE / float(f0.median()))
        push = weight = 0
        for k in range(1, 7):
            z = torch.polar(x, (-2 * math.pi * ((phase * k) % 1)).float())
            z = smooth(z, wide)[:: HOP][: len(f0)]
            turn = torch.zeros_like(f0)
            # Centred: two frames across.
            turn[1:-1] = torch.angle(z[2:] * z[:-2].conj()) / (2 * math.pi) * FRAMES_TRUE / 2 / k
            strong = z.abs() ** 2 * k * k
            push, weight = push + strong * turn, weight + strong
        step = push / (weight + 1e-12)
        limit = 0.06 * f0
        f0 = f0 + smooth(torch.minimum(torch.maximum(step, -limit), limit), 3)
    return f0


FRAMES_TRUE = RATE / HOP


def analyse(x, f0, count, span=0.03):
    """Complex amplitudes [frames, count] (against `turns(f0)`), by least squares under a window."""
    size = int(span * RATE) // 2 * 2
    phase = turns(f0, RATE)[: len(x)]
    phase = torch.nn.functional.pad(phase, (0, len(x) - len(phase)))
    window = torch.hann_window(size, device=x.device)
    pieces, angles = frames(x, size), frames(phase, size)
    out = []
    n = torch.arange(1, count + 1, device=x.device)
    for piece, angle in zip(pieces.split(64), angles.split(64)):
        a = (2 * math.pi * ((angle[..., None] * n) % 1)).float()
        base = torch.cat([torch.cos(a), -torch.sin(a)], -1) * window[:, None]
        gram = base.transpose(1, 2) @ base
        gram = gram + 1e-3 * window.square().sum() * torch.eye(2 * count, device=x.device)
        fit = torch.linalg.solve(gram, (base.transpose(1, 2) @ (piece * window)[..., None]))[..., 0]
        out.append(torch.complex(fit[:, :count], fit[:, count:]))
    return torch.cat(out)[: len(f0)]


def split(x, f0, count):
    """The partials' amplitudes, their sound, and what is left."""
    c = analyse(x, f0, count)
    top = torch.arange(1, count + 1, device=x.device) * f0[:, None]
    c = c * (top < 0.46 * RATE)
    tone = sum_harmonics(c, turns(f0, RATE), HOP)[: len(x)]
    return c, tone, x[: len(tone)] - tone


def mel_bands(size, count, low=60.0, high=16000.0, device="cpu"):
    """[bins, bands] triangles even on the mel scale."""
    mel = lambda f: math.log(1 + f / 700)
    at = (torch.log(1 + torch.linspace(0, RATE / 2, size // 2 + 1) / 700) - mel(low)) / (
        (mel(high) - mel(low)) / (count + 1))
    return (1 - (at[:, None] - torch.arange(1, count + 1)).abs()).clamp(min=0).to(device)


def bands(x, count=40, size=1024):
    """dB of mel bands [frames, count]."""
    window = torch.hann_window(size, device=x.device)
    power = torch.stft(x, size, HOP, window=window, return_complex=True).abs() ** 2 / (window ** 2).sum()
    return 10 * torch.log10(power.T @ mel_bands(size, count, device=x.device) + 1e-12)


SCRATCH = (200, 1000, 2500, 4000, 5500, 8000, 13000)


def scratch(x):
    """How much of each band (dB) is no partial, where the sound is loud and its pitch stands still:
    breath, and what a chance from cycle to cycle makes of the partials."""
    f0 = refine(x, yin(x)[0])
    _, tone, rest = split(x, f0, int(14500 / float(f0.median())))
    window = torch.hann_window(2048, device=x.device)
    of = lambda y: torch.stft(y[: len(tone)], 2048, HOP, window=window, return_complex=True).abs()[:, : len(f0)] ** 2
    whole, noise = of(x), of(rest)
    loud = 10 * torch.log10(whole.sum(0) + 1e-9)
    slope = torch.zeros_like(f0)
    slope[1:-1] = (1200 * torch.log2(f0[2:] / f0[:-2])).abs() / 2
    still = (loud > loud.max() - 12) & (slope < 4)
    at = torch.linspace(0, RATE / 2, 1025, device=x.device)
    out = []
    for low, high in zip(SCRATCH, SCRATCH[1:]):
        inside = (at >= low) & (at < high)
        out.append(round(float(10 * torch.log10(noise[inside][:, still].sum() / whole[inside][:, still].sum())), 1))
    return out
