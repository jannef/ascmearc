# The clarinet's calm on the singers and the violin

Part of #4391. The clarinet's network trembled because its filters shook from frame to frame and so turned the partials' phases (`../clarinet/README.md`). The singers and the violin have the same kind
of network. Is their pitch unquiet too, and does the cure help? No training. Development only: no recording and no weights here.

## The criteria (2026-12-26 16:27, before anything was sung)

*Singers' takes:* learned ones alone, as the clarinet's choice was made; no validation, test or sealed take is opened. One set of scales to choose on, one of arpeggios to judge on, once; both of all singers, women and men apart: two takes with vibrato, one
straight, one loud and slow each. They are sung by the pitch, loudness and brightness that were measured in them, which is what a performer imitates, and laid beside the recordings.
*The violin's:* chosen on learned takes, judged once on the three opened tests, both seeds.

- **There is something to cure** if the held notes' middle tremble (the pitch less its mean over 50 ms) is at least a quarter over the recordings', for women, for men, or for the violin. If not, that is said and the matter ends there.
- **It gains** if at least half of what is over is gone, and the movement's mean distance (14 measures) falls by at least 0.03.
- **Nothing is lost:** no single one of the 14 distances grows by over 0.1; colour in time at most 0.1 dB worse; the vibrato's own colour (what 40 bands do in step with the pitch) keeps at least 0.9 of the size it has now and misses the real
  one by at most 5 % more than now; the bands' flicker over 40 ms no further from the real one's than now by over 0.05; starts at most 0.05 worse; each of six noise figures at most 1 dB worse; words by both recognisers no worse than two draws differ.
- *Tried:* the clarinet's rule as it is (`clarinet`); all of the tone over 50 ms (`tone_50`); the tone by a network whose moving chance is still (`quiet_tone`), or only its phases so (`quiet_phase`); the last two with the clarinet's rule beside them.
  The clarinet's rule leaves notes with vibrato alone, as their pitch goes over 0.3 semitones in 100 ms; the quiet network keeps what goes with the pitch and the loudness, and so the vibrato's colour. The mildest that gains without loss is taken.
- Beside them, to tell the cause: the asked pitch over 50 ms (`pitch_50`), and no breath.

## The singers, choosing (16:27 to 16:31)

By the letter there is nothing to cure in the scales: the middle tremble of held notes is 7.4 cents for the women (recordings 7.5) and 6.2 for the men (6.3), nearly all of it the vibrato's own bend. The movement is 0.05 off, and no way makes that less.
The men lose by every way: 2 dB more of noise between the partials under 1.2 kHz are missing, of which real men have more than ours already. **For the men it ends here.**

But only two of the women's 74 held notes there were without vibrato. So 15 of their long straight takes were added, after the look and not in the criteria:

| women, 44 long notes, 31 without vibrato | recordings | as it is | clarinet's rule | quiet tone | all over 50 ms |
|---|---|---|---|---|---|
| tremble without vibrato, cents | 1.30 | 1.63 | 1.19 | 1.19 | 1.25 |
| movement | | 0.15 | 0.09 | 0.07 | 0.09 |
| flicker of 40 bands, over the real one's | 1 | 1.32 | 0.96 | 1.00 | 1.10 |
| colour in time, dB | | 2.71 | 2.63 | 2.59 | 2.66 |

There the tremble is just a quarter over, and goes. In the scales the quiet tone spoils the women's note starts (0.14 to 0.29, 0.05 allowed), all over 50 ms too (0.25); the clarinet's rule does not (0.15). **Chosen for the women: the clarinet's rule as it is.**

**To be judged once (written 16:31, before it is sung):** the women's arpeggios, where nothing may be lost, and other long learned takes of theirs (straight, soft, loud, swelling; other vowels), where it must gain; the conditions are those above. If one fails, no change is made.

## The women, judged (16:38): no change

| women | arpeggios: as it is | clarinet's rule | other long notes: as it is | clarinet's rule | asked |
|---|---|---|---|---|---|
| held notes, of them without vibrato | 231, 34 | | 93, 15 | | |
| 1. movement | 0.05 | 0.05 | 0.06 | 0.05 | 0.03 less: **fails** |
| tremble without vibrato, cents (recordings 1.27 and 1.49) | 1.95 | 1.15 | 1.83 | 1.25 | half of the excess gone: holds |
| tremble of all held notes (7.90 and 6.19) | 7.63 | 7.52 | 6.39 | 6.04 | |
| 3. colour in time, dB | 3.09 | 3.07 | 2.65 | 2.63 | holds |
| the vibrato's colour: size, miss in dB | 0.98, 1.05 | 0.98, 1.05 | 1.02, 0.82 | 1.03, 0.82 | holds |
| noise at a start | 0.28 | 0.33 | 0.20 | 0.21 | at the edge |

The fault is there, 0.3 to 0.7 cents of it, in the few notes that women sing without vibrato, and the rule takes it away with no harm. But the movement does not come nearer as a whole, for it is as near already as two halves of the
recordings are likely to be, and by the criterion that is no gain. Our singers' performer gives nearly every long note its vibrato, where the rule does nothing. So the singers stay as they are; no words were heard and nothing was made for the ear.
Should straight singing be wanted from the women one day (a boy's voice, a choir without vibrato), the rule is worth taking up again. For men it is not.

## The violin, choosing (both seeds, six learned takes, 91 held notes): no change

Sung by the pitch that a performer would imitate (`takes.py`'s reading):

| seeds 1, 2 | recordings | as it is | clarinet's rule | quiet phases | quiet tone | all over 50 ms |
|---|---|---|---|---|---|---|
| tremble, middle, cents | 3.08 | 3.51 3.33 | 3.03 3.11 | 3.17 3.13 | 3.10 3.03 | 2.91 3.03 |
| 1. movement | | 0.15 0.12 | 0.10 0.10 | 0.12 0.11 | 0.11 0.09 | 0.10 0.12 |
| of it the tremble | | 0.37 0.28 | 0.08 0.10 | 0.12 0.10 | 0.16 0.06 | 0.10 0.09 |
| flicker, over the real one's | 1 | 1.00 0.96 | **0.90 0.89** | 1.02 0.97 | **0.88 0.86** | **0.86 0.88** |
| 3. colour in time, dB | | 5.03 4.97 | 4.96 4.92 | 5.05 4.99 | 4.95 4.78 | 4.93 4.91 |
| the vibrato's colour, missed by, dB | | 1.14 1.12 | 1.15 1.13 | 1.14 1.13 | **1.28** 1.10 | 1.14 1.13 |

- The tremble is 14 and 8 % over the player's, under the quarter that was asked: by the letter nothing to cure. A bowed note trembles by 3 cents by itself, a clarinet's by 0.4; the half cent that the filters add is lost in it.
- The clarinet's rule makes the violin too still: its bands flicker as the player's do now, and by a tenth less with it. That is a loss by the criterion.
- The mildest, *quiet phases* (strengths with their life, phases from the network without chance), loses nothing by these figures and brings the movement 0.03 and 0.01 nearer, less than asked in one seed. A small thing to know of, should a held note without vibrato ever sound unquiet.
- *Worth having at once, and free:* the violin was judged so far by the pitch that `voice.py` reads by the partials' phases. With `takes.py`'s pitch its movement is 0.15 and 0.12 instead of 0.17 and 0.15. That is the measure's fault and not the instrument's; a performer's drawn pitch has it not.
- The three opened tests were not looked at, as there was nothing to judge.

**Why the clarinet gained and these do not:** it is played without vibrato and almost without unrest, so half a cent of false movement was most of what there was. In a voice or a violin the players' own movement is ten times as large.
In the live port nothing changes. (Had it come to that: the clarinet's rule hears 75 ms ahead, or 105 with its gate, within the 1.33 s that the network waits anyway; the quiet phases need the network twice.)
