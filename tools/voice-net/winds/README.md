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

## Brightness breaks above key 90, and a mend (26.12, 20:18)

1100 single notes of eleven players (flute 4, oboe 3, piccolo 2, bassoon 2). What all our networks are told as *brightness*, the energy over 1500 Hz against what is under, jumps by 40 to 50 dB where the fundamental itself passes 1500 Hz:
a flute is -11 at keys 82 to 89 and +36 at 90 to 97. Above that it says nothing of the tone. It concerns the flute's upper fifth, the piccolo nearly always, the oboe's last notes, and by the same arithmetic a violin over key 90 (not measured).

**The mend**: the edge at 1500 Hz or two and a half times the fundamental, whichever is higher. Under key 77 nothing changes, so bassoon, horn, and nearly all singers keep their numbers. The flute then goes smoothly from -12 to -26, the piccolo from
-4 to -28; what key and loudness leave unexplained falls from 14 to 20 dB to 4 to 11 (flute), 11.4 to 8.3 (piccolo, one player; the other has nine notes). It has to be decided before the last round, for it changes an input of every network.

Brighter by so many dB for each dB louder, with the moving edge: flute about 0 (-0.7 to 0.15), piccolo 0.2, oboe about 0 (-0.9 to 0.2, players differ), bassoon 0.2 to 0.5. A wind does not open with loudness as a horn does (1.05).

## The bassoon has no music: can single notes teach one? (26.12, 20:28, written before it is run)

Looked once more. A symphony's movement with the bassoons on a track of their own (open, credit asked): two period bassoons, mostly on different notes, 0.8 minutes of one clear voice. An orchestra session given to the public domain: its two bassoon
microphones hear everybody, not a second of bassoon alone. A big collection of scores with recordings keeps programs out of its files: left alone; **a person could look there** for recorded studies. A set of single instruments behind a form (public domain,
a few bassoon parts) also needs a person. So: single notes only, 230 of two players, soft to loud.

**The test is made with a horn, whose true answer is known.** Everything is taught again as if no horn had ever been recorded playing music:

1. *Sound*: a network from the horns' single notes alone, as many steps. The kept song by its player's own curves, played with a single-note player's place; beside it horn-1 with that same place, which did hear music. Passable if starts are at most 0.39,
   movement at most 0.1 and "all" at most 0.5 dB over horn-1's, jumps as allowed.
2. *Movement*: the performer (LOUD, SHAPES) from the other brass's music and all single notes, the horn's music left out. The kept song and the canon's notes. Passable if no note of the song is a half-tone astray, the canon has at most 8 % over 0.3
   half-tones, and movement and starts are at most 0.2 over those of the performer that heard horns.

Both hold: the bassoon goes into the last round with single notes and the others' music. One fails: that half needs a real player, and the bassoon keeps today's patch there, or is asked for.

## The flute's breath in today's patch (26.12, 20:29)

It is not only too loud but in the wrong place: too much over 1.2 kHz, too little under. Seven settings tried on four learned pieces, the closest taken, then judged on the kept song (**a**, by the score; dB off the real player):

| breath | held 0.2-1.2, 1.2-3, 3-6 kHz | changes | starts | colour in time, at rest |
|---|---|---|---|---|
| today: level -24, centre 2500, q 0.6, onset -10 | -7.6, 17.5, 19.4 | -14.7, 9.4, 13.5 | 1.56 | 5.75, 3.87 |
| **level -21, centre 350, q 1.4, onset -3** (fall 0.06 as before) | 0.0, 4.9, 1.5 | -5.2, -1.2, -1.6 | 1.46 | 5.54, 4.14 |

Asked was 3 dB in each held band: one is still 2 over. Colour at rest loses 0.3 dB. One player, keys 73 to 86; higher and lower notes are not measured, nor is the piccolo, whose breath is built the same way.

### The movement's answer (26.12, 20:33): fails

One draw, one seed, by horn-1; beside it the performer that heard horn music:

| | asked | never heard it | heard it |
|---|---|---|---|
| the song: furthest note off, half-tones | under 0.5 | 0.45 | 0.37 |
| the canon: notes over 0.3 half-tones off | 8 % | 7.5 % (31 of 416) | 5.0 to 5.5 % |
| movement | at most 0.2 more | **1.08** | 0.76 |
| starts | at most 0.2 more | **0.81** | 0.34 |

Pitch can be had from others' music. How a note begins and is shaped cannot: its starts are no better than today's patch's (0.79). So that half needs a real bassoon player's music. The sound's half is still being taught.

### The sound's answer (26.12, 21:17): passable with one of the two players' places

The network taught 8.5 minutes of single horn notes and no music, 10,000 steps, one seed and draw, on the horn's kept song; beside it horn-1, which heard music, with the same place:

| | asked | place hV: notes only | hV: heard music | place hI: notes only | hI: heard music |
|---|---|---|---|---|---|
| starts | 0.39 | 0.35 | 0.32 | **0.47** | 0.49 |
| movement | 0.1 over the heard one's | 0.25 | 0.23 | 0.24 | 0.23 |
| "all", dB | 0.5 over the heard one's | 4.29 | 4.03 | 4.26 | 4.54 |
| jumps | 4.7 | 3 | 0 | **6** | 5 |

With hV all hold; with hI starts and jumps fail, and they fail there for the network that heard music too, so it is that player's few notes and not the missing music. The rule did not say whether both places must hold; read strictly, it fails.
What one does lose without music: the noise where notes change is up to 12 dB too low (hV, 1.2 to 3 kHz; 9 with music). Today's patch has "all" 10.46 and starts 0.79.

So for a bassoon: its **sound** can come from single notes, with the place chosen by such figures. Its **playing** cannot.

### If no music turns up (26.12, 20:37, decided for the last round)

The bassoon's sound comes from its own single notes; in the performer it is a kind of its own beside the clarinet and the horn, and its beginnings are taught from the single notes' real beginnings. It is judged against today's patch, not against a player.

### The edge and the gaps in the pitch (26.12, 22:26)

Where the pitch is not known the moving edge first fell back to 1500 Hz, inside high notes too. Steps of over 12 dB from one hundredth of a second to the next, inside the sounding notes of 16 takes of flute and piccolo: the old edge 63, the moving one with
the gaps 68, with the pitch carried straight across them 33. So `../curves/measure.py` carries it across. `anew.py` measures takes anew with it.
