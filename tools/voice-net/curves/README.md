# The performer: a score sung as curves

A small network that gives a synthetic singer the living pitch, loudness, and brightness of a performance
from what a score knows (#4391, step A). It runs at development time only.

Results, with dates, are added below as they come. How to run it:

```
python3 -m venv venv && venv/bin/pip install torch numpy scipy      # BSD-3-Clause, BSD, BSD
venv/bin/python split.py MATERIAL MANIFESTS shared-features/split.csv
venv/bin/python measure.py MATERIAL shared-features/split.csv shared-features/curves
venv/bin/python align.py shared-features/split.csv shared-features
```

MATERIAL holds `vocalset/` (<https://zenodo.org/records/1442513>, CC BY 4.0, unpacked); MANIFESTS is the
folder with `woglinde.csv`, `woglinde_straight.csv`, and `wellgunde.csv` of the voice search (#4384).

## What counts, fixed before the first result (2026-12-25)

**The question:** does a held-out score sung by the network move as a real singer does, nearer than the
synth's own rules make it?

- **By the movements themselves** (`moves.py`), one distribution for each: the vibrato's rate, depth, and
  start; a note's first pitch; slide time, overshoot, and the small move the other way before a step; the
  dip in level at a join; slow drift of pitch, level, and brightness, and their movement at the vibrato's speed. The distance of two
  distributions is the area between them over the real takes' own spread. Compared with the real test takes:
  the synth's rules (a), the network (b), and other real takes of the same singer (the ceiling, c). **It works
  if** the network's mean distance goes at least half the way from (a) to (c), in each of three seeds.
- **By the search's own score** (`xtask voice score`, #4384's validation part): the same patch with and
  without curves. **It works if** movement and joins gain more than the spread between the seeds, and no other
  term loses more than a tenth.
- **It does not copy:** a sung curve lies no nearer to a training take than another real take does.
- **A run ends** when its validation loss is shown to have stopped: over the last half of the run the upper end of
  the one-sided 95 % interval of its fall is under 0.005 nats a frame for each 1000 steps, at three looks in a row. Looks at the validation set are counted; the test set is measured at the end, once for each reported
  model.
- One question a run, written in the diary before it starts. Two tries in a row that bring nothing beyond the
  seeds' spread end that line.
