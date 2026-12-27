# What the networks are told (version 1)

One list for all performers (score in, curves out) and one for all sound networks (curves in, sound out): singers, strings, winds, brass. The order is fixed. A weights file holds the
list's version and how many inputs of each block it has. What comes later is appended, and older weights are given only as many as they have. Nothing is kept free. What a kind of player does not have
is 0 in training and playing. Unknown is 0 with its *known* flag 0, and one lesson in five is taught so (the singers' performer: one in two).

## The performer

Per step of 20 ms, the note at a step being the one that began last. Block 1, given once a note; who reads the piece fills in the neighbours:

| | input | unit, range | in a recording | in the score | nothing said |
|---|---|---|---|---|---|
| 0 | today's: key, time in the note, lengths, two notes ahead and one behind, time in the breath; what sounds (vowel of the breath, or instrument), manner | as `phrases.knows` | notes | notes | - |
| 1 | loudness | dB / 8, −12 to 12 | the note's upper quarter of tenths of a second, over what this player usually has *at this key* (strings: over the breath's middle; the two violinists' usual goes by under 2 dB from key 62 up, 2 to 4 softer on the low G) | the upper quarter of what is written under the note (dynamic, accent, sfz, its hairpin all through; up to 0.3 s the loudest moment), over mezzo-forte | 0 |
| 2 | loudness known | 0, 1 | 1 | 1 | 0 |
| 3 | rise | dB / 8, notes of 1 s and more | last third less first third | the hairpin under the note | 0 |
| 4 | swing | dB / 8, notes of 1 s and more | range of the slow course | by the player: section 5, soloist 10 | 0 |
| 5 | rise and swing known | 0, 1 | long notes | long notes | 0 |
| 6-8 | loudness of the note before, the next, the one after | dB / 8 | as 1 | as 1; the note's own at a phrase's ends | 0 |
| 9 | slurred into the next | 0, 1 | the level dips by under 4 dB at the change; singers: the same syllable goes on | `slur` | 0 |
| 10 | cut short | 0, 1 | the recording's label where there is one; else under 0.2 s and a rest after it | `staccato`, `wedge` | 0 |
| 11 | how it begins | −0.5 soft to 0.5 hard | rise of the level within 60 ms, 24 dB is hard | `accent`, `sfz`, `wedge` 0.5 | 0 |
| 12 | 9 to 11 known | 0, 1 | 1 | 1 | 0 |

Singers alone, after these, first what is given once a breath: 13-14 rest before and after the breath (s / 2, 2 at most), 15 rests known. How much of its vibrato a voice keeps in a trio or a choir is no input but a cue, laid on the performer's breath (`curves/together.toml`).
**The singers' performer taught on 27 December (not in use: it missed its bar, `singer/README.md`) has rows 3 to 5 otherwise** (strings, winds, and brass keep them as above). A hairpin under a note of 1 s and more is laid on, a straight
line from the note's beginning to its end (`marks.line`), and row 5 is 1 there, so that the network does not swell as well; its size is not told. With none printed row 5 is 0 and the singer's own rise comes from the network. Rows 3 and 4 are always 0. Row 1 stays the
upper quarter of all that is written under the note, its hairpin with it.
Then block 2, given as curves, a row a step (`seconds`: the two numbers of `phrases.knows`; in a recording aligned words, in the score the syllable's signs):

| | input | unit | nothing said |
|---|---|---|---|
| 1-5, 6-10 | the vowel sounding, the next one: ah eh ee oh ooh | shares | 0 |
| 11-12, 13-14 | time to the next vowel's beginning, since the last one's end | `seconds` | 0 |
| 15-17 | mouth at a consonant: narrow with voice; shut or hissing with voice; voiceless | 0, 1 | 0, open |
| 18 | 1 to 17 known | 0, 1 | 0 |

Left out: a syllable's weight (the recordings have too few words to teach it, though the score now gives it); stopped notes and flutter tongue (no recording of either). A mute is no input: a muted instrument is a player's place of its own in the sound network, for there are single notes only, of one player each, and no
music a performer could learn it from. So no mute can be put on another player, and strings have none.

Of an ornament written out, only the first step has the accent and only the last the staccato; inside it all are slurred.

**Loudness is not only told, it is taken away.** The lessons' curves are less the notes' loudness and the treble that goes with it, so that every note lies at 3.0 dB; playing adds the written loudness back, one number over a note, straight to the next one's over 0.12 s. These numbers belong to a player
and stand in its data beside the weights, with its place and usual loudness. The treble's slope, dB brighter a dB louder: violin −0.3, horn 1.05, trombone 1.0, trumpet 0.25, tuba 0.4, clarinet 0.3, bassoon 0.3, piccolo 0.2, flute 0, oboe 0 (weak), English horn 0 (a guess).

## The sound network

100 frames a second, each input a curve.

| | input | unit | in a recording | from | nothing said |
|---|---|---|---|---|---|
| 0 | today's: pitch, level, brightness, five vowels, voiced or not, player | as now | | the performer | |
| 1 | breath in the voice | dB over the singer's usual, −10 to 15, / 8 | noise between partials | a cue | 0 |

More vowels are left out: their trial failed. *How a note begins* is not on it: with the real curves the network's noise at 120 changes of a cello follows the real one (0.96, 0.91, 0.86 in three bands over 1.2 kHz) and is 0.6 to 1.7 dB short. The curves say it already.

**Brightness is measured anew:** energy over `max(1500 Hz, 2.5 x fundamental)` against energy under it. With 1500 Hz alone a violin's number jumps by 27 dB between keys 88 and 91, a flute's by 40 to 50,
where the fundamental itself passes the edge. Below key 77 nothing changes. It touches every performer and sound network that goes higher, both taught together.
It has one home, `curves/measure.py`: `level_and_bright(x, key)` with the pitch curve, frame by frame; without `key` it gives the old number, bit for bit within rounding. Where the pitch is nan the edge goes from the last one straight to the next. The sound networks' lessons have the same in `singer/material.py`, `curves(x, f0)`.

**A solo's phrasing** is written in the score, as marks and lanes: real soloists' notes differ by 4 dB within one mark, the performer's by 1.3.

## Open

- 9 to 12 were tried on the strings and are 0 for them (`instruments/README.md`): the Ride's strokes were not mended, tremolos and vibrato got worse. They keep their place for players whose recordings have the labels; each tries them against 0 before relying on them.
- The time to the next note's beginning was tried too and is no row: the Ride 75 % against 74 without it.
- Brightness usual at each key, taken away like loudness: proposed for brass, untested.
- A step of 20 ms stays: 40 to 50 ms notes lose under 10 % by it, and 10 ms would double the cost. If the clarinet's quick notes fail in the last round, it is looked at again.
- More vowels for the sound network: appended if a later lesson works. The clearer vowels stay a small function beside it.
- No input of the singers' own has been tried in training.
