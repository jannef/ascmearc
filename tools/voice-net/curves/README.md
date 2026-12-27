# The performer: a score sung as curves

A small network that gives a synthetic singer the living pitch, loudness, and brightness of a performance
from what a score knows (#4391, step A). It runs at development time only.

How to run it (results with dates below; the format of all files: `../FORMAT.md`):

```
python3 -m venv venv && venv/bin/pip install torch numpy scipy      # BSD-3-Clause, BSD, BSD
venv/bin/python measure.py MATERIAL shared-features/split.csv shared-features/curves
venv/bin/python align.py shared-features/split.csv shared-features
venv/bin/python train.py shared-features runs/small-1 --seed 1          # about 5 minutes, 0.7 GB of the card
venv/bin/python judge.py shared-features val runs/small-1 --only f      # how it moves, beside real takes
cargo build --release -p xtask                                          # the synth, for the rest
venv/bin/python sound.py XTASK singers.toml:woglinde shared-features val out/small-1 --curves runs/small-1
venv/bin/python judge.py shared-features val --only f --also net=out/small-1
venv/bin/python demo.py XTASK singers.toml:woglinde shared-features 'TAKE#2-4' out NAME --run runs/small-1
```

`excerpts.py` cuts performances for the search's score (`xtask voice score CONFIG PART MATERIAL --curves FOLDER
PATCH`); `copies.py` asks whether it repeats its lessons. singers.toml is `crates/ascmearc-synth/tests/`'s.

MATERIAL is the folder with the recordings, which are not in the repository; `split.csv` says what each may be used for,
and gives a take of the voice search (#4384) the part it had there.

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
arpeggios. Three songs are among the lessons, sung by others than f6. Three seeds ended by the rule after about 17,000 steps, at 1.271 to 1.278 nats a step.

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

## A richer network (2026-12-26)

`train.py --hidden 256 --layers 3 --drop 0.25`: 1,224,032 weights, about 9 minutes and 10,600 steps on one graphics
card, 53 looks at validation, ended by `stopped()`. Three seeds of each, on validation, women, after the pitch before
a note's coming was taken out of the lessons:

| | small, 219,872 weights | richer |
|---|---|---|
| loss, nats a step | 1.259, 1.245, 1.248 | 1.206, 1.209, 1.208 |
| mean distance of the movement, curves | 0.150, 0.128, 0.136 | 0.126, 0.137, 0.145 |
| the same, through the synth | 0.204, 0.193, 0.202 | 0.163, 0.165, 0.179 |

Other real takes have 0.126. The richer one is used from here on (seed 1). The test part was opened once, for the
small network's first three runs; the richer one has no test figures.

The ends of breaths: from 3 to 20 dB under the last note a real take falls in 70 ms, the richer network in 65, 75, and
65, and through the synth in 80 to 85. (Sung vowels; no word's end was measured.)

The weights stay on the training machine. MD5 of `best.pt`, seeds 1 to 3: 44a28b6dc81c1d43baf51f2fbe65e8d3,
c5527853b8d3f463b9f351b65d22acbd, 159d412984efd66d6416218dbb2d9779. The same command makes weights as good; whether
it makes the same ones to the bit was not tried.

## Men (2026-12-26)

With no new training, on validation takes, men beside women (`judge.py --only m`, `--only f`; the hybrid's `plain` on the
takes' own curves):

| | men | women |
|---|---|---|
| movement, richer network, three seeds | 0.131, 0.124, 0.118 | 0.126, 0.137, 0.145 |
| the same of other real takes | 0.129 | 0.126 |
| `plain`: dB off a band, the middle over takes | 2.6 | 2.4 |
| the same, 2.4 to 3.6 kHz | 2.1 | 1.5 |
| `plain`: noise between the partials against the take, 0.2 to 1.2 kHz | -9.0 dB | -5.6 dB |
| the same, 1.2 to 3 kHz | -3.7 dB | -6.6 dB |

The rows of `plain` were first measured with the hybrid's level 25.84 dB too high (4.3 and 4.1 dB off a band); these are
with its commit dc416901e.

- The pulse's tilt stands at its hardest in about nine tenths of the men's frames; its open share and roundness come
  near their bounds on low notes only. A pressed voice needs a pulse that closes harder.
- More `level` alone adds no ring (from -6 to +12 dB a tenor blend's falls by 3 dB); brightness has to go with it.
- The tenors have 396 s of lessons from E4 up, 68 s from F sharp 4, and none from G sharp 4.

## Notes a little flat (2026-12-26)

The mean pitch of a note's middle (35 to 80 % of its length, notes of 0.3 s or more) less the written, in cents, the
take's tuning taken out; validation takes, the performer on the same scores (three networks, four draws each):

| | real | performer |
|---|---|---|
| last note of a breath | -10.3 | -9.1 |
| all other notes | -0.5 | -0.3 |
| spread (half of the 16 to 84 % range), all notes | 20.0 | 19.2 |

So a last note that sinks is what these singers do, and it is left so. One draw can still be well off: of a line with
seven long notes, 30 % of draws have all within 40 cents. For a song, sing some draws and take the first that passes.
Falls of an octave are rare in the lessons (24 notes) and stray most, in real takes too.

## The noise condition, mended (2026-12-26)

`../scratch.py` had a pitch floor of 130 Hz and so misheard low men; now 75. `scratch(path, notes)` reads held notes (`held`) and
the first 100 ms after a change of note (`change`) apart; `../scratch_check.py` tries it on 108 made-up voices with known noise.
A network's figure: its sound less the recording it sings, on 456 training takes; the middle of a singer's takes, then of the
singers, then of three draws. The bound: how far one real singer lies from the others of their sex, as 9 of 10 keep. dB:

| 200-1200, 1200-3000, 3000-6000, 6000-12000 Hz | held | change |
|---|---|---|
| women, bound | 4.1 4.3 4.0 4.0 | 4.0 5.8 4.1 4.6 |
| free-e4-rest | +0.8 +2.6 +1.5 +1.7 | -1.5 0.0 -0.4 +0.5 |
| plain-weia-8000 | -4.0 -5.2 -3.1 -1.9 | -6.0 -7.4 -5.7 -3.5 |
| men, bound | 9.5 5.6 4.9 4.4 | 6.2 4.8 4.8 3.3 |
| free-e4-rest | -0.9 +0.3 +0.4 +1.8 | -6.0 -2.2 -1.6 +1.3 |
| plain-weia-8000 | -11.0 -6.4 -4.4 -3.2 | -11.6 -7.7 -7.3 -3.5 |

Of eleven networks three pass: free-e4-rest, free-e1, and plain-m3 with its breath 2.5 dB down (the last two fail for their
jumps). Two outlying men make the men's first bound wide; half of the men keep 1.1 there and 2.4 after a change. After a change
of note the recordings' gaps fill by more than their pitch explains (5 to 8 dB fuller than ours, each window with its own best pitch curve).

**The men are not solved.** free-e4-rest passes by 0.2 dB at one place (-6.0 against 6.2), and that bound is wide because of those two men.

**Withdrawn: the echo.** A room of 0.3 s at -22 dB under 1200 Hz had seemed the best reason for the fuller gaps. 370 endings of breaths die away faster
than it would let them, and differ by 4 to 7 dB from singer to singer, where one room would allow 3. Nothing is taken off the comparison for it.

## Short breaths, short notes (2026-12-26)

- Breaths of 0.6 to 1.2 s: real men sing them as loud as the others, the performer 5 dB softer. The lessons have few (40 of
  the men's 1533 under 1.2 s), and nothing in the score tells it a loudness.
- Notes from 0.2 s on are as true as real ones. Those of 0.15 s at a breath's beginning, before a leap, are not (56 cents
  off; real men on fast scales 24): no lesson has them. The best of 16 draws has 21.
- Its glides are as quick as real ones on sung vowels (within a fifth of the step 20 ms from the middle of the glide; they 10). When in a
  consonant the pitch should move is another matter, measured in `../words`.

**The mend, no training** (`breath.py`; `check_breath.py RUN` tests it):

- **The truest of 16 draws**, by how far its notes stray beyond 50 cents. Of notes of 0.1 to 0.2 s, over a song and a scene, 3 % are then over
  50 cents off, none over 100; of one draw 43 and 14 %; real men on fast scales 21 and 2 %. Four draws keep the criterion (26 and 5 %) with 16
  and 1 %; two miss it. Three short notes in a leap ("Hei-a-ho!") need more: 42 % with four, 10 with sixteen. Long notes grow no steadier than life.
- **The breath's middle loudness is what the score asks**, 0 if nothing, and its brightness follows. Printed signs in dB: `dynamics.toml`.
  *Two points of its criterion were missed, in the sound:* marks of +6, +6, +6, -8 dB came out as +5.3, +6.3, +3.9, -8.2 (1 dB was allowed), and
  with no mark breaths under 1.3 s lay 3.4 dB over the others (1.5 allowed). The curves are right. An open vowel is louder than a closed one, as
  in the lessons, and the short breaths were shouts on open ones; that is left as it is.
- **Live** (`../live/src/performer.rs`): 1.3 % of a thread of an M5, the same bits on ARM, x86-64 and wasm.

## Singing together (2026-12-26)

Each of our singers sings alone, however many there are. Twelve students of singing in one room, each with a microphone, were
measured (nothing learned from them), and ours on the same notes. They are a small choir, not soloists.

| | the choir | ours, each alone |
|---|---|---|
| vibrato, half width, notes from 0.8 s | 18-21 cents | **102 cents** |
| the interval between two singers wanders inside a held chord | 28 cents | **94-104 cents** |
| a singer from the section's middle: entries, changes, releases | 23, 20, 30 ms | **10, 10, 0 ms** |
| two of a section on one note, held | 15 cents apart | 19 cents |
| a held chord from the tempered one | 20-23 cents | **14 cents** |
| vibratos in step | no | no |

- **Nobody tunes to the others.** After an entry a singer moves by 0.04 of the neighbour's error, and by 0.02 of the neighbour's
  in another take. They mend their own error in 0.2 to 0.3 s, as ours do. So there is no pull towards the chord, and no just
  intonation: ours are truer than they are already.
- **The cue** (`together.py`, numbers in `together.toml`, their one place; a cue for good since 27.12., no rule to be trained away): on notes sung with others half of the vibrato is left for a trio, a
  fifth for a choir, and moments shared with another singer are drawn from a spread, on the score, so that words go along.
- **A fifth is measured, a half is chosen**: at a fifth ours have the choir's vibrato (19 cents) and its wandering (24-28). We have no
  measure of three soloists; professional sopranos alone are published at 71 cents, so our lessons' vibrato is wide even for one.
  The half stays, by the owner's ear (2026-12-26, the trio after the rule): "this starts to be very good, i would believe if someone told me it is a recording".
- **Tried on a trio of the Rhinemaidens**, criterion written before: vibrato 102 -> 50 cents (40-60 asked), wandering 100 -> 54 (a third less
  asked), two maids 40 ms apart at shared moments (40-65 asked; trained duos are published at 52-56). A step takes 50 -> 60 ms.
  One narrow miss: a held note's middle moves by 5.6 cents at nine of ten, where 5 were allowed.
- `../words/words.py` and `../singer/sung_words.py` take the others' scores with `--with B.txt,C.txt` (`--among choir` for a choir). Without
  them a singer is bit for bit as before. Not in the Rust trial. `check_together.py` tests the rule.
