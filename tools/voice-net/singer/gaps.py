"""The noise judged by itself: what lies between the partials of a held low note, read along its pitch.

The common distance (`hybrid.distance`) asks a low note for 3 to 10 dB too much noise: in its short windows several partials fall together and beat by their phases, which no
network is told, and noise hides that (README.md, "Men's low notes"). Sixteen cycles of a sound laid along its own pitch keep the partials apart whatever their phases, so between
them stands noise alone. There the noise learns from this measure, and the common distance teaches only the rest (`held`: where).
"""
import torch
from torch.utils.checkpoint import checkpoint

from measure import HOP, RATE

LOW = 350.0  # Hz: over it the common distance asks for at most 1 dB too much
CYCLES = 16  # in a window
STILL = 1.6  # semitones within a window: more is a change of note
EDGES = [35, 200, 400, 800, 1200, 1900, 3000, 4500, 6500, 9000]  # Hz; the first is 60 for all but the lowest notes (`between`)
FINE = 4  # so many times finer the sound is laid before it is read between its samples


def held(f0, voiced, low=LOW):
    """[B, frames]: whether the frame lies in the middle of 16 cycles of one held note under `low`."""
    key = 12 * torch.log2(f0.clamp(min=20))
    out = (voiced > 0.5) & (f0 < low)
    most = lambda x, reach: torch.nn.functional.max_pool1d(x[:, None], 2 * reach + 1, 1, reach)[:, 0]
    under = 0.0
    for floor, part in ((40.0, 60.0), (60.0, 100.0), (100.0, 175.0), (175.0, 1e9)):  # half a window's frames, for the lowest note of each kind
        reach = int(CYCLES / 2 / floor * RATE / HOP)
        good = (most(key, reach) + most(-key, reach) <= STILL) & (most(1 - voiced, reach) < 0.5)
        out = out & (good | (f0 < under) | (f0 >= part))
        under = part
    return out


def shares(here, size):
    """[B, frames, bins]: 1 where the noise learns here and not from the common distance."""
    low = torch.linspace(0, RATE / 2, size // 2 + 1, device=here.device) < EDGES[-1]
    return (here[..., None] & low).float()


def finer(x):
    n = x.shape[-1]
    return torch.fft.irfft(torch.fft.rfft(x) * FINE, n * FINE)


def places(f0, here):
    """For one sound: [windows, samples] places in the finer sound, and each window's pitch; only windows whose middle is `here`."""
    n = len(f0) * HOP
    at = (torch.arange(n, device=f0.device, dtype=torch.float64)) / HOP
    low = at.long().clamp(max=len(f0) - 2)
    f = f0.double()
    each = f[low] + (f[low + 1] - f[low]) * (at - low).clamp(max=1)
    turns = torch.cumsum(each / RATE, 0)
    last = float(turns[-1])
    first = torch.arange(0, max(last - CYCLES - 1, 0), CYCLES / 4, device=f0.device, dtype=torch.float64) + 0.5
    middle = torch.searchsorted(turns, first + CYCLES / 2).clamp(max=n - 1)
    first = first[here[(middle // HOP).clamp(max=len(here) - 1)]]
    if not len(first):
        return None, None
    pitch = each[torch.searchsorted(turns, first + CYCLES / 2).clamp(max=n - 1)]
    points = 128  # samples a cycle, so many that the lowest note's hold what is under the last edge
    while 0.45 * points * float(pitch.min()) < EDGES[-1] and points < 512:
        points *= 2
    want = first[:, None] + torch.arange(CYCLES * points, device=f0.device) / points
    k = torch.searchsorted(turns, want.reshape(-1)).clamp(1, n - 1)
    share = (want.reshape(-1) - turns[k - 1]) / (turns[k] - turns[k - 1])
    return ((k - 1 + share) * FINE).view(want.shape), pitch


def between(x, at, pitch):
    """[windows, bands] of one sound, the natural logarithm of the amplitude between the partials; and which bands have any."""
    y, points = finer(x), at.shape[1] // CYCLES
    low = at.long().clamp(0, len(y) - 2)
    y = y[low] + (y[low + 1] - y[low]) * (at - low).float()
    power = torch.fft.rfft(y * torch.hann_window(CYCLES * points, device=x.device)).abs().square() * (256 / points) ** 2
    bins = torch.arange(power.shape[1], device=x.device)
    near = bins % CYCLES
    gap = (near >= CYCLES // 4) & (near <= 3 * CYCLES // 4) & (bins < CYCLES * points * 0.45)
    hertz = bins[None] / CYCLES * pitch[:, None].float()
    band = torch.bucketize(hertz, torch.tensor(EDGES, device=x.device, dtype=torch.float32)) - 1
    gap = gap[None] & (hertz >= (0.7 * pitch[:, None].float()).clamp(max=60.0))  # under the notes lies the room's rumble
    band = torch.where(gap & (band >= 0) & (band < len(EDGES) - 1), band, len(EDGES) - 1)
    sums = power.new_zeros(len(power), len(EDGES)).scatter_add(1, band, power)
    many = power.new_zeros(len(power), len(EDGES)).scatter_add(1, band, torch.ones_like(power))
    return 0.5 * torch.log(sums[:, :-1] / many[:, :-1].clamp(min=1) + 1e-6), many[:, :-1] >= 4


def partials(x, at, pitch, many=8):
    """[windows, many] of one sound, the natural logarithm of its first partials' amplitudes; all of them count. The common distance hardly hears them under a low note: in
    its longest window the first partial of 80 Hz is 7 of 2049 places, and 20 dB too little of it cost 1.3 in 100 (../brass/README.md)."""
    y, points = finer(x), at.shape[1] // CYCLES
    low = at.long().clamp(0, len(y) - 2)
    y = y[low] + (y[low + 1] - y[low]) * (at - low).float()
    power = torch.fft.rfft(y * torch.hann_window(CYCLES * points, device=x.device)).abs().square() * (256 / points) ** 2
    near = CYCLES * torch.arange(1, many + 1, device=x.device)[:, None] + torch.arange(-3, 4, device=x.device)
    out = 0.5 * torch.log(power[:, near].sum(-1) + 1e-6)
    return out, torch.ones_like(out, dtype=torch.bool)


def apart(ours, real, other, f0, here, own=1.0, read=between):
    """The energy distance between the noises (or what else `read` reads) of two draws of ours and the real one: least where all three are alike. All [B, samples]; `own` as in `hybrid.distance`."""
    total, count = 0, 0
    for a, b, c, f, h in zip(ours, real, other, f0, here):
        with torch.no_grad():
            at, pitch = places(f, h)
        if at is None:
            continue
        a, c = (checkpoint(read, x, at, pitch, use_reentrant=False)[0] for x in (a, c))  # its many numbers are made again on the way back, not kept
        with torch.no_grad():
            b, some = read(b, at, pitch)
        total = total + (((a - b).abs() + (c - b).abs() - own * (a - c).abs()) * some).sum()
        count = count + int(some.sum())
    return total / max(count, 1)
