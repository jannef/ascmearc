# The performer: a score sung as curves

A small network that gives a synthetic singer the living pitch, loudness, and brightness of a performance
from what a score knows (#4391, step A). It runs at development time only.

How to run it (results with dates below; the format of all files: `../FORMAT.md`):

```
python3 -m venv venv && venv/bin/pip install torch numpy scipy      # BSD-3-Clause, BSD, BSD
venv/bin/python split.py MATERIAL MANIFESTS shared-features/split.csv
venv/bin/python measure.py MATERIAL shared-features/split.csv shared-features/curves
venv/bin/python align.py shared-features/split.csv shared-features
venv/bin/python train.py shared-features runs/small-1 --seed 1          # about 5 minutes, 0.7 GB of the card
venv/bin/python judge.py shared-features val runs/small-1 --only f      # how it moves, beside real takes
cargo build --release -p xtask                                          # the synth, for the rest
venv/bin/python sound.py XTASK singers.toml:woglinde shared-features val out/small-1 --curves runs/small-1
venv/bin/python judge.py shared-features val --only f --also net=out/small-1
venv/bin/python demo.py XTASK singers.toml:woglinde shared-features 'f9_dona_vibrato#2-4' out NAME --run runs/small-1
```

`excerpts.py` cuts performances for the search's score (`xtask voice score CONFIG PART MATERIAL --curves FOLDER
PATCH`); `copies.py` asks whether it repeats its lessons. singers.toml is `crates/ascmearc-synth/tests/`'s.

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

## Results

**2026-12-26, the first proof.** Two recurrent layers of 128 (219,872 weights) that draw each 50th of a second's
move from a mixture of eight Gaussians. Learned from 1857 takes (261 minutes) of 20 singers; 193 takes (24
minutes) said when to stop, 272 (37 minutes) were kept for the end. Of 2602 usable takes 280 did not align, mostly fast
arpeggios. The songs "Caro mio ben", "Dona nobis pacem", and "Row, row, row your boat" are among the lessons,
sung by others than f6. Three seeds ended by the rule after about 17,000 steps, at 1.271 to 1.278 nats a step.

Mean distance over the 14 measures, 155 held-out takes of women, through the synth (0 is the same):

| Woglinde A, her own rules | the search's singer | the network, three seeds | other real takes | the takes' own curves |
|---|---|---|---|---|
| 1.258 | 0.534 | 0.164, 0.169, 0.184 | 0.200 | 0.079 |

The search's singer has one manner where the takes have ten, which costs her part of her distance. The search's
score, on its validation excerpts:

| | movement | joins | cycles | score |
|---|---|---|---|---|
| Woglinde A | 2.89 | 2.74 | 1.55 | 2.231 |
| with the network, three seeds | 1.22, 0.94, 1.07 | 1.24, 1.18, 1.39 | 2.00, 1.67, 1.77 | 1.637, 1.469, 1.557 |
| with the takes' own curves | 0.53 | 0.70 | 1.66 | 1.258 |
| real takes, one against another | 1.84 | 1.01 | 1.08 | 1.362 |
| the search's singer | 1.12 | 0.89 | 1.08 | 1.375 |
| the same with the network | 1.28, 1.16, 1.27 | 1.52, 1.34, 1.47 | 1.56, 1.27, 1.45 | 1.625, 1.509, 1.609 |
| the same with the takes' own curves | 0.82 | 0.95 | 1.19 | 1.319 |

- It moves like real singers by the first criterion, in every seed. The second is met but for *cycles*, which grew by
  more than a tenth in two seeds of three.
- **On the singer already fitted to that score it brings nothing by that score**: a drawn performance differs from
  the one take it is laid beside as another real take would, and a typical one less. Its joins are weaker than hers.
- Four more draws of one seed scored 1.42 to 1.55: the dice matter as much as the seed.
- It does not copy: a second of its held notes lies as far from the nearest lesson (0.40 of its own movement) as a real
  held-out one does (0.42).
- Finishing on one singer (f6, 7 minutes) gained nothing beyond the seeds' spread, and learns by heart after 400
  steps. A voice for use is a blend of singers in any case (`demo.py --who`).
- Weakest: a note's first pitch strays about twice as far as real ones (0.52 to 0.62 of a spread).
- Not heard yet by the owner; none of this says how it sounds.

## The scratch (2026-12-26)

Heard by the owner: the network's phrase on Woglinde A is "like very old vinyl", on the searched singer worse. One
part taken away at a time (`demo.py --use`, `--smooth`, patches with one number changed; `../scratch.py` measures):

| Woglinde A, the same draw | noise between the partials, 3 to 6 kHz | flicker at 15 to 60 Hz, 3 to 6 kHz |
|---|---|---|
| as heard | -17.8 dB | 0.62 dB |
| without `life.jitter` | -32.5 dB | 0.61 dB |
| without `life.shimmer` | -17.9 dB | 0.60 dB |
| without both | -39.8 dB | 0.60 dB |
| without `life.puff` | -17.8 dB | 0.62 dB |
| curves smoothed at 12 Hz | -17.8 dB | 0.24 dB |

The amount is not the fault: real voices have as much. Its kind is: a real voice's noise is breath, which moves each
partial by itself, and `jitter` moves them all together (`shared` in `scratch.py`, 0 to 1). With jitter 0, shimmer
0.01, puff 0.8, and breath at -18 dB (searched singer: -22) around 700 Hz that is gone. Heard by the owner: Woglinde A
"does sound better"; on the searched singer it "did not work as well". What is left in him is his balance (`above`:
dB of 4.5 to 14 kHz over 2.5 to 4.5 kHz): the search had taken his `ring` away (-23.8 dB) and left the treble bare.

| | `shared` | `above` |
|---|---|---|
| two real takes | 0.10, 0.09 | -14.1, -12.3 |
| the hybrid singer's phrase that was liked | 0.08 | -12.0 |
| Woglinde A, two draws; mended | 0.44, 0.95; 0.07 | -18.4 |
| the searched singer; mended | 0.84; 0.05 | -2.2 |
| the same with `ring` 2 (not yet heard) | 0.06 | -15.2 |

Of 17 of his numbers and parts changed one at a time only `ring` brought `above` to a real take's.
