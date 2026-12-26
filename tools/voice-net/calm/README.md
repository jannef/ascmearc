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
