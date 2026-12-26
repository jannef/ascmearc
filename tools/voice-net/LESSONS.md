# What the search for a voice left behind

For whoever trains a voice next. The search (CMA-ES over the synth's numbers, `xtask/src/voice/`,
`docs/dev/voice-training.md`) was stopped on 2026-12-26 in favour of the network. Scores are the first
score's: less is better, and two takes of one real singer stand near 1.2.

## How the score was fooled

- The best singer it saw had 1.07, nearer than f6's own other takes (1.19). The owner had just called its forerunner
  (1.25) scratchy and hollow.
- It heard how much noise there was, not whose. Uneven cycles (`life.jitter`) were the cheap way to that noise.
  Woglinde A scored 2.19, without jitter 3.01, without jitter and with breath 2.75 to 2.99: it punished the mend.
- **What the partials do together is the folds; what each does alone is breath.** Measure the two apart (`scratch.py`).
- An average over a hundred measures hides one bad one: roughness 7 dB too high hardly moved it.

You would notice sooner by these:

1. A result nearer than a singer's own other takes is a fault until it is explained.
2. Take one thing out by hand (jitter, breath, a dip) and score again. If the mend scores worse, mend the score. It takes
   seconds, and no search.
3. Test the score on voices an ear has called *bad*, not only on real ones and on noise.
4. Listen to the best singer after every change, not at the end.
5. Look for numbers at the edge of their range, and ask what they buy there.

## Consonants: nearer to the sung ones is not clearer

A search of `ipa.toml`'s numbers, by the distance to sung consonants in length, bands, course and release (three seeds
each, one man's 11,275 consonants and eight women's songs), brought most rows nearer, on other songs and other voices too.
A speech recogniser found the words no clearer with any row, and less clear with t, d, h, v, ð. So:

- Let another judge, one that knows what the sound is *for*, pass every gain before it is used.
- One singer is not "sung": the man silences b and d on high notes (-42 dB), the women do not (-19).
- Ask of a distance whether it knows a real k from a real p. Ours did not (55 %), and called a worse k nearer.
- Counting the words a recogniser writes is rough: +9 and -14 of 231 words were luck. Ask for the probability of the words
  that were sung (`words/sure.py`).

What did work, once: searching on how clearly a recogniser hears each consonant's own letters, held near the sung ones, and judged
by another family of recogniser on fresh sentences. What it taught:

- The one that leads gains two to four times what the judge does (0.63 and 0.26; 0.33 and 0.09). Never report the leader's gain.
- With nothing sung to hold a sound against, the search makes what no throat does: a ɡ whose burst was 7 dB too loud. Read a distance of 0 as "not known".
- The distance to sung ones depends on the songs it is taken in, and those on which sounds are searched together: the same w read 2.09
  and 2.53. Compare rows in one setting only.
- Numbers at the end of their way are a warning, not a result.
- Write down what counts before looking, and then keep to it: +0.09 ± 0.05 was "better in every seed" and still not enough.

## The singer's numbers

All, with their ranges: `crates/ascmearc-synth/src/singer_numbers.rs`. The search moved 71.

| Group | What it does | What was found |
|---|---|---|
| `duty`, `glottis.round`, `glottis.tilt`, `lowpass` | how long and how sharply the folds close: the source's slope | they stand in for each other (round against tilt: the gradient fit found it too): fix some |
| `size`, `width`, `tract.*` | the throat's length, its resonances' width, the high ones | `size` and `tract.over` matter; `apart`, `upper`, `spread`, `width` were loose |
| `ring`, `top` | the singer's formant; the level above it | the strongest after jitter |
| `formants.1` to `.3` | three free dips or peaks | the first two carry much, the third little |
| `register.*` | how all that changes with the pitch | `open` and `ring` matter a little, the turn's numbers were loose |
| `breath.*`, `life.puff`, `glottis.shut` | the breath's level, place, and beat with the folds | loose for score 1: its fault, not theirs |
| `life.jitter`, `life.shimmer` | uneven cycles, in length and strength | jitter was worth 0.72 of score 1, more than any other, and did the harm |
| `vibrato.*`, `swell`, `waver`, `wander.*`, `swing.*`, other `life.*` | movement | the performer's curves do this now: with both, it moves twice |
| `join.*`, `attack`, `scoop.*` | how a note is reached | ours stepped in 10 ms, f6 takes about 90 |

On one patch (the mouth trained, the movement not) 52 of 71 numbers went back to neutral, one after the other, and the
training score went from 1.892 to 1.861. Which are loose depends on the patch: ask `voice simplify` again.

## Edges that did harm, and bounds

| Number | Where the search went | What came of it | Keep it within |
|---|---|---|---|
| `life.jitter` | 0.006 to 0.02 | 8 to 25 dB more noise between the partials | 0 to 0.004 |
| `life.shimmer` | 0 to 0.05 | nothing found | 0 to 0.02 |
| `ring` | -24, the edge | a hollow at 2.8 to 4.5 kHz | -6 to 14 |
| `formants.*.gain` | -17 | part of the hollow | -9 to 6 |
| `breath.level`, `.centre` | -57 dB, 800 Hz | no breath where a real voice has some | -32 to -10 dB, 400 to 4000 Hz |

The bounds come from the ear's verdicts and f6's takes, not from the literature, and no search has run in them.

What the real takes showed: f6 belted hardly moves within a note (5 cents, 0.15 dB); her vibrato takes about 45 cents. Her
2.5 to 5 kHz lies 13 dB under 300 to 1000 Hz on "ah" and 22 dB on "ooh": compare vowel by vowel.

## Hearing a recording fairly

- Ours must pass the same room: a small booth (0.15 s, 10 dB down) passed for life in the voice.
- Cut ours where theirs is cut: our release tail was measured as part of the note.
- Measure noise where the pitch stands still: a glide passes for noise.
- "As usual" means pairs of one singer, one manner, one vowel, another recording.

## The split, its doubles, and what is sealed

- `xtask/voices/<voice>.csv`, column `part`. **`verification` was never opened: keep it so.** f6's `f6_caro_*`, `f6_dona_*`, and
  `f6_row_*` are reserved for listening, never scored.
- A phrase (singer, exercise, key, vowel) stands in one part, whatever the manner: one such pair had slipped through.
- Equal bytes and near doubles were looked for: none across the parts; the likest pair stood at 0.94.
- "ee" is in no training part, and did not come along with the others: 10 dB too strong at 1 to 2.5 kHz.
- Validation was printed at every checkpoint of 7 runs and used for 2 choices: no longer fresh. Count yours too.

## Faults of method, and the sign of each

| Fault | Its sign | Mend |
|---|---|---|
| Each round heard a random half of the excerpts, the same for all its tries | bigger crowds ended *worse* (50: 1.64, 100: 1.79, 200: 1.87) and the step grew | everything, every round |
| A stage heard two vowels, but its numbers shape all | training -0.23, validation -0.03 | hear all that you move |
| Training in stages | an hour in the first of three; all at once was far lower within minutes | all together |
| Stopped when no gain could be *shown* | it may stop while the score still falls | stop when it is shown that no gain worth having is left |
| Loose numbers drift for ever | one axis ten ranges long: the run could never "settle" | the middling axis; a small price on leaving the start |
| Guesses taken for causes | three were wrong (the walls of the ranges, unheard vowels, the vibrato) | write down what a mend should change, then look |

## The stopping test

`xtask/src/voice/stop.rs`, plain functions on a list of full scores, one each 10 rounds: `rate` gives the least and the
most it may be falling per 100 rounds (ten block means, 90 % interval); `ended` asks for "the most is under 0.01" at three
looks 100 rounds apart; `settled` for a narrow crowd. On made-up noise: still falling 0.03, stopped in at most 2 of
200 runs; flat, stopped after 760 rounds (median); flat for 2,500 and then falling, always fooled.

## The trainer

`cargo xtask voice` with `score`, `why` (which measures miss, and which way), `train`, `simplify`, `apart` (two seeds with like
scores and unlike sound mean a vague score), `numbers`, `excerpts`, `phrase`: see the head of `xtask/src/voice/mod.rs`. A run that was
stopped goes on from its `.scores` journal with the same words. Runs, curves, diary: `runs/` and `diary/` in the training folder.
