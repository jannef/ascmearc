# Voice training: the singer's numbers fitted to real voices

How the numbers of a sung patch (`crates/ascmearc-synth/src/singer.rs`) are found: a search tries
many settings, sings each, and compares it with recordings of real singers by what an ear hears.
The tool is `cargo xtask voice` (`xtask/src/voice/`). The plan was written before the first search;
the results stand at the end, the failures too.

## The goal

Two voices, each a *kind* of voice and never a named person's:

- **Woglinde**: clear, bright, strong, modern, with little vibrato, but alive. Hers was "soulless"
  to the owner's ear.
- **The growl**: low, dark, voiced. Ours was "too rough", like sandpaper.
- **Wellgunde**, added on the first night: warm, with a vibrato, already "good" to the owner, but like
  "very old LP records": her treble is far weaker than a real mezzo's. She keeps her movement and
  her warmth and is to gain the treble.

The choir is good and is not touched. The numbers are the only outcome: no
recording, and nothing made from one that could be played, is in the repository or the game. The
last word is the owner's ear; the score only decides what they hear.

## The material

| Collection | What it is | Licence | Used for |
|---|---|---|---|
| VocalSet 1.2 (Wilkins, Seetharaman, Wahl, Pardo; <https://zenodo.org/records/1442513>) | 20 professional singers, one voice at a time, five vowels, 17 techniques | CC BY 4.0 | Woglinde; the score's test |
| EMVD 1.1 (Tailleur, Pinquier, Millot, Vogel, Lagrange, Marmoret, Pasdeloup; <https://zenodo.org/records/17813678>) | 27 singers' growls and screams with no band and no effects, each file graded 0 to 2 by its authors | CC BY 4.0 | the growl |

The archives are `VocalSet11.zip` (md5 `0c09396242f946e7111ad7d8fc649b81`) and `audio.tar.xz` (md5
`179f9d3aca33d1f4fb6b3d3c47192e73`). `xtask/voices/<voice>.csv` is the manifest: each excerpt's
file, its checksum, the singer's code in its collection, the technique, the vowel, the seconds,
the notes, and its part of the split.

The licences are those the two records' pages state; neither archive holds a licence file.

**Choosing the singers.** One or two for each voice, never an average of twenty. Left out:
clipped, noisy, and out-of-tune takes, and in EMVD every file not graded 2. First the singer's
quality (the pitch held true, clean takes, enough on all vowels and several pitches), then the
nearness to the kind of voice; what our synth finds easy counts for nothing. All by measure:

| Voice | Chosen | Why | Runners-up |
|---|---|---|---|
| Woglinde | f6 of VocalSet, a soprano, her takes with vibrato | bright (1 to 5 kHz as strong as what is below), clean, a vibrato of about 45 cents | f4 (a soprano less steady), f8 (as bright and steady, but a mezzo), f3 (airy, the least steady) |
| Woglinde, straight | the same f6, belted | the steadiest in tune of the bright ones (9 cents), but she hardly moves within a note: 5 cents, 0.15 dB | |
| the growl | 4 and 2 of EMVD, professionals, their low growls | 4 is the fullest below 250 Hz, dark, the steadiest in level, and holds a vowel for 5 s; 2 as long, a little less full | 12 (shorter breaths), 8 (brighter, thin at the bottom) |
| Wellgunde | f5 and f8, mezzos, with vibrato | the only two mezzos | |

The growl's first choice was 26 and 10, for the clearest pitch under the growl. The owner heard an
amateur in it, and the collection's list says so of both: a clear pitch had been a help to the
measuring, not a mark of a good growler. The new ones are chosen among the professionals who sing
low growls "in every live performance" (their own 5 of 5; the authors found that self-rating weak and graded
each file 0 to 2 themselves, and every take here has a 2).

The straight takes were the first choice, and were then put second: what the builder of our singers
measured in the phrases the owner heard is that the good voice's pitch moves five times as far as the
soulless one's, and a singer who stands as still would teach just that. Both targets are searched. The owner then heard all four women and found f6 the best, so she is the
target by the owner's choice too.

## Who sings, and what is sung

The far goal is a singer who sings any language, so the two are kept apart:

- **Who sings** is fitted: the pulse, the throat's size, widths, and upper resonances, the registers, the life, the
  vibrato, the joins. One set for a singer, the same on every vowel, fitted on all vowels at once.
- **What is sung** is a table all singers share: a vowel's formants
  (`assets/data/sounds/vowels.toml`), which the singer's throat moves. It is not fitted. If a row must
  move, it is said here, and it moves for everybody.

The check of it: one vowel, "ee", is **held wholly out of the training**. How well the singer sings it in
validation, from the table alone, is reported beside the vowels it was trained on.

## The split

Fixed and committed before the first search.

- **Training**: the search sees it.
- **Validation**: it chooses among runs and says when a run learns by heart. The search never sees
  it.
- **Verification**: opened once, at the very end, for the finalists.

A take is one file and stands in one part. So does a phrase: the same exercise, key, and vowel of
one singer, whatever the technique. Near-duplicates (the same bytes, or level and spectrum running
alike) count as one. Two takes of one exercise are in one part. Every part has notes at several pitches, so that what changes with the pitch
(the register) can be learned and checked. A fourth part, `spread`, only says how much real takes differ;
the search is not scored on it. Verification also holds *another* singer of the same kind, so that a voice
fitted to one throat's accidents shows.

## The score

Never sample against sample: no two takes agree. For each excerpt our singer sings the same notes
at the same times on the same vowel. Both are brought to one loudness and measured alike, and each
measure's difference is divided by how much **real takes of the same singer differ among
themselves** (the root mean square over pairs of takes of one singer, in one manner, on one vowel, within two
semitones, from different recordings; for the women over all three manifests' training takes and `spread`, 58 pairs;
for the growl, which has hardly a pitch, within ten semitones, from four other singers who sang the
same growl twice, 41 pairs). So
0 is no difference, and about 1 is what one real take is from another.

| Term | Measures | Why |
|---|---|---|
| spectrum | the loudness (power to the 0.3) of 32 mel bands, 60 Hz to 15 kHz, against the whole | the whole colour, as an ear divides it |
| throat | the first 12 partials against their sum; for the growl the spectral envelope in thirds of an octave | the formants |
| noise | how alike a band is to itself a cycle later, in four bands, where the pitch stands stillest; and over six cycles | air, and hoarseness |
| cycles | one cycle against the next: its length (jitter), its strength (shimmer), its shape; against the second and third next; how the pitch leaps. A growl repeats over several cycles, so how well that pattern repeats stands for jitter, shimmer, and shape | the folds' roughness |
| movement | how much pitch, level, and brightness move within a note, each at 1.5 to 4, 4 to 9, and 9 to 25 Hz; and where they go from a note's first third to its last | life, vibrato, tremble: how much and how fast, never the course itself |
| texture | how much each of 16 mel bands moves from frame to frame, through windows of 6, 23, and 93 ms; and the modulation of four wide bands at 20 to 50, 50 to 100, and 100 to 200 Hz | sandpaper against voice |
| joins | the onset's length and pitch; at a join the slide's length, the dip in level, and the overshoot | how notes begin and meet |

- A term is the root of its measures' mean square, a measure's excess over 3 counting linearly, so
  one wild measure does not drown the rest.
- The score is the plain mean of five things heard: the mouth (spectrum and throat), the folds
  (noise and cycles), the life (movement), the surface (texture), the joins. **No weights**, since three
  verdicts could fit any by luck.
- What the real take has no measure for (a join in a single note) is left out. What it has and
  ours has not costs 3 usual differences.
- Ours is heard in a booth as the recordings were (0.15 s, 10 dB under the voice), the growl dry.

**The score's test**, before any search. It must put:

1. Wellgunde nearer to real voices of her kind (a classical mezzo with vibrato) than Woglinde A to
   hers, and A nearer than Woglinde B;
2. both our growls farther than real growls held out;
3. real held-out takes nearer than anything of ours;
4. a plain organ-like tone and white noise shaped like a voice last.

A change made to pass it is written here with its reason.

### What the test said, and what was mended

Each change was made for the reason beside it, which holds without the test. "Holds" counts the 14
pairs; `cargo xtask voice test` prints them.

| Change | Why | Holds |
|---|---|---|
| the first score | | 12: Wellgunde not before Woglinde A, noise before growl A |
| loudness, not dB, for bands and partials | a band 50 dB under the rest is not heard, yet a dB there cost as much as at the top | 13 |
| what ours lacks and the real one has costs | it was skipped, so having no pitch was free | 13 |
| five things in place of seven terms; a note's way from start to end | spectrum and throat measure one mouth twice | 13 |
| validation has held notes on "oh" and "eh" | it had nothing to measure movement on | 14, by a hair |
| how the pitch leaps | a voice's pitch goes on, noise's does not | 13 |
| the usual difference from all the women together | 10 pairs are few for 90 measures, and two voices' scores need one yardstick | 13 |
| ours is cut where the real take is | a mistake: our release was measured as a part of the note | 12 |
| the booth | a booth alone moves a steady vibrato's brightness four times as much: the recording room was taken for life | 12 |
| noise where the pitch is still; a growl by its own pattern | a glide and a growl's pattern both passed for noise | 12 |
| Woglinde's target has vibrato | above | 11 |
| only takes sung in one manner are pairs | a belted and a covered take differ by more than two takes do | 11 |
| what stands on a pitch costs at least 3 where there is none | noise's likeness to itself is chance's | 12 |

**The test did not hold (2026-12-25): 11 of 14, then 12 with the last change.** Real takes stand far
before all of ours (by 9 to 20 times the doubt, which is how far the score moves with other
excerpts), and all of ours before an organ tone and noise. It fails where it should tell one of ours from
another: Wellgunde (2.32) is not before Woglinde A (2.23), and A not before B (2.12), by 0.8 and 1.3
doubts at 11 of 14. Against the straight takes A does come before B. The third failure, growl A (2.46) farther than
noise (2.20) by 4.9 doubts, was a hole: a search would have found it. The last change mends it.

What the growl's score was **not** mended with (`cargo xtask voice strangers`): two other singers'
growls score 1.17 to 1.44, four other noises 2.50 to 2.80, growl B 1.84, growl A 2.44. The limit, two
doubts between every growl and every noise, was set before and **was missed**: growl A and a rumble
lie 1.1 apart. All real growls and growl B keep it.

The test was repeated on the synth's reviewed joins, each excerpt at its own second of the singer's
slow curves (until then all had sat at the first one, unnoticed): the same 12 of 14, no score moved by more than 0.04.

**With the professionals' growls the test fails again, and so the growl is not searched**
(2026-12-25). These growls have hardly a pitch at all. Two strangers' growls score 1.65 to 2.39, the
noises 2.73 to 3.40, but growl B 2.84 and growl A 3.93: ours are too regular in their cycles and too rough,
and a noise is as near to a real growl as they are. The score knows a real growl from a noise, but a
search from growl B would begin among the noises.

**The exception (2026-12-25).** The rule was: no search on a score that fails its test. For Woglinde, and
after her for the growl, the integrator (not the owner, who had not seen this) set it aside, as an
**exploration**: the score cannot rank our own voices, but it can tell the way towards real ones. Its terms:

- The criteria below stay as they were written. The verification part **stays sealed**: nothing
  found so is verified.
- The score does not pick the finalists. They are three that differ (a target, a start, a seed),
  each nearer to real takes than Woglinde A by more than the doubt; if none is, that is said.
- The growl starts from growl B alone. A result counts only if it is nearer to real growls than B by
  more than two doubts, has a pitch, and is no nearer to any of the noises than B is; its
  spectrum and cycles are looked at beside a real growl's before anyone hears it.
- The owner's ear judges, and each verdict is a new pair for the test.

## The search

CMA-ES in Hansen's full form ("The CMA Evolution Strategy: A Tutorial", 2016): weighted
recombination, both evolution paths, rank-one and rank-mu updates with the negative weights, the
step size by the path's length. In plain words: it draws a crowd of settings round a middle, moves
the middle toward the best, and learns which numbers should move together.

- **The numbers** are those of who sings (above), as `ascmearc_synth::numbers` lists them, each scaled to 0
  to 1 within its bounds, by the logarithm where the bounds lie far apart. The bounds are the
  voice's config, `xtask/voices/<voice>.toml`, at most the loader's. Outside its bounds a number is
  sung at the bound and costs a penalty that grows with the distance (the tutorial, B.5).
- **In stages**, since a hundred numbers at once are slow to learn. Each stage starts at the end of
  the one before, and only its own numbers move:
  1. *the pulse and the mouth*, on held notes alone: the glottal pulse and its tilt, the filters,
     the breath, the throat, the dips, and how these change with the pitch;
  2. *what moves*: vibrato, the slow curves, jitter, shimmer, the growl's cycles, the onset, the joins, on
     all takes;
  3. *all together*, with a small first step.
- **Held fixed**: what the score cannot hear in one voice (`mouth`, `tuning`, `late`: a section's
  differences; `heart` and its beat, too faint and too slow for takes of a few seconds), and what
  only repeats another number (below).
- **The simplest singer wins.** At the end each number is put back to its neutral value, one after the other,
  the least missed first; where the validation score loses under a hundredth, it stays there.
- **A try** sings half of the training excerpts, drawn anew each round and the same for every try
  of it, at a new place of the singer's slow curves, so that no lucky stretch of them wins. Every 20th
  round the middle of the crowd sings them all, at four places, the validation's too.
- **Restarts** (IPOP): populations of 50, 100, and 200, in the last stage also 400, each from a start drawn round
  the stage's own; the best of them by the training score goes on. Woglinde starts from Woglinde A (two
  seeds) and from the synth's `neutral` singer, whose controls all do nothing. For the growl the choice of
  every second or third weak cycle is not a number and `drive` cannot be nothing: both stay growl B's.
- **A run ends when it has stopped improving**: the best of the last `120 + 30 n / population`
  rounds no better in the median than before them (Hansen's stagnation rule), or the step size under a
  thousandth of the start.
- Each round's best, median, and step size go to a CSV, and every score to a journal from which a
  stopped run goes on.

**Watching for cheats**: a number at the edge of its range (widened, or explained); one term
carrying the gain; a good score with an odd spectrum; training falling while validation rises.

## Success and failure, fixed beforehand

- **Success**: on validation *and* on verification the voice is nearer than the present one by at
  least a quarter of the way to real held-out takes, no term is worse than before by more than a
  tenth, and the seeds agree: the best of each within a tenth of the best of all.
- **Failure**: anything less, or a verification score worse than the validation score by more than a
  quarter. It is then written down as such, and the present patch stays.
- Neither says that it *sounds* good. That is for the owner's ear, on three finalists for each voice.

## Doing it again

`cargo run --release -p xtask -- voice` lists the steps: `test`, `strangers`, `train`, `score`, `why`, `numbers`, `phrase`. The folder with the
two unpacked collections is an argument; the seeds are in the config. The score counts in floats,
so another machine may end in other numbers; nothing depends on that, since the patch is data.
