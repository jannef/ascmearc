"""Checks `together.py` on made-up singers: `python check_together.py`."""

import numpy as np

from together import RULES, moved, narrowed, with_others

t = np.arange(150) / 50
wave = np.sin(2 * np.pi * 5.4 * t)
x = np.stack([60 + (t > 1) * 4 + wave, -5 + wave, -10 + wave], 1)
notes = [(0, 50), (50, 150)]
assert (narrowed(x, notes, [1, 1]) == x).all(), "alone, nothing changes"
y = narrowed(x, notes, [1, 0.5])
assert (y[:53] == x[:53]).all(), "nor in the note before"
inner = slice(70, 135)
assert abs(np.std(y[inner, 0]) / np.std(x[inner, 0]) - 0.5) < 0.05, "half the vibrato"
assert abs(np.mean(y[inner, 0]) - np.mean(x[inner, 0])) < 0.03, "about the same middle"

one = [[(1.0, 2.0, 60, "a"), (2.0, 3.0, 62, "b")], [(8.0, 9.0, 60, "c")]]
other = [(1.0, 2.0, 55), (2.0, 3.0, 55)]
assert moved(one, [], np.random.default_rng(1)) == one, "alone, the score stays"
sung = [moved(one, other, np.random.default_rng(k)) for k in range(500)]
assert all(s[1] == one[1] for s in sung) and all(s[0][0][1] == s[0][1][0] for s in sung), "what nobody shares stays; notes stay tied"
for kind, got in (("entry", [s[0][0][0] - 1 for s in sung]), ("change", [s[0][1][0] - 2 for s in sung]), ("release", [s[0][1][1] - 3 for s in sung])):
    assert 0.8 < np.std(got) / RULES["spread"][kind] < 1.1, kind
assert with_others(one[0][0], other) and not with_others(one[1][0], other)
print("together: all checks hold")
