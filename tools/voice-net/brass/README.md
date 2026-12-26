# Brass: horns first

Part of #4393 and #4403. Development only: nothing here is in the game, no recording and no weights are in the repository.

## What our scores ask (26.12, 18:48, `asked.py`, 15 pieces)

| | notes | minutes | under 0.3 s, % of notes | over 1 s | keys, 1 to 99 % of the time | joined, % | two or more on one key, % of the time | four or more keys at once |
|---|---|---|---|---|---|---|---|---|
| **horn** | 7188 | **113** | 48 | 27 | 39 to 72 | 42 | 34 | 44 |
| trombone | 2259 | 38 | 47 | 24 | 34 to 66 | 34 | 16 | 0 (three: 51) |
| Wagner tuba | 1302 | 28 | 23 | 29 | 39 to 68 | 54 | 17 | 48 |
| trumpet | 2001 | 24 | 52 | 19 | 58 to 80 | 37 | 16 | 0 (three: 28) |
| bass trumpet | 1277 | 15 | 45 | 16 | 49 to 71 | 26 | 3 | 0 |
| tuba | 530 | 14 | 26 | 38 | 27 to 50 | 38 | 0 | 0 |
| contrabass trombone | 585 | 11 | 41 | 26 | 29 to 60 | 39 | 0 | 0 |

- **The order: horn, trombone, Wagner tuba, trumpet, the rest.** Horns are in all 15 pieces, and play almost three times what the trombones do.
- Loud and soft both: a tenth of the horns' time lies at -10.5 dB (pp) or under, a tenth at -1 (ff) or over.
- Muted or stopped brass is asked for twice (horns: 15 bars of the forest, five of the march), each played today by the open patch, softer. No reason for a sound of its own yet.
- A horn is hardly ever alone: for over half the time three or more different notes, and for a third two players on one note. So a horn must also be right **beside itself**: two of one key
  must differ as two players do.

## What is different from strings and reeds

1. **Colour goes with loudness**, far more than a clarinet's: the network hears loudness as a curve, and today's patch opens its low-pass by 0.055 octaves a dB. To be measured: dB of brightness for each dB of loudness, by key.
2. **The attack**: lips take some cycles to lock; a loud one spits, a low one is late. To be measured: `starts`.
3. **Slurs step over the instrument's own harmonics**: no slide, now and then a touched note between.
4. **Many at once**: copies of one player beat like a chorus effect. Different places in the players' map, chance, and tuning; to be measured as the strings' section was (`many.py`).

## The cheap way first: rule, written before any figure

As with the clarinet (`../instruments/proof.py`): the horn's takes at the player's own note times; **a** today's patch by the score's rules, **b** the patch moved by the player's own curves (the best
any performer could do), **b+eq** with one fixed filter (the best any better numbers could do at rest), **b+eq+n** with the measured noise laid on.

**Today's patch is enough, with a performer and better numbers, if b+eq+n holds all of:** colour in time at most 5.5 dB (two real takes of one tune by two players lie 4.1 to 5.5 apart, clarinet);
colour at rest at most 3 dB; each of the six noises within 3 dB; starts at most half of a's. Then no network. If it fails, a network, by the clarinet's recipe.

**Held out**, never tried on: the last song in the alphabet with both horn parts, and the one take of the other horn player.
