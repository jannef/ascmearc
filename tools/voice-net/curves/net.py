"""The performer: two recurrent layers that draw each 50th of a second's move of pitch, loudness, and
brightness from a mixture of Gaussians, knowing the score and what was sung so far."""

import math

import torch
from torch import nn

from phrases import FAR, SINGERS

MOVES = (0.35, 1.6, 1.5)  # a usual move in a step: semitones, dB, dB
HEARD = 9


class Performer(nn.Module):
    def __init__(self, score, hidden=128, layers=2, mix=8, drop=0.1, who=8):
        super().__init__()
        self.mix = mix
        self.who = nn.Embedding(len(SINGERS), who)
        nn.init.normal_(self.who.weight, std=0.3)
        self.enter = nn.Linear(score + who + HEARD, hidden)
        self.rnn = nn.GRU(hidden, hidden, layers, batch_first=True, dropout=drop if layers > 1 else 0)
        self.drop = nn.Dropout(drop)
        self.leave = nn.Linear(hidden + score, mix * 10)
        self.register_buffer("moves", torch.tensor(MOVES))

    def heard(self, last, before, now):
        """What it hears of itself: the step before, and the two moves to it."""
        a, b, c = last, before[0], before[1]
        off = (a[..., :1] - now[..., None]).clamp(-14, 14)
        return torch.cat([off, torch.tanh(off / 0.7), a[..., 1:] / 8, (a - b) / self.moves, ((a - 2 * b + c) / self.moves)[..., :2]], -1).clamp(-8, 8)

    def forward(self, score, who, heard, state=None):
        x = torch.cat([score, who, heard], -1)
        x, state = self.rnn(torch.tanh(self.enter(x)), state)
        return self.leave(torch.cat([self.drop(x), score], -1)), state

    def parts(self, out):
        """Each part's weight, middle, and the triangle that turns its error into plain noise."""
        out = out.unflatten(-1, (self.mix, 10))
        weight = torch.log_softmax(out[..., 0], -1)
        middle, scale, cross = out[..., 1:4], out[..., 4:7].clamp(-6, 4), out[..., 7:]
        return weight, middle, scale, cross

    def loss(self, out, move):
        """Nats a step for each step."""
        weight, middle, scale, cross = self.parts(out)
        e = move[..., None, :] - middle
        z0 = e[..., 0]
        z1 = e[..., 1] + cross[..., 0] * z0
        z2 = e[..., 2] + cross[..., 1] * z0 + cross[..., 2] * z1
        z = torch.stack([z0, z1, z2], -1) * torch.exp(-scale)
        log = -0.5 * (z**2).sum(-1) - scale.sum(-1) - 1.5 * math.log(2 * math.pi)
        return -torch.logsumexp(weight + log, -1)

    def draw(self, out, dice, heat):
        weight, middle, scale, cross = self.parts(out)
        k = torch.multinomial(torch.softmax(weight / heat, -1), 1, generator=dice)
        pick = lambda x: torch.take_along_dim(x, k[..., None], -2).squeeze(-2)
        middle, scale, cross = pick(middle), pick(scale), pick(cross)
        z = torch.randn(middle.shape, generator=dice, device=middle.device) * torch.exp(scale) * math.sqrt(heat)
        e0 = z[:, 0]
        e1 = z[:, 1] - cross[:, 0] * e0
        e2 = z[:, 2] - cross[:, 1] * e0 - cross[:, 2] * (z[:, 1])
        return middle + torch.stack([e0, e1, e2], -1)

    @torch.no_grad()
    def sing(self, score, now, who, seed, heat=1.0):
        """Curves for a batch: score (batch, step, ...), now (batch, step), who (batch, `who`)."""
        self.eval()
        dice = torch.Generator(score.device).manual_seed(seed)
        a = torch.stack([now[:, 0], torch.full_like(now[:, 0], -30.0), torch.zeros_like(now[:, 0])], -1)
        b, c, state, out = a, a, None, []
        # About one breath in a hundred would run away and not find back; no take it learned from is
        # further from the notes within half a second.
        reach = lambda x: nn.functional.max_pool1d(x[:, None], 51, 1, 25)[:, 0]
        high, low = reach(now) + FAR, -reach(-now) - FAR
        for t in range(score.shape[1]):
            heard = self.heard(a, (b, c), now[:, t])
            x, state = self(score[:, t : t + 1], who[:, None], heard[:, None], state)
            new = a + self.draw(x[:, 0], dice, heat) * self.moves
            new = torch.stack([new[:, 0].clamp(low[:, t], high[:, t]), new[:, 1].clamp(-30, 12), new[:, 2].clamp(-25, 25)], -1)
            a, b, c = new, a, b
            out.append(new)
        return torch.stack(out, 1)
