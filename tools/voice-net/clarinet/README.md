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
