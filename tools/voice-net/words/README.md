# Sung words: score and phonetic signs in, singing out (#4391)

```
words.py songs/weia.txt OUT.wav --voice PLAIN.pt --performer RUN --shared SHARED
```

`PLAIN.pt`: a `plain` rung of `../singer`; `RUN`: a run of `../curves`; `SHARED`: `../FORMAT.md`. A score is a line
of notes with syllables (`signs.py`); the signs are `assets/data/sounds/ipa.toml`'s.

## Who rules where they meet

| | Vowels | Beside and on a consonant |
|---|---|---|
| Pitch | the performer; it leaves for a note where that note's consonants begin, so that it has come when the vowel does | the performer |
| Loudness, brightness | the performer, off each vowel's own usual in the lessons of the singers asked for | the same: the vowel's voice runs on underneath, and the table's losses are taken from its formants |
| Mouth | the hybrid, given the five vowels' shares over time; a vowel glides to the next by `glide`, or under the consonants between | bent from the hybrid's formants towards the consonant's place by its locus equation, and let go; the places are moved by how much shorter this throat is than the table's |
| Hiss, burst, h, nose, beats | none | the table. A hiss stands as many dB from the vowel beside it as it did from the voices it was set beside |
| Pulse, breath, dips | the hybrid | the hybrid; an open glottis takes the voice away |

The time is the table's: the vowel is on the beat, and what stands before it takes at most half of the vowel before.
When there is too little, all but the stops shrink to a half first. Two consonants of one place are one, half as long
again.

## How words end and join, as trained singers do it

Each number stands beside its rule in `signs.py` and `mouth.py`, and was measured with the tools below.

- The voice softens for 90 ms before the folds part, is a few dB down as the last consonant begins, and gone 30 ms in.
- A breath's last hum is twice as long as another, a last hiss 1.3 times; part of it lies in the rest.
- A last t, k, p is silence, a tick 20 to 25 dB under the vowel, and a breath that falls 230 dB a second.
- The pitch steps down as a consonant begins, up when half of it is over, and sags in b, d, ɡ, and a little in ɹ.

## Measuring

| | |
|---|---|
| `align.py` | labels for songs whose text is known, by a small net taught with hand-labelled singing |
| `ends.py`, `steps.py`, `colour.py` | the end of a word; the pitch through a consonant; its bands and course: sung ones, and ours |
| `lengths.py` | whether the length of a consonant can be told from more than the table. On a song unseen a net is no better than the table (72 to 80 % off, 73); on singers unseen it seems to be (39 %), since it knows the three songs by heart |
| `touch.py` | whether the hybrid can learn more at consonants than the rules say: real passages sung again, a song kept back. It cannot: a small net gained 0.2 to -0.2 dB of 6 to 7, a constant for each sound 0.0 to 0.2 |
| `vowels.py` | which mixture of the five vowels a sung vowel is: fitted on half of the singers, judged on the others. Only that of "row" was wrong: it is oʊ, not əʊ |
| `hears.py` | how many words a speech recogniser makes out in sung sentences: `trials.txt` to tune on, `sentences.txt` only to check. English and German, mean of three seeds: 63 and 57 % in the first round, 85 and 84 % now |
| `sure.py` | how probable the same recogniser finds the words that were sung: one table against another, sentence by sentence. Steadier than counting words (a known worse k: -0.62 ± 0.18; seeds differ by 0.15). `soft.txt`: sentences full of s, ʃ, z, h, w, v, l, m, n, to tune on |

`--louder 25.84` asks the hybrid for more than it ever learned, as all samples before 2026-12-26, 01:40, did by a fault;
it sounds like full force, and is what was judged good.
