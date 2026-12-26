# Voice training: the singer's numbers fitted to real voices

How the numbers of a sung patch (`crates/ascmearc-synth/src/singer.rs`) are found: a search tries
many settings, sings each, and compares it with recordings of real singers by what an ear hears.
The tool is `cargo xtask voice` (`xtask/src/voice/`). The plan was written before the first search;
the results stand at the end, the failures too. **Stopped on 2026-12-26**
in favour of the network ("Results").

## The goal

The voices, each a *kind* of voice and never a named person's:

- **Woglinde**: clear, bright, strong, modern, with little vibrato, but alive. Hers was "soulless"
  to the owner's ear.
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
| EMVD 1.1 (Tailleur, Pinquier, Millot, Vogel, Lagrange, Marmoret, Pasdeloup; <https://zenodo.org/records/17813678>) | 27 singers' growls and screams with no band and no effects | CC BY 4.0 | the growl, which was dropped |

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
| Wellgunde | f5 and f8, mezzos, with vibrato | the only two mezzos | |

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
semitones, from different recordings; for the women over all three manifests' training takes and `spread`, 58 pairs). So
0 is no difference, and about 1 is what one real take is from another.

| Term | Measures | Why |
|---|---|---|
| spectrum | the loudness (power to the 0.3) of 32 mel bands, 60 Hz to 15 kHz, against the whole | the whole colour, as an ear divides it |
| throat | the first 12 partials against their sum | the formants |
| noise | how alike a band is to itself a cycle later, in four bands, where the pitch stands stillest; and over six cycles | air, and hoarseness |
| cycles | one cycle against the next: its length (jitter), its strength (shimmer), its shape; against the second and third next; how the pitch leaps. | the folds' roughness |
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
- Ours is heard in a booth as the recordings were (0.15 s, 10 dB under the voice).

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
| noise where the pitch is still | a glide passed for noise | 12 |
| Woglinde's target has vibrato | above | 11 |
| only takes sung in one manner are pairs | a belted and a covered take differ by more than two takes do | 11 |
| what stands on a pitch costs at least 3 where there is none | noise's likeness to itself is chance's | 12 |

**The test did not hold (2026-12-25): 11 of 14, then 12 with the last change.** Real takes stand far
before all of ours (by 9 to 20 times the doubt, which is how far the score moves with other
excerpts), and all of ours before an organ tone and noise. It fails where it should tell one of ours from
another: Wellgunde (2.32) is not before Woglinde A (2.23), and A not before B (2.12), by 0.8 and 1.3
doubts at 11 of 14. Against the straight takes A does come before B. The third failure, growl A (2.46) farther than
noise (2.20) by 4.9 doubts, was a hole: a search would have found it. The last change mends it.

The test was repeated on the synth's reviewed joins, each excerpt at its own second of the singer's
slow curves (until then all had sat at the first one, unnoticed): the same 12 of 14, no score moved by more than 0.04.

**The growl** was the third voice of the first plan. Its score had a hole, noise nearer to real growls than
growl A, and the last change in the table mended it. Its first two target singers were amateurs, and the owner
heard it at once; against professionals, whose growls have hardly a pitch, our growl B stood no nearer
than a rumbling noise. The owner then dropped the growl (2026-12-25), before any search. The rows about it
stay in the table as they were counted.

**The exception (2026-12-25).** The rule was: no search on a score that fails its test. For the women's
voices the integrator (not the owner, who had not seen this) set it aside, as an
**exploration**: the score cannot rank our own voices, but it can tell the way towards real ones. Its terms:

- The criteria below stay as they were written. The verification part **stays sealed**: nothing
  found so is verified.
- The score does not pick the finalists. They are three that differ (a target, a start, a seed),
  each nearer to real takes than Woglinde A by more than the doubt; if none is, that is said.
- The owner's ear judges, and each verdict is a new pair for the test.

## The second score

The first score (above) liked a scratchy, hollow singer. It took uneven cycles for breath (its noise measures say how
much, not what), and it averaged: a ring missing from four bands is lost among 44, a roughness 8 dB too strong among 60.
The second has six plain terms, their mean, and **no weights**. It hears in the ear's 24 bands, with masking (Zwicker;
Schroeder 1979), and prints beside the first.

| Term | What it hears |
|---|---|
| hollow | loudness missing in a band, against the five real moments most alike of the same pitch |
| glare | loudness too much there |
| breath | noise that the voice does not mask, by band |
| rough | what bands far apart do *together* from cycle to cycle (breath is each band's own), and clicks; too clean costs as well |
| life | the first score's movement |
| meets | the first score's joins; only where the notes are known |

`voice hear CONFIG MATERIAL FILE.wav...` scores any sound without its score, against 329 excerpts of nine women
(`women.csv`); `--why` prints each measure, `--without SINGER` leaves a singer's own takes out; `voice faults` spoils
real takes one fault at a time; `voice resung` holds a folder of re-sung takes against the real ones.

**How far to trust it (2026-12-26).** It was mended while the owner's verdicts were in sight, so they are no blind proof.
Of 18 pairs, which share files, it puts 12 right, the first score 7, Meta's Audiobox Aesthetics (CC BY 4.0) 9 by
enjoyment and 8 by quality.

- *Rough* can be trusted to find scratch: 34 real recordings, each without its singer's other takes, read 0.2 to 1.3; every voice the owner
  called scratchy or an old record reads 1.8 or more. It tells rough from clean, not which of two rough ones
  is worse: the searched singer, to the owner "way more" scratchy than A with the network, reads 1.8 against 2.7.
- **It does not tell the hybrid from Woglinde A mended by hand**: it says 0.98 against 0.86, the wrong way round, where the
  owner heard "a very wide margin". Audiobox errs the same way. The ear decides there.
- Our best sound as near as real singers do, so a lower score than a real take's means nothing.
- Between two checkpoints of the hybrid the mean of five takes moves by 0.016, between two draws of one by 0.011
  (standard deviations): under 0.05 apart is a tie.
- The spoiled takes all score worse on f6's validation takes, the stronger more, 10 of 14 most under
  their own name; on her training takes 0.3 % jitter does not.
  The first score passes that test too, so it does not tell the two apart.

## The search

CMA-ES in Hansen's full form ("The CMA Evolution Strategy: A Tutorial", 2016): weighted
recombination, both evolution paths, rank-one and rank-mu updates with the negative weights, the
step size by the path's length. In plain words: it draws a crowd of settings round a middle, moves
the middle toward the best, and learns which numbers should move together.

- **The numbers** are those of who sings (above), as `ascmearc_synth::numbers` lists them, each scaled to 0
  to 1 within its bounds, by the logarithm where the bounds lie far apart. The bounds are the
  voice's config, `xtask/voices/<voice>.toml`, at most the loader's. Beyond a bound a number is
  sung as its mirror image; a number that ends at a bound is a finding.
- **All together from the first round** (2026-12-26). The first plan had three stages: the pulse and the mouth,
  then what moves, then all. One such run is kept (`staged`, seed 1). Its first stage took over an hour,
  its crowds of 50 and 100 both ended near 1.79, and most of its numbers proved loose (52 of 71 could be put
  back at no loss), while what our voices lack most is movement. What the change should bring: seeds that end as
  low as the staged one in a third of its time.
- **Held fixed**: what the score cannot hear in one voice (`mouth`, `tuning`, `late`: a section's
  differences; `heart` and its beat, too faint and too slow for takes of a few seconds), and what
  only repeats another number (below).
- **The simplest singer wins.** At the end each number is put back to its neutral value, one after the other,
  the least missed first, while the training score loses under a hundredth in all (`simplify`). Validation
  has no part in it.
- **A try** sings all the training excerpts, at a place of the singer's slow curves drawn for the round, so that no lucky stretch of them wins. Every 10th
  round the middle of the crowd sings them all, at four places, the validation's too.
- **One crowd of 100** for each seed; the seeds are each other's restarts. Whether 200 goes lower is a
  question for a later series: on held notes it did (1.57 against 1.68), for seven times the tries.
- **Seeds**: the same config again, only the seed another, and all of them are reported with median and
  spread. Runs from another start (Woglinde A, or the synth's `neutral` singer whose controls all do nothing) answer
  another question and have their own table. The seeds' singers are also compared by sound (`apart`):
  numbers that differ where the sound does not are loose, and can be fixed or dropped.
- **A run ends when improvement is shown to have ended** (`xtask/src/voice/stop.rs`), below.
- Each round's best, median, and step size go to a CSV, and every score to a journal from which a
  stopped run goes on.

**The rules changed on 2026-12-25**, after one run's first stage and before any result of the new ones. That
run stands as `old method`.

| Fault in the method | Mend | What the mend should change |
|---|---|---|
| A run ended when improvement could no longer be *shown* (Hansen's stagnation). In noise that is soon: it stopped crowds that may still have been winning 0.03 to 0.06 a hundred rounds | It ends when it is shown that less than 0.01 a hundred rounds is left: the upper end of the one-sided 95 % interval of the rate, over the last 300 rounds or the last half of a longer run, in ten blocks; at three looks a hundred rounds apart; and only once the crowd is narrower than a tenth of the ranges. It judges the crowd's middle on all excerpts at fixed places, not the round's luck | Runs last longer, and end lower |
| Past the walls of the box a number was sung at the wall for nothing until the middle itself was through it. So a crowd whose best lies at a wall spread out behind it: the step grew from 0.15 to 0.5, and crowds of 100 and 200 ended worse (1.79, 1.87) than the crowd of 50 (1.64) | A number past a wall is its mirror image. The search is told the point as drawn, never as sung | The step does not grow, and 200 ends under 1.64 |
| Each round heard a half of the excerpts, drawn anew, the same for the whole crowd. A large crowd follows that half's own best, the next round another's, and the strategy takes the wandering for a reason to step further | Every round hears all the excerpts, at twice the cost | The step shrinks at every size of crowd |
| The first stage heard held notes only, and training has those on "ah" and "ooh" alone; but its numbers shape every vowel. It won 0.23 on training and 0.03 on validation, which holds "eh" and "oh" | Every stage hears every excerpt | Validation falls with training in the first stage too |
| (2026-12-26) The crowd had to be narrow along its longest axis. A number the score does not hear drifts for ever: on held notes that axis reached 10 ranges while the middling one stood at 0.06, and the run could never end | The middling axis counts, under a tenth, and grown by less than half in the last hundred rounds | Flat runs end |
| (2026-12-26) The score measured noise by its amount, and took uneven cycles (`life.jitter`) for breath: it gave Woglinde A 2.19, A without jitter 3.01, and A without jitter but with breath 2.75 to 2.99. The owner's ear had found the first searched singer scratchier than A, and hollow; the search stood at 1.08, under the 1.19 of her own other takes | The last series runs on a second score, tested on the owner's verdicts. The ranges hold what no healthy singer does: jitter 0 to 0.4 %, shimmer to 2 %, breath from -32 to -10 dB, `ring` from -6 dB up, the dips 9 dB at the deepest | The singer found is no scratchier than A mended by hand |
| (2026-12-26) A number the score does not hear went anywhere | A small price on the way from the start: 0.1 for every number a whole range away, by the square | Loose numbers stay near the start |
| Only the last round's middle or best was kept | The checkpoint best on all training excerpts is kept too | |

A run stopped by the clock is no proof of anything: it is marked NOT CONVERGED, and can go on from its
journal. On made-up curves with a wandering noise of 0.02 the rule never ended a run that still fell by 0.03
a hundred rounds; a flat one it ended after 760 rounds (the median; 1,350 at most). A
flat of 300 rounds before a new fall never fooled it, one of 2,500 always did: no rule sees what is to come.

**Did the mends do what was foretold?** Same start, same seed, the first stage. The mirror alone did *not*: with it
and the drawn halves a crowd of 200 spread to 1.28 in 200 rounds. With all excerpts its step shrank from 0.45
to 0.22 in the first 100. So the halves were the cause, not the walls; the mirror stays, unproven by itself.

**Every series answers one question, written here before it starts.** When two series in a row gain no more than
the spread between seeds, the searching stops: then the synth or the score is the limit.

| Series | Question | What settles it |
|---|---|---|
| 1. Woglinde, vibrato, from Woglinde A | Is what the search finds more than luck? | Not answered: ended in its first seed, when the score proved wrong |
| 2, the last. Woglinde from A mended by hand (`woglinde_mended.toml`), second score, under the performer's curves, seeds 1 to 3 | How near does ONE fixed set of numbers come to the hybrid of synth and network? | The second score of each seed against the hybrid's and against real takes; then the owner's ear, blind. If it is not near, that is the result |

The belted target, Wellgunde, and the neutral start wait for that answer.

**Watching for cheats**: a number at the edge of its range (widened, or explained); one term
carrying the gain; a good score with an odd spectrum; training falling while validation rises.

## Success and failure, fixed beforehand

- **Success**: on validation *and* on verification the voice is nearer than the present one by at
  least a quarter of the way to real held-out takes, no term is worse than before by more than a
  tenth, and the seeds agree: the best of each within a tenth of the best of all.
- **Failure**: anything less, or a verification score worse than the validation score by more than a
  quarter. It is then written down as such, and the present patch stays.
- Neither says that it *sounds* good. That is for the owner's ear, on three finalists for each voice.

## Results (2026-12-26)

**The search was stopped before its last series**: the owner chose the network and the hybrid singer
(`tools/voice-net/`, issue #4391), which they heard win over Woglinde A mended by hand "by very wide margin". No
singer found here is recommended: no run of the joint method converged, and the verification part was never opened. The
scores below are the first score's; less is better.

| Singer | Training | Validation | The ear |
|---|---|---|---|
| f6's own other takes | 1.19 | 1.36 | |
| Woglinde A, not trained | 2.13 | 2.23 | "like very old vinyl record" (under the performer's curves) |
| The first method, seed 1, not converged | 1.25 | 1.41 | "way more scrachyness, and some hollowness" (the same curves) |
| All numbers at once, seed 1, ended after 220 rounds | 1.07 | 1.21 | not heard |

One seed each, so nothing here says how much was luck. Validation was printed at every checkpoint of seven runs and
used for two choices of method. The lessons, for whoever trains a voice next: `tools/voice-net/LESSONS.md` on the
branch `voice-lab`.

## Doing it again

`cargo run --release -p xtask -- voice` lists the steps: `test`, `strangers`, `train`, `score`, `why`, `numbers`, `phrase`. The folder with the
two unpacked collections is an argument; the seeds are in the config. The score counts in floats,
so another machine may end in other numbers; nothing depends on that, since the patch is data.
