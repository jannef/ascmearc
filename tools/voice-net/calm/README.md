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
