# Flute, oboe, English horn, bassoon: the first look (part of #4393)

What our scores ask, minutes of notes (all fourteen pieces): bassoon 63, clarinet 50, oboe 41, flute 33, bass clarinet 16, English horn 12, piccolo 6. Half of the oboe's, English horn's, and flute's notes last under 0.13 s (piccolo: 88 %);
two thirds are joined. Keys, nine tenths of the time: bassoon 39 to 63 (lowest 34), oboe 65 to 81, flute 70 to 91, English horn 59 to 73. A fifth of the flute's and bassoon's time two or three play one line.

## The rule, written before any figure (26.12, 20:03)

As for the horn (`../brass/README.md`), by its tools (`../brass/brass.py`): **a** today's patch by the score, **b** the patch by the player's own curves, **b+one+n** the same through one filter for the instrument and the measured noise.
Flute, oboe, and English horn: ten chorale parts of one player each; the last song in the alphabet is kept out. The bassoon has single notes only.

**Today's patch with a performer and better numbers would be enough if b+one+n holds, on the kept song, all of:** colour in time at most 5.5 dB, at rest at most 3; each of the six noises within 3 dB; starts at most half of a's. And on single notes soft to
loud, one filter for each collection: colour at rest at most 3 dB in each loudness. What fails goes to the network of the last round (#4413), with what held as its low setting.

## Its answer (26.12, 20:09): all three fail, so the network

The kept song, b+one+n (a in brackets):

| | asked | flute | oboe | English horn |
|---|---|---|---|---|
| colour in time, dB | 5.5 | **5.60** (5.75) | 5.28 (6.61) | 5.16 (6.76) |
| colour at rest | 3 | 2.85 (3.87) | 2.57 (7.25) | 2.86 (8.72) |
| noise, held notes, three bands | within 3 | -1.6 **18.9 16.8** | -0.3 -0.7 -1.0 | **-7.4 -3.6 -5.5** |
| noise, changes | within 3 | **-9.2 10.1 12.1** | **-7.2 -7.0 -6.3** | **-11.3 -11.6 -10.5** |
| starts | half of a's | 0.25 (1.56) | 0.75 (4.64) | 0.44 (3.39) |

- The **flute**: the tone is close already, but today's patch blows: 17 to 19 dB more breath over 1.2 kHz than the player. That one number can be mended in the patch at once, for the low setting.
- **Oboe** and **English horn**: right in tone through one filter, like the horn; starts pass with a player's curves; the noise where notes change is missing, 6 to 12 dB.
- The **bassoon** is not judged: no music, and its single notes (three collections) were not run, since the others have settled the way. It has the most to play of all winds, and its performer will have to learn how a phrase goes from the others.
- Single notes soft to loud were not run either, for the same reason: the rule's second half is **untested**, not held.

One player for each in the chorales, all at one loudness, keys 73 to 86 (flute), 59 to 74 (oboe), 55 to 69 (English horn): narrower than what our scores ask. The lessons need the single notes, and the shapes of `../brass/teach.py` (SHAPES) for quick notes.

