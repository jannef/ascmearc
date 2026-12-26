# The clarinet on a network, gone on with

Part of #4393. What went before (the proof, our patch a and b, the network d, its six conditions, and the measures' names) is in `../instruments/README.md`; nothing here changes its
files. Development only: no recording, no weights, and no source is named here.

## Where the tremble comes from (criteria 2026-12-26 16:07, before any of it was measured)

One look at an early snapshot said that the network's held notes tremble by some 0.9 cents where the player's do by 0.3 (the pitch less its mean over 50 ms, both read by one tracker). That is a pointer and is
measured again first. Then both seeds at step 10,000 play four *learned* chorale takes (ch12, ch31, ch51, ch72) again with one thing at a time taken away: the pitch curve's quick part (smoothed over 20, 50,
and 200 ms); the quick part of loudness and brightness; the noises drawn anew for each frame, which move the filters and with them the partials' phases; the breath; and all four. Beside them the asked pitch's own
tremble, and what the tracker reads from a made tone of still pitch with a clarinet's noise.

- **The cause** is what, taken away alone, takes off at least half of what is over the player's, in both seeds. If none does, the pair that does; if no pair, there is no one cause and that is said.
- **The cure**, chosen on those learned takes alone and the mildest that brings the middle tremble to at most 1.5 times the player's, is then judged once on the two tests (chorale, stranger) in both seeds: movement at most 0.1 over b's, as
  asked before; and nothing lost: colour in time and all at most 0.2 dB worse than without it, each noise figure at most 1 dB, starts and jumps still held.
- If the tremble goes and the movement still fails, the tremble was not the reason, and the next largest of the 14 distances is told.

### The cause (16:11)

124 held notes of the four learned takes, middle tremble in cents; the player's 0.44:

| | seed 1 | seed 2 |
|---|---|---|
| as it is | 0.82 | 0.92 |
| *the pitch that was asked, by itself* | 0.44 | 0.44 |
| pitch smoothed over 50 ms | 0.67 | 0.77 |
| loudness and brightness over 50 ms | 0.75 | 0.85 |
| no chance in the frames | 0.66 | 0.71 |
| no breath | 0.83 | 0.90 |
| pitch over 50 ms, and no chance | 0.41 | 0.50 |
| loudness and brightness over 50 ms, and no chance | 0.54 | 0.56 |
| breath alone, all else still | 0.28 | 0.30 |

- **The pitch curve is not at fault**: it trembles as the player does, by another method and to the hundredth; smoothing it only takes away what belongs there. Nor is it the tracker or the breath.
- No one thing by itself takes off half. What the network's *chance* and the *quick parts of its inputs* have in common is that they move the tone's filters from frame to frame; a filter of least delay that moves turns the partials' phases,
  and a turning phase is a wrong pitch. Shown by leaving the strengths of all partials as they are and letting only the filters' phases follow slowly (outputs under a bell of so many ms at half its height):

| | phases over 25 ms | 50 | 100 | whole tone over 25 ms | 50 | 100 |
|---|---|---|---|---|---|---|
| seed 1 | 0.60 | 0.54 | 0.54 | 0.58 | 0.49 | 0.50 |
| seed 2 | 0.62 | 0.53 | 0.51 | 0.61 | 0.50 | 0.48 |

**The rule widened before the tests were looked at.** By the letter 25 ms would be the cure. But on the learned takes the same fault, a little slower, is also a false vibrato (distance 1.2 and 1.9, larger than the tremble's 0.9 and 1.2), which only 100 ms
takes away (0.4), and 100 ms blur the beginnings of breaths (first pitch 0.14 to 0.7). So a cure that is slow in held notes and quick where pitch or loudness go somewhere is tried on the learned takes too. Taken is the one with the least movement
distance there, of those that keep the tremble under 1.5 times the player's and lose at most 0.1 dB in colour in time. The tests, and what is asked of them, stay.

### The choice on the learned takes (16:15, the tests not yet looked at)

Held notes are those where neither pitch (0.3 to 0.6 semitones) nor loudness (3 to 8 dB) moves in 100 ms, 60 ms about it too; elsewhere 15 ms. Both seeds; b's movement is 0.21, its starts 0.40:

| | as it is | whole tone 100 ms | held notes' phases 150 ms | held notes' whole tone 50 | 100 | **150** |
|---|---|---|---|---|---|---|
| 1. movement | 0.39 0.55 | 0.22 0.20 | 0.29 0.37 | 0.28 0.37 | 0.23 0.29 | **0.23 0.25** |
| 2. starts | 0.13 0.05 | 0.44 0.33 | 0.14 0.06 | 0.11 0.06 | 0.11 0.06 | **0.11 0.06** |
| 3. colour in time, dB | 2.41 2.75 | 2.47 2.70 | 2.41 2.76 | 2.38 2.72 | 2.36 2.70 | **2.35 2.68** |
| tremble, cents (player 0.44) | 0.82 0.92 | 0.50 0.48 | | | | |

**Taken: the whole tone, over 150 ms in held notes.** By the letter of the widened rule it would be 100 ms everywhere, by 0.03; that rule forgot to ask for the starts, which it spoils (0.44, 0.33), so it is passed over. The one taken is a
little nearer in colour as well: what it takes away was no life, only unrest.
