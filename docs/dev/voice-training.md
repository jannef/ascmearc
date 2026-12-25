# Voice training: the singer's numbers fitted to real voices

How the numbers of a sung patch (`crates/ascmearc-synth/src/singer.rs`) are found: a search tries
many settings, sings each, and compares it with recordings of real singers by what an ear hears.
The tool is `cargo xtask voice` (`xtask/src/voice/`). The plan was written before the first search;
the results stand at the end, the failures too.

## The goal

Two voices, each a *kind* of voice and never a named person's:

- **Woglinde**: clear, bright, strong, modern, with little vibrato. Hers was "soulless" to the
  owner's ear.
- **The growl**: low, dark, voiced. Ours was "too rough", like sandpaper.

The choir and Wellgunde are good and are not touched. The numbers are the only outcome: no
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

**Choosing the singers.** One or two for each voice, never an average of twenty. Left out:
clipped, noisy, and out-of-tune takes, and in EMVD every file not graded 2. Among the rest the
choice is by measure:

- Woglinde: women on the techniques "straight" and "belt"; a strong upper spectrum (1 to 5 kHz
  against below), little noise between the partials, a vibrato under a quarter of a semitone, notes held
  in tune.
- The growl: death growl, low or mid; the most voiced (the likeness of one cycle to the next), the
  least level in the rough modulations (30 to 150 a second), a low centre of the spectrum.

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
alike) count as one. Every part has notes at several pitches, so that what changes with the pitch
(the register) can be learned and checked. Verification also holds *another* singer of the same kind, so that a voice
fitted to one throat's accidents shows.

## The score

Never sample against sample: no two takes agree. For each excerpt our singer sings the same notes
at the same times on the same vowel. Both are brought to one loudness and measured alike, and each
measure's difference is divided by how much **real takes of the same singer differ among
themselves** (the spread over pairs of training takes with the same vowel within two semitones). So
0 is no difference, and about 1 is what one real take is from another.

| Term | Measures | Why |
|---|---|---|
| spectrum | the mean level in 32 mel bands, 100 Hz to 14 kHz | the whole colour, as an ear divides it |
| throat | the first 12 partials against their sum; for the growl the spectral envelope in thirds of an octave | the formants |
| noise | partials against what lies between them, in four bands | air, and hoarseness |
| cycles | one cycle against the next: its length (jitter), its strength (shimmer), its shape; and against the second and third next, which a growl's subharmonics lift | the folds' roughness |
| movement | how much pitch, level, and brightness move within a note, each at 0.7 to 3, 3 to 9, and 9 to 25 Hz | life, vibrato, tremble: how much and how fast, never the course itself |
| texture | how much each of 16 mel bands moves from frame to frame, through windows of 6, 23, and 93 ms; and the modulation of four wide bands at 20 to 50, 50 to 100, and 100 to 200 Hz | sandpaper against voice |
| joins | the onset's length and pitch; at a join the slide's length, the dip in level, and the overshoot | how notes begin and meet |

- A term is the root of its measures' mean square, a measure's excess over 3 counting linearly, so
  one wild measure does not drown the rest. The score is the plain mean of the terms: **no weights**,
  since three verdicts could fit any by luck.
- What a voice has no measure for (a join in a single note) is left out for both.

**The score's test**, before any search. It must put:

1. Wellgunde nearer to real voices of her kind (a classical mezzo with vibrato) than Woglinde A to
   hers, and A nearer than Woglinde B;
2. both our growls farther than real growls held out;
3. real held-out takes nearer than anything of ours;
4. a plain organ-like tone and white noise shaped like a voice last.

A change made to pass it is written here with its reason.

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
- **A try** sings every training excerpt, each at another place of the singer's slow curves, the
  same places for every try of a round and new ones each round, so that no lucky stretch of them wins.
- **Restarts** (IPOP): populations of 50, 100, 200, and 400, each from a start drawn round the present
  patch; 3 independent seeds. The growl starts from both present growls: the choice of every second or third weak
  cycle is not a number, so each has its own runs.
- **A run ends when it has stopped improving**: the best of the last `120 + 30 n / population`
  rounds no better in the median than before them (Hansen's stagnation rule), or the step size under a
  thousandth of the start.
- Each round's best, median, and step size go to a CSV.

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

`cargo run --release -p xtask -- voice` lists the steps: `train`, `score`, `phrase`. The folder with the
two unpacked collections is an argument; the seeds are in the config. The score counts in floats,
so another machine may end in other numbers; nothing depends on that, since the patch is data.
