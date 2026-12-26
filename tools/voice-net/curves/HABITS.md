# Habits: does each singer sing in a way of her own, and does the performer learn it?

What was thought: that the performer has no place for each singer. **It has one** (`net.py`, `who`): 8 learned numbers a
singer, given to the first layer beside the score. The first three Rhinemaidens sang from one blend; the set farther apart
sings from three (`performer` in `../singer/singers.toml`), with the vibrato's rate and depth of two laid on by hand. What no
one had asked is what those 8 numbers carry. So the questions are asked of the network as it is, of one with no place, and of
one whose place reaches further.

## What counts, written before any figure (2026-12-26, 10:57)

Everything on training takes. A tenth or so of their groups (a phrase in every manner, `group` in split.csv), drawn by
chance, two to four a singer, is held out of the training as the *trial part*; it also says when a run stops. The part `val` is
opened once, at the end, for a finished recipe. `test`, `sealed` and the reserved songs stay shut.

**1. Do singers differ?** One number a take for each habit (the middle over its notes): the 14 of `moves.py`, and attack (ms
from 20 to 3 dB under the first held note), release (ms from 3 to 20 dB under the last), swell (dB, the second half of a held
note less its first), peak (where in a held note it is loudest). Vibrato's rate, depth and start without the manner `straight`,
swell and peak without `messa`: there the score asks for them. Women and men apart, the mean of each section and manner taken
out. Then the spread of singers (its variance component) against the spread of one singer's takes.
- A habit is *personal* if the singers' spread is at least the takes' spread, and singers shuffled among the takes of the same
  sex, section and manner reach it in under 1 of 100 (after Holm, over all habits).
- **Go on if at least three habits are personal in women.** Fewer: stop.
- Told beside it, no gate: habits that differ surely but by less than a singer's own takes do.

**2. Does the performer learn them?** Three kinds, three seeds each, the recipe of `large-1`: *none* (all singers one place),
*today* (8 numbers into the first layer), *further* (16 numbers, into every layer and the end). On the trial part:
- a. The loss is lower with places than without, in each of the three seeds, by more than the seeds' spread.
- b. Each singer's drawn habits lie nearer to her own real ones than those of *none*: the mean distance over habits and
  singers falls, 95 % interval over singers off zero, all three seeds together.
- c. A singer is told from drawn curves alone, by a judge that learned on real training takes, among those of her sex, more
  often than chance (1 in 9, 1 in 11), at 1 in 100. The same judge on real trial takes is the most that can be asked.
- d. Nothing gets worse against *today*: the mean distance of movement (`judge.py`) by no more than the seeds' spread; jumps
  in held notes (over 100 cents, or over 6 dB, within 30 ms, the vibrato's own turn taken out) no more a minute than *today*
  or than real takes, whichever is more; breaths that run off (5 semitones) none.
*further* replaces *today* only if it wins a, b and c against it and keeps d.

**3. The Rhinemaidens.** Three blends, none over half of one singer, chosen by the real habits of the singers in them, against
today's `*_far` (places and vibrato by hand), on the same scores, 20 draws each. **It works if** the nearest pair and the mean pair lie
farther apart than today's (the distance of `moves.py`, over real women's spread, the mean over all habits), in each of three
seeds, and each one's middle of every habit lies between the least and the greatest of the nine real women.

## What came of it (2026-12-26)

**Question 1: no, and the trial stopped there by its own rule.** In women one habit is personal where three were asked.
`habits.py`, 750 takes of nine women, 1107 of eleven men; the singers' spread over the takes' (90 % interval):

| | women | men |
|---|---|---|
| vibrato's rate | **1.42** (1.21 to 1.64) | **1.26** (1.12 to 1.40) |
| vibrato's depth | 0.90 (0.80 to 1.04) | **1.45** (1.33 to 1.55) |
| tremble | 0.88 (0.81 to 0.98) | **1.11** (1.02 to 1.18) |
| attack; release | 0.74; 0.66 | 0.51; 0.66 |
| overshoot; dip before a step | 0.43; 0.57 | 0.95; 0.84 |
| swell; where it peaks | 0.41; 0.45 | 0.43; 0.32 |
| slide; first pitch | 0.36; 0.18 | 0.65; 0.66 |
| vibrato's start; drift of the pitch | 0.32; 0.38 | 0.44; 0.67 |

Every habit differs between singers more than chance gives (p 0.004 after Holm, the least 5000 shuffles can show), but
nearly all by less than one singer's takes differ. Women's depth and tremble miss narrowly; the ratio counts errors of
measuring as the singer's own unrest, so it is rather too low. Mostly exercises: songs may show more.
Questions 2 and 3 were not run: no network was trained, `val` was not opened.

**What the place of 8 numbers carries already** (`places.py`; looked at after the stop, no criterion set before). Each
woman's place sang the same 48 breaths, all of them lessons. Her vibrato's rate goes with the real one by 0.97 to 0.98 in
the three seeds, its depth by 0.89 to 0.93, tremble 0.83 to 0.89, attack 0.68 to 0.76, release 0.67 to 0.80 (nine women).

**So blends of places can do what the numbers by hand do**, on the same breaths, three seeds:

| | by hand | places | rate a second | depth, cents |
|---|---|---|---|---|
| Woglinde | 5.8, 95 | two women, half each | 5.75 to 5.79 | 96 to 97 |
| Wellgunde | 4.9, 125 | two women, half each | 5.03 to 5.10 | 125 to 131 |
| Flosshilde | none | two women, half each | 5.32 to 5.41 | 133 |

Not sung through the voice yet, and whether the trio is then farther apart in all else is not measured. `flosshilde_far`
performs today with 0.67 of one singer, over the half that no persona may have. The blends are named in the training folder
(`net-habits/blends.txt`).
