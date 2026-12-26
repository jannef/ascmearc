# Do our instruments live when a player's curves move them?

A proof for #4393: one solo violin and one solo clarinet. Development only; nothing here is in the game, no recording and no
weights are in the repository, and what the lessons are stands in the training folder's private record.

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
| 4. noise off by, mean of the six, dB | 14.6 | 14.0 | 11.6 | 11.1 | 9.6 | 12.6 | 12.3 | 8.6 | 11.0 |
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
