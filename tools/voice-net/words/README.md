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
A breath that begins or ends without voice has no voice before or after it.
