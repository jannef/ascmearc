"""The mouth's heavy steps in short stretches that stay in a core's own cache: the same sound, many processes at once."""
import torch
import mouth, singer

FRAMES = 96  # a stretch: about 1 MB of numbers at a time
whole_tract, whole_sum = mouth.tract, singer.sum_harmonics


def part(v, a, n):
    if isinstance(v, (tuple, list)):
        return [part(x, a, n) for x in v]
    if not torch.is_tensor(v) or not v.dim():
        return v
    if len(v) == n:
        return v[a : a + FRAMES]
    return v[:, a : a + FRAMES] if v.dim() > 1 and v.shape[1] == n else v


def tract(freq, p, rate):
    n = len(p["f0"])
    parts = [whole_tract(part(freq, a, n), {k: part(v, a, n) for k, v in p.items()}, rate) for a in range(0, n, FRAMES)]
    return torch.cat(parts)


def sum_harmonics(c, phase, hop, chunk=16):
    n = len(c)
    out = []
    for a in range(0, n, FRAMES):
        b = min(a + FRAMES, n)
        # One frame more, for the last step's end.
        more = c[a : min(b + 1, n)]
        ph = phase[a * hop : min(b + 1, n) * hop]
        out.append(whole_sum(more, ph, hop, chunk)[: (b - a) * hop])
    return torch.cat(out)


def on():
    mouth.tract, singer.sum_harmonics = tract, sum_harmonics
