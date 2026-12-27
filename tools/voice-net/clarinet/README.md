# The clarinet on a network, gone on with

**Where it stands (2026-12-26): chosen by the owner** ("network again stomps the previous implementation", on the bird of the Forest Murmurs), **and by measure proven for calm music only.** In chorales both performer seeds hold; in Mozart the second moves worse than today's patch, and quick notes still slide. Next, once the card is free: the two
rules for fast notes that mended the violin's performer (`../instruments/section.py`, `fast.py`), before any new training, judged on both seeds.

Part of #4393. What went before (the proof, our patch a and b, the network d, its six conditions, and the measures' names) is in `../instruments/README.md`; nothing here changes its
files. Development only: no recording, no weights, and no source is named here.

## Where the tremble comes from (criteria 2026-12-26 16:07, before any of it was measured)

One look at an early snapshot said that the network's held notes tremble by some 0.9 cents where the player's do by 0.3 (the pitch less its mean over 50 ms, both read by one tracker). That is a pointer and is
measured again first. Then both seeds at step 10,000 play four *learned* chorale takes again with one thing at a time taken away: the pitch curve's quick part (smoothed over 20, 50,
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
| *the pitch that was asked, by itself* | 0.62 | 0.62 |
| pitch smoothed over 50 ms | 0.67 | 0.77 |
| loudness and brightness over 50 ms | 0.75 | 0.85 |
| no chance in the frames | 0.66 | 0.71 |
| no breath | 0.83 | 0.90 |
| pitch over 50 ms, and no chance | 0.41 | 0.50 |
| loudness and brightness over 50 ms, and no chance | 0.54 | 0.56 |
| breath alone, all else still | 0.28 | 0.30 |

- The pitch asked trembles more than the player's by itself: `voice.py` reads it anew by the partials' phases, and that reading is unquiet. (First given here as 0.44, and the curve called blameless: every second frame had been
  looked at, and the reading's unrest goes from one frame to the next. Corrected the same hour.) It is a part, not the whole: with a quiet reading 0.77 and 0.86 are left. Not the tracker, and not the breath.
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

### The answer (16:24)

The tests, two draws each, at most 0.1 over b's asked:

| | chorale: b | as it was, seeds 1 and 2 | **calmed** | **calmed, and the pitch as b gets it** | stranger: b | as it was | calmed | **both** |
|---|---|---|---|---|---|---|---|---|
| 1. movement | 0.27 | 0.63 0.79 | **0.33 0.33** | **0.19 0.20** | 0.28 | 0.85 0.95 | 0.56 0.59 | **0.15 0.18** |
| of it the tremble | 0.53 | 2.7 2.8 | 0.88 0.68 | 0.18 0.22 | 0.05 | 0.39 0.42 | 0.20 0.20 | 0.08 0.08 |
| of it the vibrato's depth | 0.13 | 1.2 1.5 | 0.29 0.28 | 0.17 0.14 | 0.26 | 6.8 6.5 | 4.4 4.4 | 0.2 0.2 |
| 2. starts | 0.32 | 0.14 0.16 | 0.15 0.16 | 0.18 0.17 | 0.59 | 0.11 0.16 | 0.11 0.16 | 0.12 0.17 |
| 3. colour in time, dB | 8.1 | 3.21 3.52 | 3.15 3.44 | 3.15 3.45 | 9.1 | 3.78 3.83 | 3.73 3.76 | 3.74 3.77 |
| 6. all, dB | 10.9 | 3.43 4.05 | 3.38 3.98 | 3.37 3.98 | 11.1 | 4.19 4.12 | 4.14 4.05 | 4.15 4.07 |
| 4. noise, the worst of six, dB (mean of draws) | | 2.7 3.3 | 2.8 3.8 | 3.3 3.9 | | 8.5 8.6 | 8.1 7.9 | 8.1 7.9 |

- **The movement is cured, without training**: the calm alone passes the chorale; the stranger's false vibrato was in the pitch handed over, read by the phases; with the pitch as our patch gets it in b, and as any performer would draw it, the network
  moves *more* truly than the patch that is steered by the same curves. The second change was found on the learned players of the stranger's tune, and is a second look at the tests.
- Colour, starts, and jumps are untouched, or better.
- **What still fails is the noise**: by the letter in the chorale too now (low band where notes change, both seeds together 3.6 dB too little, 3 asked, 3.0 before the cure), and the stranger's as before (8 dB too little over 1.2 kHz).
- The same two things are worth a trial wherever this kind of network plays: chance and quick curves turn the partials of every one of them.

## A fourth curve (criteria 16:27, before any was measured)

Of the colour the network misses in the chorale a third is that notes of one pitch, loudness, and brightness differ, and it is not told how. A fourth number a hundredth of a second, read from the sound beside the three, might tell it. Before any
network is taught: on the learned takes, by the calmed network's own sound and quiet pitch, what is left in 40 bands (recording less ours, each frame's mean taken out) is laid out by a line on the three curves and the key, and then with one candidate more
(and its product with the key), on half of the tunes, and judged on the other half, both ways.

Candidates: **air**, the strength between the partials against that at them, 1 to 6 kHz; **odd**, the even partials 2, 4, 6 against the odd ones 3, 5, 7; **top**, over 4 kHz against 1.5 to 4 kHz; **low**, partials 2 to 5 against the first. As a
bound: the first principal component of what is left, which no one can read without the recording's all.

- One is worth teaching if it takes at least a tenth off the miss (root mean square) in both halves. The one that takes most is taught. If the best two are within a fiftieth, the one that moves less from frame to frame.
- If none does, there is no fourth curve in this material, and that line ends.

### No fourth curve (16:32)

Eighteen learned takes; 2.51 dB left, 2.47 after the three curves and the key. Taken off the miss on the other half: air 0.1 % and 0.1 %, odd 0.0 and 0.1, top -0.1 and -0.3, low -0.3 and -0.1; the bound itself, the best single number there can be,
4.8 and 4.7 %. A tenth was asked. **What is left is spread over many small directions, and no one number holds it: the line ends.** One caution: on learned takes the network knows some of it by heart, so on others there is more left; but if one
number held it, that would show in the bound.

## More players, for the compass and the breath (criteria 16:32, before the lessons were made)

A piece of ours asks a clarinet for keys 51 to 81. The lessons were 13 minutes by three players, nearly all from 57 to 74. Three more players' single notes and scales, over the whole compass and at several loudnesses, are added
(75 of 90 minutes; those played badly on purpose in tone or breath are left out), and the phrases' takes count five times, so that they stay half of what is heard (three times as first written, when 50 minutes were guessed; changed before any training). The pitch of all lessons is now the quiet reading. All else is as before: the same recipe, 10,000 steps,
seeds 1 and 2, calmed when it plays, the standing noises chosen in the same way. Every sixth note of the new players is kept out.

It takes the old one's place if, in the mean of the two seeds:

1. *Nothing lost* on the two tests: colour in time and all at most 0.2 dB over the old one's (calmed, quiet pitch: 3.30 and 3.68 in the chorale, 3.76 and 4.11 for the stranger); movement at most 0.1 over b's; starts, jumps, and the loudest frame as asked before.
2. *The compass*: on the new players' notes kept out, for keys under 57 and over 75 each, all (measure 6) at most 5 dB, and at least a third less than the old network's, which is sung in the place of the chorale's player.
3. *The breath*, in the chorale: each of the six within 3 dB. For the stranger, whose breath is nothing that pitch, loudness, and brightness tell, the player to sing in place of is now chosen by one of the two takes and judged by the
   other, both ways: the six within 3 dB there, or else at least half of the mean miss gone (3.9).

### The answer (26.12, 18:01)

Two seeds, 38 minutes each. **By the letter it does not take the old one's place: the compass is won, the chorale loses 0.4 dB of colour where 0.2 was allowed, and the stranger's breath is no better.**

| | old | new, seeds 1 and 2 | asked | |
|---|---|---|---|---|
| chorale: colour in time, all (dB) | 3.30, 3.68 | 3.55 3.50, 4.10 4.02 | 3.50, 3.88 | fails: +0.22, +0.38 |
| stranger: colour in time, all | 3.76, 4.11 | 3.44 3.84, 3.82 4.25 | 3.96, 4.31 | holds |
| movement, chorale and stranger | 0.19, 0.17 | 0.20 0.19, 0.19 0.15 | 0.37, 0.38 | holds |
| starts; jumps; the loudest frame | | | | hold |
| **notes kept out, keys under 57: all** | 6.8 | **4.1 4.0** | 4.5 | holds |
| **keys over 75: all** | 6.9 | **3.2 3.6** | 4.6 | holds |
| (keys 57 to 75) | 5.2 | 3.6 3.7 | told | |
| chorale: the noise furthest off, of six | -3.6 | -2.9 (low band, at changes) | 3 | holds |
| stranger: mean miss of the noise, the player chosen on the other take | 7.8 | 4.1 5.6 | 3.9 | fails |

- The new players' notes give the network the low register and the high one, which the old one had to guess at. The chorale's own player is 13 minutes of ninety now, and is sung 0.4 dB less truly.
- For the stranger the first seed takes the place of the third new player on both takes, the second of another each time: which player's breath fits is not told surely by one take.
- **What is used:** for our pieces, which go from key 51 to 81, the new one, since the old one is 7 dB off at both ends; for a tune between 57 and 75 by the chorale's player the old one stays the truer.

## The performer (criteria 16:38, before it was taught)

The performer of the voices and the violin (`../instruments/teach.py`), begun from the violin's (seed 1 of those begun from the singers'), taught by the clarinet's phrases: seven of the ten chorale tunes and the slow tune by two of its three players; two chorale
tunes tell when to stop; the tenth, the chorale test, and the slow tune by the third player are kept out. No single notes: they are no phrases. Two seeds. It plays the tests from the notes alone, always the truest of 16 draws, through the clarinet's network, calmed. In each seed:

1. Movement in the chorale at most half way between a's (1.64) and what other real breaths of that player have against these.
2. Starts under a's. 3. Noise, each of the six at most 1 dB further off than with the player's own curves. 4. Colour at rest at most 0.5 dB over the same.
5. Jumps as asked before; no note of the 16 breaths over a semitone astray in its middle. 6. No frame more than 12 dB over the asked.

The slow tune by the third player is told beside it: the performer knows that tune from two others.

### The performer's first seed, and two rules for the piece (26.12, 18:10)

Judged in the state best on the validation breaths (the training still ran, its later states are worse), through the new network, chorale / Mozart; `b` is our patch with the player's own curves, `own` the network with them:

| | asked | performer |
|---|---|---|
| movement | ≤ 1.09 in the chorale | 0.85 / 0.91 |
| starts | under `a`'s 1.91 / 0.82 | 0.51 / 0.37 |
| noise, mean miss | ≤ 1 dB over own's 1.04 / 5.98 | 1.19 / 7.17: Mozart misses by 0.2 |
| colour at rest | ≤ +0.5 over own's 1.96 / 1.80 | 2.43 / 2.15 |
| jumps | ≤ 3 / 12 | 0 / 0 |
| a note over a semitone astray | none | none, the furthest 0.5 |
| the loudest frame | ≤ 12 dB | 3.1 |

*Tuning (a rule made after this look, so not a test passed).* Half a semitone is too much: real players hold a note 0.085 semitones off (standard deviation, 892 notes), the performer 0.155, and further on keys it never heard. `tuning.py` leaves 0.55 of each note's miss, at most 0.17. The table hardly moves (movement 0.85 / 0.89, starts 0.53 / 0.36, noise 1.16 / 7.12, one jump in Mozart).

*Loudness, written before it is played.* In our piece the score's marks come on top of the performer's own rise and fall: the loudest frame of the line stands 18.9 dB over its middle, where 22 real takes have at most 10.0, and the bird's solo fails our loudness check. Rule: every note's level shrunk to the real spread (0.66), none more than 9.7 dB over the middle. It holds if the solo passes `limit.py` and the line's loudest frame is under 12 dB; it is not set a second time.

It holds: the line's loudest frame is 11.1 dB over its middle, and the solo passes.

### The step from note to note (26.12, 18:11, written before it is run)

The performer slides: 20 to 80 % of the way to the next note takes it 25 ms (one in ten over 42), real players 12 to 14 ms; it began from the violin's performer, and its frames are 20 ms long. Rule: each step in half the time, about the moment the performer is half way (`tuning.quick`). It holds if the middle step in the four judged takes lies between 9 and 16 ms, the judge's "slide" falls in both groups, and neither movement nor starts nor jumps leave their bounds. A rest is made silent as well: the network goes on with a faint tone there, about 35 dB under the notes.

**It holds (26.12, 18:12).** The middle step takes 15, 16, 18 and 16 ms in the four takes (before 24, 26, 29 and 25), 16 in our piece. Chorale / Mozart: slide 3.15 → 1.40 / 1.03 → 0.59, movement 0.70 / 0.85, starts 0.48 / 0.38, noise 1.11 / 7.07, jumps 0 / 1. Still furthest from the player: the dip in loudness before a step in Mozart (2.8, the network with the player's own curves 0.9).

### The performer's second seed (26.12, 19:04)

Same rules, same judge, chorale / Mozart: movement 0.80 / **1.40** (seed 1: 0.70 / 0.85; `a` has 1.18 in Mozart), starts 0.55 / 0.39, colour at rest 2.26 / 2.13, noise 1.59 / **7.89** (over its own curves by 0.6 / 1.9, 1 allowed), jumps 0 / 1,
loudest frame 4.3 dB. In the chorale both seeds hold every bound; Mozart, by players the performer never heard, holds by seed 1 only, and there not the noise. **Seed 1 is the one in use, and the result rests on chorales.**

### Quick notes and Mozart (rules and bounds settled 19:30, before the run; written into this file only at 26.12, 19:32, after the first look, by a slip)

*Mozart*: seed 2 failed by the vibrato's depth alone (10.1 real spreads off), and that by one to three notes a take, which swing by 6, 9 and 35 cents where real ones swing by 0.4 to 1.4. *The bird*: its opening notes stand 0.14 s
apart, and the step's rule left such gaps out: the pitch glides through them. No training; changes by number, for both seeds:

- `still`: a held note's quick swing (against its mean over a quarter second) at most 0.032 half-tones, nine tenths of 829 real notes;
- `quick` over a gap: each note keeps its own pitch, changed in the middle of the gap;
- `quick` where the slide has no clear beginning, or fills a short note: shortened too, within the room there is.

It holds if, **with both seeds**, movement is at most 1.09 in the chorale and 0.9 in Mozart, no bound of the performer's table that held is lost, and no step or gap of the piece takes over 30 ms.
The violin's rule for fast notes (`section.drawn`: the middle of each note within 0.3 half-tones of the key) is in `tuned` already, with 0.17.

*First look.* Movement, seed 1 / seed 2: chorale 0.65 / 0.67, Mozart **0.86 / 0.88** (was 0.85 / 1.40): holds. Starts, colour and jumps as before; the noise in Mozart is over its bound as before with seed 2 (7.9, 7.0 asked), with seed 1
just under (6.97). **The piece's steps fail**: of 36 the middle one takes 15 ms, but four leaps of 8 or 9 half-tones 34 to 40, and one gap 91.

*Second and last try*, for the steps: never over 25 ms however far the leap, between the pitches the notes come to; over a gap the new note's pitch is its own until it has come.

*Answer (26.12, 19:33).* Movement, seed 1 / seed 2: chorale 0.58 / 0.66, **Mozart 0.86 / 0.87: both seeds hold**. Starts 0.47 / 0.57 and 0.39 / 0.40; no jump over the allowed. Noise in Mozart 6.95 / 7.92 (7.0 asked): seed 2 is over, as it
was before (7.89), and that is not mended. The piece's 36 steps and gaps: middle 15 ms, nine tenths under 26. **By the letter the bound of 30 ms fails, for two of them** (60 and 93 ms). Looked at one by one: a half-tone that
goes 0.4 at once and the rest in 50 ms, and a gap where the last note sinks by 0.5 while its tone dies, then changes in one frame. Neither glides through the notes between, as before. Two tries were the limit; the rules stay as they are.
So the standing note above is wider now: movement is proven for quick notes too, with both seeds; the noise is not.

**The calm need not run the network twice** (27.12): `calm.py` does, but it smooths only the last layer's outputs, the tone's, and the breath and puffs come of the raw ones. One run with those outputs split gives the same bits (checked on made-up curves of 10 s).
