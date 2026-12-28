# The hybrid singer (#4391, step B)

A copy of our synthetic singer through which gradients flow, and networks that steer it or a freer
fork of it. For development only: nothing of this is in the game, and `crates/ascmearc-synth` is not
touched. No recording, no sound and no weights are in the repository.

## Running it

Python 3.12 or later with `torch` (BSD-3), `numpy`, `scipy` (BSD-3) and `soundfile` (BSD-3; its
library libsndfile LGPL-2.1), and a graphics card. Material: recordings of real singing, one
voice at a time, and the split and format of the performance curves beside this folder. No weights of others.

| Step | Command |
|---|---|
| 1. The copy against the Rust singer | `python check_copy.py XTASK OUT` |
| 2. It finds itself again | `python recover.py XTASK OUT` |
| 3. Today's synth fitted to one take | `python ceiling.py TAKE.wav FROM TO OUT NAME` |
| 4. All usable takes measured | `python material.py SHARED VOICE_TRAINING OUT.pt [SHARD OF]` |
| 5. A rung trained | `python train.py MATERIAL.pt OUT NAME plain\|free\|full SEED` |
| Files to listen to | `python listen.py IN.wav OUT.wav [FROM TO]` |

`XTASK` is a build of the voice trainer (`cargo xtask voice`, #4384, commit d36e9db1a). With
`score.patch` applied it has `voice resung CONFIG PART MATERIAL OURS`, which gives sound made here,
stored at the recordings' paths and seconds, the search's own score.

## Results

### 1. The copy (2026-12-25)

Criterion, written before: at least 95 % of the first 30 partials within 1 dB. 40 singers drawn at
random stood still and 40 moved (a low-pass sweep, gliding vowels, a swell), over five vowels and eight
pitches from C3 to G5.

| | Partials | Median | 95 % within | Worst |
|---|---|---|---|---|
| still | 954 | 0.01 dB | 0.08 dB | 0.32 dB |
| moving | 4,148 | 0.02 dB | 0.10 dB | 0.56 dB |

**Holds.** The breath by itself: within 0.2 dB in each band above 1 kHz, 0.5 dB from 300 Hz to 1 kHz.
Not copied: the first formant's change while the glottis is open (`lift`, `widen`), the growl, copies in
unison, chance from cycle to cycle, the DC blocker. Two mistakes were found by the check: the player
halves the power of a sound in the middle (3 dB off everywhere), and a breath swelled *after* the mouth
instead of before it is up to 4 dB off.

### 2. It finds itself (2026-12-25)

Criterion, written before: 0.5 dB, and each number that sound pins down within 5 % of its range. Six
singers of 15 numbers, 32 starts each. **Holds**: the best start ends 0.01 to 0.05 dB off, 8 to 32 of 32
starts within 0.5 dB. How far a number can move while the others make up for it, at half a dB, as a
share of its range (1 and more: the sound does not say at all):

| Loose | | Firm | |
|---|---|---|---|
| second dip's width, place | 1.5, 1.1 | formants' width | 0.15 |
| high-pass | 1.0 | ring | 0.10 |
| low-pass | 0.48 | top | 0.08 |
| first dip's width | 0.28 | first dip's place | 0.04 |
| roundness of the pulse | 0.28 | open share | 0.03 |
| second dip's depth | 0.20 | size | 0.01 |
| tilt | 0.17 | | |

### 3. The ceiling of today's synth (2026-12-25)

One phrase (a scale with vibrato on "ah") and one held note of the target singer, both of the training
part. The table is the phrase; the score is the search's (0 is the take itself).

| What may follow the take | Partials off | Spectrum | Throat | Noise | Cycles | Texture | Joins | Score |
|---|---|---|---|---|---|---|---|---|
| pitch and loudness; one mouth, one pulse | 3.3 dB | 0.37 | 0.28 | 0.71 | 0.72 | 1.47 | 0.57 | 0.77 |
| also pulse, tilt, breath, 10 a second | 3.0 dB | 0.37 | 0.37 | 0.65 | 0.77 | 1.47 | 0.70 | 0.81 |
| also the mouth, 10 a second | 2.1 dB | 0.19 | 0.16 | 0.49 | 0.92 | 1.30 | 0.41 | 0.65 |
| all, 50 a second | 1.4 dB | 0.16 | 0.13 | 0.63 | 0.66 | 0.91 | 0.28 | **0.50** |
| her measured partials and noise bands | | 0.03 | 0.02 | 0.30 | 0.33 | 0.65 | 0.14 | 0.28 |
| another real take of the same | | 1.11 | 1.81 | 1.47 | 1.74 | 2.62 | 1.85 | 2.11 |

On *all* her training excerpts, so on another yardstick, the untrained Woglinde has 2.13 and another real take 1.19.

**On this phrase, what is missing lies mostly in the numbers and in how they move, not in the synth.**
Read with care: the fit copies the take's own pitch and loudness, so movement and joins come for free,
and it is one phrase. What stays wrong is above 5 kHz (2 to 3 dB, against about 1 dB below) and in the
texture: the synth's one wide peak and one breath band are too few there.

### 4. The rungs on takes never heard: the plan (2026-12-26 00:01, before any result)

The question: given the measured pitch, loudness, and brightness of a take it never heard, its vowel, and
who sings, how near does each rung come? Asked on the target's validation takes of #4384 (arpeggios with
vibrato on "eh", "oh", and "ee"; none of these phrases, and no "ee" of hers at all, is in training), by the
search's score, 12 excerpts. Each asking is counted here.

What stands there already: the untrained Woglinde by her own rules **2.23**; the same numbers made to
follow the takes' measured pitch and loudness (`untrained.py`) **1.44**; another real take 1.36. So of
the way from Woglinde to the ceiling, the curves alone are about half.

- **`plain` succeeds** at 1.0 or less with each of three seeds. If it does, today's synth needs no fork
  for this, only curves.
- **`free` succeeds** if its worst seed is nearer than `plain`'s best.
- **`full` succeeds** if its worst seed is nearer than `free`'s best *and* the texture and noise terms
  fall. Its listeners do not aim at the score, so a tie with better texture is told as a tie.
- A run ends when validation (other takes, the spectral distance) has not fallen by half a percent for 12
  looks a thousand steps apart; a run stopped earlier is marked so.

#### Amended 2026-12-26 00:39, before any result of the runs begun at 00:33

What stands above is kept as it was written. The first runs of `plain` and `free` (stopped at 8,000 and 10,000 steps)
showed four faults in it:

- **The baseline was wrong.** 1.44 is the copy of Woglinde, which has no chance from cycle to cycle. The Rust singer
  herself has 1.26 on the takes' own curves and 1.47 to 1.64 on the performer's (`../curves/README.md`, the same 12
  excerpts). The first `plain` had 1.21 and 1.31 at two checkpoints, and 1.56 on the performer's: no gain by this score.
- **One checkpoint is no figure.** Those two are 1,000 steps of one run apart, and the training distance fell between
  them. Another draw of the breath moves the score by 0.002 only. So every 1,000th checkpoint is kept, and a run's figure is
  the middle of its last five, with their range.
- **The score is in doubt**: it liked a singer that is heard as scratchy and hollow. It decides nothing until its second
  version; all checkpoints and renderings are kept to be scored again.
- **What decides `plain`** is the ear: the same performed curves sung by `plain` and by Woglinde with her noise mended
  (`OURS_7`). Beside it `../scratch.py`: `shared` near a real voice's 0.1, and the noise between the partials within 3 dB of a
  real take's in each band.

- **A run ends** by the search's equivalence test (`train.py`, `ended`), in place of "half a percent for 12 looks".

Each rung is also put through `probe.py` (vowel glides, voices between two singers).

#### The energy distance (2026-12-26 00:49, before any result)

The first `plain` has 8 to 15 dB less noise between the partials than a real take. The training distance is a cause: sung with
a breath that was known, it is least at 8 dB too little of it (4 at a breath 12 dB stronger), since no two draws of a noise lie
on each other. Less the distance between two draws of our own (`hybrid.distance` with `other`) it is least at 0 dB in both.

Expected of `plain` trained so (`plain-e1`), at 8,000 steps against the 8,000 of the second plain run (`plain-1`, same data, seed,
and steps; only the distance differs): 4 to 8 dB more noise between the partials on the pair's phrase, `shared` still under 0.15.
If the noise rises by less than 2 dB, the distance was not what held the breath down. Whether more breath sounds better is the ear's
to say: the owner liked the clean one.

Result of `plain-e1` at 8,000 steps: 9 to 17 dB more noise on the pair's phrase, `shared` 0.04: the expected direction, twice the
expected size. Take by take against the real, `measure.scratch` finds it within 1 dB (48 takes), the finer `../scratch.py` 2 to 8 dB
too loud (12 takes). Before, by the same two, 5 to 8 and 6 to 13 dB too little.

#### Life, learned (2026-12-26 01:06, before any result)

Real takes differ from `plain` on their own curves by about 1 to 2.5 dB (rms) in each of ten bands, at each range of rates
from 1 to 20 Hz, each band nearly by itself; two draws of `plain` by 0.14 at most. (Corrected after `plain-z1` was begun and
before it was judged: the first figures, 0.4 to 1.6, came of a table smoothed across its bands instead of over time.) `plain-z1` has eight white noises among its controls (`--chance 8`), else it is
`plain-e1`. The guess: with no other chance to use, the energy distance took breath for what is life.

- It holds if at 10,000 steps the surplus by `scratch.py` under 6 kHz is at least 2 dB smaller than `plain-e1`'s at 10,000.
- Life is learned if two draws differ by at least half of what real takes differ from `plain`, at 1 to 20 Hz.
- Under 0.1 dB between two draws, the network pays the chance no heed, and the ear must choose life laid on by hand (`dress.py`).

The guess tested by itself, before `plain-z1` was judged: against a "recording" of our own with a breath that is known, and with life
that our copy lacks, the energy distance is least at 0.9 dB too much breath, with a small room at 1.1 to 1.5, with both at 1.7 to
2.0; women and men alike. `plain-e1` has 4 to 10 dB too much (13 women's takes, 14 men's), at 8,000 steps and at 13,000. So missing
life is a small part of it at most.

#### The wrong loudness, and all of it measured again (2026-12-26 01:41)

Until 01:32 `sing.py` gave the networks 25.84 dB more loudness than they learned from. **Every figure above that is a network's
own sound (from "The rungs" on: 1.21, 1.31, 1.56, the noise of `plain-1` and `plain-e1`, life) is void**, kept as a record only.
There is one scale now, a guard (`hybrid.known`), and a test (`check_sing.py`). Measured again, against real takes:

| | noise between the partials less the real, dB, from 200, 1200, 3000, 6000 Hz: women | men | a band's typical miss: women, men |
|---|---|---|---|
| first `plain`, with the fault (the owner liked it) | -3, -14, -11, -9 | -4, -11, -11, -9 | 3.9, 3.9 |
| the same, mended | -4, -8, -4, -2 | -11, -6, -6, -4 | 1.9, 2.3 |
| `plain-e1`, energy distance, 10,000 steps | 0, 4, 8, 8 | 1, 10, 8, 8 | 2.3, 2.2 |
| `plain-z1`, chance too, 10,000 steps | 2, 0, 3, 4 | -1, 0, 0, 2 | 1.5, 1.9 |

(13 and 14 takes for the noise, 31 and 41 for the bands; training takes; `../scratch.py`.) By what was written before: `plain-z1`'s surplus
is at least 2 dB smaller from 1200 Hz up: it holds there, not at 200 Hz for women. Life is learned, and too much of it: its bands
move about twice to three times as much as real ones above 2.5 kHz. No upper bound had been written down; there should have been one.

Why too much: `distance` hears every moment by itself. Against a voice that differs by 4 dB and stands still, one that differs by 4 dB
and keeps changing is 0.77 off, one that stands still 0.71 (errors 0.04 to 0.05). `hybrid.movement` tells them apart: 0.19 and 0.07.

#### Movement, and folds that shut harder (written before any result)

`plain-m1`: as `plain-z1`, with the movement's distance (`--movement 1`), four of the eight noises holding still (`--still 4`), and
`--press`, for `tilt` stood at its bound in 78 % of women's and 94 % of men's frames at the right loudness. At 10,000 steps, on men
and women apart, it passes if

- its bands move within a third of the real, at 1-4, 4-8 and 8-20 Hz (the middle over ten bands),
- the noise between the partials is within 3 dB of the real in each of the four bands, and `shared` under 0.15,
- the typical miss of a band is no worse than 1.9 dB (women) and 2.3 (men), the mended `plain`'s.

All three must hold before the owner is asked to listen to it.

Result of `plain-m1` at 10,000 steps: **it fails.** Its bands move within a third of the real in nearly all bands and rates, women and
men: what the movement's distance was for. But a band is 3.0 dB off (women) and 3.1 (men) at its middle voice, against 1.9 and 2.3,
mostly too weak above 4.5 kHz.

A fault in the judging, found by it: one seed gave every take the same four standing noises, and that draw was an extreme voice (7.1 dB
off; the other seven 2.1 to 4.5). From 02:10 on a network with standing noises is judged at their middle (`--stray 0`, now what
`sing.py` does unasked), which is the voice that would be used. The distance was still falling, so the run goes on; the same three
conditions are asked of it at 20,000 steps.

Result at 20,000 steps (validation distance 1.156, still falling slowly): **it fails, by less.** Movement passes, women and men, at
every rate. Noise: women -3, -5, 0, +5 dB from the four bands' edges up, men -2, 0, 1, 4; the bound was 3. Bands: 2.6 dB off (women,
bound 1.9) and 2.5 (men, bound 2.3), 3 to 6 dB too weak above 8 kHz.

`plain-m2` (02:33, before any result): the same without standing noises (`--chance 4 --still 0`), one change. The guess: the network puts
part of a singer's own timbre into them, and their middle is then nobody's. It holds if the bands come under 1.9 and 2.3 dB at 20,000
steps while the movement stays within a third. If the bands stay over 2.4 in both, the standing noises were not the cause. The three
conditions for the owner's ear stay as they are.

Agreed with the coordinator at 02:35, before `plain-m2`'s result: nothing is called the winner before it meets the same conditions on
**validation** takes and with a **second seed**. `plain-m1` was given to the ear in spite of its failed conditions, marked so, to learn
whether the bounds ask for what an ear minds; its failure stands.

Result of `plain-m2` at 20,000 steps: **the guess is refuted.** Bands 2.5 (women) and 2.6 dB off (men), over 2.4 in both. The treble came
right (within 1.4 dB above 8 kHz), but the noise is too much again: 0, 2, 7, 9 dB in women, 2, 3, 5, 5 in men.

**The surplus noise is unexplained, and no longer hunted.** With a breath that is known, none of four suspects moves the distance's best
breath by more than about 2 dB, where the networks have 5 to 10 too much: life that ours lacks (0.9), a small room (1.5), recordings that stand
2 to 6 dB apart (0.2 to 2.3), errors of the measured pitch (0.3). If a network is chosen that breathes too much, its breath is turned down
by the measured amount, and that is said.

**How sure the bands' figure is** (found 03:30): on another choice of the same singers' takes the mended `plain` misses by 2.25 dB in women, not
1.9. So 0.3 dB between two networks is nothing, unless both sing the same takes. There `plain-m1` has 2.13 against its 2.25 (women), 2.49
against 2.19 (men). And a network that draws life misses a single take by more than its own middle does (`plain-m2` 2.55 against 1.92). The marks
already given stand; from now on bands are judged by the mean of 8 draws, on the same takes as the mended `plain`, and pass if no worse by
more than 0.2 dB.

`plain-m1b` (before any result): `plain-m1`'s run goes on from step 20,000, for it was stopped while its distance fell. The conditions are the
three, with the bands judged as just said; then validation takes and a second seed.

Result of `plain-m1b` at 20,000 further steps (04:24; training takes, distance on validation 1.128, still falling slowly): **it fails, narrowly.**
Movement passes, women and men, at every rate. Noise, from the four bands' edges up: men -3, -1, -2, 0 dB, a pass; women -3.2, -4.0, 0.9,
3.4, over the bound of 3 in three bands. Bands: women 2.11 dB off against the mended `plain`'s 2.24, a pass; men 2.57 against 2.18, a fail
(0.2 allowed), and no better than 20,000 steps before (2.54). So no validation takes and no second seed. The run goes on unchanged
to its end by the equivalence test, and is judged there once more, by the same conditions, and not in between.

What the men's miss is (04:26): a singer's own real takes, same vowel and another tune, differ in a band by 2.2 dB (women, 19 pairs) and 1.8
(men, 33), so the networks stand near what a take can tell. On all 82 men's takes `plain-m1b` misses by 2.48, the mended `plain` by 2.00. The
excess is each singer's colour of each vowel: with each singer's mean taken off, 3.9 dB (rms) is left against 2.5.

*Do the weights wander?* (before the result) Two draws a step make a noisier lesson than `plain`'s. The mean of `plain-m1b`'s weights over
its kept checkpoints from 10,000 to 20,000 is judged by the same three conditions. If the men's bands come within 0.2 dB of the mended `plain` on
the same takes, wandering was the cause, and a running mean of the weights belongs in the training; if they gain under 0.1 dB, it was not.

Result: **the weights' wandering is not the men's cause.** With the mean of six checkpoints men miss by 2.72 dB, against 2.57. Women gain (1.95
against 2.11, the mended `plain` 2.24). Noise: women -4, -5, 0, 4, men -5, -2, -2, 2, still a fail.

*Two suspects, asked before the look.* (a) In every network the breath slants: too little low, too much high, by 7 to 9 dB in women. If its
colour (`air_centre`, `air_q`) stands within 2 % of a bound in over 20 % of frames, the bound is the cause. (b) The men's miss: `plain-m2`,
which has no standing noises, had 2.16 by the mean of 8 draws, `plain-m1b` 2.57. If the mean of 8 draws with the standing noises drawn (`stray` 1)
misses by at least 0.2 dB less than at their middle, they carry the singers' colour of the vowels.

Result (04:29; training takes): **both hold.** (a) `air_q` stands at its widest in all frames of `plain-m1b` and `plain-m2`, `air_centre` at its top in
83 to 100 %: the networks want a breath flatter than today's 37 numbers can make. (b) With the standing noises drawn, the mean of 8 draws misses by
1.81 dB (women) and 1.89 (men), at their middle by 2.11 and 2.57. They carry the singers' colour, and their middle is nobody's voice; what was
called refuted after `plain-m2` was judged by single draws. So `plain-m1b` is ended at 22,000 steps, before its end by the test: more steps move no bound.

`plain-m3` (before any result): `plain-m2` again (`--chance 4 --still 0 --movement 1 --press`, seed 1), with one change, `--airy`: `air_q` may go down
to 0.03, a breath as good as white before the mouth (whether the game's synth can: below). The slant was the bound's if the noise of the
women's four bands, less real, spreads by under 5 dB from the least to the most (9 in `plain-m2`). At 20,000 steps the three conditions as they stand,
on the last checkpoint. If the slant stays, the breath is given its own colour in bands or left to `free`, and this line is closed.

**Can the game's synth make that breath?** The filter can, the check refuses it. `BreathVoice`'s own formulas (`breath.rs`), run in Python at 48 kHz with
a Q of 0.03, lie within 0.002 dB of the copy and die away; at a centre of 12 kHz the breath is then 2 dB down at 600 Hz, where a Q of 0.3 is 18. But `check.rs`
holds `breath.q` to 0.5 to 16 (`range::Q`, shared with the formants), so the 0.3 of every network so far, the liked one too, is refused already. Needed: a
range of its own for `breath.q`, from 0.03. Needed besides, for any of these networks: breath, bells and tract that move within a note, and for `--press` a
fold filter turned over (`glottis.tilt` ends at 0).

**Every number's bound, once** (`plain-m2`, share of frames within 2 % of a bound, women and men; and whether the training distance falls if those frames
alone are moved a little past it, 192 training excerpts of each, nothing trained again):

| number | bound | women, men | past the bound |
|---|---|---|---|
| `air_q` | widest, 0.3 | 1.00, 1.00 | falls: 0.003 (women) and 0.018 (men) at 0.03 |
| `air_centre` | top, 12 kHz | 0.92, 1.00 | 0.001 and 0.004 at 16 kHz: little |
| `lowpass` | top, 20 kHz | 1.00, 1.00 | nothing: it is off |
| `puff` | 0 | 0.61, 0.99 | nothing; 0 is its natural end |
| two of the three bells: 12 kHz, -24 dB, Q 0.5 | all three | 0.4 to 1.0, 0.7 to 1.0 | nothing |
| `round` | sharpest, -1 | 0.25, 0.57 | nothing |
| `open` | 0.3 | 0.00, 0.08 | nothing |

The other 23 of the 35 that have bounds stand at a bound in 5 % of frames or fewer. So the breath's width is the only bound worth a run by this test. It moves one number and lets no other
follow: it can miss a bound that pays only when several move together.

Result of `plain-m3` at 20,000 steps (05:25): **it fails, and is the best `plain` so far.** Bands pass: 1.66 dB off (women, the mended `plain` 2.24) and 2.10
(men, 2.18). Movement passes by the middle of the bands (at 1-4 Hz 1.2 and 1.3 times the real), though the men's top two bands move 1.6 and 1.9 times too much.
Noise fails above 3 kHz: women 0.6, -1.2, 4.1, 5.4, men 0.4, 1.8, 4.3, 2.6. The slant in women fell from 9 to 6.6 dB, not under 5: the bound was part of it.
By the rule above **the `plain` line is closed**; `plain-m3` is stopped at 20,500 steps, not ended, one seed, no validation takes.

*Breath turned down by hand* (05:25, before any result). `sing.py --breath DB`, one number for all bands and singers, laid on and not learned. -1.5, -2, -2.5,
-3 are tried on the same training takes. The one with the least worst band of the eight is used for the ear, passed or not. It is chosen on those takes, so
its figure there is flattering; validation takes and a second seed stand before the word "winner" as before.

`free-e1` (before any result): the 80-knot mouth, its breath in 48 bands of its own, with what `plain` taught: energy distance, `--movement 1 --chance 4
--still 0`, seed 1. Does a freer mouth beat a `plain` that breathes? At 20,000 steps, on the same takes: the three conditions, and its bands nearer than
`plain-m3`'s by 0.2 dB in women or men, and not worse in the other. If it is no nearer, `plain` stays, for it costs the game far less; the ear may
overrule either way.

Result of the breath by hand (05:27): the worst of the eight bands is 3.6, 3.5, 3.3 and 3.7 dB at -1.5, -2, -2.5 and -3. **-2.5 dB is used for the ear, and
still misses the bound of 3, narrowly** (women -0.6, -3.3, 1.8, 3.1, men -0.5, 0.1, 3.0, 0.7). On the listening phrase the flicker at 6 to 12 kHz is 1.39 quick and
1.55 slow, against 2.26 and 2.28 for `plain-m1` (real takes about 1.7). Given to the ear with that said: the phrase by seven women, and an octave down by ten men.

*The proof of `plain-m3`* (05:29, before any result; agreed with the coordinator). The line is closed to new ideas, but `plain-m3` is what `free` must beat and what the
game would get. After `free-e1`'s judging: `plain-m3s2`, the same command with seed 2, to 20,000 steps; and one look at validation takes for `plain-m3`, the fourth
in all. Both with the breath at -2.5 dB, which is not chosen again, and by the three conditions as they stand (bands on the same takes as the mended `plain`, no worse by more
than 0.2 dB). `free-e1` gets the same if it wins, its own breath number included if it needs one.

### The kept weights

They stay on the training machine (`net-singer/runs/keep/`, read-only, `SHA256` beside them). To make one again: check out the commit, run the command with the
material of step 4, and take `NAME-STEP` from the keeper (it copies `NAME.last.pt` every so many steps). The same seed on the same card comes close, not to the bit.
Weights older than `dc416901e` learned on the material's old loudness scale, which the code now adds for itself.

| file | SHA-256 | code | `train.py MATERIAL OUT NAME` and |
|---|---|---|---|
| `plain-weia-8000` (the mended `plain`, liked by the owner) | `512b5c40…39acf4b` | `4ac573e6d` | `plain 1` |
| `plain-ladder5-e1-8000` | `defadd7f…77e946be` | `31ad5f7f5` | `plain 1` |
| `plain-z1-10000` | `65a1c35a…5ce49f24` | `0bb33c0db` | `plain 1 --chance 8` |
| `plain-m1-20000` | `f00f703b…75525b47` | `b84d7340c` | `plain 1 --chance 8 --still 4 --movement 1 --press` |
| `plain-m1b-20000` | `c2ca24de…898edad` | `16444c98f` | `plain 2`, as `plain-m1`, `--start plain-m1-20000.pt` |
| `plain-m2-20000` | `e2cdcd47…e2a39969` | `16444c98f` | `plain 1 --chance 4 --movement 1 --press` |
| `plain-m3-20000` | `bf43772d…ec07cf5d8` | `2a938f9d1` | `plain 1 --chance 4 --still 0 --movement 1 --press --airy` |
| `plain-m4-20000` | `1cde1f8e…c1472573` | `7f4696ef3` | `plain 1 --chance 8 --still 4 --movement 1 --press --airy` |
| `free-e1-20000` | `0686ef26…41576dd6` | `7f4696ef3` | `free 1 --chance 4 --still 0 --movement 1` |
| `free-e3-20000` | `208d6481…73e8752b` | `b1c08d39c` | `free 1 --chance 8 --still 4 --movement 1 --reach` |
| `free-e4-20000` | `61827cf0…277a0505` | `ec7bce60d` | `free 1 --chance 8 --still 4 --movement 1 --reach --ceiling` |
| `free-e4-rest-20000` | `5b1a198d…3a6df38` | `5a9ffe07f` | the same weights, with the standing noises at 0.4488, -0.4167, 0.2091, -0.2852 (`rest`) |
| `free-e4-second-rest-20000` | `3792bfbc…50e9f69` | `70c21b6d6` | as `free-e4` with seed 2, 20,000 steps; standing noises at 0.1373, 0.5159, 0.0812, -0.0207 |
| `free-e5-rest-20000` | `1176de6a…3f9fa66` | `f09eefe93` | as `free-e4`, with `--guard --hold FILE`; standing noises at 0.5268, -1.8115, 0.7159, 0.0330; **fails, not in use** |

`plain-m3` and later need this code or newer: older code loads it without an error and sings it wrongly.

**A fault the three conditions do not see** (05:38; found by the performer agent). `plain-m3` changes its sound at a stroke inside held notes: the treble steps by 8 dB
or more between the means of the 150 ms before and after a point, 11 to 13 times a minute in men's takes, where real ones have 2.1, the mended `plain` 0.4 and
`plain-m3` without its chance 2.7. Medians hide what is rare. **A fourth condition, for `free-e1` and all that comes: jumps a minute, women and men apart, at most
twice the real on the same takes.** The proof of `plain-m3` waits for it.

*Can it be cured when singing?* (before any result) The chance is scaled (`heat` 1, 0.7, 0.5, 0.35, 0) and smoothed (`slow` 0, 4, 10, 20 frames of 5 ms), breath at
-2.5 dB, on every second training take with vibrato. A setting holds if, in women and in men, the jumps are at most twice the real and the movement (the middle over ten
bands) is within a third of the real at 1-4, 4-8 and 8-20 Hz. Of those that hold, the one whose movement is nearest the real is used. If none holds, it is a matter
for training.

Result (05:46; two draws of 31 women's and 41 men's takes; real: 3.5 jumps a minute in women, 2.1 in men). **One setting holds the rule, and is no good
cure.** Jumps a minute, women and men:

| `plain-m3`, chance times | 1 | 0.7 | 0.5 | 0.35 | 0 | | mended `plain` | `plain-z1` | `plain-m1` | `plain-m2` |
|---|---|---|---|---|---|---|---|---|---|---|
| women | 19.6 | 19.6 | 16.8 | 11.9 | 2.1 | | 0.0 | 87 | 6.3 | 12.6 |
| men | 11.9 | 13.3 | 12.1 | 6.3 | 0.6 | | 0.0 | 102 | 2.7 | 8.8 |

A smoothed chance makes it worse at every strength (20 to 59). With the chance off the movement is 0.9, 0.8, 0.8 of the real, so the rule is met; but the rule did not ask for
the bands, and those are 3.8 (women) and 3.9 dB (men) off, against 1.7 and 2.2 with the chance. It is another voice. **So this is a matter for training.** `plain-m1`, with
noises that hold still, is the only one with chance that keeps to the fourth condition: a network without them seems to make the lasting differences between recordings out of
white noise and its own memory, and to change its mind within a note. That is a reading, not tested.

*Four numbers for each singer, chosen and held* (05:47, before any result). `plain-m1`'s four standing noises are set to fixed values: of 64 random sets and the middle, the one
whose bands are nearest a singer's takes, chosen on every other training take (vibrato, scales and arpeggios) and judged on the rest. It holds if, on the rest, the bands
miss by at least 0.3 dB less than at the middle in women and in men, and the jumps stay at most twice the real. Then a singer is a place and four numbers, in the data, and
the same is done for the next network with standing noises. A control: the best single set for all singers. **Blends** take the same shares of the numbers as of the places.
They hold if a blend's bands lie no more than 0.5 dB farther from the mean of its singers' own than a blend at the middle lies from theirs, and its jumps stay in bounds.

`plain-m3` with words (the words agent, 17 sung sentences, 3 seeds): clearly worse than the mended `plain`. English words made out 35, 52, 32 % against 63, 57, 73. The consonants
were set by trials with the mended `plain`, which favours it.

Result (05:51): **it does not hold.** On takes not chosen on (30 women's, 38 men's), bands and jumps a minute:

| `plain-m1` | at the middle | each singer's own set | one set for all | real |
|---|---|---|---|---|
| women | 2.23 dB, 5.1 | 2.35 dB, 5.5 | 2.29 dB, 4.2 | 3.2 |
| men | 2.50 dB, 3.3 | 1.98 dB, 4.3 | 2.30 dB, 5.0 | 1.9 |

Men gain 0.5 dB but jump more than twice as often as real ones, narrowly; women gain nothing. So the noises hold more of a recording than of a singer, women's above
all; or three or four takes are too few to choose one of 64 sets by. Blends do hold: 1.2 and 1.1 dB from the mean of their singers, against 0.9 and 0.9 at the middle, no jump in 11 blends.

`plain-m4` (05:51, before any result; the coordinator agrees to this one run in a closed line): `plain-m1`'s recipe with the wider breath, `--chance 8 --still 4 --movement 1
--press --airy`, seed 1. Two questions. Does the wider breath mend `plain-m1`'s noise (women -3, -5, 0, 5)? Do noises that hold still keep the jumps away, as in `plain-m1`,
or was that luck? At 20,000 steps, at the middle voice, with the breath as learned, four conditions: movement within a third; noise within 3 dB in each of four bands and `shared`
under 0.15; bands by the mean of 8 draws no worse than the mended `plain` on the same takes by more than 0.2 dB; jumps at most twice the real. All in women and in men.
If all but the noise hold, -2.5 dB is laid on, as for `plain-m3`, and only that. If it jumps, the standing noises are not the cure and sudden change needs a term of its own.
Then validation takes and a second seed.

Result of `free-e1` at 20,000 steps (06:15; training takes, one seed, 48 minutes): **the first network to pass the three first conditions, women and men, with nothing laid on by hand; it
fails the fourth.**

| | women | men | |
|---|---|---|---|
| bands, dB off (`plain-m3`, mended `plain`) | 1.26 (1.66, 2.24) | 1.62 (2.10, 2.18) | pass, and nearer than `plain-m3` by 0.4 and 0.5: over the 0.2 asked |
| noise less real, four bands | 2.7, 0.9, 2.3, -0.9 | 0.2, -0.8, 0.7, 1.7 | pass |
| movement against the real, three rates | 1.18, 0.92, 0.99 | 1.17, 0.90, 0.97 | pass |
| jumps a minute (real) | 11.9 (3.5) | 8.7 (2.1) | **fail** |

So a freer mouth, and a breath with its own colour, are worth their price to the measures; the ear has not spoken. Stopped just after 20,000, not ended.

**What it would cost the game**, one voice, while it sounds (200 frames a second, as trained):

| | `plain-m3` | `free-e1` |
|---|---|---|
| weights (32 bits; 8 would be a quarter) | 157,796 (0.6 MB) | 638,418 (2.6 MB) |
| multiplications in the network, counted | 32 million a second | 128 million a second |
| making the sound, estimated | today's filters, moving | about 70 million operations a second: five transforms of 2048 a frame |
| all of it in PyTorch, one processor thread, measured | 8 % of real time | 8 % of real time |
| baked instead: numbers a frame, at 16 bits | 36: 14 kB a second | 146: 58 kB a second |

Half or a quarter of the frames may do for baked curves; not tried. Both networks read a phrase both ways, so it must be known before it is sung: a score is.
The synth lacks for `free`: a mouth of 80 gains, minimum phase, that moves within a note; noise in 48 bands; strengths of their own for the first 12 partials; puffs by four numbers in place of one. In short a
second way to make sound, by transforms, beside its filters. `plain` needs only moving numbers, a wider breath and a turned fold filter.

`free-e2` (06:15, before any result), after `plain-m4`: `free-e1` with noises that hold still, `--chance 8 --still 4 --movement 1`, seed 1. All four conditions at 20,000 steps, at the middle voice.
If `plain-m4` jumps, the standing noises are no cure and `free-e2` gets a term for sudden change instead, whose terms are written then.

Result of `plain-m4` at 20,000 steps (07:13; training takes, one seed): **noises that hold still are the cure for the jumps; the network fails on two others.** Jumps 3.2 a minute
in women and 0.5 in men (real 3.5, 2.1), movement 1.03, 1.00, 0.99 and 0.96, 0.93, 1.03 of the real: passes. Bands 1.51 dB in women (mended `plain` 2.24), a pass; 2.47 in men
(2.18; 2.38 allowed), a fail. Noise -1, -5.9, -2.4, -1.7 in women, -5.2, -1.3, -0.5, 1.2 in men: too clean in one band each, a fail. Stopped just after 20,000, not ended.

**On performed curves** (07:17), which is what a game sings: 60-odd excerpts of men's training takes as the performer (`large-1`) sings them, 215 to 234 s of held notes; for women an octave up. Jumps a minute:

| | mended `plain` | `plain-m1` | `plain-m3` | `plain-m4` | `free-e1` |
|---|---|---|---|---|---|
| men, each by themselves | 0.3 | 3.1 | 13.4 | 4.2 | 6.4 |
| men, a blend of ten | 0.0 | 2.1 | 19.0 | 3.9 | 6.4 |
| women, each by themselves | 0.0 | 7.4 | 34.7 | 9.2 | 13.9 |
| women, a blend of seven | 0.3 | 12.8 | 39.0 | 7.4 | 11.3 |

More than on the takes' own curves for the women (`plain-m4` 7.4 and 9.2, bound 7.0), who sing men's phrases there. **From `free-e2` on, and before its result, the fourth condition is asked here as well: at
most twice the real (women 7.0, men 4.2) in all four rows.** (A first count here was void: the singer's usual loudness was left out.)

**`free-e2` broke at step 6,216** (07:26) and ran on dead to 07:45: every step not finite, found by the coordinator; nothing here looked. The weights kept at 6,000 are sound (slopes 1.6 in the middle, 2.5 at most), the 600
steps after them on the same batches and noises ran without a fault from those weights with a new optimiser, and the machine's log shows no fault of the card then. **The cause is not found**: what stood in the
weights and the optimiser at 6,215 was not kept. What is found is where such a run can break: the mouth, the noise and the first partials set loudness by an exponential without a
ceiling. The highest mouth value is 6.5; 10 more in one frame of a thousand and no step is finite any more. Pulse and puffs bear 30 more, and everything bears 30 less.

`train.py` now keeps the whole state at every look (`NAME.state.pt`), goes on from it with `--resume`, writes at the first bad step what stood where and keeps it (`NAME.broken-STEP.pt`), and stops with an error after 20
bad steps in a row. A resumed run is not the unbroken one to the bit: after 500 and 500 steps weights lie up to 0.05 from those of 1,000 straight; how much of that two straight runs differ by is not measured.
The same command was begun again at 07:53, same seed. If it breaks, the kept state tells; a ceiling is laid on the exponentials if they are the cause, and before any longer run.

**It broke again, at step 8,880, with its papers** (08:14): the distance is an everyday one (1.25), the largest weight 1.63, the optimiser's numbers normal, but the slopes are 1e22 to 1e35, led by the recurrent layers and what
feeds them. So it is not the exponential, where the sound would go first. The coordinator and I read it alike: slopes that grow from frame to frame back through a recurrence.

*Is a recurrence that lets small things grow the cause of the jumps as well?* (08:15; a first, cruder form of the test was already running, its output not yet seen.) In held notes of training takes the state of each recurrent layer, forwards
and backwards by itself, is pushed by a billionth; the growth is the mean change of the logarithm of the difference from 20 to 120 frames after, in nepers a second. A network's figure is the most of its four. Eight networks,
their jumps a minute known (women and men, mean). The two go together if the ranks agree by 0.8 or more (Spearman) **and** every network with over twice the real jumps grows (above 0) and the
mended `plain` does not. Then the trunk is mended and both should go; if not, the plainest remedy for the slopes alone.

Result (08:16): **no, by the rule: the ranks agree by -0.07.** Growth, the most of four layers, nepers a second (jumps a minute, women and men): mended `plain` -0.9 (0, 0), `z1` -3.1 (87, 102), `m1` -0.4 (6.3, 2.7), `m2` -0.4
(12.6, 8.8), `m3` -0.4 (19.6, 11.9), `m4` -0.5 (3.2, 0.5), `free-e1` -0.3 (11.9, 8.7). In all of them a small push dies in held notes. (Seen afterwards, so a guess: without `z1`, which learned without the movement's distance, the more a network jumps
the longer it remembers.) **The break itself is explained**: in the broken state a push of a billionth is as large as the outputs themselves a quarter of a second later, on common training excerpts, where the state of step 8,500 and
the other networks make it smaller; the slopes at the outputs are everyday ones, those at the weights 1e17 to 1e38.

*Two resting places?* (before the look) A small push cannot show a memory that rests in either of two places: it dies in both. In held notes the second layer's states are begun anew from those of eight other moments. A note has more than one place if two
of the outcomes still differ after 1.5 s by over 1 in some output number. If that is so in over 10 % of the notes of `m3` and `free-e1` and under 2 % of the mended `plain`'s, it is the likely source of the jumps.

`free-e3` (before any result): `free-e2`'s recipe and conditions, with one change, the cause of its break taken away: convolutions in the recurrence's place (`--reach`), 1.27 s to either side, about as many weights. It has no state that could
grow or rest in a wrong place. If its jumps pass and all else holds, it answers `free-e2`'s question; if it jumps still, the jumps are not of the recurrence at all.

Result (08:23): **yes: the jumpy networks' memory has more than one resting place.** By the rule as written only 6 notes were long enough: `m3` 100 %, `free-e1` 50 and 83 % (forwards, backwards), mended `plain` 0. So it was done again with all takes, 175 notes, and
each note's inputs held for 6 s, when a memory that is only slow has faded. Share of notes still over 1 apart after 6 s, forwards and backwards:

| | mended `plain` | `m4` | `m1` | `free-e1` | `m2` | `m3` | `z1` |
|---|---|---|---|---|---|---|---|
| more than one place | 0, 0 % | 29, 21 | 23, 16 | 17, 46 | 73, 52 | 71, 64 | 0, 0 |
| jumps a minute (women, men) | 0, 0 | 3.2, 0.5 | 6.3, 2.7 | 11.9, 8.7 | 12.6, 8.8 | 19.6, 11.9 | 87, 102 |

`z1` stands apart: it has one place and jumps the most; it learned without the movement's distance and passes its noises straight on. For the others the two go together, which fits the performer agent's first guess; that taking the memory away
takes the jumps away is not shown before `free-e3`. **Both faults are then of the recurrence, but not the same one**: the break is a state in which small things grow, the jumps are a choice between resting places.

`free-e3` was begun twice: the first trunk had 1.08 million weights, not "about as many", and was stopped after a minute; now 618,082 (`free-e1` 638,418), begun 08:18.

Result of `free-e3` at 20,000 steps (09:05; training takes, one seed, 45 minutes): **the jumps are gone; three conditions pass, the noise fails.** So they came of the recurrence.

| | women | men | |
|---|---|---|---|
| jumps a minute, on takes (real 3.5, 2.1) | 0.4 | 1.5 | pass |
| on performed curves, singly and in a blend (bounds 7.0, 4.2) | 6.4, 5.9 | 3.9, 1.5 | pass, singly not by much |
| movement against the real | 0.90, 0.89, 0.95 | 0.96, 0.97, 0.94 | pass |
| bands, dB off (`free-e1`, mended `plain`) | 1.69 (1.26, 2.24) | 1.89 (1.62, 2.18) | pass |
| noise less real, four bands (bound 3) | -3.3, -2.4, -3.0, 2.0 | -7.0, -3.8, -4.6, 0.8 | **fail**: too clean |

**And a second fault, now caught:** 23 of 20,180 steps were not finite, from 13,744 on and ever more often. Made again from their seed: on everyday curves a rare draw of the noises, one sound in some hundreds, drives the mouth's outputs from
12 to 29 or even 453, and the exponential overflows. The weights are sound and the steps were left out. So the exponential without a ceiling is a true fault, beside the recurrence's; a rare draw could also have been loud beyond sense in a song.

`free-e4` (09:06, before any result): `free-e3` with one change, `--ceiling`: the outputs end softly at 4 (mouth), 3 (noise) and 4 (first partials), where everyday ones reach 4.6, 1.3 and 4.7. The four conditions as they stand, and no
step may be left out. If only the noise fails again, and is too clean again, the middle of the standing noises is suspected (the middle of many breaths is a clean one): then one set of standing values for all singers is chosen
for noise and bands on half of the takes and judged on the rest.

**The owner's ear on `free`** (told by the coordinator between 09:07 and 09:36): of the mended `plain` against `free-e3` on the same phrase, women and men, "i am quite sure the freer is a net positive". So `free` is the line.

*The second score's first test on a verdict it was not fitted to* (09:36, before the run). `xtask voice hear` (acf27ddcac80eb729's, 0.05 is a tie) on the four files. It agrees if `free-e3` is nearer the real takes than the mended `plain` by over
0.05 in women and in men; it disagrees if the other way by over 0.05 in either; else it says nothing.

Result (09:36; `woglinde.toml`; the least is nearest): women, mended `plain` 0.797, `free-e3` 0.720: the owner's order, by 0.08. Men 1.652 and 1.806: the other way, by 0.15. **By the rule it disagrees.** The rule was badly put: the score knows
women's takes only (its own words), all men lie far from them, and it has no material for men. So: right in its first true test, of one pair; not to be asked about men.

**Words on `free`: `sung_words.py`** (09:38, before the run). `free` has no numbers a consonant could bend. So the mended `plain` sings the same curves silently beside it, `../words` bends that mouth, and what the bending changes (a filter from frame to frame) is laid on `free`'s sound;
hisses, the h's breath and the last breath are added as before. Game cost: both networks. Seen first on two songs: the plain voice sent this way lies within 0.4 dB of `words.py` in each of six bands.
Test: `trials.txt` (the set to tune on), three seeds, the trial table, f5 and f8, Whisper turbo. *The way is good* if the plain voice through it loses no more than 5 points of a hundred against `words.py`;
*`free` is fit for words* if `free-e3` loses no more than 5 against the same.

Result of `free-e4` at 20,000 steps (45 minutes; read 09:44): **no step left out; one figure of the four conditions fails, by half a dB.**

| | women (`free-e3`) | men (`free-e3`) | |
|---|---|---|---|
| jumps a minute, on takes (real 3.5, 2.1) | 0.0 (0.4) | 0.5 (1.5) | pass |
| on performed curves, singly and in a blend (bounds 7.0, 4.2) | 3.9, 2.1 (6.4, 5.9) | 1.4, 1.0 (3.9, 1.5) | pass |
| movement against the real | 0.88, 0.88, 0.88 | 0.99, 0.96, 0.95 | pass |
| bands, dB off | 1.59 (1.69) | 1.79 (1.89) | pass |
| noise less real, four bands (bound 3) | -1.4, -1.2, -2.3, 2.5: pass | **-3.5**, -2.8, -2.7, 2.3 | men fail, too clean at 200-1200 Hz |

The bound stands: `free-e4` does not pass. So the step written above, `one set of standing values for all`, in detail, before the run: 48 sets drawn (seed 11) and the zero one; each sung by women and men on 20 training takes that neither
`match2` nor `mean` judges on; chosen by the least of (bands' miss, women plus men) + (mean size of the eight noise figures off the real) / 2. Then the four conditions on the judges' own takes, as ever. The network's weights stay the same.

Result with set 22, `free-e4-rest` (09:46): **men's lowest band is 3.1 dB too clean, the bound is 3: by the rule it still fails, by 0.1 dB.** All else passes, and better than before: bands 1.49 and 1.49 dB off (1.59, 1.79); noise of women 0.4, 1.4, 0.6, 2.8, of men -3.1, -1.4, -1.1, 2.0;
jumps on takes 0.0 and 0.3, performed 1.5, 1.8 and 1.4, 0.8; movement 0.87 to 0.94. (Bands and noise are judged on takes not chosen on; the jumps' and movement's takes may overlap with those of the choice.)

*Is that 0.1 dB the network or the chance of one training?* `free-e4-second`, begun 09:46: the same with seed 2, 20,000 steps, its own set of standing values chosen by the same script. Rule, written after seeing the first seed and before the second:
the *recipe* passes if the mean of the two seeds keeps all four conditions; then, and only then, the validation look, with both seeds, and the first seed is the one kept (no picking of the better one).

Result (09:51): **the way is not good, as first made.** Words made out, English and German, middle of three seeds: `words.py` 67 and 61 %; the plain voice sent this way 41 and 61 %; `free-e3` 37 and 49 %. Much of the English loss is Whisper falling
into a loop ("log, log, log"), where a sentence counts as lost whole, but it falls there oftener. Beside `words.py` the way was 0.96 dB off in the consonants (two draws of `words.py`: 0.5), most below 600 Hz: the change had been smoothed over 430 Hz, too wide for a moving first resonance.
Without smoothing 0.73 dB. Second attempt (rule unchanged, seeds the same), and beside it the steadier `words/sure.py` (how probable the true words are to the recogniser): the way is good by it if it lies no more than two standard errors under `words.py`.

Game cost of `free-e4` (counted, and measured on one processor thread, 5 s of sound): 618,082 weights, 124 million multiplications a second of sound; the network 0.3 % of a thread (`free-e1` 1.5 %: convolutions run together, a recurrence step by step), with the sound's making 4.9 % (6.0 %). It must know 1.27 s ahead. Baked 58 kB a second.

Result of the second attempt (10:01): **better, still not good by the rule.** Words made out, English and German, middle of three seeds, and the true words' log probability against `words.py` (a standard error over 17 sentences):

| | English | German | against `words.py` |
|---|---|---|---|
| `words.py`, mended `plain` | 67 % | 61 % | |
| the plain voice this way, smoothed over 430 Hz | 41 | 61 | -0.118 ± 0.044 |
| the plain voice this way, not smoothed | 57 | 54 | -0.077 ± 0.024 |
| `free-e3`, not smoothed | 41 | 54 | -0.238 ± 0.075 |
| `free-e4-rest`, not smoothed | 44 | 41 | -0.218 ± 0.056 |

So `free` is not yet fit for words: about a third of its loss is the way's, two thirds its own. Its songs can be listened to; for words that must be understood the mended `plain` stays the better.

**Why are `free`'s own words less clear?** (10:02, before the run.) Three suspects, each taken away alone from `free-e4-rest` on the same sentences and seeds; one is a cause if the words' log probability rises by more than two standard errors:
its *chance* (`--heat 0`); its fuller *breath* (`--breath -12`); its *vowels between* the five it learned (ɪ, ə, æ, ʌ, the diphthongs: `plain` moves its resonances between two vowels, `free` may only fade one spectrum into the other):
with `--nearest` it sings the nearest of the five, and the plain mouth bends that to the word's.

Result (10:11): **none of the three by the rule.** Against `free-e4-rest`: nearest vowel -0.017 ± 0.078 (English 48 for 44 %, German 54 for 41 %, but the true words no more probable); chance off -0.014 ± 0.046; breath 12 dB down +0.033 ± 0.024, in three seeds of three, but small.
The cause of `free`'s share is not found. A guess, not tested: it has learned the singers' own way of singing a vowel, and the five-resonance mouth keeps vowels plainer than singers do. The line rests here until someone has listened to the songs.

**The three Rhinemaidens** (10:12, before the run; on `free-e4-rest`). Three places, none with more than half of one person. They count as told apart if every two lie at least 6.2 dB apart (mean over 40 bands, three pitches, three vowels), the lower quarter of the 36 pairs of the nine real women's places; and in character if,
on the same notes at the same loudness, Woglinde is the brightest above 2.5 kHz and Flosshilde the darkest, by 2 dB each. Of the blends that keep this, the ones furthest apart.

Result (10:13): **in character, but not told apart by the rule: 5.5 dB, not 6.2.** 266 blends for the two upper voices, 68 for the lowest. Blending draws voices together: single singers lie 4.4 to 11 apart. The best three: Woglinde `f1:0.5,f9:0.5`, Wellgunde `f2:0.5,f6:0.5`, Flosshilde `f5:0.5,f2:0.25,m2:0.25`,
with -13.0, -18.4 and -21.2 dB above 2.5 kHz on the same note. A quarter of a man helps a little (without one 5.0). The two mezzos both in Flosshilde bring less (4.7): `f8` is the brightest of all nine, `f5` among the darkest. Half and half of them lies 4.9 dB from `f5` and 5.3 from `f8`, so nearer to neither than some real pairs are to each other.

*A larger or smaller mouth* (`size`, a number of the singing alone; 10:13, before the run): the same three, Woglinde at 0.96 or 0.93, Flosshilde at 1.04 or 1.08, Wellgunde at 1. Same rule. The most that is allowed is the least that passes.

Result (10:14): **for Flosshilde yes, for Woglinde no; not all three pairs pass.** With Flosshilde (and a quarter of `m2`) at 1.08: Woglinde to Wellgunde 5.5, Woglinde to Flosshilde 6.2, Wellgunde to Flosshilde 7.3 dB. A smaller mouth for Woglinde lessens the first to 5.1. Without the man, Flosshilde at 1.08 lies 5.1 from both.
The first pair stays under the bound; in the music Woglinde sings higher too, which this test leaves out.

Sung (10:14): the known phrase, Woglinde 4 semitones up, Wellgunde as it is, Flosshilde 5 down (MIDI keys 67-79, 63-75, 58-70), and all three together, each up to 20-60 ms before or behind by a slow course of its own. No jump of 8 dB but at changes of note. All three sing one performance moved up or down, so their vibratos are nearly the same; three performances would blend better.

**Leaps in `free-e4-second`'s training, and a guard** (the coordinator saw them; found 10:26). Six rows of its log have a mean distance of 932 to 5.4 million where 1.1 is usual: about one draw in each, up to 170 dB too loud, held by the ceiling and the clipping. Sought with 8000 sounds drawn as in training, frames louder than the real one's loudest by more than 40 dB:
1 in `free-e4`, 7 in the second seed at 9,000 steps, 2 at 14,000. The four worst at 9,000 are low notes (221-308 Hz) with several *standing noises* large together, two or more of them beyond 1.4: there the network's outputs run to 73 and all rest on the ceiling. The ceiling makes the number finite, not small: exp(20) is 174 dB.
*Can singing meet it?* On training takes with the standing noises held: 8000 sounds, none over 11 dB. But with blends of three, 7 semitones off, 4 dB louder or softer: 13 of 40,000 over 20 dB, 3 over 40, the worst 113 (at 71 Hz; two at 117 and 125 Hz). **So yes, rarely: a fault of the recipe, whatever the four conditions say.**
Cure in singing: `guarded` in `hybrid.py`, on for `free` in `sing.load`: no frame more than 12 dB over the usual strength for the loudness asked. The same 40,000: none over 20 dB, 15 over 10. It alters 152 of 4800 everyday sounds. The game needs the same few lines. The colour of such a frame may still be wrong; only its strength is held.
Cure in the recipe, for the next network: the guard in the training too, and standing noises cut at 2.

Result of `free-e4-second` (10:29; its best standing values, set 35 of 49; no step left out): alone it fails too, in one band. **The mean of the two seeds keeps all four conditions, so by the rule above the recipe passes.**

| | first seed, women; men | second seed | mean |
|---|---|---|---|
| jumps on takes (bounds 7.0, 4.2) | 0.0; 0.3 | 2.5; 1.5 | 1.3; 0.9 |
| on performed curves, singly, in a blend | 1.5, 1.8; 1.4, 0.8 | 3.3, 3.6; 0.8, 1.8 | 2.4, 2.7; 1.1, 1.3 |
| movement | 0.90 0.90 0.87; 0.94 0.94 0.93 | 0.95 0.96 0.88; 1.03 1.02 0.93 | 0.93 0.93 0.88; 0.99 0.98 0.93 |
| bands, dB off | 1.49; 1.49 | 1.92; 1.52 | 1.70; 1.51 |
| noise less real, women | 0.4 1.4 0.6 2.8 | -1.9 -1.0 **-3.5** 0.8 | -0.8 0.2 -1.5 1.8 |
| noise less real, men | **-3.1** -1.4 -1.1 2.0 | -1.9 -2.5 **-3.6** 1.1 | -2.5 -2.0 -2.4 1.6 |

Did the leaps touch the second seed? Not visibly: its distance on the exam runs as the first's (1.005 against 0.994 at the end), and each leap is one clipped step in 20,000. Its poorer bands in women may have to do with them or not: two seeds cannot say. The guard alters none of the first seed's figures for jumps, movement and bands.

**The fourth look at validation** (10:30, before it). Takes of the part `val`: scales and arpeggios, vibrato and slow forte (women 26, men 21; vibrato alone would be 7 and 6), both seeds with their standing values and the guard, and mended `plain`. The recipe holds if the mean of the seeds keeps the conditions with this part's own real figures:
movement within a third, noise within 3 dB and `shared` under 0.15, bands no worse than mended `plain` by 0.2, jumps at most twice the real. The noise goes by every take that can be measured.

Result of the validation look (10:31): **it does not hold: two figures miss.**

| mean of the two seeds (first; second) | women | men | |
|---|---|---|---|
| movement | 0.89, 0.92, 0.87 | 0.97, 1.01, 0.97 | pass |
| bands, dB off (mended `plain`) | 1.56 (2.09) | 1.74 (2.23) | pass, far better |
| jumps a minute (real 2.1; 0.0) | 1.1 (0.0; 2.1) | 0.7 (0.0; 1.4) | men **miss** a bound of nought: the real ones have none in 64 s |
| noise less real | -1.8, 0.9, -1.1, 2.1 | **-6.3** (-5.2; -7.3), -2.9, -2.4, 1.4 | men **miss** at 200-1200 Hz: too clean |

So what is wrong is one thing, seen in training and validation alike: men sing too cleanly between their low partials. All else carries over to takes not learned. The second seed is worse than the first in every noise figure of men's lower three bands. The first seed stays the network in use, not validated. That was the fourth look; no choice was made by it.

**The three Rhinemaidens stand** (told by the coordinator between 10:15 and 10:31): the owner on the first four files, "rhinemaidens are pretty good. they do sound distinct". And then: "they are slightly too similar, but they are distinct. you can set them farther a part if you can". So the bound of 6.2 dB was right. These three stay as the fallback, and one more set is to be made. They are data now, `singers.toml` (`sing.py --who woglinde`), for `free-e4-rest` alone:
if another network is used, the second seed's too, they must be measured there again.

**The Rhinemaidens farther apart** (10:33, before the search; one round, on `free-e4-rest`). *Aim:* all three pairs over 6.2 dB, measured as before; the brightness above 2.5 kHz in the same order, 2 dB between each; and for each voice at most 7 jumps a minute on held notes of her own performance, and its noise in each band no more than 3 dB outside what the nine real women have in it (the middle of each one's training takes).
Flosshilde stays. For Woglinde the 266 blends with a mouth of 0.92, 0.96 or 1, for Wellgunde the same with 1, 1.04 or 1.08, each at her singers' usual brightness or 3 dB to her side of it, within the women's own usual (-18.2 to -5.5 dB). Taken: the trio whose nearest pair is farthest apart.
*Her own way of singing*, middles of real women's training takes (vibrato and slow forte, `../curves/moves.py`):

| | vibrato a second | depth, cents | step from note to note | begins a note | performer's places |
|---|---|---|---|---|---|
| Woglinde | 5.8 (`f1`, `f4`) | 95 (`f4`) | 40 ms (`f4`, `f9`) | from above, 30 cents (`f4`) | `f4:0.5,f9:0.5` |
| Wellgunde | 4.9 (`f7`; `f3` 4.8) | 125 (`f2` 123, `f9` 127) | 60 ms (`f2`, `f6`) | from below, 36 cents (`f2`) | `f2:0.5,f6:0.5` |
| Flosshilde | 5.4 (`f5`) | as performed | as performed | as performed | `f5:0.67,f2:0.33` |

Rate and depth are set on the performer's own vibrato; the steps and beginnings are the performer's, as those singers make them. How soon the vibrato wakes tells no one apart (0.2 to 0.3 s in all nine). Brightness against loudness neither, as the voice makes that itself.

Result (10:40): **all three pairs over the bound: Woglinde to Wellgunde 6.6 dB (was 5.5), Woglinde to Flosshilde 6.8 (6.2), Wellgunde to Flosshilde 7.3 (7.3).** Woglinde `f3:0.5,f4:0.5` with a mouth of 0.96 and 3 dB brighter, Wellgunde `f2:0.5,f6:0.5` as she was but at -18.2 dB of brightness (3 asked, 1.7 given: the edge of the women's range), Flosshilde as she was.
As first sung Wellgunde and Flosshilde failed the noise check above 6 kHz (0.6 and 2.4 dB beyond the bound), and so do the first three's Wellgunde and Flosshilde (2.5 and 3.8). So their breath is laid 1.5 and 3.5 dB lower by hand (`breath`); the distances above are with it. Then all three hold, with no jump in 3.2 s of held notes each (little to judge on).
Vibrato measured in the sound, on the last long notes: 5.9, 4.8 and 5.2 a second, 121, 149 and 128 cents. In `singers.toml` as `woglinde_far` and so on, sung each from her own performance; not yet heard by the owner. Pairs over the bound were 637 of 1.2 million in character: with blends of at most half a person there is little more to gain on this network.

**Why are men too clean between their low partials?** (10:45.) All on training takes; validation is not steered by.
*A distance of its own below 3 kHz* (`low`, not kept in the code: windows of 2048 and 4096, 100-3000 Hz), tried on `free-e4` before any training: with noise under 1.5 kHz raised by 2, 4, 6, 9 dB it does not fall but rises, in men by 0.003, 0.011, 0.024, 0.058 (error at 4 dB 0.001). It asks for no more noise, so a network trained on it would have come out no better: **not trained.**
*The shape of the gap* says why: against the real, our men lack 3 to 5 dB at two and three sixteenths of the way from one partial to the next, close to the partial, and in low notes 5 to 6 dB all the way. That is a partial's own unrest, not breath: a real pitch trembles from cycle to cycle, ours follows its curve (100 points a second) exactly, and the network cannot move the pitch.
*Test, before the run:* pitch trembling laid on `free-e4-rest` between 8 and 60 Hz, 3, 6, 10 and 15 cents, each draw its own. It is a cause if at some depth the distance itself (`low`, and not worse in `distance`) falls by more than two errors in men, and the same depth brings the gap's shape nearer.

Result: **not the tremble.** In men `low` rises at every depth (3 cents +0.007 ± 0.005, 6 cents +0.033 ± 0.005), and `distance` does not fall.
*Second and last suspect, before the run* (10:45): the room. The recordings were made in rooms; what a wall sends back of the pitch a moment ago lies beside and between the partials of now, the more the lower and slower the voice. A network that filters each moment by itself cannot make it, and need not: the game lays its own hall. Test: a small room (noise falling by 60 dB in 0.3, 0.5 or 0.8 s, 10 to 25 dB under the voice) on `free-e4`.
The same rule: a cause if both distances' sum falls by more than two errors in men, and the gap's shape comes nearer.

Result: **not the room either**; every room makes both distances worse, the smallest too. So three things that could fill the gap are all refused by the distance the network learned from: as it was trained, with its standing noises drawn anew for each sound, it lacks nothing on average.
What is judged and sung is another thing: the standing noises at one chosen place. *Check* (10:46, before the run): the same men's training takes with the standing noises drawn (`--stray 1`, five draws). If the noise at 200-1200 Hz is then within 1.5 dB of the real, the network is right and the one place is wrong for men.

Result: **no: men are 3 dB too clean there on average, too.** Over five draws the noise at 200-1200 Hz is -3.1 dB off the real on 28 slow forte takes and -3.4 on 14 vibrato takes (single draws -0.9 to -5.8). So the chosen place (-1.3 and -3.1) is no worse than the draws. The high bands differ widely between draws (-1 to +15 dB), which is why one place is chosen and not drawn.
Three suspects refused, one check failed: **the cause is not found, and by the rule of two attempts the line rests.** What is left is 3 dB in something that lies 26 dB under the partials; whether anyone hears it is not known. The bound stays.

**`free-e5`** (10:49, before any result): `free-e4`'s recipe, seed 1, with two changes that are to cure nothing in the sound: the guard in the training, its standing noises ended at 2 (`--guard`); and 28 groups of training takes left unlearned (`--hold FILE`, a list kept outside the repository: 18 of men, 10 of women, drawn by chance), to judge on in validation's place. Questions:
1. *Do the leaps go?* Yes if no row of its log has a mean distance over 3 and none of 8000 sounds drawn as in training is more than 20 dB over the real one's loudest.
2. *Is what validation showed there in all unlearned takes?* The men's noise at 200-1200 Hz on the held takes, slow forte and vibrato, with standing values chosen on the learned ones. If more than 3 dB too clean, the held takes are the measure from now on; if not, it came of those few takes or of chance.
3. The four conditions on learned takes, as ever: no worse than `free-e4`, or the changes cost something.

*The jumps' bound, for looks from now on* (written before the next): twice the real rate, or the most the real count allows if that is more: the upper 95 % limit of a Poisson count (3.0 for none heard, 4.7 for one, 6.3 for two, 7.8 for three), over the seconds counted. The look at 10:31 stays judged by the old one.

**A limiter at the end** (10:57): `limit.py`, used by `sing.py` and `listen.py`. No 0.1 s more than 16 dB over the middle of what sounds, no peak more than 23; `limit.py FILE...` tells how loud a file is, and every file is checked so before anyone listens. On 519 recordings of real singing the loudest 0.1 s lies 9.5 dB over the middle in half of them and 18 in one of twenty.
Made-up leaps of 60 and 113 dB for 5 ms came out within the bounds; a sound within them is not touched. Everything sung from `free-e4` for the ear so far has 13 dB at most.
*Its middle, mended (13:36).* It was counted from a share of the whole file, so for a maid who sings 29 % of a scene it was the middle of her rests: Wellgunde was turned down by up to 11.5 dB over 8.5 s, and her held notes had 7 dB between the softest and the loudest where she had sung 16. She was asked nothing odd, and the network answers 3.0 to 3.7 dB over the asked loudness for every maid and for Siegfried. Now the middle is that of all within 25 dB of the loudest second. No held note of the four is turned down by more than 0.2 dB. Leaps of 5 ms end within 0.5 dB of the bounds; five of 25 dB for 0.1 s within 1.6, nearly as before where the old one worked. On 519 recordings the loudest 0.1 s lies 9.4 and 17.2 dB over the middle (9.6 and 18.3 the old way), so the bounds stay. The words tools tell the limiter their notes, and then the middle is the notes' own, however few; without notes one who sings under a second in a long file is still measured by the rests. `check_limit.py`.

*What the game needs for `free`, beside the network and its sound:* the guard (`guarded` in `hybrid.py`); this limiter, which in the game must go by the loudness asked for, since a song's middle is not known ahead.

**The Rhinemaidens' ways of singing from the performer** (11:05, before the run). The habits trial (`../curves/HABITS.md`) found that the performer's own numbers for each singer carry vibrato well, so nothing need be set by hand. A third set: voices as in `*_far`, the performer singing from two halves for each maid, no `vibrato` line. (Flosshilde's performer in `*_far` had two thirds of one singer: mended to half and half.)
It becomes the maids' data if its pairs are no closer than in `*_far`: the voices are the same, so their 6.6, 6.8 and 7.3 dB stand; the ways of singing are compared by `moves.py` on the known phrase, twelve performances for each maid: the mean over its measures of how far two maids' crowds lie apart, over the real women's own spread. No closer: for no pair lower by more than the spread between two halves of the twelve.

Result (11:12): **no; `*_far` stays, with Flosshilde mended.** How far apart the ways of singing are, twelve performances each:

| | Woglinde, Wellgunde | Woglinde, Flosshilde | Wellgunde, Flosshilde |
|---|---|---|---|
| `*_far` (halves of the twelve) | 0.54 (0.56, 0.55) | 0.58 (0.60, 0.58) | 0.36 (0.34, 0.43) |
| from the performer alone | 0.44 (0.47, 0.46) | 0.43 (0.49, 0.41) | 0.20 (0.22, 0.23) |

The performer alone gives 5.8, 5.1 and 5.3 swings a second of 89, 125 and 127 cents: right for each of its singers, and Wellgunde comes close to Flosshilde. *A fault of mine, mended first:* the depth set by hand was measured over whole breaths, so Wellgunde's held notes swung 170 cents where 125 were asked, more than any of the nine women (84 to 145). `swing` now goes by the held notes: 89 and 130 cents. The four `*_far` files sung before 11:08 have the old, too wide vibrato.
What setting it by hand costs: it smooths the pitch, so steps from note to note take 70 ms, not the performer's 50 to 60.

*What does the guard touch in a song?* The live trial counted 258 of 2124 frames in Woglinde's phrase. They are all in the silences: asked for 67 dB and more under the loudest, the network goes less low, still 39 dB and more under the singing. In what is sung no frame of any maid is touched, the loudest 7.4 dB over the asked where 13.7 is the bound.

**The men's missing noise, taken up by the performer agent** (told 11:12; its diary and `net-gap`, training takes only). Most of it is not in the held notes (-1.3 dB) but in the first 100 ms after a change of note (-4.5), above all after leaps; and part is the measure's: it hears no pitch under 130 Hz, so men's low notes drop out or are read an octave up. Best supported, not proven: the old note ringing on in the room.
So the noise figures of men above in this file are too harsh by up to some 1.7 dB, differently for each network. The measure is mended there, the condition split into held notes and changes with bounds set first, and all kept networks measured anew. Until then no new recipe against this and no look at validation. `free-e5` is still judged by the old rule.

**The Rhinemaidens are chosen** (told 11:14). The owner, of the trio with the vibrato set by hand against the one from the performer alone: "i think the second is better overall". So `woglinde`, `wellgunde` and `flosshilde` in `singers.toml` have the farther set's voices and sing as the performer does for two halves each. The first set, `*_far` and the hand-set vibrato (`swing`) are gone from the data and the code.
**Here the ear went against the measure**, which had the first of the two farther apart in all three pairs: distance between ways of singing is no aim in itself. It said how different, not how good; a vibrato bent by hand also slowed the steps between notes. This is closed; no more variants.

Result of `free-e5` at 20,000 steps (47 minutes; read 11:47, with standing set 38 of 49 as the chooser gave it; no step left out): **the leaps are gone, and it fails: too much noise, and men's bands. `free-e4-rest` stays in use.**

1. *Do the leaps go?* **Yes.** No row of the log over 3; of 8000 sounds drawn as in training 20 were over 10 dB, none over 20.
2. *Is what validation showed there in all unlearned takes?* **No.** On the 28 held groups (29 takes of men, 15 of women) the men's noise at 200-1200 Hz is 0.3 dB too clean. So the -6.3 of the fourth look is not explained by takes being unlearned; it came of those few takes, of the measure's fault, or of chance. The held takes do not become the measure by this question.
3. *No worse than `free-e4`?* **Worse.**

| | `free-e4-rest`, women | men | `free-e5-rest`, women | men | bound |
|---|---|---|---|---|---|
| bands, mean of 8 draws, dB | 1.49 | 1.49 | 1.96 | **2.62** | 2.44, 2.38 |
| noise between partials, four bands, dB | 0.4, 1.4, 0.6, 2.8 | **-3.1**, -1.4, -1.1, 2.0 | 2.1, 0.0, 3.0, **4.4** | -0.2, -1.4, 2.9, **4.9** | 3 |
| the same on the held takes | 1.0, -0.1, -1.0, 1.7 | -1.7, 0.1, 0.3, 1.6 | 2.7, 1.3, 1.2, 4.7 | -0.3, 0.3, 4.8, 3.5 | |
| jumps a minute, on takes | 0.0 | 0.3 | 0.4 | 0.2 | 7.0, 4.2 |
| the most jumps a minute, performed | 1.8 | 1.4 | 3.1 | 2.5 | 7.0, 4.2 |

Movement passes in both. (`free-e4` has learned the held takes, `free-e5` has not.) Which of the two changes cost it, or whether the standing set did, is not told apart: one seed. The first judging stopped for want of a data file and was run again; two empty tables it had left were deleted.

**A short room about the leaps: the distance refuses it too** (read 11:47). The performer agent's question: does the training's distance want the old note ringing on? Noise falling by 60 dB in 0.10, 0.15 or 0.20 s, 13 to 22 dB under the voice, on `free-e4`, only in windows of 0.25 s about changes of 3 to 14 semitones; 183 batches of men, 144 of women. **In all 24 cases the distance grows**, the more the louder the room: men +0.004 to +0.035, women +0.007 to +0.060, each at least 7 standard errors; the same between 100 and 1500 Hz alone. The mildest costs least.
So training with a room would not be asked for by this distance. It does not say there is no room in the recordings: the test's room is plain noise with one decay for all pitches, and it says nothing of a room under -22 dB.

#### How high and how low (26.12, 11:49, before any result)

The songs being written ask for more than our samples so far: sopranos to C6, basses to B flat 2, tenors on A4. The question: *from which note upward and downward does each voice break, and what goes wrong there?* Nothing is trained for it.

- **Voices:** the three Rhinemaids as in `singers.toml`; Siegfried (m2 0.4, m11 0.4, m1 0.2) and Alberich (m10 0.45, m8 0.3, m4 0.25) from the men's trial; a bass (m8 0.5, m10 0.25, m4 0.25); a high soprano (f4 0.5, f2 0.25, f3 0.25: the three with the most over A5). On `free-e4-rest` and on `plain-weia`.
- **Sung:** each semitone by itself, women F3 to F6, men F1 to F5, 1.6 s with a vibrato of 5.5 a second and 60 cents to either side; ah, ee and ooh; at the singers' usual loudness and 6 dB over it.
- **Measured** on each note: noise between the partials in four bands (`../scratch.py`, held notes); ten bands of colour, how far from the nearest real held note of that sex and vowel within 2 semitones (over the highest and under the lowest real ones: from those at the edge); how much louder than asked; jumps (a band moving by over 6 dB in 10 ms).
- **Bounds:** what 95 % of real held notes of the lessons keep, women and men apart, those within 3 semitones; for the colour, each real note against those of the *other* singers. For loudness 3 dB, for jumps the real rate's 95 %.
- **It breaks** at the first note outward from C5 (women) or A3 (men) from which two semitones in a row are out of bounds in the same measure, by the middle of the three vowels. Told apart for usual loudness and for 6 dB over.
- Beside it: seconds of lessons at each note, in all singers of that sex and in the voice's own.
- **Gestures**, each beside the same one a fifth lower (women) or higher (basses): octave leaps of 0.24 s up to C6, a whole-tone trill of 2 s at 6 a second about B5, A flat 5 held 6.4 s, B flat 2 held 3 s. Out of bounds if the loudest or the softest 10 ms, against the middle, is over 3 dB farther out than in the lower one, or the noise more than 3 dB.

The colour's bound says little over the last real note: it then only says how unlike the edge a note is, and a real C6 is unlike a real G5 too. Where only that fails, the note is called *unknown*, not broken.

Result (read 12:06 to 12:08; 3652 notes sung on the processor, against 4920 real held notes of women and 7574 of men): **`free-e4-rest` carries up to C6 and, on "ah", down to about B2; lower it grows rough. `plain` breaks nowhere asked for, but is too clean for a man everywhere.**

Seconds of lessons, all singers of the sex (the countertenor left out): women G5 47, A flat 5 14, A5 3, B flat 5 1, B5 0, C6 1; men F4 513, G4 55, A4 4, B flat 4 and over 0; C3 818, A2 26, G2 9, F2 23 (one bass).

| voice, on `free` | upward, usual loudness | 6 dB over | downward, usual (middle of three vowels) |
|---|---|---|---|
| Woglinde | C6: 3.8 dB quieter than asked; C#6 noise | B5: quieter | F#3 region: noise |
| Wellgunde | C#6: noise, quieter | C#6: quieter | G3: noise |
| Flosshilde | C6: noise, quieter | C6: quieter | F#3: noise |
| high soprano | C#6: noise | C#6: noise | G3: noise |
| Siegfried | C#5: noise | B4: 1 to 4 dB too *clean* at 3-6 kHz | B flat 2: noise |
| Alberich | B4: noise | B4: noise | G2: noise |
| bass | C#5: noise | C#5: noise | G2: noise |

*Unknown*, not broken: the sopranos' colour from B5 (B flat 5 louder), further from any real note than real ones are from each other; no lesson says what is right there. `plain`'s sopranos carry to D6 or E flat 6 but for the same colour.

- **The middle of three vowels hides the worst: "ah" low down.** Noise at 200-1200 Hz, bass and Alberich, against real men's middle: B flat 2 -10 and -11 against -23 (95 % of the real ones under -16), A flat 2 -8 against -24, C3 -15 and -16 against -23, F3 -24 and -25 against -28. "Ee" and "ooh" are within the real ones at B flat 2. Siegfried's "ah" on C3 and D3 is as rough (-14, -15). So on "ah" the men break at about B2.
- **The gestures hold**, all but one: Flosshilde's trill is 3.8 dB more uneven than lower down. (The rule also marks the softest 10 ms of three long notes and leaps; for the long note I looked, and it is its beginning and end. Inside the A flat 5 of 6.4 s nothing falls more than 5.7 dB, against 4.8 a fifth lower.) The trill sung was A5 to B5, not about B5 as written. The rule's comparison of noise says nothing, since `plain` changes as much between the two heights: fewer partials lie in a band.
- **A cure without training, for the low "ah"**: the breath 6 dB down and the chance halved (`--breath -6 --heat 0.5`) gives at B flat 2 -20, -16, -11, 0 dB in the four bands (bass) where real men have -23, -12, -10, -1; "ee" and "ooh" stay within the real ones. At F3 the same is 5 dB too clean, so it must fade out from B flat 2 to F3. Tried on these notes only, and heard by no one.
- **For the top**: ask for the missing loudness (3 to 4 dB at C6, 5 to 6 at C#6). Not tried.

The countertenor is among the men's real notes, so the men's bounds over A4 are mostly one light voice's. Under 75 Hz (D2) the measure reads no pitch.

#### A rule by pitch for the low "ah" and the top (26.12, 12:09, before its numbers are set)

In `singers.toml` under `[reach]`, used by `sing.py` for every voice on `free`: low down less breath and a calmer chance, fading out upward; high up as many dB more as the voice falls short. **It stays if**, on notes not used to set the numbers (other takes of the real men, other draws, another vibrato and another length of ours):

1. *Low:* at every semitone from A2 to F3, on all five vowels, for the bass blend and Alberich, the noise in each of the four bands (middle of three draws) lies within what 95 % of the real men's held notes on that vowel keep, neither rougher nor cleaner. Siegfried the same from C3.
2. *No step:* between neighbouring semitones from A2 to G3 no band's noise changes by over 1.5 dB more than it does without the rule; on a glide of 4 s over the same way neither the loudness (0.1 s) nor a colour band moves faster than without it, by more than two draws of it differ.
3. *Top:* the level within 1 dB of what was asked, at every semitone from G5 to C#6, for the four women, at usual loudness and 6 dB over (middle of five vowels and three draws); noise and colour no worse than now by more than two draws differ.
4. *Elsewhere the same bits:* from F#3 to G5 a note sung with the rule is the same file as without it, and the chance is drawn alike everywhere.

One fails: the numbers may be set once more; then what fails is told as it is.

First check of the rule by pitch (12:33; breath -9 dB at B flat 2 to 0 at F#3, chance 0.5 at A2 to 1 at C#3; high up no table would do, since at C6 the shortfall is 0 to 9 dB by the vowel, so the voice measures its own loudness and makes up what is missing):

- *Low:* bass and Alberich all 360 figures within the real men's, where 34 were out; from the real middle 1.7 to 2.6 dB on average, where it was 2.2 to 6.5. Siegfried 1 of 120 out ("ah" on D3, by 0.2 dB), where 6 were.
- *Step:* the glides move no faster than before. Of 600 steps between neighbours two are over the bound (1.99 and 1.67 dB more, at B2).
- *Top:* **fails**: 1.0 to 2.0 dB too loud from A5, evenly: the aim was 1.6 dB too high. The vowels, 11 dB too quiet at worst, now lie within 1 dB of each other. Noise and colour as before.
- *The same bits* from F#3 to G5: 78 of 78.

Set once more (12:33): the aim 1.6 dB lower (`HELD`), the chance rising to 1 only at E3. Checked with fresh draws.

**The noise condition, mended** (12:27; `../scratch.py`, by the performer agent). From now on the noise is judged on held notes and on the first 100 ms after a change apart, and the bound is what 9 of 10 real singers keep against the middle of the others of their sex. `free-e4-rest` passes (no figure of 8 out, women and men); `free-e5-rest` fails (2 and 1 out), `free-e4-second-rest` fails (men 1 out), `plain-weia` fails (4 and 6). So with its two old conditions `free-e4-rest` now keeps all four; its second seed does not. Its weak place: men after a change, 200-1200 Hz, -6.0 dB against a bound of 6.2, which two outlying men make wide. No fifth look at validation is spent on it; that waits for the network that would ship.

Second and last check of the rule by pitch, on fresh draws (12:49): **what it was made for it does; by the letter it fails in five places, all small, and it is not set a third time.** It stays in `singers.toml`, unless the ear refuses it.

- *Low:* bass and Alberich 0 of 360 figures out of the real men's (36 without the rule). Siegfried 3 of 120, all on "ah", by at most 0.2 dB too rough (6 without).
- *Step:* the glides move no faster. One step of 600 is over the bound of 1.5 dB ("ah" from A2, highest band, bass: 1.7).
- *Top:* from B5 to C#6 within 0.4 dB of the asked, where 5 dB were missing and up to 11 on single vowels. Out: Woglinde's G5 1.2 too quiet (the rule begins above it), Wellgunde's A5 and B flat 5 1.1 and 1.6 too loud, as they were before: the rule only adds. Noise and colour move by under 0.1 dB.
- *The same bits* from F#3 to G5: 78 of 78.

It holds for `free-e4-rest`; another network needs it checked again. For the game: one number a frame for the breath, one for the chance, and high up the frame's own loudness, averaged over a quarter of a second with 0.12 s ahead.

*For the ear* (`sung_words.py`, numbers as above): Wotan's farewell, bars 49 to 53 and 59 to 62, by the bass blend, without and with the rule; Helmwige's call, bars 53 to 60, by the high blend, her trill made by hand. On "-heit" (B2) the noise at 200-1200 Hz falls from -16 to -25 dB, on "von" from -12 to -23; real men have about -23.

**Settled by the owner's ear** (told by the coordinator, 12:54): "2nd wotan is better, helmwige is good"; the second is the one with the rule. So the rule stays, the sopranos' top is taken as it is, with no lessons shifted up and no new material for it, and both blends stand in `singers.toml` beside the maids, as `wotan` and `helmwige`. Their way of singing is noted in equal parts, unlike the voice: `../words/words.py` takes the names in `--who` for the performer and leaves out the shares, so that is what was heard.

**The chooser of the standing noises stands in the repository** (`rest.py`; tried 12:48 to 12:57). On `free-e4-20000`, with the measure as it was at the time of the first choice, it picks the same set of 49 as then (number 22), and with `--at` it writes the same weights as `free-e4-rest-20000`. Under ten minutes on the processor alone. With today's `../scratch.py` it has not been run: that may pick another.

#### The fifth look at validation: the voice in use (26.12, 13:31, before it)

The words network's verdict is no, so `free-e4-rest` stays the voice, and the one look kept for the network that would ship is spent on it. One look, nothing chosen by it, nothing done about it.

- **What sings:** `free-e4-rest-20000` as a game would have it: the guard on, the standing noises at their rest (`stray` 0), the rule by pitch on (`[reach]`), nothing else laid on. Each singer's own place, on the recording's own pitch, loudness and brightness. Beside it, for knowledge only: the same without the rule by pitch.
- **On what:** the takes of the part `val`, scales and arpeggios, vibrato and slow forte, as in the fourth look: 26 of women; of men 21 for bands, movement and jumps (without `m10`, as ever) and 24 for the noise (with `m10`, as its table has him).
- **It is validated if all four hold, in women and in men:**
  1. *Noise* (mended, `../scratch.py`; bounds in `../curves/README.md`, "The noise condition, mended"): ours less the recording, the middle of a singer's takes, then of the singers, then of three draws; none of the 8 figures of a sex, rounded to 0.1 dB, over its bound. Women held 4.1 4.3 4.0 4.0, change 4.0 5.8 4.1 4.6; men 9.5 5.6 4.9 4.4 and 6.2 4.8 4.8 3.3. And `shared`, the middle over the takes, under 0.15 in every draw. A figure that cannot be read counts as failed; under 5 singers read is told.
  2. *Bands*: by the mean of 8 draws, off the recording by no more than the mended `plain` on the same takes and 0.2 dB.
  3. *Movement*: the middle over ten bands within a third of the real at 1-4, 4-8 and 8-20 Hz; two draws.
  4. *Jumps* a minute in held notes: at most twice the real, or the most the real count allows if that is more (the upper 95 % limit of a Poisson count over the seconds counted; written 10:49, before this look). Two draws.
- **How blind it is:** not wholly. The fourth look has shown this very network's bands, movement and jumps on these takes, without the rule by pitch; all held but men's jumps, by the old bound. New are the noise measure, its bounds, and the rule by pitch. The noise measure was mended after the fourth look had failed by it, on training takes alone. The bounds come of whole singers' training takes; here a singer has one to seven, so chance weighs more, and both ways.
- On the processor, so its draws are others than the card's. The tools were tried first on 12 training takes: recordings read as in the table to the last digit, the voice within 0.3 dB of it at the middle.

Result (13:45; the look taken once, 13:31 to 13:45): **it is not validated. One figure of all fails: after a change of note men are 9.1 dB too clean at 200-1200 Hz, where 6.2 is allowed: over by 2.9 dB.** Everything else holds.

| noise, ours less real, dB; 200-1200, 1200-3000, 3000-6000, 6000-12000 Hz | held | change | |
|---|---|---|---|
| women, bound | 4.1 4.3 4.0 4.0 | 4.0 5.8 4.1 4.6 | |
| women | +0.3 +3.7 +1.0 +1.5 | -1.2 -0.2 +0.7 -0.1 | pass |
| men, bound | 9.5 5.6 4.9 4.4 | 6.2 4.8 4.8 3.3 | |
| men | -1.6 0.0 -0.3 +1.1 | **-9.1** -4.4 -3.4 +0.5 | **fail**, 1 of 8 |
| *men, without the rule by pitch* | -1.0 +0.4 -0.3 +1.6 | *-9.1* -4.3 -3.0 +0.9 | the same one |
| *men, with the rule, without `m10`* | -0.9 -0.6 -0.2 +0.9 | *-9.0* -3.8 -3.4 +1.0 | the same one |

| | women | men | |
|---|---|---|---|
| `shared` in three draws (bound 0.15; real 0.11, 0.07) | 0.100 0.106 0.104 | 0.070 0.065 0.072 | pass |
| bands, dB off (mended `plain`; allowed) | 1.38 (2.09; 2.29) | 1.62 (2.24; 2.44) | pass |
| movement at the three rates | 0.86 0.90 0.88 | 0.91 1.05 0.98 | pass |
| jumps a minute (real; allowed) | 1.0 (2.1; at least 4.2) | 0.5 (0.0; 2.8) | pass; by the fourth look's bound of nought men would miss |

- Three draws differ by at most 1.3 dB in any noise figure: the miss is not one draw's luck. All sounds were read, seven singers of each sex.
- The rule by pitch is not the cause: without it the same figure is the same. It takes up to 0.6 dB from the men's other figures, and leaves the women's as they are.
- It is the known weak place, on training takes -6.0 against 6.2. On takes never learned it is 3 dB worse. In held notes, which the fourth look's old measure mixed with it, nothing is wrong.
- *A slip in the rule above:* the men's takes are 21 with `m10` and 18 without, not 24 and 21. The choosing is as written; only my count was wrong.
- By the rule nothing is done about it. `free-e4-rest` stays in use, not validated.

#### Breath at changes of note, for men: tried, and dropped (26.12, 13:46 to 17:20)

Men's voices are too clean after a change of note: at 200-1200 Hz about 7 dB less noise between the partials than the recordings, 25 ms after the pitch is half-way. A rule that laid breath on by hand was set on half of the eleven men's training takes (1624 changes) and checked on the other (1425).

- **One size for every change of a step** brought the mean to 2.3 dB under the real one, just outside its bound. The owner heard a man who runs out of breath.
- **The real spread is wide:** half of the changes have under 4 dB more noise than ours, a quarter under 0.2, a tenth over 11.7; within a singer and a size of step they spread 1.42 times as far as with the rule.
- **What tells a strong one:** only the step, a little (5 semitones and more: down 10.2 dB, up 6.1), which takes the unexplained spread from 5.2 to 4.8 dB. The place in the breath, the notes' lengths, the loudness, its dip and the slide's length say next to nothing. One vowel only: whether a new syllable does it was not asked.
- **Each change drawing its strength from the spread** missed its bounds too (the middle change 2.2 dB too little, the ninth tenth 2.6; bound 2), and was over the whole spread no better than one size.

The owner, 26.12: "drop the breaths, if you can't figure out a way to guess." Nothing of it is left in the tools; the lack after changes stands as it is.

## The last round (#4413). Written 2026-12-26, before its first step

**What is taught**, all from curves measured anew (`again.py`): brightness over the edge that moves with the pitch, and the breath in the voice. `../INPUTS.md` is what each is told.

| Network | How | Seeds |
|---|---|---|
| plain, the mouth | `train.py ... plain --told --steps 8000`, as `plain-weia` | 2 |
| free, the voice | `train.py ... free --chance 8 --still 4 --movement 1 --reach --ceiling --told --high 6 --raised 2 --steps 20000`, as `free-e4` but for the last three | 2 |
| the performer | `../curves/train.py SHARED OUT --hidden 256 --layers 3 --drop 0.25 --words LABELS`, as `large-1` | 3 |

`--high`: excerpts of G5 and higher come up to six times as often. `--raised`: two excerpts more in each batch, a woman's curves moved up to between E5 and D6 at their middle, where there
are three seconds of recordings over G sharp 5; no sound is given there, only the loudness and the brightness asked for. How a note is played (rows 9 to 12) is 0 for singers: it did not help the
strings, and nearly all the lessons are sung on one vowel.

**The sound networks pass if both seeds do,** each held against today's on the takes of `test`, which none has heard:

1. *Colour:* the median distance to the real sound is no more than 1 % over today's.
2. *High notes:* with no `lift`, each key from G5 to C6 lies within 2 dB of the loudness asked, in the mean over the five vowels, held and in the high soprano's song. Today: up to 6.5 dB short.
3. *Leaps:* the 99.9th hundredth of the change over 30 ms, the whole and each of seven bands, is no more than 1 dB over today's.
4. *Noise:* what lies between the partials (`../scratch.py`, four bands) is in the mean no farther from the real takes than today's, within 0.5 dB.
5. *Breath:* told 6 dB more, there is 3 to 9 dB more between the partials from 1200 to 6000 Hz; told nothing, it sounds as in 4.
6. *Words:* 24 new German and 16 new English lines, sung once by women and men with today's performer's curves: neither recogniser worse by two standard errors in either language.

**The performer passes if two of three seeds do;** the one used is the middle one by the movement's measure. Against today's `large-1`, on `test`, the notes' written loudness laid on:

1. *Movement:* the mean distance of `../curves/judge.py` is no larger than today's.
2. *True:* with four draws no fewer notes lie within 50 cents of the written pitch than with today's sixteen.
3. *Loud:* notes told -8, 0, and 8 dB lie within 1.7 dB of it in the mean, over what the singer has at that key anyway (`singers.by_key`), with no rule after it (`at_loudness`).
4. *Together* (added 23:15, before its first step; main's): told that half of the vibrato is taken away, 40 to 60 % of its depth is left, and pitch, times, and loudness stay: at most 1 % fewer notes within 50 cents,
   0.5 dB, 0.3 Hz of the vibrato's rate, 10 ms of the slides. Told nothing, no change: its depth within a tenth of the real takes', or nearer to them than today's. Then `together.narrowed` can go. If this costs 1 to 3
   anything, the made lessons for it are left out and the rule stays.

What fails is told with its figures. No second set of numbers is tried on the same lines or on `test`. If only one network of a kind passes, today's stays in its place, so far as the new edge
lets old and new be used together: under D sharp 5 they mean the same.

**How these are read,** settled before the first step too, with the tools (`round_judge.py` here and in `../curves`):

- Both sing as the game does: standing noises at their rest, the guard, `[reach]`'s breath and calm; today's with `lift`, the new without. Nothing is told of breath but in 5.
- `plain` is never heard itself, only what it does to the consonants and the vowels' colour: 1, 3, and 6 bind it. 6 is sung by a new free and a new plain together, seed by seed.
- 2: held with a vibrato, at the singers' usual loudness and 6 dB over it; the song is Helmwige's call, by today's performer.
- 4: the middle over women's takes and over men's in each of four bands, less the real takes'; the mean of these eight, without their signs.
- The performer's 1, and which seed is the middle one: 24 draws of each network, today's too, not 2 (settled 27.12., before the round's first verdict): the strings found that three draws wander by 0.013 to 0.023.
- The performer's 3: the mean of each note's miss *without its sign*, for each of the three, notes of 0.15 s and more. That is the stricter reading.

### Men's low notes, and the lesson's short windows (2026-12-26, 23:40; measured before any sound network of this round)

The brass found that the lessons' distance itself asks low notes for too much noise (`../brass/README.md`, "Where the tuba's breath ... come from"). So it is with men. Held notes, noise between the partials at 1.2 to 3 kHz, ours less the
real take's, the middle; `free-e4-rest`, each singer's own place on the real curves; and where the distance is least on made-up voices ("ah", vibrato, noise 20 dB under the partials) with phases unknown:

| keys | never heard, no rule | learned, no rule | never heard, with `[reach]` | made-up: five windows | made-up: 2,048 and 4,096 |
|---|---|---|---|---|---|
| to B flat 2 | +9.6 | +8.4 | +1.6 | +10 (the most tried) | +5 to +7 |
| B2 to D3 | +6.5 | +6.9 | +1.1 | +8 | +2 |
| D sharp 3 to F sharp 3 | +4.8 | +4.7 | +4.1 | +5 | +2 |
| G3 to B3 | +3.3 | +3.1 | +3.3 | +3 (C4) | +1 |

With the phases right it is 0 everywhere. Learned takes are as far over as others: it is the lesson, not a lack of material, and `[reach]`'s breath is a patch over it that ends too low. In Wotan's place D sharp 3 to F sharp 3 stands at +4.9, and +6.6 at 3 to 6 kHz.

**If the tuba's trial with long windows holds,** excerpts of low notes learn by the long windows in this round, and the free network must also pass, with nothing of `[reach]` but `calm`:

7. *Low notes:* held notes of the men of `test`, as above: at 1.2 to 3 and at 3 to 6 kHz within 2 dB of the real in the middle, from B2 to D3, from D sharp 3 to F sharp 3, and from G3 to B3. Lower there are 109 moments: told, and it decides nothing.
8. *Beginnings:* over the first 0.1 s of the men's notes in `test` the distance by the windows 256 and 512 is no more than 2 % over today's. The consonants are 6, where half the lines are sung by Wotan.

If the trial does not hold, the round goes as planned, and 7 and 8 fall away.

**Before you use `--noise`** (27.12): it cures the breath and hiss between the partials of low held notes, which the common distance hardly hears. It also takes from the clarinet's low partials, whose tone at 3 to 6 kHz under 350 Hz came 4.4 dB under the recordings with it and 0.3 without (one seed, one instrument; `../brass/README.md`), so tell tone and noise apart (`../winds/apart.py`) before you keep it.

**The other cure, better on made-up voices** (`gaps.py`, `train.py --noise`; main's idea, 23:55): over held notes under 350 Hz the noise is judged by itself, between the partials, in windows of 16 cycles laid along the pitch, in nine bands up to
9 kHz. The common distance teaches all the rest there, but no noise. How many dB too much each asks for, "ah" and "oo", noise 14 dB under the partials:

| | F2 | B flat 2 | D3 | F sharp 3 | C4 |
|---|---|---|---|---|---|
| today's windows | 10, 10 | 7, 9 | 5, 5 | 3, 4 | 2, 2 |
| 2,048 and 4,096 | 3, 4 | 2, 3 | 1, 2 | 1, 1 | 1, 1 |
| the noise by itself, true pitch | 0 | 0 | 0 | 0 | 0 |
| the same, the pitch as the lessons read it | 1, 1 | 1, 1 | 0 | 0 | 0 |
| the same, noise 24 dB under the partials | 2, 2 | 1, 1 | 1, 1 | 1, 1 | 0 |

*A short trial, asked before its first step:* today's `free-e4-rest-20000`, taught 2000 steps more on the same lessons with `--noise`, nothing else changed: do held notes of men it has learned (each sixth take, no rule by pitch) come within 2 dB of the
real at 1.2 to 3 and at 3 to 6 kHz from B2 to B3, where they stand 3 to 7 over? If so the round's free network learns so, whatever the tuba's trial with windows says, and 7 and 8 bind it. If not, that trial decides.

Two things the cure changes in how the round is judged, settled now, since the old measure rewards too much noise:

- *Colour (1)*: takes whose middle pitch is under 350 Hz are judged by the windows 2,048 and 4,096 alone, the others by all five; both medians at most 1 % over today's.
- The weights kept are the last step's, as today's are, not those of the least distance.

*It failed* (27.12., 00:34), though it went the right way. Noise at 1.2 to 3 and 3 to 6 kHz over the real, learned men's held notes, no rule by pitch, before and after:

| | to B flat 2 | B2 to D3 | D sharp 3 to F sharp 3 | G3 to B3 |
|---|---|---|---|---|
| today | +8.4, +6.6 | +6.9, +5.3 | +4.7, +3.4 | +3.1, +1.5 |
| 2000 steps with the cure | +8.4, +7.9 | +5.9, +5.0 | +2.7, +2.1 | +1.2, +0.5 |
| the same, its moving chance held still (fewer takes) | +1.6, -2.5 | -0.2, -2.4 | -2.4, -3.8 | -2.2, -3.6 |
| the same, chance but no breath (fewer takes) | +9.3, +7.3 | +4.0, +2.3 | -0.4, -1.3 | -3.3, -5.0 |

So the breath is cured from B2 up. What is left is no breath: the network draws a chance 200 times a second, its partials tremble by it, and between a low note's partials that is noise. The common distance likes it for the same reason, and the
noise's own measure could not hinder it, for it taught the breath alone. Chance smoothed over 15 or 20 ms in singing brought nothing on this network.

*Asked, before its first step (00:55):* the same trial again, but the noise's measure teaches the tone too (`--noise 3`, its weight). The same rule: within 2 dB from B2 to B3 at both bands. It is the last trial of this kind. If it fails, first the
chance is slowed on low notes, to the speed at which real men's partials are measured to move, in today's network, and noise and movement are read. If that does not hold either, the round's free network learns with the cure and with no
moving chance on low notes (`--hush`: none under 200 Hz, all of it from 350): the third row says that this holds the noise, and what life it costs is told.

*It failed too* (27.12., read after 01:02), by itself: with the measure teaching the tone as well, B2 to D3 is left at +4.4 and +3.8, D sharp 3 to F sharp 3 at +2.3 and +1.8, G3 to B3 at +1.7 and +0.7.

**The chance slowed to what people do.** Each partial's own movement, in dB, along the pitch of real men's held low notes (600 to 3000 Hz, less what all partials do together): most at the vibrato's rate, clear of the breath up to 20 to 27
movements a second, and faster than that nothing can be told from breath. So the moving chance loses what is faster (`hybrid.slowed`, 20 Hz: half its power there, a tenth at 37) and keeps the strength of what is slower. (The first try, above, kept the whole
strength instead, and blew the slow part up.) In the same network, with no more teaching, on fewer takes: to B flat 2 +1.1 and +0.3, B2 to D3 +1.2 and +0.5, D sharp 3 to F sharp 3 -1.1 and -2.0, G3 to B3 -0.9 and -2.7.

*Main's word (before 01:24):* taught with it, for all notes at one speed (`--slowed`, the number in `lessons.toml`), if the movement left is near the real men's; women's partials are measured the same way, and if they move faster the speed follows the pitch.
Then the round begins with `--noise 3 --slowed`; the criteria stay as they stand.

Read before the free network began (01:26), dB of the partials' own movement by its rate; men's low held notes, and women's held notes:

| movements a second | 1-2 | 2-3 | 3-4 | 4-6 | 6-8 | 8-11 | 11-15 | 15-20 | 20-27 | 27-36 |
|---|---|---|---|---|---|---|---|---|---|---|
| real men | -3.7 | -6.6 | -6.5 | -3.4 | -6.9 | -10.7 | -12.9 | -15.9 | -18.7 | -21.5 |
| real women | -3.3 | -6.3 | -7.0 | -4.1 | -8.5 | -11.7 | -14.2 | -17.6 | -20.7 | -23.8 |
| men, today's network | -8.2 | -9.1 | -8.4 | -7.1 | -9.3 | -12.0 | -15.4 | -17.4 | -19.9 | -20.5 |
| men, cured and slowed | -7.3 | -9.2 | -8.0 | -6.5 | -9.6 | -12.9 | -16.3 | -19.8 | -23.1 | -24.7 |
| men, cured, chance still | -8.9 | -12.2 | -11.1 | -7.7 | -11.9 | -16.6 | -18.8 | -22.6 | -24.8 | -25.7 |

Women's partials move as men's do and no faster: one speed for all. Slowed, a voice keeps today's movement within 1 dB up to 11 a second and loses 1 to 2.5 from there to 20. Both are 1.5 to 5 dB calmer than people. In women the movement still stands over the
breath from 20 to 36 a second, so there a little is given away.

The round's free network: `free SEED --chance 8 --still 4 --movement 1 --reach --ceiling --told --high 6 --raised 2 --noise 3 --slowed --steps 20000`.

**Can the rules by pitch go?** (main's question, before the free network began) The new voices are judged with nothing of `[reach]`: no `calm`, no `breath`, no `lift`. Beside 7 stands what each of `calm` and `breath`, laid on alone, would change. If 7 holds
without them and neither brings the noise nearer to the real by more than 1 dB from B2 to B3, both go from the data and the code of the singers; if 2 holds too, `lift` goes with them.

### The singers' performer of the last round: failed (27.12., 03:39)

All three seeds fail 1 and 2 and hold 3 and 4, so today's `large-1` stays, with `at_loudness`. (`../curves/judge.py` with 24 draws, `../curves/round_judge.py`; `test`.)

| | today | seed 1 | seed 2 | seed 3 |
|---|---|---|---|---|
| 1. movement, mean distance (real singers from each other 0.115) | 0.098 | 0.115 | 0.119 | 0.122 |
| of it, the loudness' swing | 0.18 | 0.23 | 0.22 | 0.24 |
| 2. notes within 50 cents, %: today of 16 draws, the new of 4 | 98.7 | 96.7 | 97.0 | 97.2 |
| 3. told -8, 0, +8 dB, off in the mean, dB | not told | 1.26, 0.75, 1.07 | 1.23, 0.74, 1.07 | 1.32, 0.70, 1.04 |
| 4. told half the vibrato, % left | not told | 45 | 46 | 47 |

- 2 is only the draws: of one draw and of four today's network has 91.7 and 96.7 %, seed 1 91.5 and 96.7, seed 2 92.0 and 97.0, and with eight 98.0 and 98.2. It turns nothing round: 1 is a real loss.
- Without `at_loudness` eight of ten of today's breaths lie from 3.7 dB under to 3.4 over the middle it sets (real ones 2.6 under to 2.5 over), and those under 1.5 s 4.6 dB under it (real ones 0.6; 15 breaths). Note by note
  it gains nothing: 2.5 dB off the singer's usual loudness without it, 2.6 with it. So the short breaths are what is left to teach.
- At four draws, as the game has them, six times over: movement today 0.100, seeds 0.112, 0.107, 0.119; within 50 cents 96.7 %, and 96.8, 96.9, 97.1; the loudness' swing 0.80 dB, and 0.77, 0.76, 0.76 (real 0.93).
- `narrowed` is no longer to go: it is a cue (`../curves/together.toml`). At a half it leaves 42 of 84 cents, at a fifth 17.

### The mouth, `plain`: failed (27.12., 03:42)

Seed 1 fails 3 in one band of the eight figures (26.2 dB, today 24.8, at most 1 more), so not both seeds pass, whatever seed 2 shows, and today's `plain-weia` stays. It holds 1 with room to spare: 5.1 % nearer to the real sound from
F4 up, 7.9 % on low takes. Seed 2 is taught all the same, last in the queue: it tells whether the leap is the seed or the teaching, and so whether a second round of the mouth is worth it (main).

*Changed in 6 (27.12., 03:45, before any of its lines was sung):* the new voice sings them with today's mouth, not with a new one. The new mouth has failed, so that is the pair the game would have, and the lines may be sung only once. All
their notes lie under D sharp 5, where the old brightness and the new mean the same.

### One more performer, without changed copies (27.12., written 04:40, before its first step)

*Why the last one was flat.* Each lesson came five times: as sung with all told, as sung with nothing told, and three times with its slow loudness made steadier or livelier, two of these with the vibrato cut. `narrowed` cuts the
loudness' and the brightness' swing with the vibrato. The swing of the loudness in the lessons (649 breaths): as sung 1.02 dB, vibrato cut 0.54, of some notes 0.76, all five kinds together 0.86; the drift 0.78, livelier or steadier 0.71.
On validation and learned takes no row of what is told makes the notes less true.

*What changes:* each breath comes twice, as it was sung: once with all told, once with nothing. No other copy, and no row for the vibrato's share, which is a cue. All else as before: `large`, seeds 1 to 3, behind all that waits.

*The bar.* Two of three seeds must hold all four, on `test`; the middle one by movement is used, and then `at_loudness` goes:

1. *Movement* at most 0.103, the mean of four sets of 24 draws (`judge.py --draws 24 --first 100`, 200, 300, 400; changed at 05:00, before the first step: today's four sets gave 0.0986, 0.1060, 0.0947, 0.0984, so one set wanders
   by 0.005, as much as the bar leaves; today's mean is 0.099; two real performances lie 0.115 apart). An equal network would miss 0.098 every other time, and equal is enough where a rule goes for it.
2. *True:* of four draws, as the game has them, at least 96.7 % of the notes within 50 cents, today's own figure at four.
3. *Loud:* told -8, 0, and 8 dB each off at most 1.7 dB in the mean.
4. *Short breaths,* under 1.5 s (15): their middle loudness off at most 1.5 dB in the mean from the real takes'. Today's lean 4.6 dB too soft there.

`test` was read before for this performer, by the last round and by the studies after it, so a narrow pass is worth less than it looks. If it fails on movement alone, there is no further round: `at_loudness` then stays only for breaths
under 1.5 s, if that is the smaller rule.

*Added to this bar at 05:20, before the first step (main's):* in the lessons each note's loudness is told already; how a printed swell comes out was never measured.

5. *Swells:* 6 dB told over a breath's notes, and 6 dB under held notes of 1.5 s and more, each less the same draw told none: 4 to 8 dB in the middle.
6. *Lively without them:* a breath told no swell has at least nine tenths of today's swing and drift of the loudness.

*Changed at 05:45, before the first step, after seeing validation takes* (main's yes). The last round's seeds 1 and 2 were asked for 5 and 6 on `val`: the 170 breaths of four notes and more there, and the 142 long notes. Both failed the
held swell (2.6 and 2.5 dB of 6) and the drift (0.57 and 0.60 dB, today 0.73). `test` was not opened. So in the lessons:

- the rise under a note of 1 s and more is taken out of the curves as a straight line (`marks.leaning`, `marks.line`), told, and laid on again in playing, as the note's loudness is;
- in half of these notes, by lot, it stays in the curves and is told as unknown: that is a note with no hairpin printed, sung with the singer's own rise in it;
- the row for the swing inside a long note is 0: no score says it.

Judged as a score without hairpins is told, all rises unknown, but where 5 asks for one. Of the bar nothing moves; the drift of 6 (0.73 today) is the one to watch: if the half with an unknown rise does not bring it back, the performer has failed.

**Seed 1 fails** (`test`, 06:21): 1. movement 0.1028, holds. 2. true 97.4 %, holds. 3. loud, off 1.31, 0.77, and 1.01 dB, holds. 4. short breaths off 1.55 dB, *fails*. 5. over a breath 5.7 dB, holds; under a held note 1.6, *fails*. 6. lively untold,
swing 0.96 (today 0.97), drift 0.60 (0.64), holds: the notes with an unknown rise did bring it back.

*The ruler of the held swell was wrong, and is changed after `test` was read for seed 1:* since 05:45 a rise is told from the note's beginning to its end, but the judge still took the last third less the first, where a perfect line of 6 dB reads 3.0. It is now
`marks.leaning`, the unit told; 4 to 8 dB stays. By either ruler seed 1 fails: on `val` told 6 is 1.3 dB more than told nothing by the old one, 2.7 by the new (alone 4.0; told -6: -3.1). The line is laid on exactly, so the network sings 2 to 3 dB
against it. Seeds 2 and 3 were taken out of the queue before their first step until the cause is found.

*Why it sang against the line* (06:27, `val`, on the processor). Not the span: the line is fitted and laid on over the same. Not the course of real swells: on the takes' own marks the network's level goes as the lessons' does, tenth by tenth, and leans by
+0.7 dB where 4 and more are told, by -0.8 where -4 and less. But in the lessons the rise told is always the one that the breath would have had anyway: told nothing, the network rises by 4 dB in those same notes. So it learned "what I would have
done, less what I am told", and where a score prints a hairpin that the breath would not have, the rest is a swing the other way. A line of +6 or -6 dB under held notes comes out so (the middle, alone; less the same draw with no line):

| told | +6 | -6 | the right way |
|---|---|---|---|
| the rise | 4.0; 2.9 | -3.1; -4.4 | 84, 77 % |
| only that a line is laid on | 6.5; 5.4 | -5.5; -6.6 | 91, 91 % |
| nothing | 7.2; 6.0 | -4.8; -6.0 | 92, 83 % |

*The last teaching* (main's; written 06:35, before its first step): the lessons as they were, but the size of the rise is not told, only that it is laid on (row 3 is 0, row 5 as before). Seeds 4 to 6, two of three must hold 1 to 6, the middle one by movement
is used. `test` was read for seed 1 and for the last round, so a narrow pass is worth less than it looks. **If only the held swell fails** in two or more, it is no reason to refuse the performer: it is then never told of a line (row 5 is 0
too), and the line is laid on as the game does with today's performer. So told, a line of 6 dB up and one down must still each come out at 4 to 8 dB in the middle for the seed that is chosen, by the new ruler, alone (less the same draw it is 6 of itself). If anything else fails in two, today's stays, and there is no further round.

**It holds** (`test`, 07:30): seeds 4 and 6 hold all, seed 5 fails movement. The middle one by movement, **seed 4, is the singers' performer**, and `at_loudness` goes.

| | bar | seed 4 | seed 5 | seed 6 |
|---|---|---|---|---|
| 1. movement, the four sets' mean (today 0.099) | 0.103 | 0.1013 | *0.1077* | 0.1010 |
| 2. true, of four draws, % | 96.7 | 96.8 | 97.0 | 96.9 |
| 3. told -8, 0, 8 dB: off | 1.7 | 1.33, 0.82, 1.08 | 1.31, 0.72, 1.02 | 1.31, 0.77, 1.04 |
| 4. short breaths off, dB | 1.5 | 1.42 | 1.43 | 1.45 |
| 5. 6 dB over a breath; under a held note | 4 to 8 | 5.8; 5.0 | 5.8; 5.1 | 5.9; 5.2 |
| 6. untold, swing (today 0.97); drift (0.64) | 0.87; 0.576 | 0.95; 0.58 | 0.94; 0.58 | 0.97; 0.60 |

What it is worth, in plain words: it is not livelier than today's (0.101 against 0.099) and is as well in tune; movement, truth, short breaths, and drift hold only narrowly; and `test` had been read before for this performer. The gain is that the score
is obeyed, each note's loudness and the hairpins, and that `at_loudness` goes. Today's stays the default until the owner has heard the two side by side.

**What the bar lacked: the whole way.** It judged the performer alone, never with the voice and the mouth after it. This performer is told the words, so its level falls at consonants as the recorded singers' does, and the mouth's rules (`../words/mouth.py`), which
were set on a level that knows no consonants, shut the voice there once more. That could have been seen before the seeds.

*The rule for it, written 07:35, before it was read.* Real songs' consonants inside a breath, by kind (narrow with voice; shut or hissing with voice; voiceless; a cluster by its hardest), against ten German lines sung by a man's and a woman's place on a made-up tune: how deep the
level falls at the least, dB under the two vowels beside it, and how long it lies over 6 dB under them. Four ways: today's performer; the new one; the new one with its level led straight from vowel to vowel over the consonants; the new one with the words
untold. A way holds if in every kind its depth is at most 1 dB and its length at most 10 ms further from the real songs' than today's way, and its vowels under 0.2 s lie no softer against the line's last than today's. Of those that hold and lie within 1 dB
of each other in the mean, the one with less code and no rule on top is taken: one place shall say how loud a consonant is. If that is "words untold", the performer must hold its bar 1 to 6 so told too, on the same takes.

*Read* (07:42, `../curves/dips.py`; least level, dB; ms over 6 dB down):

| | narrow, with voice | shut or hissing, with voice | voiceless | vowels under 0.2 s over the line's last, dB | |
|---|---|---|---|---|---|
| real songs (534, 374, 417) | -7.4; 66 | -15.2; 87 | -24.8; 159 | | |
| today's way | -9.4; 49 | -23.1; 108 | -47.4; 176 | 1.9 | |
| the new, told the words | -11.4; 73 | -24.1; 119 | -52.7; 180 | 1.0 | fails |
| its level led straight over them | -9.8; 52 | -21.3; 109 | -46.6; 176 | 1.1 | fails by its quick vowels |
| the words untold | -9.2; 52 | -23.0; 109 | -47.8; 173 | 2.4 | **holds** |

So the dip did come twice, though by 2 to 5 dB and not by 10 to 20, the mouth having shut nearly all by itself. With the words untold the mouth alone says how loud a consonant is. (All ways shut deeper than the real songs', whose recordings have rooms that ring on.)

*The words untold do not hold the bar* (07:49): movement 0.1227, at most 0.103, the rest holds (true 97.6 %, loud 1.32, 0.84, 1.06, short breaths 1.46, swells 5.8 and 5.0). Marks known and words unknown together were hardly ever in the lessons. So that way is out.

*A fifth way, written before it is read:* every breath told as a vocalise, "ah" from its first note's beginning to its last one's end and no consonant. That is how nine in ten of the lessons were told, and nearly all the takes that the bar was held on. It must hold the same
rule for the whole way, and the bar on `test` with every breath told as one vowel (the take's own; the songs' "ah").
Since `test` has been read so often, seed 6, which none of these choices looked at, must hold the same bar told the same way (added 07:51, before either was read). If only one of the two holds, it is no pass; it is the last way, and today's performer stays if it fails.

**It fails too** (08:28): the whole way holds (-9.0, -22.0, -46.9 dB; 50, 103, 176 ms; quick vowels 2.6), but not the bar: movement 0.116 for seed 4 and 0.114 for seed 6, the mean of four sets, against 0.103 at most. All the rest of the bar holds for seed 6 (96.9 % true; short breaths 1.42; swells 5.8 and 5.3 dB; level drift 0.59). Seed 4 misses one more by a hair: level drift 0.57 dB, where nine tenths of today's is 0.576. **Today's performer stays.**

*Was it the bar?* (Written 08:29, before it was read; main's.) The bar lays the sung curves beside real ones, and in songs these have the consonants' dips in them, which a curve made for our mouth must not have. So, on validation takes only, with every breath told "ah" as
the game tells it, today's performer too: movement of the vocalises as they are, and of the songs with the consonants' places led straight over (0.04 s to either side) in the real curves and the sung alike; the mean of four sets of 24 draws. The bar asked for the
impossible, and not the network failed, if for seeds 4 and 6 both numbers are at most 0.004 over today's performer's, the slack that the bar itself gave. Then `test` is not read again and no new bar is made: the owner hears a pair and is told so. If not, the matter is closed
for this round, and no more seeds are taught.

| `val`, told "ah", mean of 4 sets of 24 | vocalises | songs, consonants led over |
|---|---|---|
| today's performer | 0.128 (0.122 to 0.134) | 0.334 |
| seed 4 | 0.136 (0.133 to 0.141) | 0.320 |
| seed 6 | 0.133 (0.129 to 0.136) | 0.320 |

**No: the matter is closed.** In the songs' vowels both seeds move a little more like the real ones than today's, so that part of the bar did ask for the impossible (today's own, told "ah", would miss it too: 0.114 on `val`). But in plain vocalises, where no
consonant is in the way, seed 4 is 0.008 and seed 6 0.005 farther off than today's, where 0.004 was allowed. For seed 6 that is less than the sets scatter; the rule was written first, and it stands. `fair.py` measures it.

*On what it was changed for* (07:35 to 07:50). Quick notes inside a breath lie 0.0 dB off the real takes' in the middle at every length, a tenth of them over 1 to 2 dB (today: a tenth over 3 to 6). "ˈdʊnstɪç ɡəˈdɛmpf", written alike, 16 seeds: the three
quick notes under the long one by 3.2, 2.3, and 3.2 dB, a tenth of the seeds by 4 to 5 (today 6.5, 5.1, 6.3, a tenth by 10 to 11). What is left is the usual of a key a fourth lower.

*Played* (only if such weights are in use; as of 27 December none are, see the verdict below): `../curves/asked.py` makes its inputs from a score and sings the truest of four draws; `../words/words.py` and `sung_words.py` use it when the weights ask for words; `../curves/example.py` works out one made-up breath for another player. The singers' places are
its own: the shares of `singers.toml` hold, the eight numbers are new.

To be heard after it, in the game's scores: the Valhalla scene, bars 134 to 137 (a swell to a held note and back in one breath), and the rainbow bridge, bar 59 (one note told 3 dB softer inside a breath; its G flat 4 stands 7 dB over the
others' peaks today). And quick low notes inside a breath, which today come 10 to 20 dB under what is written (from the game's side; the rainbow bridge, bars 7 and 17, Valhalla, bar 87): each note's sung loudness less its written one,
by length and pitch, on `val`, beside today's. It decides nothing. (05:57, `curves/quick.py`: today's performer is no softer on quick notes than the takes, -0.8 to +0.3 dB by length. It is the
beginning of a breath: notes 3 semitones and more under its first long one are sung 8.3 dB softer than that by real women, 6.6 by the performer; 37 notes, of men too few. The other half of what was heard comes after the performer.)

**A case for the vowels' next round** (from the game's side, 27.12.): the short open o of "Gold" (ɔ). The three maidens sing it 6 to 8 times each in the Valhalla scene, bars 95 to 128, and the recogniser mostly writes "Galt", "Geld" or
"Dalt"; worst in the lowest voice, with the l after it. "Trog" and "Donner" are not looked at yet.

### Bursts in the last round's `free`, and a cost against them (27.12., written 05:35, before its trial)

`free` seed 1 burst: at 12,000 steps 13 of 504 sounds sung with the standing noises drawn as in the lessons were up to 209 dB too loud (`free-e4-rest`: none); in 9 of its 40 stretches of 500 steps a batch had an enormous loss, to the end. It
is therefore a probe only, and seed 2 waits. What was measured, on the processor:

- In a burst the outputs of the mouth, the noise, and the first partials all run off together, to 72, 47, and 135, where 99 of 100 sounds of `free-e4` stay under 11, 2, and 5. They rest on the ceiling, which has almost no slope there, so
  the lessons can hardly bring them back.
- *Not the cause:* standing noises beyond 2 (cut there, 110 of 1008 in place of 116 still pass the ceiling; so 26.12.'s cure does not cure this one); silent lessons (there are none); takes never heard (learned ones 6 in a thousand over 10,
  others 3); or a difference between the lessons' curves and the singing's (none).
- *A nearer ceiling cannot do it:* an everyday mouth's output stands at 3.3 of the 4 allowed, and it is all of them there at once that bursts.

*The cost:* `train.py --within 1`: the mean of what the outputs go past 6, 3, and 6 (`Free.EVERYDAY`), upwards only. *The trial:* from the checkpoint that burst, 1000 steps with it and 1000 without, same seed and lessons. It cures if of the
same 504 draws none is over +20 dB, no lesson excerpt of 4000 has the noise over 6, the first partials over 10, or the mouth over 20, and its distance on validation is at most 1 % over the control's. The control tells whether 1000 steps alone
would have done it. If it holds, both seeds are taught anew with it.

*The trial* (05:32 to 06:10): **does not hold.** Of the same 504 draws none is over +20 dB (without the cost 13, up to +215), and the distance on validation is 0.9996 (0.9993). But of 4000 excerpts one has the mouth over 20 (without 25), two the
noise over 6 (42), one the first partials over 10 (55). 1000 steps without the cost cure nothing.

*A second trial* (main's yes; written 06:15, before it): the same with the cost ten times as heavy, `--within 10`, beside the same control, by the same rule on the same 4000 excerpts and on 4000 fresh ones; and the loudest tenth of the validation takes' notes no
further off than the control's by rule 10 below. If it holds, seed 1 is taught anew with it. If a rare excerpt still runs off, the weight is not raised again: then a cost is tried that one such excerpt pays in full, in place of a mean over the lesson.

**It does not hold, by one excerpt** (07:49): the 504 draws none over +20 dB, the loudest tenth's level 0.53 dB off (0.54) and colour +0.4 %, validation 0.9984 (0.9993), mouth at most 8.8, noise at most 3.6; but of the 4000 excerpts one has the first partials over 10 (19.9), and one of the
4000 fresh ones (17.7).

*A third trial, written before it:* the cost not averaged over the lesson but paid in full by each excerpt: the farthest that any of its outputs goes past 6, 3, and 6, summed over the excerpts of a step (`--within 1`, which means this from here on). From the same checkpoint, beside the same control, by the same rule as the second.

*What the probe of seed 1 showed* (validation takes, 05:35; it had burst, so a direction only): high notes at the loudness asked with no lift (0.1 dB off at the worst key; today 5 dB short at the top without it), leaps within bounds, and the low
men's noise at 1.2 to 3 kHz from 4.4 dB over the real takes' to 1.9 under. But colour 13.4 and 8.6 % further off, noise 1.8 dB off in the mean (today 1.2), beginnings 8.5 % further off, and 6 dB of breath gives 2.5.

*The third trial* (08:18 to 08:22): **does not hold, by one excerpt.** The loudest tenth is 0.53 dB off (0.54 without), colour 0.9 % farther (1 allowed), validation 1.0001. Of 4000 excerpts one has an own ringing over 10 (15.3), of 4000 fresh ones none; of the 504 sung one is over +20 dB. No fourth trial (main's rule).

*What runs off, and why* (09:30, one excerpt of 7680): 100 dB over the real sound, for the whole 2 s, a bang and not a blemish. Its four standing noises were drawn at 3.71, 1.23, -0.1, and 0.03: one number of that size comes about once in 5000. The same noises bring it back
with six other breaths out of six; at nine tenths of their size one of six is 0.2 past the everyday, at eight tenths none; with twenty other draws the same notes are quiet. So this one is a standing noise far out in the bell, where there were next to no lessons. Why this recipe goes wrong there
more often than today's is unknown. *When playing* nothing of this kind is drawn: the standing noises are a singer's fixed numbers. Sung so (they at 0, no guard), 19,840 excerpts, or 11 hours, of curves (8.9 h of the lessons', 2.1 h of validation's) have none past the everyday; in the lessons' 8.9 h the loudest 5 ms is at most 7.8 dB over the
real one's. The guard, which holds the draws within 2, brings the one excerpt back to the real loudness.

*It is not the bell's far end alone* (09:33). Main's thought was to draw the standing noises within 2.5 in the lessons, to refuse a singer's numbers outside that, and to teach seed 1 once more; but first to look at the sung take that burst, `m6`'s slow loud arpeggio on ah, +32.9 dB. Its four are 1.91,
2.03, 0.69, and -0.75, all inside. With six other breaths it bursts six times (+31 to +32 dB), at nine tenths of their size it is still 18 to 20 dB over, at eight tenths 6 to 10. Without the first, the second, or the fourth it is quiet (0.2 to 7 dB), without the third it is not: so it is several at once, in one direction.
The next strongest, 12.6 and 10.1 dB over, have the first two up and the last two down as well. Of the 504, the 16 with a noise over 2.5 are at most 2.5 dB over. **The bound would not cure it.** The cost makes runaways rare; it does not take away what they come from.

**The end of this round for `free`** (main, 27.12., about 09:35): no more trainings, `free-e4-rest-20000` stays in use. The cost against bursts makes them rare and does not take away their cause, several standing noises leaning one way at once, and seed 1, taught without it, also missed colour, noise, and beginnings. Why this
recipe bursts more often than today's is unknown. A next recipe is a new round, with that found first.

*Why nothing brings a runaway back* (21:44, `slope.py`, on the processor; 16 excerpts of a taught horn's lessons, the distance being the same for all). Of the voice's two draws one was made louder and the other left:

| dB too loud | the lessons' distance | its pull back, per dB x 1000 | to the recording alone | pull |
|---|---|---|---|---|
| 0 | 0.431 | +4.9 | 0.354 | +15 |
| 3 | 0.400 | -9.5 | 0.685 | +172 |
| 6 | 0.384 | -4.6 | 1.32 | +259 |
| 10 | 0.374 | -2.3 | 2.64 | +409 |
| 20 | 0.367 | -0.4 | 10.1 | +1225 |
| 40 | 0.365 | 0.0 | 102 | +11600 |

**One draw that runs off costs nothing, and from 3 to 20 dB over it is even pushed on.** What it loses by its distance to the recording it wins back by its distance to the other draw: the two grow alike and cancel. This holds for every energy distance made of plain differences: it is blind to what lies outside both draws and recording. (If both draws run off together it does pull.) So the ceiling, a
bound on the noises, and a cost on outputs each treat what the distance lets happen. Why the last recipe bursts more often than `free-e4`'s is still not measured; a guess is that with the moving chance slowed the standing noises have to make more of the difference between two draws.
*A cure to try* (nothing is taught with it yet): count the distance between the two draws a little less than whole, 0.9 or 0.95. Then a runaway is pulled back by a tenth or a twentieth of the last column, from 3 dB on. Its price is a little less breath, for the plain distance is least with 4 to 8 dB too little. *Measured* (21:46, `breath_at.py`, 24 excerpts of the same horn, its breath turned by -10 to +6 dB): the distance is least at +0.7 dB counted whole, at +0.5 with 0.95, +0.3 with 0.9, 0.0 with 0.8, and -2.5 without the second draw. So 0.9 costs 0.4 dB of breath.

The same is known of weather's ensembles, whose fair score leaves the last member free where all others are right; they count the members' own distances a share 0.05 / M less than whole for that (Lang et al. 2024, arXiv 2412.15832: "almost fair", alpha 0.95). With two draws theirs would be 0.975 in our count.

*The fourth trial, written 21:48, before it* (allowed by the coordinator; `train.py --own`, in the common distance, the movement's, and the noise's own measure alike; no other cost). From the checkpoint that burst, 1000 steps, once with 0.95 and once with 0.9; the control is the first trial's, today's recipe from the same checkpoint, seed, and lessons, which burst on (of
4000 excerpts the mouth over 20 in 25, the noise over 6 in 42, the first partials over 10 in 55; 13 of the 504 sung draws over +20 dB). A share holds by the third trial's rule: of the 504 draws none over +20 dB; of the same 4000 excerpts and of 4000 fresh ones none with the mouth over 20, the noise over 6, or the first partials over 10; the distance on
validation (counted whole) at most 1 % over the control's; the loudest tenth at most 0.2 dB and 1 % farther off. New, since the cure has its own price: the breath at most 0.5 dB weaker than the control's. If both hold, the one nearer to 1 is taken (0.95), and 0.975 is tried after it; if only 0.9 does, 0.9. If neither, the finding stands and the cure does not.
If one holds: which of the three treatments of results (the ceiling, the bound on the standing noises, the cost on outputs) can go is asked of a teaching without them, from its beginning, not of these 1000 steps.

*The trial's rule, changed 28.12. at 00:20 (the coordinator's), after the first readings.* 0.95 gave one excerpt in 4000 over the first partials' bound where the rule above allows none; today's recipe gives 55. So the count is read for both on two more sets of draws:

| of 4000 excerpts, three sets | mouth over 20 | noise over 6 | first partials over 10 |
|---|---|---|---|
| the control | 25, 34, 35 | 42, 51, 48 | 55, 64, 71 |
| 0.95 | 0, 0, 0 | 0, 0, 0 | 1, 0, 1 |

0.9 is out: the loudest tenth's colour lies 2.4 % farther off (1 allowed). 0.95 moves 1 to 4 % less than the control within 50 to 200 ms. 0.975 is taken if it too gives 0 or 1 in each of three sets and loses less movement than 0.95; otherwise 0.95.

*The share is 0.975* (28.12., 01:32, by the rule above). It gives 0, 0, and 1 in each of three sets, none of 504 sung draws bursts, and it moves more than 0.95: the bands over 50 ms 0.959 of the recordings' (0.95: 0.930, the control 0.973), over 200 ms 0.938 (0.927, 0.939). Its validation distance is 0.7 % over the control's. Neither the loudest tenth
nor the words were read for it; 0.95 held both. 0.95 itself, 1,000 steps on from a voice that had failed, is no voice for the game: against today's it misses beginnings (2.6 % farther), noise (0.95 dB), men's low notes, sudden changes, and the breath told.

**The voice taught whole with the cure: its bars, written 28.12. at 00:20, before its first step.** `free 1 --chance 8 --still 4 --movement 1 --reach --ceiling --told --high 6 --raised 2 --noise 3 --slowed --own SHARE --steps 20000`: the last round's recipe and lessons, and the share alone is new, so that seed 1 of that round is its control. On validation takes, against today's voice:

1. *Bursts:* none in 3000 fresh draws; of 4000 lesson excerpts at most 1 with the mouth over 20, 1 with the noise over 6, and 1 with the first partials over 10, in each of three sets.
2. *What is loud by right stays:* the loudest tenth at most 0.2 dB and 1 % farther off than the last round's seed 1.
3. *Colour* from F4 up, and of low takes: at most 1 % farther off.
4. *Change over 30 ms:* at most 1 dB more. 5. *Noise:* at most 0.5 dB more; men's held low notes within 2 dB of the real.
6. *Beginnings:* at most 2 % farther off. 7. *Breath told 6 dB more* gives 3 to 9.
8. *Movement* of loudness and of the bands over 50 and 200 ms: each at least 0.92 of the recordings'. 9. *High notes:* the worst key at most 2 dB off.

Only if all hold are `test` and the last lines opened, once: 3 to 7 there too, and *words* by the last round's bar. If it fails, the misses stand beside those of the last round's seed 1 and tell what the bursts had spoilt and what the recipe does.

*Which ruler of the noise is right?* (28.12., 00:58; asked by the coordinator, and read before the whole teaching began. `rulers.py`.) The judge finds the pitch in the sound and reads everything; the lessons' measure goes along the told pitch and reads held notes. On men's low notes the two were up to 4 dB apart about the
trial's 0.95. So both read made-up voices whose noise is known, 12, 20, and 30 dB under the partials: 11 learned takes of men from E2 to E3 and 4 of women from C5 up, once on one steady key, once along the take's told pitch and loudness, and once with what the told pitch misses of the recording besides (the middle take 3.8 cents, the worst 8.1).
A verdict is ours less the recording, and ours follows the told pitch while a singer does not, so a ruler's fault is what it reads more in the third than in the second. The worst of the three bands and three strengths, dB, men; women:

| | held notes | where the pitch moves |
|---|---|---|
| the judge's (`../scratch.py`, bar 5's mean) | 0.0; 0.3 | 0.1; 0.7 |
| the judge's held low notes (bar 5's second half) | 0.4; 0.1 | not read |
| the lessons' (`gaps.py`) | 0.8; 0.2 | 5.6; 0.1 |

Noise made 8 and 18 dB weaker is read as 7 to 8.3 and 16.9 to 18.2 weaker by all of them. **So the judge's ruler decides, for today's voice and the new one alike, and bar 5 stays as written;** what 0.95 lacks in men is real. The lessons' measure is right where it teaches, on held notes, but is no judge of moving ones. What this test leaves
out: a room's echo, and partials that move each by itself; both are in recordings and read as noise by either ruler.

*And a room's echo?* (28.12., 01:01, `echo.py`; asked by the coordinator.) It can be a good part of what our men lack. Three of the made-up low voices, dry and with an echo; dB that the judge's ruler reads more at 0.2 to 1.2, 1.2 to 3, and 3 to 6 kHz, the noise 20 dB under the tone:

| echo: dies away by 60 dB in, its strength under the voice | held notes | changes of note | 0.1 s after a breath's end |
|---|---|---|---|
| 0.3 s, -20 dB | 0.2, 0.8, 1.6 | 1.3, 1.7, 1.3 | -48 dB |
| 0.3 s, -12 dB | 1.1, 3.5, 5.7 | 4.7, 5.9, 5.4 | -40 |
| 0.5 s, -20 dB | 0.4, 1.2, 1.8 | 1.6, 2.2, 1.5 | -37 |
| 0.5 s, -12 dB | 1.8, 4.7, 6.1 | 5.7, 7.0, 5.5 | -29 |

With noise 30 dB under the tone the same echoes add 1.5 to 14 dB, with 12 dB at most 2.4. The real men's recordings lie 31 dB under the note 0.1 s after a breath's end and no lower at 0.3 s (4 men; the driest -38, the wettest -18): there the room's own noise is reached, so an echo of up to about 0.5 s and -12 dB could be in them, and how strong it is
cannot be read so. So of the 4.8 dB that men lack on held notes at 1.2 to 3 kHz, 1 to 5 may be the room's, and not a fault of the teaching; at changes of note 1 to 6 of the 8 to 9 at 0.2 to 1.2 kHz. Today's voice is read against the same recordings, and the bar stays.

**The voice taught whole: it does not pass** (28.12.; taught 01:32 to 02:55, judged by 03:23 on validation takes; one seed). `test` and the last lines stay closed. Three bars are missed; beside them the last round's seed 1, the same recipe without the cure:

| missed | today | this one | last round's seed 1 | allowed |
|---|---|---|---|---|
| 3. low takes' colour, off today's | | +3.4 % | +8.6 % | +1 % |
| 5. men's held notes B2 to D3, noise less the real, 1.2 to 3 and 3 to 6 kHz | +1.5, +1.4 dB | **-3.4**, -1.6 | -1.4, +2.0 | 2 either way |
| 7. breath told 6 dB more gives | | 2.9 dB | 2.5 | 3 to 9 |

| held | today | this one | last round's seed 1 | allowed |
|---|---|---|---|---|
| 1. lesson excerpts of 12,000 over the bounds; bursts in 3000 draws, the strongest | | 0; 0, +9.6 dB | 13 bursts of 504 at 12,000 steps, +209 dB | 3; 0 |
| 2. the loudest tenth, level off; colour | | 0.33 dB; 13 % nearer than seed 1 | 0.44 | 0.2 dB, 1 % more than seed 1 |
| 3. colour from F4 up | | -1.5 % | +13.4 % | +1 % |
| 5. noise, the mean of eight | 1.18 dB | 1.67 | 1.80 (missed) | 1.68 |
| 5. D sharp 3 to F sharp 3; G3 to B3 | +4.4, +2.7; +3.3, +1.9 | -1.6, -0.6; +1.1, +1.7 | -1.9, +0.9; not kept | 2 |
| 6. beginnings | | +1.9 % | +8.5 % | +2 % |
| 8. movement of loudness and of the bands, 50 and 200 ms | | 0.996, 0.993; 0.987, 0.954 | | 0.92 |
| 9. high notes, the worst key | 5.0 dB without its lift | 0.1 | 0.1 | 2 |

So the bursts had spoilt colour and beginnings, and the recipe itself makes men's low notes too clean. That was so before the cure, no resting point mends it, and the rules `calm` and `breath` laid on do not either.

*How far do the narrow misses wander?* (03:33; `val`, four fresh sets of draws, 107 low and 34 high takes; read after the verdict, which it does not change.) Low takes' colour +2.7, +3.3, +1.7, +1.3 %, each over the bar; on each take's mean of the four +2.2 %, and other takes of the same kind would give -1.1 to +5.6 (9 in 10). So the draws don't explain
the miss, but another choice of takes might. High takes -5.3 to -8.9 %. Breath told 6 dB more gives 3.2 to 3.3 on these, mostly low, takes: it wanders by 0.1 from draw to draw, as much as it missed by, but these are not the bar's takes, and the bar's reading stands.

*Over F sharp 5 it cannot be asked rightly yet* (03:44, `val` and training takes, the 33 with 6 in 100 or more of their time up there). Its lessons counted brightness over an edge that moves with the pitch, today's performer and mouth count it over a fixed one. Up to F5 the two are the same number; above, they part by 2 to 15 dB in the middle.
Told today's number it is farther from the recording than told its own in 31 of the 33 (middles 0.910 and 0.731; today's voice 0.742). One wish goes to voice and mouth, so before women's top notes can use it, it is taught with today's count, or performer and mouth with the new one. A mean gap laid on was tried for the mouth and did not help.

**The second one does not pass either** (taught 03:50 to 05:07, judged by 05:50; validation takes). It misses three bars, and one of them the first one held. Beside the first:

| | today | first | second | allowed |
|---|---|---|---|---|
| **missed:** 3. low takes' colour, off today's | | +3.4 % | +2.6 % | +1 % |
| **missed:** 5. men's held notes, noise less the real at 1.2 to 3 and 3 to 6 kHz: B2 to D3 | +1.5, +1.4 dB | -3.4, -1.6 | -3.9, -1.4 | 2 |
| D sharp 3 to F sharp 3 | +4.4, +2.7 | -1.6, -0.6 | -2.2, 0.0 | 2 |
| G3 to B3 | +3.3, +1.9 | +1.1, +1.7 | +0.7, +2.3 | 2 |
| **missed:** 6. beginnings, men's | | +1.9 % | +3.2 % | +2 % |
| 1. excerpts of 12,000 over the bounds; bursts in 3000 draws, the strongest | | 0; 0, +9.6 dB | 0; 0, +14.5 dB | 3; 0 |
| 2. the loudest tenth: level off; colour, off last round's seed 1 | | 0.33 dB; -13 % | 0.38 dB; -13 % (1.0204 against 1.1684) | 0.64 dB; +1 % |
| 3. colour from F4 up | | -1.5 % | -4.4 % | +1 % |
| 5. noise, the mean of eight | 1.18 dB | 1.67 | 1.57 | 1.68 |
| 7. breath told 6 dB more gives | | 2.9 dB (missed) | 3.1 | 3 to 9 |
| 8. movement, loudness; bands; 50 and 200 ms | | 0.996, 0.993; 0.987, 0.954 | 0.988, 1.001; 0.984, 0.964 | 0.92 |
| 9. high notes, the worst key | | 0.1 dB | 0.2 | 2 |
| 10. over F sharp 5, off today's | | not read so | -17.3 % (nearer in 30 of 43; `val`'s 8: -16.9 %) | 0 |

So the count was the fault over F sharp 5, and the men's low notes are the recipe's in both. Two teachings differ by about 1 % in low colour and beginnings, which is as much as those bars allow. (The judge's own line says -17 % for the loudest tenth's colour: it told last round's seed 1 the count that it does not know.)

**The women with the second one, the men with today's? The bars, written 28.12. at 05:53** (the coordinator's question), before any figure was read for women alone. **The split was thought of after the verdict on the whole was seen**, which failed by low takes and by men: a second look at the same takes always finds something that passes. So validation takes only decide whether it goes on; `test`, opened once and the women's only, decides.
The bars are the ten above with the limits they had, each read on women's takes alone (`round_judge.py sound ... val women`, `highest.py --women`, `WHOSE=f bursts.py`). What was read on men alone is read so: *beginnings* on women's notes; *men's held low notes* fall away, and nothing takes their place. For the loudest tenth last round's seed 1 is read on the same women's notes, told the count it knows.
On `test`: colour, changes, noise, beginnings, breath, movement, the loudest tenth, over F sharp 5 (if 5 takes or more have it), and 1000 draws for bursts; high notes and lesson excerpts have no takes there. One failure anywhere ends it. The men's sealed takes and the last lines stay closed.

*Result (05:58): it ends on validation takes, and today's voice stays for all.* Breath told 6 dB more gives 2.7 dB on women's 117 takes, where 3 are asked. What was read before that holds: colour of low takes -1.0 %, from F4 up -4.4 %; changes; noise 0.83 dB (today's 0.87); beginnings -3.2 % (1237 notes). The loudest tenth, movement, over F sharp 5, and bursts were not read for women alone, for the rule ends it at the first miss.
`test` was not opened. The bars had promised draws of its own, wrongly: women stand first among the takes, so colour and noise are the very draws of the verdict on the whole.

**One bar is set aside after its result was seen** (28.12., 05:59; the coordinator's decision, a new one, against the rule as it was written). What breath told 6 dB more gives measures an input that the game doesn't have: its file leaves the column out. So for the women's question it decides nothing. It stays written as missed, 2.7 of 3, and stays a bar for any voice that shall get that input.
A bar set aside so makes a pass worth less, so passing merges nothing by itself this time: the owner's ears have the last word. Now the bars not yet read for women alone are read on validation takes: movement, over F sharp 5, bursts, high notes, and the loudest tenth. One miss ends it for good; nothing more is set aside. If they hold, `test` once, the women's only; breath is read there too and decides nothing.

*The rest of the women's validation takes* (05:59 to 06:20): **all hold.** The loudest tenth (108 notes): level 0.34 dB off, last round's seed 1 0.39, today's 0.60; colour 0.964, 1.137, 1.056. Movement of loudness over 50 and 200 ms 0.987 and 0.995 of the recordings', of the bands 0.986 and 0.951 (today's 1.004, 1.004, 0.999, 0.973). Over F sharp 5 -17.3 % (all 43 takes are women's, so it is the very
reading of the verdict; so is that of high notes, 0.2 dB, sung by a woman). No burst in 3000 draws, the strongest +7.3 dB; of three times 4000 women's lesson excerpts none over a bound. So `test` is opened once, the women's 163 takes with a vowel (`women-test.sh`), with the bars written above.

*The women's sealed takes, opened once* (06:21 to 06:31, 163 takes; written 06:30): **a miss, and so the end for good. Today's voice stays for all.** No ship files are made and nothing goes to the owner's ears.

| Bar | On `test`, women's only | |
|---|---|---|
| Colour, low takes | today 1.041, new 1.128: +8.4 %, +1 allowed | **missed** |
| Colour from F4 up | 0.853, 0.821: -3.8 % | holds |
| Change over 30 ms | at most +1.0 dB in any band | holds |
| Noise | 0.77, 0.83 dB off | holds |
| Beginnings, 1466 notes | -0.1 % | holds |
| Breath told 6 dB more | 2.9, of 3 | missed, decides nothing |
| Loudest tenth, 133 notes: level, colour | new 0.50 dB, 1.058; last round's seed 1 0.64, 1.305; today's 0.87, 1.157 | holds |
| Movement: loudness, bands, over 50 and 200 ms | 1.007, 1.010, 1.011, 0.976 | holds |
| Over F sharp 5 | -8.4 %, 3 of 4 takes; five are needed to decide | decides nothing |
| Bursts, 1000 draws | none, the strongest +9.0 dB | holds |

On validation the women's low notes were 1.0 % nearer than today's, here 8.4 % farther: that bar moves by several hundredths from one set of takes to another, as it did for the first teaching from draw to draw. What it shows all the same is that the gain is in high and loud notes, and that low ones aren't safe with this voice, men's or women's. A next teaching has to look there first. The women's sealed takes are spent for this network.

**Three files for the owner's ear** (03:42; the coordinator's order), by the game's own code in a copy of it: `../live/voice_file.py` writes the voice as the game reads it (today's comes out byte for byte as shipped), and gives each singer in it the same shares of the same places as in today's. Alike in both: performer, mouth, consonants, chance, `usual`. New: the voice, its places, `rest`,
`speed` 20, `breath` and `calm` at nothing, and in the scene `gain`, so that each singer is as loud as before (0.1 to 0.6 dB). Phrases from the score alone, before a note was heard: men's with the most time in B2 to D3, the loudest high ones up to F sharp 5, and the 30 s with the most singers and nobody above that. What differs, new less today's:
noise under the partials on the low phrases within 0.5 dB from 0.2 to 6 kHz, but for one man at 3 to 6 (-2); above 6 kHz 1 to 6 dB less, and 3 to 4 less on the loud high ones. So the lack at 1.2 to 3 kHz does not show beside today's voice there, whose own breath the game's rule takes down on low notes. The pitch is the same.

**What men lack at changes of note** (28.12., 03:53 to 03:55; read only, on 70 of the men's low takes, 380 changes of two semitones and more; `train` and `val`, never `test`). **It is 2 to 4 dB for a tenth of a second, not 8, and no room.**

*Is it the old note, ringing on in the room?* No. In 80 ms windows from 50 ms after the new note is reached, what lies at the old note's partials (200 to 1200 Hz) is 1 to 2 dB over what lies where neither note has one, in the recordings, in today's voice, and in the new one alike (at 50 ms 2.4, 1.6, 2.1); all are 37 to 41 dB under the new note.
An echo as strong as the made-up ones above, 12 dB under the voice, would stand well over that. One man of the eleven has 5 dB there, and has it 0.4 s later too.

*How unlike is each cycle to the next?* Read so, no pitch has to be told and no long window straddles the change. dB, the middle over the changes, by ms from the new note's being reached:

| | 200 to 700 Hz: -100, -40, 0, +20, +60, +200 | 1.2 to 3 kHz |
|---|---|---|
| recordings | -29.0, -22.0, -18.3, -22.3, -27.6, -29.2 | -15.2, -8.6, -6.4, -12.1, -13.8, -16.0 |
| today's voice | -29.6, -23.5, -21.4, -26.7, -28.8, -30.0 | -14.1, -9.7, -6.9, -12.2, -13.4, -14.2 |
| the first whole one | -30.3, -23.4, -21.2, -27.8, -29.8, -31.4 | -16.4, -10.5, -7.7, -14.2, -16.0, -17.2 |

So a real voice is rougher while it moves, and ours nearly as much. The 8 to 11 dB came from the judge's windows of sixteen cycles, over a tenth of a second at these keys, which hold two notes at once; why they read recordings so much worse than us is not known. No lesson is made for it.

**The second whole teaching: its bars, written 28.12. at 03:50, before its first step** (the coordinator's yes). Why: the count of brightness over F sharp 5 is a fault of the lessons, not another try at the same dice. **No third is taught for a better draw, and whatever comes out stands beside the first one's figures.** Recipe, share 0.975, seed 1, steps, and lessons are the first one's;
brightness alone is counted over 1500 Hz whatever the pitch, as today's performer and mouth count it (`edge.py`). One thing follows from that: women's curves moved up took their number lower down, so they are asked for the moving count they had, plus what the fixed one has more at that vowel and key in real notes (0 up to F5, 1 to 14 dB above), and judged by the fixed count (`Takes.over`).

The first one's nine bars hold as they are, read the same way; for bar 2 last round's seed 1 stands at what it read then (0.44 dB, 1.1684), since it knows only the moving count. New: 10. *Over F sharp 5* no farther from the recordings than today's voice, both told today's count: the middle over 43 takes, four sets of draws (`highest.py`; `val` has only 8 of them, so it is told too and decides nothing).
`test` and the last lines are opened only if all ten hold. If it misses 3's low takes, 5's low notes, and 7 again and nothing else, the owner's ear decides, with the same three files and a woman's phrase over F sharp 5 more.

*Does today's voice do it, with our singers' own numbers?* (10:10) **No, none of the nine.** All nine artists of the first scenes share one set of standing noises (0.4488, -0.4167, 0.2091, -0.2852), and each has one player, whose copies repeat the same sound: there is no spread of them to go wrong. Sung by the game's own code with its networks, tapped before the consonants and before
the limiter: every sung line that has an artist (scenes of the Rhinemaidens, Alberich, the gold, Valhalla, the rainbow bridge, Wotan's farewell and his magic fire), and for each a set of slow arpeggios and held lowest and highest notes over his or her stage range, five vowels, pp, mf, and ff; 2.2 hours. How far a 5 ms lies over what real takes have for the loudness asked (`tapped.py`):

| | 99.9th hundredth, dB | most, dB | over +6 dB, s |
|---|---|---|---|
| real takes, women; men | 1.9; 2.6 | 4.0; 5.1 | 0; 0 |
| Woglinde: exercises; lines | 3.5; 3.2 | 8.0; 4.5 | 0.02; 0 |
| Wellgunde | 3.3; 3.8 | 4.5; 6.2 | 0; 0.01 |
| Flosshilde | 3.4; 4.0 | 5.0; 5.4 | 0; 0 |
| Fricka | 3.7; 2.6 | 5.2; 2.7 | 0; 0 |
| Wotan | 4.0; 4.3 | 6.5; 5.4 | under 0.01; 0 |
| Alberich | 3.8; 4.1 | 7.1; 8.5 | 0.01; 0.04 |
| Donner | 4.5; 4.2 | 6.5; 5.1 | 0.01; 0 |
| Froh | 4.8; 2.9 | 6.2; 3.3 | 0.01; 0 |
| Loge | 4.4; 3.7 | 6.6; 4.5 | under 0.01; 0 |

Nothing is over +10 dB, and the limiter had nothing to do. All nine are 1 to 2 dB more uneven at the top than real takes. The parts without an artist yet (Siegfried, Hagen, the vassals, the Valkyries, the tavern) were not sung. A new artist with other standing noises is to be measured so first.

*So the seeds are taught one after the other* (05:50, before the trial's end): seed 1 anew, and first probed on validation takes. Seed 2 is taught only if colour, noise, and beginnings are within their bars there; `test` is opened only if all of the probe holds. If the colour
fails without a burst, it is the recipe, and it stops there.

Why this recipe bursts more often than `free-e4`'s is **unknown**.

*Added to the seeds' rule, before either is taught (main's):*

9. *No burst:* none in 3000 fresh draws on validation takes (`bursts.py draws`, from 0 on; not the 504 the cure was tried on). A rate of 1 in 1000 would show with 95 in 100.
10. *What is loud by right stays:* over the loudest tenth of the validation takes' notes, level and colour no farther off than those of the first `free` seed 1, the same recipe without the cost (`bursts.py loud`; 0.2 dB and 1 % are left to chance).

**The mouth's seed 2** (05:34) fails 3 in the same band as seed 1, 1.9 to 2.8 kHz (26.4 dB, today 24.8), and in the next, 2.8 to 4 kHz (24.3, today 23.1); its colour is 5.7 and 6.4 % nearer. So the leap is the teaching's, not the
seed's. In seed 1 it sits at beginnings and ends (436 frames over 24.8 dB, today 281; at steps of the pitch 80 and 90, within held notes 12 and 13), most in fast singing, on ee and oh, and women's double.

*The cause of the mouth's leaps* (09:52, 105 validation takes; the verdict stands): **the real takes leap there too, and today's mouth is too soft.** The 99.9th hundredth of the change over 30 ms, dB:

| | 1.9 to 2.8 kHz | 2.8 to 4 kHz | the same bands at real beginnings and ends, mean dB off the real change | elsewhere |
|---|---|---|---|---|
| real takes | 25.2 | 23.5 | | |
| today's mouth | 22.7 | 22.6 | 4.70, 4.38 | 1.86, 2.34 |
| seed 1 | 24.8 | 22.3 | 4.52, 4.41 | 2.15, 2.73 |
| seed 2 | 23.5 | 21.4 | 4.64, 4.47 | 2.14, 2.75 |

Of the frames where a new mouth changes by over 24.8 dB, 364 of 368 have the real take changing by over 15 dB within 20 ms, by 28 to 31 dB in the middle. The bar asked for no more than today's; it should have asked for no more than the real takes', and how near to them moment by moment. *What is a little worse:* away from beginnings
and ends the new mouths' two bands move 0.3 to 0.4 dB less like the real ones. Why is not known. A next round of the mouth needs no cure for leaps, but a bar set beside the real takes, and that looked at.

*A pair for the owner's ear* (main; 27.12., 10:28): seed 1, nearer than seed 2 on validation (5.9 and 8.9 %, seed 2 4.1 and 8.8), in the game's own code with today's sound network and performer. `../live/mouth_file.py` writes a mouth as the game reads it (today's comes out byte for byte as shipped), the singers' places in it, and their throats by the same rule; these are 7 to 15 %
larger with it, so the consonants differ too. Places from the score: Woglinde's 20 s with the most singing and nothing over F5 (the gold, "Nur wer der Minne Macht"), Alberich's with the most syllables ("Garstig glatter"), Donner's call; each alone.

| | letters wrong, a recogniser that knows no words, %: today, new | Whisper | loudest 5 ms over the usual, dB |
|---|---|---|---|
| Woglinde | 80, 84 | 33, 94 (it wrote "Musik") | 3.7, 3.7 |
| Alberich | 41, 41 | 11, 10 | 4.0, 3.9 |
| Donner | 67, 73 | 23, 23 | 4.3, 4.8 |

No clearer to a machine. *Over F sharp 5* the new mouth counts brightness otherwise (at G5 and A flat 5 some 10 dB less, with a spread of 7), and one wish goes to both networks, so neither the converter nor a singer's numbers can make that right: a singer has one brightness for each vowel, not for each key. It would be a rule in the game's code, and the mean gap laid on did not
help; or the mouth taught once more with today's brightness. Told today's as it is, it is about as far from ten high takes as with its own (medians 0.944 and 0.938 on the 3 of validation, today's mouth 0.908; 1.185 and 1.070 on 7 learned, today's 1.277): too few to say more.

**The swells, tried on the last round's seed 1** (validation takes, 05:32): 6 dB over a breath's notes come out as 5.8 (5.5 to 6.1), under a held note as 2.6 (1.5 to 4.0): what is taken out and laid on again comes out, what is only told
is followed by less than half. Told no swell, the loudness' swing is 1.10 dB (today 1.09), its drift 0.57 (today 0.73): a rise told as 0 makes a held note flatter than people sing it.

*A caution for whoever reads our noise bands (27.12):* they are noise over the tone in the same band, so upper partials that are too weak read as hiss. It was so with a clarinet (`../brass/README.md`); whether it is with the voices at 3 to 6 kHz was not looked at. `../winds/apart.py` reads the two apart, for instruments; a voice needs its own takes there.

**From the winds, for whoever teaches a performer next** (27.12; nothing is taught for it here): notes after a leap land off because the distance still to go reaches the answer only through layers that flatten large numbers. Handed to the last layer as well (`STRAIGHT=1`, `../brass/teach.py`), the winds' performer has 9 % instead of 34 over 0.3 semitones off at 40 to 90 ms after 5 semitones and more, and 4 instead of 11 in the middle; one seed so far. An older performer goes on with it: the new column begins as noughts.
