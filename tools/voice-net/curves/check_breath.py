"""Does `breath.py` sing true, and as loud as asked? Fails if not.

    check_breath.py             the loudness and the choice, on made-up curves
    check_breath.py RUN         and with the performer: short and long breaths, soft and loud
"""

import sys

import numpy as np

from breath import BRIGHT, at_loudness, breath, stray
from judge import open_net
from phrases import FLOOR, LEAD, STEP, TAIL, Phrase, knows
from sing import blend

SHOUT = [(0, 15, 57), (15, 30, 53), (30, 60, 47)]  # "Hei-a-ho!"
LINE = [(0, 60, 57), (60, 90, 59), (90, 180, 60), (180, 240, 57), (240, 380, 55)]


def phrase(notes, manner="slow_forte"):
    notes = np.array(notes, float) + [LEAD, LEAD, 0]
    length = (int(notes[-1, 1]) + TAIL) // STEP * STEP
    return Phrase("", "", "", 0, notes, *knows(notes, length, "ah", manner), None)


def middle(p, x):
    t = np.arange(len(x)) * STEP + (STEP - 1) / 2
    return np.median(x[(t >= p.notes[0, 0]) & (t < p.notes[-1, 1]), 1:], 0)


def made_up():
    p = phrase(SHOUT)
    x = np.stack([p.now, np.linspace(-12, -2, len(p.now)), np.full(len(p.now), 1.5)], 1)
    assert stray(p.notes, x) < 0.01
    for loud in (0.0, -7.0, 2.5):
        y = at_loudness(p.notes, x, loud)
        assert np.allclose(middle(p, y), [loud, BRIGHT * loud])
        assert np.allclose(np.diff(y[:, 1]), np.diff(x[:, 1])), "the shape inside the breath has changed"
    x[:3, 1] = FLOOR
    assert (at_loudness(p.notes, x, 6.0)[:3, 1] == FLOOR).all(), "silence was made louder"
    x[:, 0] += 1.5
    assert abs(stray(p.notes, x) - 3 * 1.0) < 0.01, "three notes, each a semitone past what is free"


def performed(run):
    p, long = phrase(SHOUT), phrase(LINE)
    net = open_net(run, p.score.shape[1], "cpu")
    who = blend(net, "m1+m2+m11")
    off = lambda p, x: [abs(np.median(x[int(a / 2 + 0.175 * (b - a)) : int(a / 2 + 0.4 * (b - a)) + 1, 0]) - k) for a, b, k in p.notes]
    each = {n: np.array([off(p, breath(net, p, who, 50 * s, draws=n)) for s in range(40)])[:, :2] for n in (1, 16)}
    share = {n: (e > 0.5).mean() for n, e in each.items()}
    print(f"notes of 0.15 s over 50 cents off: {100 * share[1]:.0f} % of one draw, {100 * share[16]:.0f} % of sixteen")
    assert share[16] <= 0.26 and (each[16] > 1).mean() <= 0.05, "falser than real men on fast scales"
    for loud in (0.0, -7.0):
        a, b = (middle(q, breath(net, q, who, 3, loud))[0] for q in (p, long))
        assert abs(a - loud) < 0.01 and abs(b - loud) < 0.01
    assert np.array_equal(breath(net, p, who, 5), breath(net, p, who, 5)), "one seed, two songs"


if __name__ == "__main__":
    made_up()
    if len(sys.argv) > 1:
        performed(sys.argv[1])
    print("sung true, and as loud as asked")
