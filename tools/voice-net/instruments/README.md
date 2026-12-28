# Do our instruments live when a player's curves move them?

A proof for #4393: one solo violin and one solo clarinet. Development only; nothing here is in the game, no recording and no
weights are in the repository, and what the lessons are stands in the training folder's private record.

## One seed decides nothing where the lesson hardly weighs what is judged (2026-12-28; a general rule)

*Weighs*: spoil the thing in the recordings themselves and see what the common distance says (`../brass/first_cost.py`). A trombone's first partial 20 dB too weak costs it 0.7 %, so where that partial ends up is mostly luck: 10 to 19 dB between two seeds of one recipe, 11 to 19 between two teachings of the trombone whose lessons down there were the same (`../brass/README.md`, "The odd rows"). Where the partial weighs, from key 50 up, the same two seeds lie within 4 dB.

So for such a thing:
- a recipe counts only if two seeds hold the bars, written before; one good file shows a good file, not a good recipe, and one bad file no bad recipe;
- if the two differ there by more than the bar can bear (6 dB for the low first partial), the recipe is not in hand and nothing ships;
- the file that ships is chosen on kept takes and then judged once on sealed ones.

*What it means for the low strings' verdict of this morning* (`strings-share-1`, one run, below). Not measured for them: no recipe of theirs has two seeds. The nearest figures are of the violin's and clarinet's two seeds, both with far more lessons: the worst noise band 2.0 and 4.1 dB, the mean miss of noise 3.6 and 5.3; colour in time 0.0 to 0.3 apart; the loudest frame 7.1 and 10.1 dB. So some 2 dB in noise is a seed's to give or take, at the least.
- **Violas: a second seed could turn it, both ways.** They missed by 1.5, 1.7 and 0.1 dB of noise at other keys, and by 9 ms of rise on one take of eight notes. But the bar they held, 3.3 dB nearer for 3 asked, stands by 0.3 dB and could fall as easily.
- **Cellos: not likely.** At the keys it was for, the noise went 1.4 dB the wrong way where 2 the right way was asked, 3.4 dB short; other keys missed by up to 3.6, colour in time by 0.3, loudness by 0.8, and one seed would have to turn all of them.

The file stays out in both cases, for that judges the file. What the run does not show is that the recipe is bad for the violas.

## What counts, written before any result (2026-12-26)

**First question, before any network.** The same phrase, at the player's own note times:

- **REAL**: the recording. **a**: our instrument as the game plays a solo line today: the patch with no `players` (the
  solo violin of the Forest Murmurs is the section's patch, five copies and all), the score's dynamics, hairpins and slurs, the
  game's gates. **b**: the same patch as one player, moved by the recording's own pitch, loudness, and brightness, less each
  one's middle: the patch's colour and noise stay ours.
- Beside them, to tell the reasons apart: **a1**: a as one player (violin); **a+eq**, **b+eq**: a and b with one fixed filter
  that gives them the recording's mean spectrum.

Measured in the sound, over all breaths of at least 3 s with one note at a time, both instruments apart:

| Measure | What it is |
|---|---|
| 1. movement | `curves/moves.py`, the mean over its 14 distances to the real breaths, each over their spread |
| 2. starts | the same distance of: the rise of a breath's first note (ms from 20 to 3 dB under it); the dip in level at each new note, repeated ones too; the noise above 5 kHz in the first 60 ms of a note against the note's middle (dB) |
| 3. colour in time | 40 bands (mel, 60 Hz to 12 kHz), 100 a second, dB, each band less its mean: RMS difference to the recording |
| 4. noise | `scratch.py`'s `held` and `change`, 0.2 to 6 kHz: the difference to the recording, dB |
| 5. colour at rest | the bands' means, loudness taken out: RMS difference, dB |
| 6. all | 3 and 5 together: only one loudness for the whole breath taken out |

**(b) is clearly nearer** if all hold, for each instrument by itself: 1 at most half of a's; 2 at most 0.7 of a's; 3 at most 0.75
of a's in the middle breath, and less than a's in nine of ten; 4 at most 2 dB worse. The first is nearly given, since the
curves are its measure: 2, 3 and 4 decide. **If not, the timbre is the weak part: stop, with the two files.**

**Which is the larger part**, told in any case by 6: what the player's curves take off a (b), and what the fixed filter alone
takes off it (a+eq). If the filter takes more, the timbre is the larger part even where (b) wins.

**A network (c), only then**, by the recipe of `../curves`: takes held out by piece, three seeds. It works if by 1 it goes at least
half the way from a to other real breaths in each seed, no held note jumps (over 100 cents or 6 dB in 30 ms, more a minute
than in the real ones), and by 2 it is nearer than a. The held-out pieces are looked at once.
The phrase for the ear comes from a held-out piece and is picked before (c) is heard or measured.

**Changed after three violin pieces and four clarinet ones had been looked at (2026-12-26), the rule itself untouched**: in b each
note is now a voice of its own that rings on for the patch's release, as in the game. As one long note, b had lost the
patch's own ring where notes change (14 dB less between the partials there than a), which was a fault of the test and not
of the curves; the old way is still told as b1. The three violin pieces are the try-out; **the violin is judged by the others,
which nobody has looked at**, the clarinet by the chorales not looked at, and by all.
Added to tell what can be asked at all: `floor.py`, two real takes of one tune.

## The first question's answer (2026-12-26)

145 breaths of 23 clarinet takes, 91 breaths of the 17 violin pieces nobody had looked at; the middle breath for 3, 5 and 6:

| | clarinet a | b | a+eq | b+eq | violin a | a1 | b | a+eq | b+eq |
|---|---|---|---|---|---|---|---|---|---|
| 1. movement | 0.95 | 0.15 | 0.89 | 0.17 | 0.64 | 1.04 | 0.09 | 0.66 | 0.10 |
| 2. starts | 1.03 | 0.17 | 0.83 | 0.18 | 0.61 | 0.87 | 0.17 | 0.63 | 0.19 |
| 3. colour in time, dB | 9.2 | 8.2 | 8.7 | 7.8 | 8.0 | 8.0 | 5.6 | 7.9 | 5.2 |
| 4. noise off by, mean of the six, dB | 14.6 | 14.0 | 11.7 | 10.8 | 9.6 | 12.6 | 12.3 | 8.6 | 11.0 |
| 5. colour at rest, dB | 7.9 | 7.2 | 4.9 | 4.6 | 4.9 | 5.2 | 4.2 | 2.9 | 2.1 |
| 6. all, dB | 12.0 | 10.9 | 10.1 | 8.9 | 9.5 | 9.6 | 7.0 | 8.4 | 5.6 |

Two real takes of one tune lie 4.1 to 5.5 dB apart in 3 (clarinet, two players; a third player 7.0 to 7.5) and 6.2 (violin, one player
twice); the chorales the clarinet was not tried on give the same answer (8.9, 8.1).

- **Clarinet: no.** 1, 2 and 4 hold, 3 fails (0.89 of a's, 0.75 asked). One fixed filter does more than the player's curves: the timbre
  is the weak part. Within the bands that lie less than 30 dB under the loudest the curves do reach 0.80, within 20 dB 0.64
  (asked after the result): what stays wrong is weak partials and missing noise.
- **Violin: missed by 0.7 dB.** 1, 2 and 3 hold (0.70 in 3, nearer in every breath), and the curves do twice what the filter does; but the
  noise is 2.7 dB worse than a's where 2 were allowed. a is noisier only because its five copies beat: a1, one copy, has 12.6.
  **The network was gone on with although the rule missed by 0.7 dB**, by the coordinator's decision, not by the rule.
- **The noise is missing in every version of ours.** Held notes have 11 to 20 dB less between the partials than the recordings.

### A finding of its own: the noise of a real bow and a real reed

Held notes from 150 ms after their beginning, moments whose pitch moves under 35 cents in a tenth of a second, windows of 93 ms; what lies between
the partials, spread over the band, in dB under the whole sound. "Ours" plays the same curves; its patches have
one band of breath each, at -40 dB in all, and what is read there is that and the measure's own floor, which so lies at least 7 to 17 dB under the violins. The rooms' own noise lies 9 dB (one clarinet, in the treble) and more under it, for
the violins 13 to 40.

| from, Hz | 200 | 600 | 1200 | 2000 | 3000 | 4500 | 6000 | 9000-13000 |
|---|---|---|---|---|---|---|---|---|
| violin, first player, softest (over 8 dB under their middle) | -31 | -32 | -36 | -28 | -29 | -34 | -40 | -46 |
| middle | -37 | -38 | -43 | -37 | -36 | -41 | -47 | -53 |
| loudest (over 8 dB above) | -43 | -41 | -47 | -42 | -38 | -47 | -51 | -56 |
| violin, second player, middle | -36 | -39 | -37 | -35 | -37 | -42 | -43 | -46 |
| ours, b | -50 | -50 | -49 | -46 | -48 | -53 | -55 | -60 |
| clarinet, chorale player, middle | -49 | -44 | -41 | -44 | -48 | -53 | -53 | -54 |
| clarinet, two others, middle | -54 | -48 | -44 | -46 | -45 | -49 | -51 | -53 |
| ours, b | -51 to -67 | -55 | -50 | -52 | -58 | -67 | -71 | -77 |

**The noise grows half as fast as the tone**: 0.4 to 0.8 dB (violin), about 0.4 (clarinet, uncertain) for each dB of loudness. So a soft note is noisier than a loud one, by 8 to 12 dB between a
violinist's softest and loudest. A patch wants for a violin noise in all bands up to 6 kHz at about -37 dB each at the middle loudness (all together about -28), 6 dB less from 6 kHz and 12 from 9, following
the loudness at half its dB; for a clarinet about -44 from 600 Hz to 3 kHz (together about -38), less above. Today's patches have about 12 dB (violin) and
7 dB (clarinet) too little of it in all, most in the treble, and theirs moves with the tone dB for dB.

### That noise laid on (2026-12-26 12:19, before any result)

`noise.py`: broad noise in those bands on a and on b, growing at the measured part of the tone's dB. The bands and the slope are the mean of the players' (violin two, clarinet three),
from takes of the learned part only; judged on all breaths of the first question, and on the held-out pieces by themselves. No recording of the phrase goes into it.

- The noise is cured if each of the six figures of measure 4 is within 3 dB of the recording's in a+n and in b+n, and measures 3 and 6 are not worse than without it.
- (b) keeps its rule if b+n against a+n holds all four conditions of the first question.

| | violin a | b | a+n | b+n | clarinet a | b | a+n | b+n |
|---|---|---|---|---|---|---|---|---|
| 1. movement | 0.64 | 0.09 | 0.64 | 0.09 | 0.95 | 0.15 | 0.93 | 0.15 |
| 2. starts | 0.61 | 0.17 | 0.57 | 0.17 | 1.02 | 0.17 | 0.92 | 0.14 |
| 3. colour in time, dB | 8.0 | 5.6 | 7.9 | 5.5 | 9.2 | 8.2 | 9.1 | 8.2 |
| 6. all, dB | 9.5 | 7.0 | 9.1 | 6.8 | 12.0 | 10.9 | 11.8 | 10.8 |
| 4. held notes | -20 -13 -11 | -19 -16 -14 | -2 -1 -1 | -3 -2 -2 | -10 -13 -20 | -11 -12 -20 | 0 -3 -6 | -1 -4 -8 |
| 4. changes | -10 -3 -1 | -15 -6 -5 | -7 -2 0 | -10 -4 -3 | -11 -14 -20 | -10 -12 -19 | -6 -6 -8 | -7 -7 -11 |

(Violin 91 breaths, clarinet 145; the five held-out violin pieces say the same.)

- **Violin: (b) keeps its rule once the noise is there** (3: 0.70; 4: 1.6 dB worse than a+n, 2 allowed). The noise is cured in held notes, b+n's lowest band by 0.1 dB
  not, and **not at changes** below 1.2 kHz: a bow's change makes a noise that loudness alone does not ask for.
- **Clarinet: no.** The held notes are nearer, not cured above 3 kHz, and the colour stays: the partials are its fault, not the noise.
- **What the synth would need**: `Breath` has one band (Q 0.5 at the widest) and no slope; it goes through the envelope and the voice's gain, dB for dB.
  A field for the slope, left out as today, and perhaps a second band.

## The performer, c, on the violin (2026-12-26 12:34)

`teach.py train.py`, 26 minutes of two players. Four ways, one seed each, by the validation loss: from nothing 2.86, from nothing with six more shapes of each lesson 2.83, **from
the singers' performer 2.68**, from it with more shapes 2.70. The third was taken, with seeds 1, 2 and 3 (2.68, 2.67, 2.67). Then the three pieces it never heard, on our patch, no noise:

| | a | c, three seeds | asked | |
|---|---|---|---|---|
| 1. movement | 0.60 | 0.48, 0.49, 0.49 | at most 0.37 | **fails** |
| 2. starts | 0.94 | 0.32, 0.30, 0.33 | under a | holds |
| jumps a minute, pitch and loudness (recordings 3.3, 17) | | 1.8 9.9, 1.4 11.7, 1.4 11.3 | no more than the recordings | holds |
| 1, with first notes held (below) | 0.60 | 0.37, 0.36, 0.36 | (0.37) | after the look |

One of the 12 distances does it: the pitch a breath begins on. The network slides into first notes by up to a tone and more, the players by under half a semitone. It is no habit of
the singers: taught from nothing it does the same; there are few beginnings of breaths in 26 minutes. A rule by hand (`--stopped`: the first quarter of a second within 40 cents of the note) takes it
to 0.36. That was found on the held-out pieces, so it is a repair to be tried on other pieces and not a success; the file for the ear has it, and says so.
What stays too small besides: how loudness and brightness swing within a held note (0.6 and 0.8 against 0.4 and 0.3 between halves of the recordings).

### Why it slides in, and two cures (2026-12-26 12:36; cause measured, cures not yet run)

The mark of a breath's first note does not sit late, and the network is told that no note goes before. But the lessons begin 0.1 s before the mark, and there the **note before still sounds**: a violin's
pause is often not silent. At the mark's 80 ms before, 58 % of the first player's 199 breaths (42 % of the second's 65) are over 0.6 semitones off the first note, at a median of only 3 dB under it for the first player; 44 % (8 %) are at the mark, 10 %
(2 %) 60 ms after. So the network was taught to begin on a pitch that nothing it knows can tell, and draws one.

- *Cure in the lessons* (`OWN=1`): before the mark and up to 60 ms after it, the pitch of a breath is the one it has when it first comes within 0.6 semitones of its first note. Nothing else changes.
- *The clamp* (`--stopped`), as it is: 40 cents, a quarter of a second.

One test for each, on pieces neither trained on nor looked at with the network: no such are left, so four of the learned ones, drawn by chance from those not among the first tried, are left out, and the performer is taught again
without them, three seeds with today's lessons (for the clamp) and three with the cured. The same three conditions: movement in each seed at most half way between a's and 0.143 (other real breaths, 91 of them), starts under a's,
no more jumps than the recordings. If both hold, the cure in the lessons is the one to keep.

Result (13:14), pieces kept out, a 0.74, so at most 0.44 asked: no cure 0.47, 0.48, 0.46; the clamp 0.50, 0.50, 0.49; the cured lessons 0.50, 0.50, 0.47. **Neither passes, all fail narrowly**; starts and jumps hold in all.
On these pieces the players begin their breaths as far off pitch as the network does without a cure (distance 0.14; 0.5 with either), so the slide is no general fault and neither cure is kept as a rule. What is left: brightness
swings in held notes (1.3; b has 0.9 with the player's own curves, so that is mostly the patch), vibrato's depth, slides, tremble.

### "It sometimes breaks on higher notes, like fraying on the top ends" (2026-12-26 12:37, before any measuring)

The owner of the violin with noise, probably c+n. Searched note by note on the phrase (`fray.py`), high notes (key 76 and over) and low, bodies and the last 0.15 s: the noise of each band against the partials, the wobble
of pitch and of loudness at 10 to 50 Hz, breaks of loudness. Each of a, b, c with and without the noise, and the recording.

A suspect is guilty if its measure stands clear of the recording's (3 dB of noise, half as much again of wobble) on high notes or on ends, in the files that have it and not in those that lack it, and if it is taken
away alone the measure comes back. Mended if afterwards, on a phrase that lies high from a piece not learned from as well: noise within 3 dB of the recording in every band, high and low, body and end; wobble at most 1.5 times the
recording's; and nothing of the four old conditions lost.

Found (12:46). The first phrase has no note over 68, so "high" there is its own top; a second phrase of the same held-out piece lies at 74 to 83.

- **A digital fault of the tool, in b and c alike, in the tone and not in the noise**: `by_curves` corrected loudness and brightness frame by frame, and switched the correction off wherever the tone lay 25 dB under its middle.
  So single hundredths stepped by 3 to 5 dB, and every quick wobble was raised (over 10 Hz: loudness 0.50 to 0.75 dB, brightness 0.6 to 1.06, its largest step 7 to 18 dB). Soft high notes had it worst. The
  correction now goes over 0.4 s and fades; what is asked is the curve's own wobble. All of b's and c's figures above were measured with the fault.
- **The noise alone is clean** at 1 ms: no steps, no peaks, nothing cut. But one table did for all heights, taken from moments whose pitch still moved by up to 35 cents. Taken within 12 cents and by height the noise at 2 to 4.5 kHz lies about 5 dB lower on keys over 82
  than on the middle ones (first player; the second's is flat). `noise.py` has it by height now, and on a made tone it is read back within 1 dB, one band 2.
- **The network overshoots in joins**, by up to 2.6 semitones: over one semitone past the notes about it 1.0 % of the time, the players 0.4. `--within` stops it at 0.6. Its treble dips as deep and as often as the players'.
- By the criterion: wobble holds; noise on the high phrase is within 3 dB in the bodies but for the lowest band of c (6), and in the last 0.15 s 4 to 6 dB too strong at 2 to 4.5 kHz: **not wholly mended**. The ear decides.

All measured again with the mended tool and the noise by height (13:00; violin 91 breaths, clarinet 145):

| | violin a | b | a+n | b+n | clarinet a | b | a+n | b+n |
|---|---|---|---|---|---|---|---|---|
| 1. movement | 0.64 | 0.13 | 0.64 | 0.13 | 0.95 | 0.17 | 0.94 | 0.17 |
| 2. starts | 0.61 | 0.23 | 0.57 | 0.23 | 1.02 | 0.25 | 0.88 | 0.23 |
| 3. colour in time, dB | 8.0 | 5.7 | 8.0 | 5.6 | 9.2 | 8.2 | 9.1 | 8.2 |
| 6. all, dB | 9.5 | 7.0 | 9.1 | 6.8 | 12.0 | 10.8 | 11.9 | 10.8 |
| 4. noise, mean miss, dB | 9.6 | 13.3 | 2.17 | 4.18 | 14.6 | 15.0 | 4.8 | 6.0 |

- The fault had not made b look worse, as was thought, but a little better: the per-frame correction also followed the curves closer. The verdicts stand but for one: **with the noise the violin's b now
  stands on the line of condition 4**: 2.01 dB worse than a+n, where 2 were allowed. 1, 2 and 3 hold (3: 0.70). What is over is the noise at changes of note.
- c with both repairs: movement 0.41, 0.40, 0.38 against a's 0.60, 0.37 asked: **fails, narrowly, in each seed**; what was said above (0.36, 0.37) had the fault's help. Starts 0.31 to 0.33: holds.

## The instrument network, d (2026-12-26 12:10, before any result)

The voice's `free` network (`../singer/`, the recipe of `free-e4`) learns the instrument in the patch's place: from the pitch, loudness and
brightness of a take it makes the strengths of partials and bands of noise. Asked of it as of b: the player's own curves of a take it never heard.

    train.py MATERIAL OUT NAME free SEED --chance 8 --still 4 --movement 1 --reach --ceiling --steps 10000

One network an instrument, seeds 1 and 2; each is judged at step 10,000, whatever its validation says, and its standing noises are chosen as
for the voice (the best of 48 sets and the zero one, on learned takes, by colour and noise). No guard while it learns; the guard when it plays.

**What it learns.** Violin: the learned pieces of the performer's split. Clarinet: the chorale player, and two of the three players of the other
tune, for the chorales have nothing above the 74th key and that tune goes to 82. So the clarinet has two tests: *chorale* (two parts by a
player it knows, a tune it does not) and *stranger* (a player it does not know, a tune it knows from others; sung in the place of the
one of the two with more takes, loudness and brightness moved by one number each to that one's middle). Violin: three pieces never heard, a known player.

**It succeeds** if the mean of the two seeds, on the middle breath, in each of the tests:

1. *Colour in time* (measure 3) is at most 0.75 of b's (clarinet; two real players of one tune are 5.0 to 5.5 dB apart), and for the violin, whose b has the
   curves' worth already, at least 0.5 dB under b's.
2. *All* (measure 6) is under b+eq's, whose filter is fitted to the very recording: a network that is worth no more than a filter is not worth having.
3. *Noise*: each of the six numbers within 3 dB of the recording's.
4. *Jumps* in held notes, as for the voice (the treble 8 dB off between the 150 ms before and after): a minute at most twice the recordings', or the
   most their count allows (the upper 95 % limit of a Poisson count) if that is more.
5. *Movement and starts* (1 and 2) at most 0.1 over b's: the curves are obeyed.
6. No frame's loudness more than 12 dB over the asked.

Told beside it: the same on learned takes (what it knows by heart), each seed alone, and what one seed's draws differ by. A distance less than that of two real takes is
no fault here by itself, since the curves are the take's own; one under 2 dB is one until explained.

### The clarinet, first seed (13:07)

Step 10,000 (training 0.66, validation 0.777, flat since 3,500), standing set 40 of 49. The middle breath; two draws agree within 0.1 dB in colour, so one is shown:

| | chorale: a | b | b+eq | **d** | stranger: a | b | b+eq | **d** | learned: d |
|---|---|---|---|---|---|---|---|---|---|
| 3. colour in time, dB | 8.7 | 8.1 | 7.5 | **3.2** | 10.2 | 9.1 | 7.7 | **3.8** | 2.4 |
| 6. all, dB | 11.9 | 10.9 | 8.8 | **3.4** | 12.5 | 11.1 | 8.4 | **4.2** | 2.5 |
| 4. noise, mean miss, dB | 16.6 | 15.8 | 12.3 | **1.3** | 14.0 | 16.6 | 14.3 | **3.6** | 1.3 |
| jumps, allowed | 0 | 5 | | 0 of 3 | 0 | 14 | | 5 of 12 | 0 |
| 2. starts | 1.9 | 0.32 | 0.31 | **0.11** | 0.82 | 0.59 | 0.57 | **0.11** | 0.12 |
| 1. movement | 1.6 | 0.27 | 0.29 | **0.62** | 1.18 | 0.28 | 0.35 | **0.82** | 0.46 |

- Conditions 1, 2, 4 and 6 hold in both tests, 3 (each noise figure within 3 dB) for the known player and not for the stranger, whose held notes have 5 and 8 dB more noise over 1.2 kHz than ours.
- 5 fails in both, by the movement: at step 5,000 the pitch trembled by 0.9 cents, the player's by 0.3. Tiny, but this player hardly moves.
- It has not learned by heart alone: 2.4 dB on learned takes, 3.2 on a tune never heard.
- *What is left of its 3.2 dB* (13:15; chorale, 105 held notes, after their first 80 ms: 3.18 dB, 10.1 squared): 12 % is a pitch's mean colour missed, all that more material could mend; 35 % is that notes of one pitch differ, and it does
  not know how (the player's differ by 3.7 dB, by 3.0 with loudness and brightness taken out; the network leaves 1.9 of it, and two draws of it differ by 0.3); 53 % is movement within the notes, two fifths of it mere chance of the breath.
  A fourth curve could tell the second part; a slow chance for each note would only make it less even.

### The violin, first seed (13:45)

Step 10,000 (validation 1.196, flat since 5,000), standing set 7. The middle breath, mean of two draws (they lie within 0.1 dB):

| | never heard, three pieces: a | b | b+noise | b+eq | **d** | asked | learned: d |
|---|---|---|---|---|---|---|---|
| 3. colour in time, dB | 8.1 | 5.49 | 5.32 | 5.15 | **4.97** | 4.99 | 4.8 |
| 5. colour at rest, dB | 4.8 | 3.9 | 3.8 | 2.0 | **1.8** | | 1.4 |
| 6. all, dB | 9.5 | 6.9 | 6.6 | 5.54 | **5.34** | 5.54 | 5.0 |
| 4. noise, mean miss, dB (worst single one) | 10.8 | 13.9 | 5.1 | 13.2 | **0.9 (2.3)** | each 3 | 1.9 |
| jumps in 76 s (recordings 13) | 3 | 9 | 8 | | **20, 13** | 26 | |
| 1. movement | 0.60 | 0.11 | 0.11 | 0.12 | **0.15** | 0.21 | 0.24 |
| 2. starts | 0.94 | 0.20 | 0.20 | 0.25 | **0.15** | 0.30 | 0.21 |
| loudest frame over the asked, dB | | | | | **7.1** | 12 | 13.0 |

- All six hold, **the first by 0.02 dB**, which is less than two draws differ by: one draw alone passes and the other does not. The second seed decides.
- Against b with noise and against b with the filter the colour in time is only 0.35 and 0.2 dB better. What the network brings the violin is the noise, right where the note changes too, and the
  colour at rest without a filter fitted to the recording; not, by this measure, a livelier colour. On pieces it learned it is hardly better (4.8): so more material would not help here either.
- One frame of a learned piece lies 13.0 dB over the asked. The condition is on the tests, so it holds, but a game would need its limiter.

### The clarinet, second seed, and the verdict (14:20)

Standing set 41. Both seeds, chorale and stranger:

| | chorale: seed 1 | 2 | asked | stranger: seed 1 | 2 | asked |
|---|---|---|---|---|---|---|
| 3. colour in time, dB | 3.2 | 3.5 | 6.1 | 3.8 | 3.8 | 6.8 |
| 6. all, dB | 3.4 | 4.0 | 8.8 | 4.2 | 4.1 | 8.4 |
| 4. noise, mean miss, dB | 1.3 | 1.3 | each 3 | 3.6 | 5.3 | each 3 |
| 1. movement | 0.62 | 0.79 | 0.37 | 0.82 | 0.95 | 0.38 |
| 2. starts | 0.11 | 0.16 | 0.42 | 0.11 | 0.16 | 0.69 |
| jumps | 0 | 2 | 3 | 5 | 6 | 12 |

**By the letter the clarinet fails, in both seeds alike**: its movement (1), and the noise of a player it does not know (up to 8.7 dB too little over 1.2 kHz). Colour, starts, jumps, and loudness hold in both tests, by a wide margin: it is less than
half as far from the recording as our patch.

### The violin, second seed, and the verdict (14:55)

Standing set 14. The three pieces never heard, mean of two draws:

| | seed 1 | seed 2 | mean | asked |
|---|---|---|---|---|
| 3. colour in time, dB | 4.97 | 4.98 | 4.97 | 4.99 |
| 6. all, dB | 5.34 | 5.38 | 5.36 | 5.54 |
| 4. noise, the worst of six, dB | 2.0 | **4.1** | 2.5 | 3 |
| jumps in 76 s | 20, 13 | 7, 11 | 13 | 26 |
| 1. movement | 0.15 | 0.16 | 0.15 | 0.21 |
| 2. starts | 0.15 | 0.08 | 0.11 | 0.30 |
| loudest frame over the asked, dB | 7.1 | 10.1 | | 12 |

**The violin succeeds**, by the rule set (the mean of two seeds). Its first condition holds by 0.02 dB, alike in both seeds; the second seed alone would miss the third, with 4 dB too much noise under 1.2 kHz in held notes. The first seed is the one to keep.

## The performer through the instrument network, c on d (criteria 13:50, before anything was played)

The performer as taught (seeds 1, 2, 3, no clamp, nothing changed) draws the curves of the three pieces from their notes alone; the violin's network makes the sound, with
loudness and brightness brought to the player's own middle on learned takes. No number of the recordings goes in but the notes' times. The performer is known to miss its own first condition narrowly on our patch,
and no instrument can mend that, so what is asked is whether the network can be *driven* by drawn curves. In each performer's seed:

1. Movement at most 0.1 over the same curves' on our patch. 2. Starts under a's. 3. Noise: each of the six within 3 dB of the recordings'. 4. Colour at rest at most 0.5 dB over d's.
5. Jumps as for d. 6. No frame more than 12 dB over the asked.

Colour in time says nothing here: another playing is another playing.

### Its first answer (13:52, the instrument network's seed 1; three performer seeds)

| | a | the same curves on our patch, three seeds | **through the network** | asked | |
|---|---|---|---|---|---|
| 1. movement | 0.60 | 0.51 0.53 0.53 | **0.42 0.44 0.44** | 0.1 over the patch's | holds |
| 2. starts | 0.94 | 0.31 0.30 0.32 | **0.13 0.13 0.18** | under a's | holds |
| 3. noise, the worst of six, dB | 19.9 | 23.8 23.5 24.3 | **1.8 3.3 1.7** | 3 in each | **one number in one seed misses** |
| 4. colour at rest, dB | 4.8 | 4.3 4.4 4.3 | **2.0 2.0 2.1** | 2.3 | holds |
| 5. jumps in 76 s (recordings 13) | 3 | 6 11 12 | **23 20 21** | 26 | holds |
| 6. loudest frame over the asked, dB | | | **8.4 9.1 8.3** | 12 | holds |

By the letter it fails, by 0.3 dB in one of 18 noise numbers. The network makes the drawn curves livelier than the patch does: loudness and brightness swing in held notes as in the recordings (0.2 to 0.4, half against half of the
recordings 0.3 and 0.4), where on our patch they missed by 0.7 and 1.3. So that part of the performer's fault was the patch's. What is left of its movement is the slide into first notes (2.4 to 2.7), as before.

*With the instrument network's second seed* (14:55): movement 0.40 0.40 0.42, starts 0.24 0.22 0.25, colour at rest 2.3 2.4 2.4 (2.5 asked), jumps 19 19 18, loudest 9.4: all hold; the noise fails in every seed (4.3, 4.1, 5.6 dB the worst), as that network's own does.

*Fraying*, on the high phrase, the last 0.15 s of the high notes, noise from 2 to 4.5 kHz: d is 3 to 5 dB over the recording, the performer through the network 3 to 5, the patch with fitted noise 4 to 6. In the notes' bodies d is within 2 dB in every band.

## A section (criteria 14:25, before any section of ours was made)

**The piece**: Wotan's Farewell, bars 13 to 20, 29 s, "the great song of the orchestra": both violins carry the tune, ff and slurred, in notes of half a second to four and a half; keys 64 to 93, of which the
lessons know all to 88 well and 92 and 93 hardly (4 s each); no tremolo and no plucking, which the network has not learned. Elsewhere our violins shimmer or accompany.
Both parts are replaced, for the seconds double the firsts (in unison in bars 14 to 17); the rest of the orchestra is rendered as today, without those two voices. The violins are as loud together as today's are.

**What tells many from one** (`many.py`): held notes of a real section and of a real soloist from one open collection, same hall and hands (keys 69 to 90, stretches of 1.5 s; tenth, middle, nine tenths):

| | section (number of players not told) | soloist |
|---|---|---|
| agreement of the partials' pitch | 0.09 **0.22** 0.44 | 0.50 **0.70** 0.87 |
| rise and fall of a partial, dB | 4.9 **5.2** 5.5 | 4.0 **4.9** 5.3 |
| width of a partial, cents | 3.8 **5.3** 7.9 | 4.1 **7.1** 12.0 |

Only the first parts them; the others are told and decide nothing. **A few of ours sound like many** by it if, over the first violins' long notes and four choices of the players, the middle agreement is within 0.09 to 0.44 and nine
tenths of the stretches lie under 0.50. The cheapest that does is the section. This cannot hear a doubled sound's hollowness (the comb of a copy that is late): **that, and whether it is beautiful, only the ear judges**, and
one small section is a thin yardstick.

What is taken from the singers' measures (`../curves/together.toml`), and is a guess for strings: each player's spread at entries, changes, and ends (35, 30, 45 ms). What is a guess outright: the
places between the two learned players, bodies 2 % larger or smaller, vibrato left whole or at 0.6 (the choir's fifth would be too little for violins), ff as 4 dB over the learned middle.

## Smaller networks (criteria 14:35, before any was taught)

The violin's network at about a half and a quarter of its weights: 104 nodes (329,722 weights, 0.53) and 72 (163,802, 0.27) in place of 144 (617,762), by the same recipe, material, steps, and seed 1, judged by
the same six conditions as d on the same three pieces. Beside the conditions: how far each lies from the large one of the same seed. First taught by the recordings alone, as the large one was. The large one's own playing as further lessons is
tried only if a small one fails where the large one passes: on pieces it learned the large one is hardly better than on others (4.8 and 5.0 dB), so it does not lack lessons, and what a small one lacks would be room.
`many.py` then asks of each size how few players sound like many.

### The section's answer (14:50, violin network seed 1)

*The performer strays.* Of twelve players' single draws of the 31 s, three held a note four to six semitones wrong for near a second, after the long note of bar 19. The truest of 16 draws, as the singers have it (`../curves/breath.py`), cured all: each of 24 players
had one with nothing astray. All below is with it. Players then stand 13 to 15 cents apart (measured before the cure, on medians); the choir's do 15.

Agreement of the first violins' long notes, middle and nine tenths of the stretches (asked 0.09 to 0.44, and under 0.50). Doubles are the finished sound 20 and 32 ms late, wandering by 2 ms:

| real players | whole vibrato: no doubles | one each | two each | vibrato at 0.6: no doubles | one each | two each |
|---|---|---|---|---|---|---|
| 1 | 0.76 0.98 | 0.69 0.91 | 0.72 0.83 | 0.96 0.98 | 0.84 0.91 | 0.75 0.82 |
| 2 | 0.58 0.89 | 0.51 0.78 | 0.45 0.73 | 0.74 0.92 | 0.59 0.80 | 0.56 0.71 |
| 3 | 0.49 0.82 | 0.39 0.72 | 0.38 0.67 | 0.59 0.83 | 0.44 0.68 | 0.43 0.62 |
| 4 | 0.46 0.78 | 0.39 0.61 | 0.37 0.62 | 0.55 0.78 | 0.47 0.62 | 0.40 0.54 |
| 5 | 0.41 0.68 | 0.34 0.57 | 0.29 0.52 | 0.49 0.70 | 0.35 0.56 | 0.31 0.54 |
| 6 | 0.40 0.60 | 0.31 0.55 | **0.30 0.43** | 0.46 0.63 | 0.32 0.51 | **0.30 0.46** |

- **Six real players with two doubles each**, whatever the vibrato and with either depth of wander tried (0.9 and 2.3 ms). Six without doubles do not, nor do five with them. From three with doubles on the middle is right already, and single notes still give them away.
- The yardstick is strict: it was recorded in a hall, which blurs the partials too (its soloist has 0.70, our dry one 0.76 to 0.96), and a hall laid on ours would let fewer pass. Not tried.
- *Today's patch* (twenty and fifteen detuned saws) has 0.42 and 0.53, on the notes in unison: nearly many. What it lacks is not number.
- With whole vibrato the partials are 10.6 cents wide, with 0.6 7.7; the real section's are 3.8 to 7.9. So the section's file has 0.6.
- *Cost* (M5, one thread, measured): one player 0.77 % and the performer 0.19 %; both parts as sections, twelve players with two doubles each, 9.5 % and 2.3 % (the performer's by its share); one player a part 1.5 % and 0.4 %.

## The half-size network's answer (15:15; 104 nodes, seed 1, taught by the recordings alone)

| | large, seed 1 | **half** | asked |
|---|---|---|---|
| 3. colour in time, dB | 4.97 | **5.14** | 4.99: **missed by 0.15** |
| 6. all, dB | 5.34 | 5.42 | 5.54 |
| 4. noise, the worst of six, dB | 2.0 | 2.9 | 3 |
| jumps in 76 s | 20, 13 | 12, 12 | 26 |
| 1. movement, 2. starts | 0.15, 0.15 | 0.16, 0.13 | 0.21, 0.30 |
| loudest frame over the asked, dB | 7.1 | 8.0 | 12 |
| *c through it*: movement, starts, colour at rest | 0.43, 0.15, 2.0 | 0.41, 0.19, 2.3 | |

- By the letter it fails, by one condition that the large one holds by 0.02. It has one seed. In every number it is nearer to the large one than the large one's two seeds are to each other in noise.
- **Not tried: lessons from the large one's playing**, though the rule allowed it now. The half is as good on pieces it never heard (5.14) as on those it learned (5.02): it lacks no lessons. And not the quarter, as the half is no easy pass.
- *What it saves* (M5, a player): 0.60 % of a thread in place of 0.77; a quarter would take 0.49 (timed with made-up weights). Making the sound is what remains.
- *In a section* the doubles hide it wholly, by `many.py`: with vibrato at 0.6, six with two doubles 0.31 and 0.45 (large 0.30 and 0.46), and even five with two just pass (0.30 and 0.46; the large one's five missed, 0.31 and 0.54). That is chance between draws and not a virtue of the small one.

## What our scores ask of the strings (counted 16:00, `asked.py`, all pieces with bowed strings)

Share of the strokes / of the sounding time, %. *Shake*: two pitches to and fro. *Slurred*: begins where the last one ends.

| | violins | violas | cellos | basses |
|---|---|---|---|---|
| plucked | 0.1 / 0.1 | 0.3 / 0.7 | 1.1 / 2.0 | 5.4 / 4.6 |
| tremolo (one pitch, repeated) | 10.0 / 6.2 | 16.2 / 8.9 | 5.1 / 2.2 | 7.6 / 1.8 |
| shake | 15.4 / 9.6 | 8.8 / 4.1 | 12.6 / 5.0 | 0 |
| separate, under 0.13 s | 4.7 / 2.1 | 6.0 / 2.4 | 14.8 / 4.2 | 35.8 / 5.5 |
| separate, 0.13 to 0.3 s | 5.6 / 5.9 | 9.9 / 9.1 | 10.8 / 7.1 | 9.0 / 3.2 |
| separate, longer | 0.4 / 4.4 | 1.2 / 6.2 | 3.5 / 14.5 | 13.2 / 63.8 |
| slurred, under 0.13 s | 15.2 / 9.3 | 9.9 / 5.1 | 7.3 / 2.2 | 16.9 / 2.1 |
| slurred, 0.13 to 0.3 s | 46.2 / 47.0 | 43.7 / 40.3 | 34.6 / 23.3 | 6.4 / 2.9 |
| slurred, longer | 2.3 / 15.4 | 4.1 / 23.3 | 10.2 / 39.5 | 5.7 / 16.2 |
| strokes; minutes of a voice | 35073; 91 | 15086; 44 | 9611; 39 | 3399; 27 |
| two keys or more at once | 6.7 | 14.1 | 6.0 | 0.6 |
| keys: lowest, middle, highest (1 and 99 % of the time) | 55, 70, 91 | 48, 59, 79 | 36, 51, 71 | 25, 36, 50 |

One piece's shimmer is 40 of the violins' minutes in "slurred, 0.13 to 0.3 s". Mutes stand in the scores as words only; the game plays none.

So the order is: **slurred and fast notes and shakes, then tremolo, then short separate notes; plucking last**, if at all. And the violas' and cellos' long and slurred notes (63 % of the violas' time, 63 % of the cellos') outweigh every special way of playing: a lower instrument with only the violin's present ways would already cover most of its part.

## Fast notes and tremolo by what we have (criteria 16:12, before any of ours was played)

The instrument network knows no notes, only curves, and its lessons have 314 notes under 0.13 s. So first the present violin and performer (the truest of 16) play a fast passage as they are. `fast.py` measures; the real players' own fast notes are the yardstick (known before: 95 % within 50 cents, 98 % within 100; dip of the level between two joined ones 2.0 **4.9** 9.2 dB).

1. *True*: of the notes under 0.13 s, at least 85 % within 50 cents and 95 % within 100 of the score, in the finished sound.
2. *Joined notes*: the middle dip within 2.0 to 9.2 dB, and at least 60 % of all dips.
3. *Tremolo*: the middle dip between two strokes on one pitch inside the real tremolo's tenth to nine tenths (held-note tremolo of a real violin and a real section, measured before ours).
4. *Rate*: one stroke heard for each written, within 10 %.

What holds needs no lessons; what fails says what to teach.

### The answer (16:21, violin network seed 1): nothing to teach the instrument, two rules for the performer

Three passages of 24 s: Magic Fire from bar 66 (arpeggios and tremolo at 0.107 s a note, four voices of three players), the Ride's beginning (runs at 0.060 s a note, two of six), the Storm from 40 s (tremolo at ten a second, one of six). In brackets the real players.

| | the performer as it is (Magic Fire) | with the rules: Magic Fire | Ride | Storm |
|---|---|---|---|---|
| 1. brief notes within 50 cents, *asked of the network* | 54 to 65 % | 97 to 99 % | 94, 95 % | 100 % |
| the same in the finished sound (85 asked; real 95) | **53 to 64 %** | 94 to 97 % | 91, 94 % | 100 % |
| within 100 cents (95 asked; real 98) | **75 to 84 %** | 99 % | 98, 100 % | 100 % |
| 2. dip between joined notes, dB (2.0 to 9.2; real 4.9) | 4.3 to 5.2 | 4.5 to 4.9 | 4.0, 4.2 | |
| of all dips inside (60 % asked) | 77 to 81 % | 76 to 83 % | 74, 82 % | |
| 3. dip of a tremolo, dB (soloist 5.3 **7.6** 10.2, section 5.2 **6.0** 7.3) | 5.7 to 7.3 | 7.1 to 7.7 | | 7.1 |
| 4. tremolos with the written rate (within 10 %) | **14 to 39 %** | 94 to 100 % | | 100 % |

- *The instrument network plays brief notes as truly as it is asked to*, 3 to 5 points in a hundred at most lost, though its lessons hold 314 of them. All that failed was the performer's: wrong pitches in runs, lost strokes in tremolos.
- **The owner on the Storm, today against network: "i think the storm sound pretty good"** (17:00). So the rules stay.
- `sing --land`: *every note's middle is brought to within 0.3 semitones of the score* (`drawn`: only the excess goes, straight between the middles, so slides and vibrato stay), *a tremolo's strokes are parted by dips as deep as real ones* (`bowed`), and a player's lead over the others changes within a second and not with each note (`placed`: singers' spread, drawn anew for notes of 0.1 s, tore them apart).
- Both rules are made of what is measured here, so 1, 3 and 4 say that they work through the network and not that it sounds as a real one does. That the tremolo's noise and colour are real ones' is not measured, nor how a section of real players does either.
- Not as planned: the real violins' tremolo came down after ours was played, so the rule's depths (4.5 to 8.5 dB) are a real cello section's; the violins' were read last and hold it too.
- The truest of 16 draws helps little in runs: the best of them still strays by 40 to 100 semitones summed over 200 notes.

## Violas, cellos and basses (criteria 16:32, before the network was taught)

No openly offered lessons of a viola or a bass playing music were found; of a cello, two takes of two minutes. There are single notes of all three, every half-tone at three loudnesses (one viola, one cello, two basses). So **one network for all strings**: what a bow does between notes and in fast ones it knows from the violins, each lower instrument's colour from its notes. `tones.py` makes the lessons: 64 minutes of the lower ones (viola 13, cello 21, bass 29), the violins' 26 counted twice. free-e4's recipe, 15,000 steps, one seed first. The pitches show one collection's viola to be recorded at 96 kHz and marked 44.1 (all 13.5 semitones low); `tones.py` reads it so.

Kept from the lessons: a cello's second take (music, a known player), and each instrument's middle loudness on one string (between learned ones, so the easiest test there is).

1. *The violin loses nothing*: its own criteria on the opened test, colour in time 4.99 dB at most, all 5.54, noise's worst 3, jumps 26, movement 0.21, starts 0.30.
2. *The cello's music* by its own curves: colour in time under the patch's moved by the same curves (b), and 5.0 dB at most (the violin's own); noise's worst 3 dB at most.
3. *The kept notes* of viola, cello and bass: colour in time under b's for each, and at most 5.0 dB.
4. No frame more than 12 dB over the asked loudness; pitch as asked (the middle within 5 cents).

If 1 fails and 2 to 4 hold, the lower strings get a network of their own.

### The answer (17:37, one seed): one network for all does not hold

`strings`, seed 1, 15,000 steps. Read twice. First with one standing set for all four instruments (chosen as before, on learned takes): the violin's colour in time was 5.52 and 5.53 dB, so it failed. Then, *changed after that look and so a second look at the same takes*, each instrument with its own set (`FOR=-cello voice.py rest`: on learned takes the violin's best set stands at 1.90, the zero one at 3.39) and the lower ones with calm filters (`../clarinet/calm.py`, 150 ms, taken because on learned low takes it brought movement and noise nearer and lost nothing). The second look, draws 1 and 2:

| | violin, music | cello, music | cello's notes | viola's notes | bass's notes |
|---|---|---|---|---|---|
| colour in time, dB | **5.15, 5.20** (4.99 allowed) | 4.42, 4.37 | 2.34, 2.33 | 2.90, 2.89 | 2.87, 2.84 |
| the same, b | 5.49 | 5.64 | 4.71 | 4.20 | 4.37 |
| noise, worst single one, dB | **4.6, 5.5** (3 allowed) | **7.4, 7.1** (3 allowed) | 5.6, 5.1 | 8.9, 8.2 | 5.7, 5.8 |
| movement, semitones | 0.20, 0.19 | 0.28, 0.52 | 3.99, 6.45 | 0.52, 0.57 | 1.10, 2.63 |

- **1 fails**, in colour and in noise (all 5.51, jumps 24, movement and starts hold). The violin keeps the network of its own.
- **2 fails in the noise alone**: held notes are within 2 dB, but where the note changes the cello has 4 to 7 dB too little. Its colour holds and is better than the violin's.
- **3 holds** for all three. **4 holds**: no frame is more than 8.0 dB over, and the held notes' pitch lies within 0.6 cents of the asked, none an octave off.
- 2 not holding, the rule above ("if 1 fails and 2 to 4 hold") does not decide it by the letter. Taken all the same: a network for the lower strings beside the violin's, as nothing here speaks for sharing with it at the violin's cost. The violins stay among its lessons, for the bow between notes.
- The movement of the lower strings' kept notes (up to 6 semitones; b 0.4) is not explained: it had no criterion. In held notes the pitch is the asked one (4), so it lies in how notes begin and end, by the instrument or by the pitch reader.

## Short separate notes (criteria 16:41, before any of ours was measured)

Our scores write a dotted note as 0.03 to 0.04 s of sound and 0.11 of rest (Ride, Storm, Nibelheim) or 0.15 and 0.15 (the forging). No bow is as short as the first: 60 single short strokes of a real violin (middle half in brackets) rise in 30 ms (22 to 37), stand 82 ms above half their strength (65 to 105), and ring out by 11 dB in 0.1 s (9 to 15); their first 30 ms have −17 dB of treble (−22 to −12). `short.py` measures. The performer has 50 steps a second and hardly any such lessons.

First as it is; then, should it fail, by a rule: such a note gets the middle course of loudness and brightness of those real strokes, its top held for as long as it is written over 0.08 s, its pitch the written one.

It holds when the middle of ours lies in the real ones' middle half in all four numbers, for the Ride's short notes from 100 s, and at least 85 % of the notes are within 50 cents.

### The answer (16:43): three of four, by the rule

107 single strokes of 0.04 and 0.09 s, and the Ride's notes from 100 s, violin network seed 1. The levels are read over 20 ms and no more over 6, changed after the first look for the real strokes and ours alike (a low string's own cycles were read as a stroke's end); so the real numbers here differ a little from those above.

| | real (middle half) | the performer as it is | **with the rule** |
|---|---|---|---|
| rise, ms | 30 (22 to 36) | 35 (0 to 252) | **22**, at the edge |
| above half its strength, ms | 94 (70 to 117) | 167 (111 to 269) | **57: missed** |
| ringing out, dB in 0.1 s | 11 (9 to 14) | 21 | **11** |
| treble of the first 30 ms, dB | −17 (−22 to −12) | −24 | **−21** |
| notes within 50 cents, in the Ride | 85 % asked | 91, 95 % | 98, 99 % |

The strokes' middle course is the real one's within 2 dB, but each stroke stirs about it by some 4 dB, most under key 70, and so falls under half its strength early (30 to 36 ms there, 72 above; real 90 to 130 and 84 to 90). The rule is `struck` in `section.py`: measured numbers, no weights.

## Plucking by today's patch (criteria 17:41, before any of either was measured)

Plucked notes are 0.1 % of the violins' time and 2 to 5 % of the cellos' and basses'. A pluck has no player's curves in it (one hand's stroke, then the string alone), so a network has little to add if the patch's note goes as a real one does. `pluck.py` measures single plucked notes of a real cello and bass (every half-tone, middle loudness) and our patch's at the same keys, 36 to 60:

rise (20 to 3 dB under the peak, ms); fall in the first 0.3 s and from 0.3 to 0.8 s (dB); the treble over 2 kHz in the first 50 ms (dB); the partials 1 to 8 at 0.05 to 0.25 s against the real notes' middle course (mean distance, dB), beside a real note's own distance to it.

*The patch stays as it is* if its middle lies in the real ones' middle half in the first four, and its partials are at most 1.5 times as far as a real note's. If it fails, new numbers for the patch come first; a network only if those fail too.

### The answer (17:48): the patch fails, new numbers mend most of it, no network

103 real notes (one cello, one bass, let ring) and the patch's 25. The new numbers were fitted on the even keys (two searches, the second after the first's result was seen) and judged on the odd ones: `pluck = { ring = 6, damp = 100, bright = 0.05, lowest = 40 }`, `lowpass = 1200`, `decay` without effect.

| | real (middle half) | today | new numbers, odd keys |
|---|---|---|---|
| rise, ms | 15 to 20 | 15 | 15 |
| fall in the first 0.3 s, dB | 12.7 to 21.0 | **44.5** | **9.4** |
| fall from 0.3 to 0.8 s, dB | 6.4 to 13.8 | **65** | 13.6 |
| over 2 kHz in the first 50 ms, dB | −57 to −44 | **−30** | −55 |
| partials off the real middle, dB (a real note 3.9; 5.8 allowed) | | **17.1** | **6.7** |

Today's pluck is gone in a third of a second and its first four partials are nearly as strong as each other; a real one is almost only its first partial (the second 16 dB under it) and rings on. The new numbers hold in three of the first four, and miss the first fall by 3 dB and the partials by 1: *not wholly held by the letter*, yet far nearer than today. A network is not worth it for 0.1 to 5 % of the notes. The game's patch is unchanged; one cello and one bass are all that was compared, and written lengths, where the hand stops the string, were not.

## A slow passage of the lower strings (Forest Murmurs, 32 to 40.5 whole notes; 18:06)

Violins by their own network, violas, cellos and basses by `strings` seed 1; three players and two doubles a part. No criterion was set for this beforehand; what was found wrong on the way, by level and spectrum and not by ear:

- *Long notes sagged by 10 to 20 dB.* That is what the performer was taught: 169 long notes (over 1.5 s) of real violinists swell and sag by 10 dB (middle half 7 to 18). A soloist may; a section holding a chord may not. `held` (`sing --steady`) lets the slow course stray 3.9 dB at most from the player's middle, as the steadiest quarter of the real ones do. The number is a choice: how a real section holds was not measured. For accompaniment only, a solo line keeps its swelling.
- *Players' middles lay up to 7 dB from each other*, and so did the parts. `mix` now brings each player to the score's loudness.

## A network for the lower strings (criteria 18:08, before it was finished)

`bows`, seed 2, 15,000 steps: the lessons of `strings` and those of one more cello and one more bass (scales and single notes). The violins stay among the lessons but the violin does not play by it. Judged as `strings` in its second look (own standing sets, the lower ones calmed, draws 1 and 2), by conditions 2, 3 and 4 above and nothing of the violin's. If the cello's noise at changes of note still fails and the rest holds, it is taken with that said; if a colour is worse than `strings`' by over 0.3 dB, `strings` stays.

### The answer (18:21): it holds as `strings` does, and is no better

Draws 1 and 2:

| | cello, music | cello's notes | viola's notes | bass's notes |
|---|---|---|---|---|
| colour in time, dB: `bows` | 4.56, 4.59 | 2.53, 2.50 | 3.12, 3.21 | 3.00, 3.02 |
| the same, `strings` | 4.42, 4.37 | 2.34, 2.33 | 2.90, 2.89 | 2.87, 2.84 |
| noise, worst single one, dB: `bows` | **5.4, 6.3** (3 allowed) | 3.1, 3.0 | 8.5, 9.6 | 7.8, 7.4 |
| the same, `strings` | **7.4, 7.1** | 5.6, 5.1 | 8.9, 8.2 | 5.7, 5.8 |

- 2 fails again in the noise, now in held notes over 1.2 kHz (too much) and at changes (too little, 4.5 dB); 3 and 4 hold (no frame over 7.5 dB, the pitch's middle within 0.2 cents).
- **By the letter of the rule above `bows` is taken**, no colour being over 0.3 dB worse. But every colour is a little worse (0.1 to 0.3 dB), the bass's noise too, and in 5 % of the held bass note's hundredths the pitch is read an octave or so off, in `strings` in none. The rule asked only that it not be much worse, and should have asked that it be better. *So `strings` seed 1 is what the passage above is played with, and what is proposed, against the rule's letter.*
- A cello and a bass more, playing scales and single notes, did not mend the noise between notes; nor is one seed each enough to say which of lessons and chance made the difference. What is missing is lower strings playing music.

## A real section, for the held notes and the noise (18:27)

Ten minutes each of a real orchestra's violas, cellos and basses on tracks of their own (old instruments). Notes were cut out by the pitch reader, not by a score.

- *Held notes*: over 1.5 s they stray from their middle by 8.5 to 11 dB (middle ones), as much as a soloist's; the steadiest quarter by 4 to 8. Part of that is the swelling written in that music. So `held`'s 3.9 dB **is not how a real section plays**; it stays because our scores write the swelling themselves.
- *Noise where notes change*: not decided. Many players a little apart fill the gaps between the partials (the cellos' −10 to 0 dB, a solo cello's −23 to −15), so the measure cannot set a section beside one cello.

## A whole piece (the Farewell, 349 s; 19:02; no criterion was set beforehand)

`whole.py`: each voice's chords parted into lines, lines into passages at rests over 0.5 s; six players a whole violin line, three any other, two doubles each. 18 lines, 60 players' parts, 2125 notes. The clarinets by their network, Wotan by the singers'; plucked notes by the patch with the new numbers; the rest today's patches. Each family of strings is as loud over the piece as today's.

Found on the way and mended, by figures:

- *Loudness from note to note* strayed from the score by 5 dB (one standard deviation), a viola's note by 12: two thirds the performer's own swelling (`levelled`, before the network), the rest the network, which plays some notes louder or softer than asked (`whole.py`, on the finished sound: over 2 dB goes). Now the middle half lies within 2 dB.
- *Pitch*, every player's every note: of those of 0.3 s and more none is off by a semitone; 4 % are read an octave off, nearly all high ones, and the nine looked at that are read low have nothing at half their pitch: the reader's mistake. Under 0.13 s 97.5 % are within 50 cents.

What it does not do: levelling the finished sound needs a note's end before its beginning is played; live it must be learned or looked up beforehand.

### The levelling, ahead of the sound (written before the runs with it)

`marked` levels the asked curve, after all other rules, as `whole.py` levelled the finished sound. It passes if over all notes of 0.15 s and more the sound strays from the
score by no more than 1.7 dB (one standard deviation; 1.4 on the finished sound, 2.7 without) and nine tenths lie within 3 dB.

It passed: 1.5 dB, nine tenths within -2.5 and +2.1. 5.5 without any levelling; and the network itself strays from its curves by 1.0. (The account above blamed the network for a third of the spread: wrong, it was `bowed`, `struck` and
`held`, which came after `levelled`.) The bass sounds 0.8 dB under the others' constant.

### The mastering (written before the runs)

The files so far had no hall; the game has one for this piece. So first `_3_mended` with the game's hall and nothing else. More is changed only where that fails one of these: the voice stands over the orchestra in 1 to
4 kHz as before (middle within 0.7 dB); while he sings the orchestra keeps 80 to 315 Hz as it does when he does not (against today's patches, within 1 dB); left and right agree by no more than 0.90 while he sings (0.94
before); the piece at -22 LUFS within 1.5, its peak at -2 dBFS at most, its range 15 LU at most.

## The performer told how loud (criteria written before any training)

The performer knows a note's pitch, beginning and end, and nothing of its written loudness; it swells as its soloists did, the score's loudness is laid on afterwards, and `levelled`, `held` and `marked` mend the clash. The
recordings hold the answer: every note's loudness can be measured. So it is told, after the 27 numbers and the caller's block it has (`teach.py`, `MARKS=1`): the note's loudness (its upper quarter against the player's middle), whether that
is known, its rise from first to last third, how far its slow course swings, whether these two are known, and the loudness of the note before and the two after. In some lessons nothing of it is known. Lessons also come
with the notes' loudness moved at random and the mark with them, so that it obeys the mark and not only guesses with it.

- *It obeys*: over the Farewell's strings, without `levelled`, `held` and `marked`, the sound strays from the score by at most 1.5 dB (one standard deviation, notes of 0.15 s and more), in two seeds.
- *It moves as before*: on the three takes never heard, movement and starts (`../curves/judge.py`) no worse than the present performer's by more than two seeds of that differ, in two seeds.
- Then each rule is taken away alone and judged by the figure it was made for.

A first look, after 600 steps of training: told the loudness as eight more numbers, it strays by 3.4 dB without the rules (5.5 untold). It obeys the pitch because it hears itself from the written pitch; its loudness it
heard as it was. So that is done alike: the lessons' curves are less each note's own loudness, and playing adds the written one (`teach.marks`, `teach.course`). The criteria stand.

**The answer.** With `teach.marks` the performer needs `levelled`, `marked` and `held` no more (Farewell, 60 players' parts, notes of 0.15 s and more, dB from the score, one standard deviation):

| | untold, no levelling | untold, all rules | told, without those three (two seeds) | told, no rule at all |
|---|---|---|---|---|
| from the score | 5.4 | 1.54 | 1.61, 1.55 | 1.57 |
| long notes' range, middle and nine tenths | 7.3, 18 | 5.9, 8.7 | 4.0, 8.3; 4.2, 9.4 | 3.9, 7.5 |

1.0 of it is the instrument network's own. The limit of 1.5 is missed by up to 0.1; it is as good as the rules. Movement and starts on the takes never heard: 0.267, 0.263; the untold one's three seeds 0.256, 0.268, 0.272. The chooser among the
16 draws looks at loudness too (`astray`; without that 2.1 dB). Seed 1 on the processor and on the card: validation 2.628 and 2.640 at step 600.

## The other rules become lessons (criteria written before any training)

Without rules it still misses in fast notes (46 to 68 % within 50 cents), tremolos (63 to 71 % of the dips in the real range), short strokes (140 ms over half their strength, real ones 94) and beginnings (3.6 % click: in the lessons the note
before still sounds there). The recordings hold 314 notes under 0.13 s, and no single stroke. So `made.py` makes up lines and plays them by the performer and the rules once, each stroke and each tremolo by the plan of one real single note
(60 and 27 of them). These are a small share of the lessons, and marked as made. Of the real lessons only the beginnings change: what sounds before a breath's first note is the breath before.

It passes in two seeds if, *without any rule*: in the Magic Fire, the Ride and the Storm at least 85 % of the brief notes are within 50 cents and 60 % of the dips within the real range; single strokes
stand 70 to 117 ms; under 1 % of the beginnings click; the Farewell strays no more than 0.1 dB farther than above; movement and starts on the takes never heard stay within the untold one's seeds by 0.01. And lines
it never heard are played as well as those it did.

**On the way.** The strings' beginnings clicked because the player asked the performer to begin 0.5 s before the first note, where its lessons begin 0.1 s before: it stood there at full strength. Begun as it was taught, no rule is needed
(`section.play`). *Any player of these performers must do so.* The first made lessons (`made-*`, 15 % of what is learned) changed little. At 40 %, with quicker runs and leaps, they mended the runs. The strokes only came when their pitch stood still
through the stroke, set down in the rest before it: a player's finger is there before the bow.

How a note begins needs no input of the instrument's network: driven by the real curves, its noise at 120 changes of a cello follows the real one (correlation 0.96, 0.91, 0.86 in three bands over 1.2 kHz) and is 0.6 to 1.7 dB short.

**The answer: all but the Ride** (`made8`: 3200 lines, 60 % of what is learned, `MORE=6`, `--drop 0.3`; no rule in playing, two seeds; half the lines were played by each of two performers, both seeds learned from all).

| | asked | all rules, untold | no rule, before | seed 1 | seed 2 |
|---|---|---|---|---|---|
| Magic Fire, brief notes within 50 cents | 85 % | | 61 to 68 % | 90 to 94 % | 91 to 94 % |
| its dips within the real range | 60 % | | 63 to 71 % | 73 to 82 % | 72 to 76 % |
| Storm, the same two | 85, 60 % | | 97, 81 % | 100, 79 % | 100, 82 % |
| **Ride**, strokes written 30 ms long | **85 %** | 100 % | 45 to 54 % | **64, 80 %** | **62, 79 %** |
| single strokes over half their strength, ms | 70 to 117 | | 140 | 100 | 85 |
| beginnings that click | 1 % | 0.3 % | 3.6 % | 0.4 % | 0.4 % |
| Farewell, dB from the score | 1.67 | 1.54 | 1.57 | 1.33 | 1.31 |
| movement on takes never heard | 0.282 | 0.256 to 0.272 | 0.279 | **0.319** | 0.271 |

Seed 1 fails in movement (its vibrato is slower), so seed 2 is proposed: chosen after both were seen. Lines it never heard are played as well as learned ones. What the lessons cost: loudness and brightness swing less within the vibrato (1.2 dB, real 1.7;
1.5 before). In the Ride 84 to 92 % lie within a semitone. If that is heard, one rule (`drawn`) is left for detached strokes.

On the way a line was lost from `made.py`, and `made5` had no tremolos of their own; `made7` and `made8` have them.

**The truest of fewer draws** (88 phrases of the three pieces): the truest of four draws of seed 2 has 83 % of the brief notes within 50 cents, of sixteen 84 %; the truest of sixteen of the performers before 55 %.

**The strings' loudness on a second piece** (the Storm, 118 s; the Farewell's gains, the pieces' own gains taken out): the networks come out louder than today's patches by 6.4 dB (violins), 5.7 (violas), 4.0 (cellos), 3.9 (basses). The Storm's strings are nearly all quick notes,
at which today's slow patches do not reach their mark, as was measured in the Farewell. So the gains hold for held notes, and a piece mixed around the patches' weak quick notes needs one lower gain on its strings.

**Slurred, cut short, how it begins, and the time to the next note** (rows 9 to 12 of `../INPUTS.md`, `TOLD=12`; with the next note's beginning, `TOLD=14`). The question was first of all whether they mend the Ride. Otherwise the same training and criteria as `made8`, two seeds each, no rule.

| | asked | made8 | told how | and the next note |
|---|---|---|---|---|
| **Ride**, both parts | **85 %** | 64, 80; 62, 79 % | 78, 66; 87, 66 % | 81, 68; 84, 66 % |
| its mean | | 71 % | 74 % | 75 % |
| lines never heard, brief notes | | 90, 90 % | 89, 91 % | 90, 91 % |
| validation | | 3.895, 3.883 | 3.852, 3.847 | 3.835, 3.832 |
| Magic Fire, brief notes | 85 % | 90 to 94 % | 91 to 96 % | not run |
| its tremolos' dips within the real range | 60 % | 73 to 82 % | **55 to 68 %** | not run |
| Storm's | 60 % | 79, 82 % | **56, 53 %** | not run |
| single strokes, ms | 70 to 117 | 100, 85 | 100, 117 | not run |
| Farewell, dB | 1.67 | 1.33, 1.31 | 1.3, 1.3 | not run |
| movement | 0.282 | 0.319, 0.271 | **0.314, 0.302** | not run |

So the strings are not told these: the Ride is not mended, and tremolos (too deep now) and movement fail in both seeds. The marks of these lessons are partly heard from the curves and partly guessed from the notes' lengths, not read from a score; with real labels
the answer may be another. The Ride's strokes stay the one miss. Seed 2 of `made8`, judged again with other draws, moves at 0.279: within the limit, but barely.

**What fewer voices cost** (30 s of the strings). Computed from one voice's and one player's cost measured on quiet machines, not run whole. In percent of one processor thread, on average and at most:

| | voices at once | Ryzen 5900X, plain | with AVX2 | M5 | loudness against full, standard deviation |
|---|---|---|---|---|---|
| full sections | 18, 24 | 29, 38 | 21, 28 | 14, 19 | |
| half | 10, 14 | 16, 22 | 12, 16 | 8, 11 | 1.1 dB |
| two real players a part, and shadows | 6, 8 | 10, 13 | 7, 9 | 5, 6 | 1.6 dB |

To this comes the performer, 0.19 % of an M5's thread a player (the small one, the only one in use).

## The last round (criteria written 2026-12-26, before its first step)

What is new: brightness over an edge that moves with the pitch (`../INPUTS.md`), for the violins' sound network and the strings' performer. The lower strings' sound network stays: nothing under key 77 changes. Lessons, recipe and steps are as before; the made lines are played anew by two
performers of the new kind. No rule in playing. "Today" is `violin-1` and `violin-2` at step 10,000, and `made8`, seed 2.

**The violins' sound network**, 10,000 steps, seeds 3 and 4, its standing noises chosen on learned takes as before. *Both* must pass, on the three takes never heard, mean of two draws; seed 3 is then the one used, whichever is better:

1. No worse than the worse of today's two seeds, but for the 0.1 dB two draws differ by: colour in time at most 5.08 dB, all at most 5.48, the worst of the six noise figures at most 4.1.
2. The old limits: jumps at most 26, movement 0.21, starts 0.30, no frame more than 12 dB over the asked.
3. Notes over key 77 on those takes: their bands' mean miss at most today's (seed 1) and 0.1 dB.
4. The edge does what it is for: held notes on every key from 80 to 98 at one asked brightness; what comes out, measured with the same edge, goes by no more than 4 dB from a key to the next.

**The strings' performer**, seeds 3, 4 and 5. It passes if two of the three pass all of these; the one used is the middle one by movement, *not* the best. If that one is the one that failed, the performer has failed:

1. The Magic Fire and the Storm: 85 % of the brief notes within 50 cents, 60 % of the dips within the real range. 2. Single strokes 70 to 117 ms over half their strength. 3. Under 1 % of the beginnings click.
4. The Farewell at most 1.67 dB from the score. 5. Movement and starts on the takes never heard at most 0.282 (measured with the new brightness on both sides).
6. The lower strings, who share the performer: brightness of each part of the Farewell in the mean within 1 dB of today's. 7. The truest of four draws has as many brief notes within 50 cents as the truest of sixteen has today: 84 %.

The Ride is told and is no condition. A job stops when it cannot pass any more, and one that has 20 bad steps in a row stops by itself.

*The Ride with one rule* (measured 2026-12-27, `made8`, seed 2): with `drawn` alone 96 and 90 % of the strokes are within 50 cents, without it 79 and 62 %. It stays out unless the owner hears the miss, and then real quick detached playing to learn from is looked for first.

*The verdicts, 2026-12-27.* **The violins' sound network**: seeds 3 and 4 hold the first three conditions (colour in time 4.77 and 4.73 dB, all 5.07 and 5.04, noise's worst 1.5 and 2.5; jumps 20 and 8 of 26, movement 0.13 and 0.15, starts 0.11 and 0.14; notes over key 77
3.67 and 3.79 dB, today 3.90). Seed 3 failed the condition on brightness between keys, 13.4 dB against 4 (seed 4: 10.5); taken all the same by the integrator's decision, for what misses it is above the keys the players have lessons at (the first none over 96, the second none over 89),
today's jumps by 7.4 dB as well, and the rest is better than today's. With each player's range in the data (`HIGHEST` in `section.py`: in a phrase that goes above it that player is not asked, and all play as the other does) the largest step is 7.1 dB, at key 97,
where nobody has lessons (nor does any piece go there). So the condition stays missed. It is about single keys of one player. A section of six playings and their copies, in a line up to key 98, goes by at most 3.7 dB from key to key up to 96, today's by 4.8, mean 2.0 and 3.1;
with the copies as late as the game's 3.3 and 5.5, and with 3 playings 5.4 and 4.5, with 2 6.0 and 5.6 (the middle of all choices). One playing and 17 copies: 10.6. Over eight draws of the kept takes colour in time is 4.85 dB at worst, jumps 22, movement 0.14, starts 0.12. It goes to the game only with a performer that has learned the same brightness.

**The strings' performer**: seeds 3, 4, 5 move by 0.282, 0.288, 0.312, 0.282 allowed; one of three passes, so it **fails**, by this (the seventh condition was not measured for them then; seed 4 meets it, 927 notes of 1094 where 922 are asked). The limit was an older performer's worst seed and 0.01. From one three draws to the next the figure goes by 0.013 to 0.023; with 24 draws the three have
0.311, 0.283, 0.312, and `made8`'s two seeds 0.323 and 0.288. So 24 draws from now on wherever movement decides.

*Why it plays too evenly.* Loudness within the vibrato, in the middle: real 1.8 dB, performers taught without copies of the lessons in other keys, paces, and sizes (`MORE`) 1.6 to 1.8, with them 1.2 to 1.45, on learned takes as on others. A part of it was that the copies were read
along straight lines between the steps, which made 1.66 dB of the lessons' 1.80 (`teach.between`: 1.73).

*Three trials* (written before they run), one seed each, else as above: the copies mended; mended and not changed in size (`SIZE=0`); no copies. Judged on learned and validation takes alone, 8 draws. Among those with 85 % of the brief notes of the Magic Fire within 50 cents, the one whose swing of loudness,
in the middle over all these takes, is nearest to the real; within 0.05 dB of each other the one with more copies.

**No copies** wins: loudness swings by 1.50 dB, with mended copies 1.35, with copies of the same size 1.43; real 1.77. Brief notes 91 to 92 %. Copies were brought in for want of lessons and are not needed since the made lines. *Open*: no recipe reaches the real swing.

*Seeds 9, 10, 11, the last round with this recipe* (rule written before they are taught). The seventh condition had compared four draws with sixteen, and today's performer fails it with the four the game uses. Recipe and lessons as for 6 to 8, the choice among the three too (movement, learned and validation takes, 24 draws,
before any kept take). The chosen one alone is judged, once:
- 1, 2, 3, 4, 6 as above; the Farewell now with the written course over held notes.
- 5, movement on the three kept takes at most 0.305, the mean of 6 sets of 24 draws. Many seeds have been judged on these takes, so they no longer prove much. *So also on piece 8 of the second player*, normal and exaggerated, which nobody has learned from or been judged on: at most today's (`made8`, seed 2, on the same
  piece) and 0.017, as far as 0.305 lies over today's 0.288; the mean of 8 sets of 24 draws each, or of as many more as bring chance in the difference under a third of 0.017. The piece came without notes; they are cut by the pitch reader, which on four takes with notes by hand finds 90 to 99 % of the notes and 55 of the 58 held ones.
- 7, brief notes within 50 cents, the truest of *four* draws on both sides, 88 phrases, the mean of 24 sets: today's has 909.0 of 1094 (a set wanders by 10.1, the mean by 2.1); asked are 898, 1 % of the notes fewer (chance in the difference 2.9).

If it fails, today's pair stays and this recipe ends. If it passes, it goes with the violins' sound network, seed 3, and the range rule.

*The answer*: **seed 10 passes all seven.** Chosen by 0.185 (seeds 9 and 11 0.189 and 0.190).

| | asked | today's | seed 10 |
|---|---|---|---|
| Magic Fire, brief notes; dips | 85; 60 % | | 90 to 93; 70 to 81 % |
| Storm, the same | 85; 60 % | | 100; 67 % |
| single strokes | 70 to 117 ms | | 97 ms |
| clicks | under 1 % | 0.4 % | 0.3 % |
| the Farewell from its score | 1.67 dB | | 1.28 dB |
| movement, the three kept takes (6 sets) | 0.305 | 0.287 | 0.261 |
| movement, piece 8 (32 sets; chance in the difference 0.005) | 0.672 | 0.655 | 0.620 |
| lower strings' brightness against today's | 1 dB | | 0.40 dB |
| brief notes, truest of four (24 sets) | 898 of 1094 | 909 | 921 |

Piece 8 says little by itself: 155 notes cut by the pitch reader, 25 of them held, and one half of the recording lies 0.82 from the other. The Ride, told only: 83 and 71 % of the strokes. Loudness still swings by 1.5 dB where it is 1.8 in real playing. So `violin-edge-3` and `fresh-10` go together, with the range rule.

**Two pairs are kept** (weights on the build machine, under `/build/voice-training/instruments/`), never to be mixed, for brightness means another thing in each; what they are told is the same, number for number:
- *the old one*, approved by ear on 2026-12-26: sound `voice/runs/keep/violin-1-10000-rest.pt` (lessons `voice/violin.pt`), performer `runs/violin/made8-2/best.pt`;
- ***the new one*, seed 10, chosen by the owner's ear on 2026-12-27** ("i think new violins are better"; the Farewell and the Ride's violins alone, played as the game plays): sound `voice/runs/keep/violin-edge-3-10000-rest.pt` (lessons `voice/violin-edge.pt`), performer `runs/violin/fresh-10/best.pt`.
Both with the lower strings' `voice/runs/keep/strings-1-15000-rest-*.pt`. **The new one is the game's.** The old one is kept and used nowhere. If one of seeds 12 to 14 passes, it takes `fresh-10`'s place beside the same sound. "Today's" in the rules above and below means the old pair.

*Does the violins' sound run off, as a singers' trial did?* (2026-12-27, before the switch; guard off, its own standing noises, one set for all.) **No.** The loudest 5 ms over the loudness near it (a recording's own: at most 1.8 dB), and how long over 6 dB:

| | played | most | over 6 dB |
|---|---|---|---|
| our violins' lines (Farewell, Ride), six players at 0.2, 0.8, 0.5, 0.35, 0.65, 0.27 | 6.3 h | +13.5 dB | 1.0 s |
| phrases over key 89, all six at 0.2 (at 0) | 79 min | +17.0 (+16.7) dB | 0.8 (1.2) s |
| the lessons' curves, against the recordings (the old network) | 38 min | +17.3 (+21.8) dB | 0.7 (1.1) s |
| held notes, keys 55 to 97, four loudnesses, three brightnesses | 1.7 h | +18.9 dB | 3.5 s |
| quick notes, the same | 49 min | +12.0 dB | 0.9 s |

They are blips of 5 to 35 ms; no whole note is over 4.5 dB louder than asked. Most come on the lowest string, loud and bright, where there are next to no lessons. One take of the lessons stands up to 21 dB over for 0.3 s, asked to be 42 dB brighter than usual; our lines ask for 25 at most. Other sets of standing noises, up to those of the lessons, gave at most +11.4 dB in 1143 excerpts of 2 s.
*The players' places* in the game are those above, so that none is a double of a real player (main's rule); over key 89 all stand at 0.2.

*What is written comes out* (2026-12-27; the Farewell's 2634 notes, each passage's middle taken off): of a written range of 6 to 10 dB inside a passage the sound has 1.01, sd 1.1 dB. Inside one held note nothing came out: its mark was read at its beginning alone. Now the written course is laid over the
note as between notes (`course`, `inside`; `section.swelling` reads it from the lanes): of 6 dB written over a violin's note 6.0 came out, at most 0.4 off on the way. The performer is still told the mark alone. 60 of the Farewell's 2125 notes have a swell of 0.5 dB and more, all others are as before.

*Seeds 6, 7, 8 with that recipe* (written before they run). One of them is chosen by its movement on learned and validation takes, 24 draws, before the kept takes are played by any. That one alone is judged: movement on the kept takes at most 0.305, 24 draws; all other conditions as above. If it fails, `made8` and today's violin network stay.

*The answer*: **it fails, by the seventh condition alone.** Seed 6 was chosen (0.187; seeds 7 and 8 0.195 and 0.190) and moves by 0.248 on the kept takes, `made8`'s seed 2 by 0.288. Magic Fire 91 to 93 % of the brief notes, 71 to 80 % of the dips, Storm 100 and 73 %; strokes 115 ms;
clicks 0.3 %; the Farewell 1.27 dB from the score; the lower strings at most 0.39 dB brighter. But of its four draws the truest has 908 of 1094 brief notes within 50 cents, and 922 are asked, what today's performer has with sixteen (with four: 912). With sixteen draws it has 914. The Ride, told only: 81 and 65 %.

**The low strings' noise** (held notes, 1.2 to 3 kHz between the partials, against pitch). Only the double basses are levelled: 3.0 dB more an octave in the recordings, -0.8 in the network, on learned takes; 4 to 7 dB too much under key 44, 2 to 4 too little over 56. Violas 3.1 and 3.7,
cellos 1.9 and 1.5. It is not the pitch as an input, nor that low notes are rare. The common distance hardly hears quiet noise under a low note: with noise 50 dB under a made-up tone, 6 dB too much costs 2 to 4 at 41 to 82 Hz, 9 to 16 over 260 Hz.
`--noise` reads it whatever its strength. It made the tuba's starts read worse; why is in `../brass/README.md`, and speaks not against a run here.

*One run with it* (written before it runs): `strings-noise`, seed 1, `strings`' lessons and recipe and `--noise 3`, nothing else changed. Today's network and this one play the same takes, learned and kept, four draws each, own standing sets, calmed. It is taken if
1. *starts, judged first*: for each instrument, learned and kept, neither the attack's hiss (5 to 14 kHz, its highest in the first 60 ms, against the held note's level, what is over 50 dB under it counting as 50, as in `near.colour`; against its own moment's it would read the silence before a note is heard) nor the held middle's lies more than 0.5 dB farther from the recording than today's, in the mean of the draws; the middle rise is within 20 ms of today's;
   *starts in music, signed* (added before the run, after the tuba's notes in music came 7 to 11 ms early with the cure): `near.slowness` less the recording's, note by note, in the cello's two pieces (cp1 learned, 30 notes; cp2 kept, 27), eight draws: the mean of neither lies over 4 ms farther from nought than today's;
2. *basses' held noise*, 1.2 to 3 kHz: at most 3 dB off under key 44 and over it, on learned takes; on kept ones nearer than today's in both; violas and cellos nowhere more than 1 dB farther off than today's;
3. *colour in time* of no kept take over 0.15 dB worse than today's; no frame more than 12 dB over the asked loudness.

One seed: if it fails, `strings` stays and there is no second try with this cure.

*The recipe changed before the run* (2026-12-27, 07:40, main's word): `--noise 3` **and** `--slowed`. Why: the control tuba says that the cure does not cost the starts (its miss at starts 1.62 dB with it, 1.49 without, by chance 0.12), but the cured tuba with the fast chance came 7 ms too soon in music and the one with the slowed chance does not;
whether that is the slowed chance or the seed nobody knows, and there is one seed here. So if the run passes or fails, it does not say which of the two did it. All conditions stay as written.
*The speed*, measured before it is taught, on learned takes alone and as for the winds (`../brass/README.md`): held notes under 350 Hz, each partial's strength every two cycles less what all partials do together, its movement's power by rate; the floor is what is left at 64 to 90 a second. 20 stays unless the real partials stand 3 dB or more over it from 27 to 36 a second;
then it is the upper edge of the last band where they do. Violas and cellos decide, by the mean of the two, for only they reach that high; the basses are told as far as they can be read.

*Measured*, dB over the floor; notes that reach it: 11 of the cello, 19 of the viola, pitches 312 to 349 Hz:

| a second | 11 to 15 | 15 to 20 | 20 to 27 | 27 to 36 | 36 to 48 | 48 to 64 |
|---|---|---|---|---|---|---|
| cello | 14.0 | 12.4 | 9.9 | 6.6 | 4.9 | 2.4 |
| viola | 8.6 | 4.2 | 5.4 | 6.3 | 4.4 | 4.1 |
| mean | 11.3 | 8.3 | 7.6 | 6.4 | 4.7 | 3.2 |
| a tone that stands still, in steady noise | 2.3 | 2.2 | 2.3 | 1.6 | 1.5 | 0.6 |
| mean less that | 9.1 | 6.1 | 5.3 | 4.8 | 3.2 | 2.7 |

The mean alone would give 64. But the measure's own window weakens what moves nearly as fast as it can follow, and so makes the floor look lower than it is: a tone whose partials do not move at all stands up to 2.7 dB over it. That was seen after the first figures and is taken off; so the speed is **48** (`--slowed 48`).
By chance alone the figure at 36 to 48 goes from -0.3 to 3.5, so this is a rough number: fewer than 48 would lie within it as well.

*Which plays decide* (2026-12-27, agreed with the coordinator before the network is taught and any result is read): the lower strings have been played, judged, and heard with their held notes' filters calmed (`../clarinet/calm.py`, 150 ms). The game has no such rule. So both networks, today's `strings-1` and the new one, play every take twice, calmed and not (`CALM=0`),
and **the conditions decide on the plays without it**, today's without it as the measure; the calmed ones are told beside them. The conditions stay as they are.
Told too, deciding nothing: the held notes' tremble (cents, the pitch less its mean over 50 ms, as in `../clarinet/tremble.py`) of the new network not calmed against today's calmed, which is what the owner has heard and liked, and of the recordings.
If the new network fails, no rule goes into the game unheard: then a pair of held cellos and basses, with the rule and without, goes to the owner first.

*The answer*: **it fails, `strings-1` stays**, on the plays without calm:

| | asked | has |
|---|---|---|
| attack's hiss and held middle | 0.5 dB farther at most | holds everywhere |
| **middle rise** | within 20 ms of today's | cellos and kept takes hold; basses learned 60 against 85 (real 75), violas learned 233 against 263 (real 245) |
| starts in the cello's music | 4 ms farther at most | 2.2 and 1.2 ms, today's 0.9 and -0.6 |
| basses' held noise, learned, under key 44 and over | 3 dB off at most | 1.6; -0.6 and -1.7 (today's 11.8 under 44) |
| basses' held noise, kept | nearer than today's | holds |
| **violas' and cellos' held noise** | 1 dB farther at most | cellos learned 44 to 55 -3.1 against 0.2, 56 to 67 -2.8 against 0.0; violas kept 56 to 67 8.5 against 5.6 |
| **colour in time, kept** | 0.15 dB worse at most | cello and bass hold, viola 0.62 worse |

So it does for the basses what it was made for, and takes too much from the cellos. *Tremble*, middle in cents, told only: cello 2.6 (today's calmed 2.0, not calmed 2.9, real 0.8), bass 0.8 (1.3, 1.9, 0.5), viola 1.8 (1.6, 2.1, 0.9). Whether the calm is needed for `strings-1` is now for the ear.

*Do the measure and the lessons tell the basses from the cellos?* (2026-12-27, on the processor, nothing taught.) **The measure does.** The noise read as `--noise` reads it (`gaps.between`), learned takes, held notes under 350 Hz, each play at its take's own loudness, dB more than the recording at 1.2 to 1.9 and at 1.9 to 3 kHz:

| | windows | `strings-1` | `strings-noise-1` |
|---|---|---|---|
| basses under 44; 44 to 55; 56 to 67 | 8,406 | 6.6, 2.0; 0.3, -1.0; -2.5, -3.1 | -1.7, 0.3; -1.0, 1.0; -0.9, 0.7 |
| cellos, the same | 11,281 | 3.7, 2.4; -1.5, -0.2; -1.2, -1.6 | -4.4, -4.0; -1.6, -2.5; -2.3, -3.3 |
| violas 44 to 55; 56 to 67 | 5,117 | 1.7, -1.5; -1.0, 0.1 | 1.1, 2.0; -0.1, 4.1 |

It finds the cellos too quiet as the judge does, so the new network did not go where its own measure asks. Take by take the basses are within 0.5 dB, all four cellos under (-0.6 to -3.4), most where the pitch moves (-4.4), the violas 0.0, 2.3, and 5.9 over; the worst take has 10 s of lessons under 350 Hz.
*Likely, not tried*: the lessons under 350 Hz are 1,240 s of basses, 760 of cellos, 230 of violas (two players, two, one), and the measure is a mean over all windows, so the basses lead. A trial would give each instrument the same share of it. With one seed, chance cannot be told from this either.

### Why a third of the quick strokes are off, and what "no rise" does to held notes (2026-12-27; measured, nothing taught)

**Judged where they are heard** (the pitch weighed by the sounding power until the next note, at most 0.15 s), quick notes within 50 cents: the Ride 56 % (before), 58 % (seed 10); by the written note's middle 67 and 67 %.
Real players 94 %, but that flatters them: `takes.tidy_notes` begins a joined note where the pitch has gone over, and leaves out notes that never come near their key. Not touched by the first: from 20 to 80 % of a step
they take 10 to 20 ms (steps up to 5 semitones), the Ride 30 to 40.

*What is off*: repeated notes are right (94 %). Steps of 1 to 5 semitones between brief notes are 82 % of the misses: the pitch still hangs toward the note before and arrives in the last third. First notes after a rest of 0.2 s and more, with a leap of 6 and more: 29 % right, 10 % of the misses.

*Why*: the made lessons say so. `drawn` goes straight from one note's middle to the next one's, so a brief note is all slide: of the lessons' own joined steps of 3 to 5 only 68 % are heard in tune, of wider ones 40 %. `placed` sets the finger down in the rest only
where a rest follows too. Of 42,884 brief notes 32 leap 6 and more after such a rest. Played with hardly any chance in the draws (0.05), the performer has 76 % in the Ride: chance is the smaller part.
With the pitch of the same lessons changed over in one step of 20 ms at the written border, and standing from the rest on, 99 % are in tune.

**Held notes** (1 s and more; the slow course's standard deviation, dB; six draws): as played (told rise 0, swing 5) seed 10 has 1.78, 1.51, 1.43 on learned, validation, and kept takes; told that both are unknown 2.08, 1.98, 1.59; real 3.09, 5.31 (7 notes), 1.97. `made8-2`: 1.84, 2.03, 1.54 and 2.08, 2.28, 1.74.
So being told flattens by 10 to 24 %; the rest of what is missing has other causes. A told rise that is not the note's own, +6 or -6, yields about 3 (2.5 to 4.9). The told swing does not move the swing within the vibrato at all (1.55 to 1.63 dB for 0 to 10): that input does not do what its name says.

*Seeds 12, 13, 14: lessons whose quick notes change over as players' do* (written before they are taught; one round). For the violins' sound network seed 3 (`violin-edge-3`).

- *Quick notes* (under 0.2 s): `made.landed`. At a joined border the pitch goes over in as long as a real player took at one of 623 such borders, drawn by lot; after a rest it stands from the rest on, whatever follows. Notes of 0.2 s and more among themselves are not touched. Held as the performer holds them (20 ms a step), real joined quick notes take 14, 23, 37 ms from 20 to 80 % (a tenth, half, nine tenths of them), the lessons now 18, 23, 37 ms, before 14, 26, 48. Of steps of 3 to 5 semitones 90 % are now heard in tune, before 68.
- *Leaps after rests*: 1,200 lines of a new kind, `groups`, beside the 3,200, whose curves are otherwise as they were: 3,127 leaps of 6 and more after a rest of 0.2 s, before 32.
- *Told*: rise and swing are gone (always 0). `LAID=0.5`: of half the lessons' long notes, by lot, the rise is taken out as a straight line and only that is told, as the singers have it. The copies with steadier long notes are gone with the swing. If the singers' seeds 4 to 6 show that the flag does not hold, `LAID=0`: nothing is told, the game lays a swell on. All else as seed 10: `SHARE=0.6`, `MORE=6`, `--drop 0.3`.

*Chosen*: of those with 85 % in the Ride the one that moves most like the players on learned and validation takes (24 draws; today's 0.230, seed 10 0.185). It alone is judged further. The kept takes have been opened many times and prove little; no unused ones are left. So the judging is on the Ride, the Storm, and the Farewell, and movement on the kept takes is told but decides nothing.
1. *The Ride*, all 4,893 quick notes of its violins, within 50 cents as heard, the truest of four draws, 8 sets: at least 85 %. Today's 63, seed 10 65, real players 94 by the same measure (313 notes, flattered as said above).
2. *Slow slides stay*: joined notes of 0.3 s and more in the Farewell, 20 to 80 % of the step, 24 sets of single draws: the middle one from 30 to 45 ms, the upper quarter's from 58 to 84. Today's 39 and 74, seed 10 34 and 68.
3. *Held notes' drift* in the Farewell, 24 sets: at least 1.82 dB, what today's has when told nothing (as it is played 1.68, seed 10 1.67).
4. *A laid line*, only with `LAID=0.5`: where one is told, the performer's own leaning has its middle within 1 dB of nought.
5. As for seed 10: Magic Fire and Storm 85 and 60 %, strokes 70 to 117 ms, clicks under 1 %, the Farewell within 1.67 dB of its score, the lower strings at most 1 dB brighter than today's, brief notes 898 of 1094 with the truest of four (24 sets); and movement on learned and validation takes at most today's 0.230.

*Added before any of them has played*: the game's player tells them as a note's mark the upper quarter of what is written over it, as the lessons did (today's and seed 10 are told the mark at its beginning, as they were judged). It touches the 60 notes of the Farewell with a swell; what is laid on is the same.

If none has 85 %, or the chosen one fails, the performers stay as they are and I say why; no second round.

*The answer*: **none has 85 %, `fresh-10` stays.** Seeds 12, 13, 14: 82.5, 82.2, 81.4 % of the Ride's quick notes (`fresh-10` 64.8, `made8-2` 62.9, the real players 94); movement 0.216, 0.239, 0.250. Seed 12 alone was taken through the rest as well (main's wish, no change of the rule), and misses a second one:

| seed 12 | asked | has |
|---|---|---|
| slow slides, middle and upper quarter | 30 to 45, 58 to 84 ms | 33, 62 |
| held notes' drift | at least 1.82 dB | 2.55 |
| told a line, its own leaning | within 1 dB of 0 | **-2.5** (`fresh-10`, told nothing, -0.6) |
| brief notes, truest of four (24 sets) | 898 of 1094 | 939 |
| the Farewell from its score | 1.67 dB | 1.28 |
| lower strings' brightness against today's | 1 dB | 0.57 |

So it is closed. *The leaning* is the recipe's: all three seeds have it (-2.5 to -2.9). The flag that says a line is laid on was not learned: off, on, or as taught, on the lessons' own scores the performer leans the same. So it leans as real players do where nothing is told: their notes over 2 s fall by 4.3 dB in the middle, those before a rest by 6.4.
`fresh-10` is told a rise of 0 and heeds it (-0.6; told -4, -2.3). *Conditions 3 and 4 pull against each other*: most of the drift is that straight line. Without it the drift is, middle of the notes, 0.94 to 0.97 dB in real playing, 0.98 `made8-2`, 1.03 `fresh-10`, 1.27 seed 12; with it 1.79 and 1.44, 1.24, 1.28, 2.12. Today's lack nothing but the line.

*A mistake in that recipe*: "all else as seed 10" is written above with `MORE=6`, but seed 10 was taught without copies (`run.json`: 7,080 lessons, seeds 12 to 14 36,960), for the trials had found that copies flatten the playing. The seeds move worse (0.216 to 0.250 against 0.185) and their loudness swings less (1.33 against 1.49 dB); that the copies did it is likely and not tried.

*Why notes after a leap still miss*: in the made lines 96 to 99 % of them are right after a rest, and the pitch is there 20 ms before the note. The performer is told no interval beyond 12 semitones (`phrases.knows`) and hears its own distance from the note no farther than 8 (`net.heard`). Before a leap of 14 to 24 after 0.3 s of rest
it has gone 11.5 to 12.6, whatever the leap. After a rest of 0.09 s it does not go before the note at all from 10 semitones on, 87 % right at 10 and none at 21. Leaps of 12 and more after 0.2 s of rest are 17 % of seed 12's misses in the Ride. Both bounds are in the network's inputs; that wider ones cure it is not tried.

*Seeds 15, 16, 17: seed 10's recipe, the mended lessons, and wider bounds* (written before anything is taught; one round).

- *Bounds*: the interval told goes to 24 semitones (`knows`, 12 now), the distance heard of itself to 24 (`net.heard`, 8 now); inside the old bounds every number is the same, so `small-1` fits as a beginning. In our lines 255 leaps are over 12 and 15 over 24. It is a performer's own number (`how.json`); all others keep 12 and 8.
- *Told* as seed 10: rise and swing, played with 0 and 5, the mark at the note's beginning; no flag, no upper quarter.
- *No copies* (`MORE` unset), as seed 10. *Lessons*: `made/landed/lines.npz` as they are, `SHARE=0.6`, `--drop 0.3`, from `small-1`, the same sound network.
- *Chosen* as before: of those with 85 % in the Ride the one that moves most like the players on learned and validation takes; it alone is judged further.
- *Conditions* 1, 2, and 5 as for seeds 12 to 14. 3 is changed, for with 4 it asked for two things at once: the held notes' drift *without its straight line*, middle of the notes, at least 0.94 dB (real; seed 10 1.03), and whole at least 1.62 (seed 10's 1.67 less chance). 4: its own leaning, told a rise of 0, within 1 dB of nought (seed 10 -0.6).
- *Told only*: how many quick notes are right after a rest of 0.2 s and a leap of 12 and more (seed 12: 17 %).

If none passes, `fresh-10` stays and there is no further round with these lessons.

*The answer* (2026-12-27, 10:42): **none has 85 %, `fresh-10` stays, and the round is closed.** The other conditions were not measured.

| | seed 10 | seed 12 | 15 | 16 | 17 |
|---|---|---|---|---|---|
| the Ride's quick notes as heard, asked 85 % | 64.8 | 82.5 | 82.6 | 83.3 | 82.8 |
| after a rest of 0.2 s, leaps of 6 and more (last set) | | 35 | 68 | 71 | 68 |
| repeated; steps of 1 and 2; of 3 to 5 (last set) | | 92; 90; 80 | 89; 87; 77 | 89; 87; 78 | 88; 87; 77 |
| movement, learned and validation takes, asked 0.230 | 0.185 | 0.216 | 0.190 | 0.200 | 0.194 |
| loudness swing within the vibrato, dB (real 1.8) | 1.49 | 1.33 | 1.40 | 1.39 | 1.40 |

The wider bounds did what they were for: leaps after a rest are right twice as often. The movement is back near seed 10's. But notes in small steps, most of the Ride, are 3 points worse than in seed 12; the copies in other keys and paces are what these three lacked, so likely those helped there. Not tried apart.

*Seed 16's other conditions* (2026-12-27, main's wish though it missed the first; the bars as written). Slow slides 33 and 66 ms (30 to 45, 58 to 84), held notes' drift 1.90 dB and 1.11 without the line (1.62, 0.94), all hold. **Told a rise of 0 it leans by -1.3 dB, 1 allowed: it fails and is closed.** The Farewell, the Storm, and the brief notes were stopped there and are not judged. Six sets of draws, as for seed 10's figure; how far that figure wanders is not known.

*The same for today's sound* (`violin-1-10000`), if that is the one chosen by ear: brightness means another thing there, so its own lines are needed. The 3,200 it learned from (`made/lines-both.npz`) are landed in a minute, 1,200 `groups` played anew by the two performers those came from (40 minutes on the processor), and three seeds taught on `shared-vn` (some ten minutes of the card). The rule is the same.

**Listening files are made as the game plays** (2026-12-27, main's): the truest of 4 draws, no rule (`section.py` and `whole.py` do so unasked), cellos' and basses' short notes as loud as written. Files before this, and all judgings up to seed 11, have the truest of 16 (`DRAWS=16`) and those notes 5 dB softer (`SHORT=1`); seeds 12 to 14 are judged in point 5 as those were. What the files have and the game not yet (it comes with the networks): each player a little early or late note by note, the place between the two taught players, the filters a little larger or smaller for each; six players for an undivided violin voice and three for any other line, where the game takes what its quality setting gives.

### The lower strings' places between the learned players (2026-12-27; limits written before anything is played)

Nobody in a section may be the double of one real player. *Cellos and basses* have two each and stand as the violins do, at 0.2, 0.8, 0.5, 0.35, 0.65, 0.27 of the second (`section.PLACES`); in phrases above the second's highest lesson (cello key 64, bass 52) all have 0.2 of them.
*Violas* have one: each leans to a cellist or a violinist, by 0.2, 0.2, 0.27, 0.27, 0.35, 0.35 (`section.VIOLAS`; main's decision). Under key 55 no violinist has lessons, and those who lean that way are read there by themselves.

*Measured* on `strings-1` without calm, guard off, on the instrument's own takes, learned and kept: six players at the new places against the same six at the recorded player's own, bodies alike. The loudness is told as asked, so each play is read at its take's. **The violas are taken if**

1. *loudness*: held notes in the middle, by key range, at most 1 dB farther from what is asked than at the own place; on the Farewell's lines and on held notes over the whole range no more time over 6 dB than 0.03 s a minute, or than at the own place if that is more; no whole note more than 4.5 dB louder than asked;
2. *noise* between the partials, held notes, by key range: at 1.2 to 3 kHz at most 1 dB farther from the recording than at the own place, in every other band at most 2 dB;
3. *colour in time*: at most 0.15 dB worse on the kept take, 0.3 on the learned ones;

in the mean of the six, and no single player by more than twice as much. Colour at rest is another body's and is only told. If one fails, violas stay on their patches, and cellos and basses go ahead alone; theirs are read alike, and 1 is asked of them too.

*The answer* (new places against the own one, mean of six players):

| | asked | violas | cellos | basses |
|---|---|---|---|---|
| held loudness off, farther than at the own place | 1 dB, one player 2 | 0.1 at most, one player 0.8 | 0.7, one player 0.9 | **1.9, one player 3.3** (keys 44 to 54, single held notes); 1.1 on the takes; in the Farewell's lines none |
| over 6 dB; loudest whole note | 0.03 s a minute; 4.5 dB | none; 3.1 | 0.006; 3.1 | none; 2.3 |
| noise 1.2 to 3 kHz, farther off | 1 dB, one player 2 | **1.2 over key 67, 1.4 at 55 to 67, one player 2.4** (too little) | told: 3.0 under 44, one player 8.9 (too much) | told: 1.4 on learned takes, 6.1 on the kept one under 44 |
| colour in time, learned; kept | 0.3; 0.15 dB | 0.17; **0.29, one player 0.67** | told: 0.49; 0.42 | told: 0.29; 0.36 |

- **The violas fail 2 and 3 and stay on their patches.** Neither side passes: those leaning to a violinist lose the colour on the kept take (0.39 to 0.67), those leaning to a cellist hold it (0 to 0.09) and lose noise on learned ones.
- **The cellos hold 1. The basses miss it by the letter**: the second bassist's notes come out 3.4 dB softer than asked at 44 to 54, and the mix 3.0. Too soft, never too loud; and in the Farewell they lie no farther off than at the own place.
- *The noise and colour of cellos and basses* are told against one player's recordings, and the mix is meant to be somebody else. So the same takes were played by each learned player alone: at 1.2 to 3 kHz the mix lies between the two in every key range, learned and kept. The network makes nothing of its own there; what is more is the second player's.

*A gain of their own for the bassists near the second player?* (main's wish; written before it is measured.) One number a player, for those more than 1 dB farther off at 44 to 54 than at the first player's place. It is chosen on every other held note of the grid (all keys 28 to 60, three loudnesses, three brightnesses): the one whose worst key range is least farther from what is asked than at the first's place.
On the other notes it must then be within 1 dB of the first's place at 44 to 54, and in no other range more than 1 dB farther off than there; the Farewell's lines are told. If not, it is left out.

*The answer*: **left out.** Two of the four concerned are held by it (0.5 and 0.35 of the second player, +1.1 and +0.8 dB), the two nearest to the second player are not: at 0.8 the best number, +1.7 dB, puts keys under 44 1.5 dB farther off, at 0.65 +1.4 puts them 1.3 farther and leaves 1.1 at 44 to 54. The second bassist is too soft there and right below it, and one number moves both. The basses go to the ear as they are.

*For the ear* (2026-12-27; the game's own renderer, 3 players a voice at most, violins by their networks, no calm): the cellos in the Dawn, 69 to 94 s, the basses in Hagen's call, 4 to 29 s: there their written share of what sounds, while they move, is largest of all pieces (the Forest Murmurs' cellos have a larger one, but hold chords). The cellos alone too, by each learned player and at the new places.
In the Dawn 3 cellists play, in Hagen's call 2 bassists, for no more are written: 0.2 and 0.8. Alone the network's cellos are 1.9 LU softer than the patch there, its basses 5.4; the whole is 0.7 softer in both.

*Cost* on the Linux machine, one thread, the first 100 s, percent of a core: Hagen's call 10 on patches, violins +8, cellos +9, basses +7; the Dawn 3, 0 (they rest), +5, +3; the Ride 9, +29, +11, +0. All three by networks 36, 10, and 44.

*One gain for each network's section* (2026-12-27), set as the violins' was: the voices alone with their hall, RMS of the tenths within 20 dB of the loudest, each piece from beginning to end, by networks less by patches, 3 players a voice at most, two channels; the middle of all pieces. **Cellos +0.3 dB (20 pieces), basses +3.4 (19).** `gain` of every one of their rows. Off afterwards, dB:

| | cellos | basses |
|---|---|---|
| 0 to 1 | valhalla -0.9, rhine_journey -0.7, magic_fire -0.6, rhinemaidens -0.3, nibelheim, funeral_march, gold 0, farewell, alberich 0.3, hagen_call 0.5 | magic_fire -1.0, rhine_journey -0.9, wagner_death -0.7, funeral_march, nibelheim -0.6, valhalla -0.4, hagen_call, gold 0, dawn 0.3, forest_murmurs 0.5, farewell 0.6, change 0.9, ride 1.0 |
| 1 to 3 | forest_murmurs -2.4, dawn -2.2, wagner_death -1.6, vorspiel -1.4, forging 1.9, change 2.6 | vorspiel -1.6, alberich -1.1, forging 1.4 |
| over 3 | storm 4.2, horn_call 4.3, ride 4.3, rainbow_bridge 13.6 | storm 4.2, horn_call 5.7, rainbow_bridge 18.2 |

- *Storm*: made up in the score, 12 and 10 dB. `louder` 4.0 for `Vc`, 4.5 for `CB1` and `CB2`, and as much less `gain`: 0.2 and -0.3 off, the patches as they were (69 and 82 dB under them).
- *Rainbow bridge*: made up too, but by a lane: 11 and 12 dB on `Vch` and `CB` in bars 36 to 38, notes of 0.04 s. By networks these are 14 to 17 dB over, the whole orchestra 11 for ten seconds; everywhere else -4 to 2. `louder` holds for a whole voice, so it cannot do this. Those bars need voices of their own with a `louder`, or the lane.
- *Ride*: no lane. The cellos' dotted figure (notes of 0.03 to 0.09 s) is 9 to 11 over, their held notes and runs 0 to 1: the patch rises too slowly, the network plays what is written. The whole is 0.2 louder, 0.6 at most in ten seconds. *Horn call*: four short notes, nothing made up, nothing heard in the whole.

### The next thing to try for the noise: an equal share for each instrument (not taught, waits for main)

`--noise` is a mean over all windows of held notes under 350 Hz: 1,240 s of basses, 760 of cellos, 230 of violas. So the basses lead, and the network took too much from the cellos and gave too much to the violas. The trial: the measure's mean is taken for each instrument by itself, then over the three, so a second of violas counts 5.4 times a second of basses, one of cellos 1.6 times.
Everything else as `strings-noise-1` (`--noise 3 --slowed 48`, seed 1), so that only the share differs, and judged by its conditions. The violas' 230 s are one player's; if they still come out noisy, it is lessons they lack and not a share.

*Agreed* (2026-12-28, the coordinator's yes; written before it is taught): `strings-share-1`, one run, seed 1, 15,000 steps, `--noise 3 --slowed 48 --share`, for the violas and cellos at keys 48 to 54. Two things differ from `strings-noise-1`, and nobody will know which of them did it:
- *the labels put right* (`../brass/relabel.py`, on copies). Labelled an octave low were 58 s of the basses (54 of one player, keys 44 and 47), 5 of the cellos (key 54), 4 of the violas (76 to 81), 16 of the violins; whole notes put right 85 and 16 s; 1.4 and 6.2 s are still found. At the violas' low keys no label was wrong, so labels do not explain their noise;
- *the share*: each window of a viola, cello, or bass weighs so much that the three count alike over all lessons; the three together as before, violins as before. By windows the violas already counted more than their seconds: 2.2 times a second of basses, not once (a high note has more windows). With the share it is 5.2, so 2.3 times as much against the basses as in `strings-noise-1`, less than the paragraph above lets one think. A window of violas weighs 1.87, of cellos 0.83, of basses 0.80.

*Bars*, against the game's file (`strings-1`'s weights), four draws each, no calm, violas and cellos each by itself; held notes of 0.6 s and more, their pitch from the takes' own labels, `near.noise`:
1. *what it is for*, keys 48 to 54, learned takes, the mean of soft, middle, and loud: the noise at 0.2 to 1.2 kHz at least 3 dB nearer the recording for the violas, 2 dB for the cellos; at 1.2 to 3 kHz no farther off;
2. *noise at all other keys*, learned and kept: in no stretch more than 1 dB farther off;
3. *starts*: attack's hiss and held middle at most 0.5 dB farther off, middle rise within 20 ms of today's, starts in the cellos' music at most 4 ms farther off;
4. *colour in time* of a kept take at most 0.15 dB worse;
5. *loudness*: held notes at most 1 dB farther from what is asked, no frame over 12 dB over it;
6. *the game's own sections*: 2, 4, and 5 also in the mean of each section's players.

*Kept and sealed takes*. The kept takes have been read for earlier networks: they are not sealed. At keys 48 to 54 there is none of the violas; the cellos' (`cimfG`, `cp2`) are told beside bar 1 and decide nothing.
**Sealed for the violas: none**, so their pass, if they pass, rests on learned takes at those keys. **Sealed for the cellos: a third cellist's** five takes (`cn*`, 159 s at those keys before their labels are put right), which neither network was taught with. They are read once, last, only if the cellos hold all else.
Both networks play them from both learned cellists' places, for they have none for this one. The new one must be nearer at 0.2 to 1.2 kHz at keys 48 to 54, no farther at 1.2 to 3, and at other keys nowhere more than 1 dB farther; else the cellos fail.

*What follows*: if both pass they share one file and today's goes; if one passes it gets a file of its own. Violins and basses are told only, their files stay. No second try: a near miss is a miss, and if the violas miss bar 1 they lack lessons (230 s under 350 Hz, 44 at keys 48 to 54, one player).

**The verdict** (2026-12-28; four draws, eight for the starts in the music): **neither passes; today's file stays.** Bar 6 was not written, the sealed cellist was not opened. No second try.

| bar | violas | cellos |
|---|---|---|
| 1. noise at 48 to 54, nearer: 0.2 to 1.2 kHz (3 dB violas, 2 cellos); 1.2 to 3 (not farther) | holds: 3.3; 2.2 | **fails**: 1.4 farther; 2.1 farther |
| 2. noise at other keys, at most 1 dB farther | **fails**: learned 2.5 (62 to 67, low band), 2.7 (55 to 61, high band); kept 1.1 (62 to 67, high band) | **fails**: learned up to 4.6 (from 68 up, low band); kept up to 3.0 (36 to 43, high band) |
| 3. attack's hiss, held middle, at most 0.5 dB farther | holds: 0.0; nearer | **fails**: attack 0.3 learned, 1.0 kept; middle nearer, 0.1 |
| 3. middle rise within 20 ms of today's | **fails**: 16 learned, 29 kept (one take, 8 notes; today 311, new 283, real 305) | **fails**: 25 learned, 40 kept, both towards the real 115 and 140 |
| 3. starts in the music, at most 4 ms farther | no such take | holds: 2.4, 2.5 |
| 4. colour in time, kept, at most 0.15 dB worse | holds: 0.02 better | **fails**: 0.45, 0.46 |
| 5. held loudness, at most 1 dB farther; no frame over 12 | holds: 0.3; 4.3 | **fails**: 1.8 kept (36 to 43); 13.5, two plays of 60 over 12 |

- *The violas* got what the teaching was for, and paid above it: in learned takes the lower band at 55 to 67 is now 3 dB too little, the upper at 55 to 61 nearly 4, where today's is within 2. They did not miss bar 1, so one violist's lessons were enough for it; why the next keys lost noise is not known.
- *The cellos* got nothing of it: at 48 to 54 the lower band has 3 to 6 dB more noise in middle and soft notes, 4 to 5 less in loud ones.
- *The judges*: `low_bars.py` took a label's frame for 5 ms; it is 4.989, so notes were read up to 0.18 s late at a take's end. Put right and read again: no bar changed sides (the cellos' bar 1 was 1.0 and 2.2 farther before). Signs, columns, takes, and checkpoints are right.
  The attack's hiss counts all that is over 50 dB under the note as 50, so for the violas it says little: a third of the learned notes and 85 % of the kept ones lie there.

**From the winds, for whoever teaches a performer next** (27.12; nothing is taught for it here): notes after a leap land off because the distance still to go reaches the answer only through layers that flatten large numbers. Handed to the last layer as well (`STRAIGHT=1`, `../brass/teach.py`), the winds' performer has 9 % instead of 34 over 0.3 semitones off at 40 to 90 ms after 5 semitones and more, and 4 instead of 11 in the middle; one seed so far. An older performer goes on with it: the new column begins as noughts.

*Whether the cellos and basses get the calm in the game* (2026-12-27, the coordinator leaves it to the measurements; written before they are read side by side, though the tremble was known: cello 2.0 cents with it, 2.9 without, real 0.8; bass 1.3, 1.9, 0.5). `strings-1`, the plays of the noise run, four draws, with the calm against without it, learned and kept takes.
It is taken if the tremble is nearer the recordings' (it is) and nothing else lies farther off than that run's conditions let a new network: attack's hiss and held middle 0.5 dB, middle rise 20 ms, starts in the cello's music 4 ms, held noise 1 dB in any stretch of keys, colour in time of a kept take 0.15 dB. Both instruments must hold, for it is one rule on top of the network; if one fails, neither has it.

*The answer*: **neither has it**, the basses fail. Four draws each, with the calm for without it:

| | cello learned | cello kept | bass learned | bass kept |
|---|---|---|---|---|
| attack's hiss, held middle, dB off | 1.1 for 1.0, 0.9 as before | 1.7, 0.7 as before | 0.0, -1.0 as before | 1.2 for 1.0, 0.1 for -0.2 |
| held noise by keys, dB too much, worst change | 56 to 67: -0.3 for 0.0 | 56 to 67: -1.6 for -1.4 | 56 to 67: -5.0 for -4.0 | 56 to 67: **-4.3 for -3.0** |
| colour in time, dB | up to 0.07 nearer | 0.03 to 0.05 nearer | up to 0.02 nearer | 0.03 nearer |

Starts and rise hold. The miss is 1.3 dB where 1 was allowed, on twelve notes: the basses' noise up there is too weak already and the calm takes more of it. The cellos alone would have passed; the rule was one for both.

*The low violas' noise* (2026-12-27; the network at the violist's own place against the recording, the three takes of the lowest string, keys 48 to 54, the notes found by the takes' own pitch; learned takes). dB under the partials of the same band, 0.2 to 1.2 kHz and 1.2 to 3:

| | loud | middle | soft |
|---|---|---|---|
| recording | 37, 22 | 38, 23 | 29, 14 |
| network | 30, 20 | 29, 19 | 23, 11 |
| without its breath | 31, 21 | 32, 22 | 32, 21 |
| its tone's filters calmed | 33, 25 | 31, 21 | 23, 12 |
| both | 37, 31 | 41, 32 | 41, 32 |

So it is **too much**, by 6 to 9 dB and 2 to 4. In loud notes most of it is the tone's own unrest from frame to frame, in soft ones the breath. It is not the violas': the cellist's low notes have 4 to 8 dB too much in the lower band in the same keys. Nothing was changed for it.

*Less breath for the low violas?* (2026-12-27; the coordinator's test: all that sounds from 1.2 to 6 kHz beside the real violist's, not the noise alone.) **No.** Learned takes, keys 48 to 61, six players at their places, dB against the violist, held and in the first 80 ms; the last column is the mean miss of a start:

| | as it is | 6 dB less | 12 dB less | miss at the start |
|---|---|---|---|---|
| loud | -2.6, -1.7 | -2.6, -1.8 | -2.6, -1.8 | 2.4 in all |
| middle | 0.4, 0.3 | 0.3, -0.1 | 0.3, -0.3 | 1.9 in all |
| soft | -2.0, -1.7 | -2.2, -3.5 | -2.2, -4.6 | 3.0, 4.1, 4.7 |

In soft notes it leaves a hole where the violist has partials. So the noise stays, for the next teaching: too few partials there, and noise in their place.

**The violas go into the game** as they are (2026-12-27): `strings-1`'s own weights, the places of `VIOLAS`, no lessons more. Their short and repeated notes, which no real violist of ours plays, were held to the violins' and the cellos' networks on the same 16 passages, a fifth higher and lower:
between the two or within 1 dB and 8 ms, but for repeats of 45 to 90 ms (dip 3.6 dB for 4.6 and 4.7, 16 ms sooner than the violins).

**The basses go into the game with a voice of their own** (2026-12-27, #4524): `strings-noise-1-15000-rest-bass`, speed 48, today's places 0.2 to 0.8, no calm, gain 4.0. Against the real players at 1.2 to 6 kHz, 95 long strokes / 10 short, dB off, without the calm as in the game:

| | `strings-1` | `strings-noise-1` |
|---|---|---|
| first 80 ms | 3.3 / 1.6 | 0.3 / 0.6 |
| 150 to 300 ms | 0.6 / 3.1 | **1.4** / 0.7 |

1.1 was allowed: accepted by the coordinator as the one known miss. With the calm it would be 2.4. No key hisses (nearest 14 dB, the bar's sweep over 14 keys at six places); with `strings-1` 2 to 4 keys do at each place.

*Slipped labels* (found by the horn's `slips.py`): the lessons hold some basses' notes at 44 and 47 an octave too low, all 94 of one player's stretches at 47 and 96 of 197 at 44. The strongest of partials 1, 3, 5 less the strongest of 2, 4, 6, dB: in the lessons' slips under -25; the network at five places, keys 41 to 61: never under -8; in the pieces' own notes at 44 to 48: medians 1 to 6, none under -10. So it did not learn the slip, but keys 38 to 48 stand thinner in the fundamental than `strings-1` (medians 7 to 17) and than one of the two players. **Put the labels right before the strings are taught again**, and look at these keys then.

**The basses at other places, for the thinner fundamental** (written before anything is read; places are data, nothing is taught). Tried: 0 to 1 of the way from the fuller player to the other, the usual brightness as it comes with the place and 3 dB to either side, on held notes at keys 28 to 62 and two loudnesses, against both players' learned takes without the slipped notes (`places.py`). A new set of six goes in if, against today's six, **all** hold:
1. the first partial lies over 6 dB off the players' mean on at least a quarter fewer of the notes, and the second on no more;
2. the colour, partials 1 to 12, is at most 0.2 dB farther from the players' mean, over all keys and over those from 49 up alone;
3. no key misses the noise's bar (`sweep.py`, `hiss.py`), as today;
4. the strokes' noise (`bite.py`'s figures at the places) is no farther off the players than 0.3 dB more than today's;
5. any two of the six differ by at least 0.4 dB over 16 partials, the least that the trombone's did.

**Not better; the basses stay where they are** (2026-12-27). 24 places read (`places.py P@SHIFT ...`: P 0 is the fuller player, 1 the other). First partial over 6 dB off / second, of 64 notes; the first's middle below key 38 and from 38 to 48, dB; the colour over all and from 49 up:

| place | first / second | below 38 | 38 to 48 | colour | from 49 |
|---|---|---|---|---|---|
| 0.8, -6 dB | 6 / 24 | +0.4 | -1.3 | 8.25 | 8.36 |
| 0, -3 dB | 7 / 18 | +0.5 | -0.3 | 7.88 | 9.11 |
| 0.1, -3 dB | 7 / 19 | +0.3 | -0.5 | 7.84 | 8.65 |
| 0.2, -3 dB | 7 / 20 | +0.2 | -0.6 | 7.84 | 8.32 |
| 0.35, -3 dB | 7 / 20 | +0.0 | -0.9 | 7.89 | 7.97 |
| 0.5, -3 dB | 6 / 21 | -0.1 | -1.1 | 8.01 | 7.79 |
| 0.65, -3 dB | 6 / 24 | -0.2 | -1.5 | 8.18 | 7.71 |
| 0.8, -3 dB | 5 / 24 | -0.4 | -2.0 | 8.43 | 7.70 |
| 0, +0 dB | 6 / 19 | -0.3 | -0.5 | 7.69 | 7.73 |
| 0.1, +0 dB | 5 / 19 | -0.5 | -0.7 | 7.74 | 7.48 |
| 0.2, +0 dB | 4 / 19 | -0.6 | -0.9 | 7.82 | 7.30 |
| 0.27, +0 dB | 4 / 20 | -0.7 | -1.1 | 7.89 | 7.22 |
| 0.35, +0 dB | 3 / 20 | -0.8 | -1.3 | 7.98 | 7.15 |
| 0.5, +0 dB | 3 / 24 | -1.0 | -1.7 | 8.22 | 7.10 |
| 0.65, +0 dB | 3 / 24 | -1.3 | -2.4 | 8.54 | 7.12 |
| 0.8, +0 dB | 2 / 24 | -1.7 | -3.2 | 8.92 | 7.24 |
| 1, +0 dB | 7 / 26 | -2.7 | -4.4 | 9.52 | 7.54 |
| 0, +3 dB | 3 / 18 | -1.2 | -0.8 | 7.77 | 6.78 |
| 0.1, +3 dB | 3 / 19 | -1.4 | -1.0 | 7.89 | 6.64 |
| 0.2, +3 dB | 2 / 20 | -1.7 | -1.3 | 8.05 | 6.57 |
| 0.35, +3 dB | 2 / 22 | -1.9 | -1.9 | 8.33 | 6.54 |
| 0.5, +3 dB | 2 / 24 | -2.3 | -2.6 | 8.68 | 6.61 |
| 0.65, +3 dB | 2 / 25 | -2.8 | -3.8 | 9.09 | 6.78 |
| 0.8, +3 dB | 9 / 25 | -3.5 | -4.9 | 9.56 | 7.03 |

Nearer the fuller player more notes are off, not fewer, by a first partial that is too strong. Six at +3 dB (0 to 0.65) meet bars 1 to 3 by a hair (14 for 19, 128 for 131, colour 8.30 for 8.22), but only as the bars count both directions: the first partial itself stands lower than today's below 38 (-1.9 for -1.0) and no higher from 38 to 48 (-1.9 for -1.8), the fault this was to mend. So they do not go in, and bars 4 and 5 were not read. The trombone's lesson does not carry over; the rest is for the next teaching. A bar for a thin fundamental must have a sign.


### The muted and the stopped horn (2026-12-28; both estimates)

`muted_horn.py` finds what one horn's 17 muted notes have in common against its 22 open ones, each note's own strength taken out (dB, standard error by keys drawn anew):

| Hz | 118 | 167 | 237 | 335 | 473 | 669 | 951 | 1345 | 1902 | 2689 | 3807 | 5384 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| curve | -15.2 | -20.6 | -18.0 | -8.4 | -8.1 | -11.5 | -7.5 | +4.8 | +10.7 | +17.1 | +23.4 | +33.1 |
| error | 6.7 | 3.3 | 5.1 | 3.1 | 2.7 | 2.0 | 3.1 | 2.5 | 2.3 | 2.7 | 3.0 | 3.9 |

It takes muted and open notes as blown equally hard on the average, which the notes cannot say. Taken bare, the patch would sound louder muted than open, so the game's tone takes the muted notes as blown harder (4 dB an octave above 400 Hz) and is milder still: it lies about 5 dB (rms) off the bare curve. The stopped horn has no measurement behind it: weak below 500 Hz, a hill about 1.6 kHz. A recording of one horn at known strengths, open, muted, and stopped, would settle both.

## Piccolo, cor anglais, bass clarinet by their relatives' networks (#4510; written 2026-12-28, before anything of the three is played)

What our pieces ask (`xtask music --dump`, all of them): piccolo 8.6 min in 17 pieces, keys 77 to 104, half of its time from 90 to 95, 85 % of its notes under 0.13 s; cor anglais 30.9 min in 25, keys 52 to 79; bass clarinet 27.4 min in 23, keys 37 to 79, half of its time at 46 and lower. The clarinets' network has heard nothing under 49.

*What is known already.* The flute's network learned two piccolos and the oboe's a cor anglais. Both were judged with their relatives (`last/verdicts.txt`): the piccolo's kept notes lie 2.4, 3.1, 3.4 dB from the recordings, soft, middle, loud (the patch 7.4, 9.3, 10.9); the cor anglais's kept song 4.30 dB (the patch 11.14), its noises within 3. So for these two the sound has passed; asked is only the playing of our own lines. No bass clarinet was ever played.

*Asked of the playing*, all three on all our lines, the winds' performer, four draws, five sets: (1) of the notes of 0.12 s and longer at most 0.7 in a thousand over a half-tone off or silent, and none with three voices or fewer beside it; (2) shorter notes no worse than the relative's own on its lines, by half a percent at most; (3) the four ranges of the marks within 2 dB with a table of its own.

*Asked of the bass clarinet's sound*: 46 loud notes and the older soft and middle ones of one player, keys 37 to 82, played by the player's own curves: colour at rest and in time in each third of loudness and under and over key 50. It goes in if it is at most half the patch's distance in each, or within 0.7 dB of the clarinet's own on its kept notes (2.9, 3.3, 3.4); and the noise between the partials within 3 dB of the recording's in the three bands, or nearer than the patch's. Tried: the clarinets' network as it is, with a larger bore (`size` 1.25, 1.5, 2), and asked an octave or a fifth higher with the bore that brings it back. The variant is chosen on every other note and judged on the rest.

### The answers (2026-12-28; nothing taught)

*The bass clarinet's sound: it misses.* **Loud, all, and over key 50 are void here**: the reader had written the loud notes from key 73 up an octave too low (found the same day; made anew below). 140 notes, colour at rest / in time in dB, noise between the partials against the recording at 0.2 to 1.2, 1.2 to 3, 3 to 6 kHz; the half that was not chosen on:

| | soft | middle | loud | under key 50 | over | noise under 50 | over |
|---|---|---|---|---|---|---|---|
| today's patch | 8.9 / 4.5 | 7.1 / 4.4 | 9.0 / 5.0 | 5.7 / 4.8 | 9.7 / 4.6 | -16, -25, -11 | -16, -23, -31 |
| the clarinets' network as it is | 4.5 / 2.7 | 5.9 / 2.8 | 6.8 / 3.1 | 6.2 / 3.3 | 5.9 / 2.7 | +6, -1, +2 | +2, -3, -2 |
| bore 1.25 | 4.7 / 2.6 | 6.4 / 2.8 | 7.6 / 3.3 | 6.0 / 3.3 | 6.4 / 2.8 | +4, -4, -0 | +3, -5, -6 |
| bore 1.5 | 4.9 / 2.6 | 7.3 / 3.0 | 8.2 / 3.4 | 7.2 / 3.4 | 7.2 / 3.0 | +5, -4, -2 | +5, -7, -7 |
| bore 2 | 6.2 / 2.7 | 9.2 / 3.4 | 10.1 / 3.9 | 9.0 / 4.2 | 9.2 / 3.4 | +3, -7, -8 | +3, -10, -9 |
| asked a fifth higher, bore 1.5 | 5.2 / 2.7 | 7.0 / 3.0 | 8.4 / 3.4 | 7.0 / 3.4 | 7.0 / 2.9 | +6, -2, -3 | +6, -6, -6 |
| asked an octave higher, bore 2 | 7.4 / 2.9 | 10.0 / 3.3 | 10.7 / 3.7 | 9.2 / 3.9 | 10.0 / 3.3 | +7, -5, -4 | +4, -11, -9 |

Asked was half the patch's distance everywhere or the clarinet's own 2.9, 3.3, 3.4 and 0.7 more. Under key 50, where half of its time lies, it is at rest no nearer than the patch; its starts and its breath are far better. A larger bore makes it worse, and no single clarinettist's place or bore of 0.85 brings more than half a decibel. So it is no clarinet made larger, and needs its own notes among the lessons.

*The playing*, five sets of draws of all lines:

| | notes of 0.12 s and longer | wrong or silent | shorter ones wrong | marks, the worst range |
|---|---|---|---|---|
| cor anglais, a performer's place 0.8 of its own player | 10,829 | 1 (0.09 in a thousand) | 0.13 % (oboes 0.53) | 0.2 dB |
| bass clarinet, the clarinets' performer asked an octave higher | 8,498 | 1 (0.12) | 0.22 % | 0.3 dB |
| piccolo, its own players' places | 6,184 | **18 (2.9)**, all in the Magic Fire | 0.97 % (flutes 0.59) | 2.0 dB (one set) |
| piccolo, the flutes' performer asked an octave lower | 6,184 | 3 (0.49) | 0.81 % | 1.6 dB |

None with three voices or fewer beside it. The piccolos had only single notes to learn from; the flute's player had music, and hears the line in the octave it is written in. The flutes' and oboes' own lines, two sets: none of 8,190 and 10,753.

*Places in the game, between players the network learned* (the kept takes, colour in all, dB; a player's own place, then the game's):

| | own place | the game's | half and half |
|---|---|---|---|
| cor anglais, 0.8 of its player and 0.2 of an oboist | 4.28 | 4.62 | 5.53 |
| piccolos, 0.65 and 0.35 of two, either way round | | 0.05 to 0.5 more than their own | |

*Gains* (`artists.toml`, `gain`, as for the others by one tune at mf): cor anglais 5.8, piccolos 0.2, dB.

### The bass clarinet among the clarinets' lessons (criteria written 2026-12-28, before the first step; one teaching)

`bass_notes.py` cuts its notes, puts an octave read too low right, and keeps out by the rule; `bass_judge.py` reads the kept ones.

*Kept out for judging, by a rule:* every note whose key divided by four leaves three (39, 43, 47, … 79), at all three loudnesses: 33 notes of 140, nine of them under key 50. All others are lessons.

*The teaching:* the clarinet's last recipe (`--noise 3 --slowed 20`, 10,000 steps, seed 4, which passed for the clarinets alone), its lessons unchanged, and the bass clarinet's 5 minutes counted five times, as music is.

*Asked of the bass clarinet*, the kept notes played by the player's own curves, dB off at rest: at most half the patch's distance, or within 0.7 of the clarinet's own (soft 2.9, middle 3.3, loud 3.4; the mean of these for the ranges).

| | soft | middle | loud | under key 50 | 50 and over |
|---|---|---|---|---|---|
| today's patch | 9.2 | 6.8 | 7.5 | 5.3 | 8.9 |
| the clarinets' network, untaught | 4.9 | 5.8 | 6.3 | 5.8 | 5.8 |
| **at most** | **4.6** | **4.0** | **4.1** | **3.9** | **4.5** |

In time it must be no worse than the patch. The noise between the partials, at 0.2–1.2, 1.2–3, and 3–6 kHz, under and over key 50: within 3 dB of the recording's, or at most half the patch's distance.

*Asked of the clarinets:* their own bars against the network the game has now: the kept songs' colour (0.3 dB), starts, movement, noises (2 dB), jumps, and their kept notes (0.7 dB).

*What follows:*
- Both pass: one network for both, once our own lines are played with it: at most 0.7 in a thousand notes of 0.12 s and longer wrong, the marks within 2 dB.
- Only the bass clarinet passes: it gets a file of its own, and the clarinets keep theirs.
- The bass clarinet fails: it stays on its patch.

#### The verdict (2026-12-28, one teaching, seed 4)

| kept notes, dB off at rest | soft | middle | loud | under key 50 | 50 and over |
|---|---|---|---|---|---|
| at most | 4.6 | 4.0 | 4.1 | 3.9 | 4.5 |
| **taught** | **3.0** | **3.4** | **3.2** | **2.2** | **3.2** |
| untaught | 4.9 | 5.8 | 6.3 | 5.8 | 5.8 |
| patch | 9.2 | 6.8 | 7.5 | 5.3 | 8.9 |

Its noise between the partials lies within 1 dB of the recording's in all bands (3 allowed), and in time it is 2.2 dB off (the patch 4.6).

The clarinets by the same network miss two of their own bars: movement 0.31 (0.19 today, 0.06 more allowed), and the noise where notes change, at 0.2–1.2 kHz, 4.3 dB too weak (1.9 today, 2 more allowed). Their colour, starts, and kept notes hold. They keep the network they have.

Our own lines had passed already, for the performer is the clarinets' and does not change: 1 of 8,498 notes of 0.12 s and longer wrong, the marks within 0.3 dB.

Its gain by one tune at mf is 4.1 dB (a first guess had 8.3), the piccolos' by the same -1.6 (0.2 before).
