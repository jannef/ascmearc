"""The truest of the draws, picked every few notes and not once for a whole breath (README, "Picked in stretches").

In a line without a rest every one of four draws has a wrong note somewhere, and the pick can only take the least bad. Here the four go on from the one that was picked last, at the first note that begins after `most` more;
the work is the same, and a breath of up to that many notes comes out bit by bit as before.
"""

import numpy as np
import torch
from net import FAR
from phrases import STEP

EVERY = 8  # notes; set before anything was counted, no other was tried


def cuts(notes, steps, most):
    """The steps at which a stretch begins: the first within its note."""
    at = [int(np.ceil((notes[i, 0] - (STEP - 1) / 2) / STEP)) for i in range(most, len(notes), most)]
    return [0, *(a for a in at if 0 < a < steps), steps]


@torch.no_grad()
def sing(net, p, draws, seed, who, cost, most=EVERY):
    """The curves of the breath `p`; `cost`: of some notes and the curves up to their end, the lower the truer (`group.true`)."""
    net.eval()
    score, now = torch.tensor(p.score)[None].expand(draws, -1, -1), torch.tensor(p.now)[None].expand(draws, -1)
    who = who.expand(draws, -1)
    dice = torch.Generator().manual_seed(seed)
    a = torch.stack([now[:, 0], torch.full_like(now[:, 0], -30.0), torch.zeros_like(now[:, 0])], -1)
    b, c, state, out = a, a, None, []
    reach = lambda x: torch.nn.functional.max_pool1d(x[:, None], 51, 1, 25)[:, 0]
    high, low = reach(now) + FAR, -reach(-now) - FAR
    edges = cuts(p.notes, len(p.now), most)
    for k, (start, stop) in enumerate(zip(edges, edges[1:])):
        for t in range(start, stop):
            x, state = net(score[:, t : t + 1], who[:, None], net.heard(a, (b, c), now[:, t])[:, None], state)
            new = a + net.draw(x[:, 0], dice, 1.0) * net.moves
            new = torch.stack([new[:, 0].clamp(low[:, t], high[:, t]), new[:, 1].clamp(-30, 12), new[:, 2].clamp(-25, 25)], -1)
            a, b, c = new, a, b
            out.append(new)
        so_far = torch.stack(out, 1)
        here = p.notes[k * most : (k + 1) * most] if stop < len(p.now) else p.notes[k * most :]
        best = min(range(draws), key=lambda d: cost(here, so_far[d].numpy()))
        a, b, c = (v[best : best + 1].expand(draws, -1).clone() for v in (a, b, c))
        state = state[:, best : best + 1].expand(-1, draws, -1).contiguous()
        out = list(so_far[best : best + 1].expand(draws, -1, -1).unbind(1))
    return torch.stack(out, 1)[0].numpy()
