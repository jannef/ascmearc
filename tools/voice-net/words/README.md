# Sung words: score and phonetic signs in, singing out (#4391)

```
words.py songs/weia.txt OUT.wav --voice PLAIN.pt --performer RUN --shared SHARED
```

`PLAIN.pt`: a `plain` rung of `../singer`; `RUN`: a run of `../curves`; `SHARED`: `../FORMAT.md`. A score is a line
of notes with syllables (`signs.py`); the signs are `assets/data/sounds/ipa.toml`'s.

## Spelling English in sounds

**The r after a vowel is written, `ɹ`** (the owner, 2026-12-26, by ear: "english with r"): her `hɜɹ`, bird `bɜɹd`, door `dɔɹ`, before `bɪ fɔɹ`, are `ɑɹ`, heart `hɑɹt`, there `ðɛɹ`, our `aʊ̯ɹ`, fire `faɪ̯ɹ`; and in the weak
syllable, over `oʊ̯ vəɹ`, silver `sɪl vəɹ`, under `ʌn dəɹ`. `ʰ` stands where a stop is breathed: before a stressed vowel, not after s. German keeps its own r's (`r`, `ɐ`) as they are.
The lists of test sentences (`*.txt` here) were sung without this r and stay so, for their figures to hold: do not copy a spelling from them. `songs/` has it.

## Who rules where they meet

| | Vowels | Beside and on a consonant |
|---|---|---|
| Pitch | the performer; it leaves for a note 0.3 into the time of that note's consonants if it falls, 0.7 if it rises, so that it has come when the vowel does | the performer |
| Loudness, brightness | the performer, off each vowel's own usual in the lessons of the singers asked for | the same: the vowel's voice runs on underneath, and the table's losses are taken from its formants |
| Mouth | the hybrid, given the five vowels' shares over time; a vowel glides to the next by `glide`, or under the consonants between | bent from the hybrid's formants towards the consonant's place by its locus equation, and let go; the places are moved by how much shorter this throat is than the table's |
| Hiss, burst, h, nose, beats | none | the table. A hiss stands as many dB from the vowel beside it as it did from the voices it was set beside |
| Pulse, breath, dips | the hybrid | the hybrid; an open glottis takes the voice away |

The time is the table's: the vowel is on the beat, and what stands before it takes at most `share` of the note before, 0.65.
When there is too little, all but the stops shrink to `least` of their length first, 0.8. Two consonants of one place are one, half as long
again.

## How words end and join, as trained singers do it

Each number stands beside its rule in `signs.py` and `mouth.py`, and was measured with the tools below.

- The voice softens for 90 ms before the folds part, is a few dB down as the last consonant begins, and gone 30 ms in.
- A breath's last hum is twice as long as another, a last hiss 1.3 times; part of it lies in the rest.
- A last t, k, p is silence, a tick 20 to 25 dB under the vowel, and a breath that falls 230 dB a second.
- The pitch is half way to the next note 50 to 60 ms before the vowel when it falls, 20 to 35 when it rises, on short notes as on long (19 singers, 681 steps), and sags in b, d, ɡ, and a
  little in ɹ. With the marks at 0.3 and 0.7 ours is at 57 and 51 (short, long), and at 20 and 36; before (0 and 0.5) at 90 and 77, and at 27 and 65. Words are neither clearer nor
  less clear for it (36 new sentences: English +0.01 ± 0.04 and -0.02 ± 0.06, German -0.02 ± 0.08 and 0.00 ± 0.08). One consonant takes 70 ms of a note under 0.25 s, 43 % of it, so ours take
  no more than real ones. `words.rs` still has the old marks.
- `loud -3` before a breath: how loud that breath alone is sung, in the dB of the game's dynamics, where a voice with no mark is at -4.8 (`UNMARKED` in `signs.py`; no line means that); the performer does it, brightness too.

## What was tried

The numbers are all in the game's `assets/data/sounds/ipa.toml`, which the tools read; `--trial TOML` lays a second table over it, for numbers not yet
heard. Three seeds; words a
recogniser makes out, and what it (Whisper) and a German recogniser that spells gain in log probability:

| | 16 German sentences, never tuned on | |
|---|---|---|
| the shared table | 57, 55, 49 % | |
| longer soft consonants, more room | 59, 54, 53 % | +0.12 ± 0.06, +0.10 ± 0.10 |
| and new l, w, m, h, f | 68, 67, 66 % | +0.39 ± 0.11, +0.34 ± 0.12 |

`sentences.txt`: English 91, 88, 82 % before, 96, 94, 85 % now; German 88, 81, 83 %, then 87, 88, 87 %.

The rows of l, w, m, h and ɹ came from `search_words.py`. On 20 English sentences never tuned on Whisper gained +0.26 ± 0.08
by them, over the timing. l and m lie 0.01 to 0.02 further from the sung ones than was allowed beforehand. The same search on θ ð f v n ŋ w b
gained +0.09 ± 0.05 on 24 others: less than the two standard errors asked for, so none of those rows is here.

What did not help German: vowels as 41 women read them; more lip in ü (the two judges disagree); the ten vowels'
mixtures searched together; ç and x as read; louder b and ɡ; a shorter s in ts. Real readers moved to this pitch and
pace are far clearer (-1.0 and -0.9 against our -2.0 and -2.1), so neither is the excuse. Worst heard: ɡ, b, r after a
vowel, m, ö.

**The r: a roll and a tap, tried together, failed.** Trained singers do not beat one r everywhere: before a vowel, at a word's beginning or
after a consonant, two to four times, 27 a second; between vowels, before a consonant, and last mostly once, at times
not at all. Each gap is some 10 dB deep and 16 ms wide. No clear tie to the note's length was found. The table's r beats
twice everywhere, 25 a second, its gaps 10 ms wide. A roll and a tap set by those measures failed on 24 fresh sentences
(`german_r.txt`): the letters r lost 0.41 [0.11, 0.72] in log probability, the sentences neither gained nor lost. By
place, seen only afterwards: heard more often before a vowel (62 to 76 %, 68 to 81 %), less at a syllable's end (41 to
24 %, 38 to 31 %).

**The roll alone is here**: `rː`, before a stressed vowel, at a word's beginning and after a consonant. On 40 other sentences
(`german_r_roll.txt`, used once) its letters gained 0.39 [0.21, 0.58], the sentences 0.11 [0.05, 0.20] with the speller and
0.06 [-0.01, 0.12] with Whisper.

**An r at a syllable's end stays as it was.** Singers mostly tap it once; the voice goes on for some 30 ms before a consonant and 56 ms
at a breath's end, 3 to 4 dB down, and after o and u the vowel bends towards 1600 Hz from 0.1 s ahead. Made so, its letters lost 1.50
[1.11, 1.92] and the sentences 0.33 and 0.26 on 40 more sentences (`german_r_end.txt`, used once). Which part did the harm is not known.

**The searched consonants, tested once more on the free voice.** `final_en.txt` (60 sentences) and `final_de.txt` (40), used once; three
singers, one draw each; Whisper's log probability of the true words. The rows of l, ɹ, w, m and h against those before them: +0.28 ± 0.04 in
English. Those of θ, ð, v, n, ŋ, b and once more w, which had missed by a hair on 24 sentences: +0.12 ± 0.02 in English, +0.05 ± 0.03 in
German, better in each singer; so they are here now. f stays as it was: the one the search found lost in German.

**A lone piece of voice is heard as a stutter.** On a sixteenth ("Dünste zu") the consonants leave a weak vowel 50 ms between two silences.
`stutter.py` finds such pieces; trained singers' unaccompanied songs have 5 in 39 minutes, with holes of 25 ms and under 30 dB. Making all
consonants beside a short syllable quicker cured it and cost the words 0.21 ± 0.07 (Whisper) and 0.40 ± 0.11 (letters) on quick lines, so it is not here.
Three gentler ways, on the same 24 lines (Whisper, letters): the vowel keeps 90 ms, cured, -0.20 and -0.20; only the closures shorter, cured in four draws of
six, +0.02 and -0.02; no closure deeper than 27 dB, -0.17 and +0.02. None is here.
What is here (`weak_stop`) is how 87 readers say such a t: closure 59 ms, 34 dB deep, the voice back 7 ms after the burst. On 24 fresh
lines, quick -0.04 ± 0.07 and +0.11 ± 0.10; at an even 0.45 s a syllable -0.27 ± 0.11 and -0.07 ± 0.08, so it fades out by there. That
limit was set after seeing the result.
**A hiss does not shout with its vowel.** Sung (one man, 600 of each), an s grows 0.27 dB with a dB of its vowel, z 0.47, f 0.55, ʃ 0.67; ours
1 dB. A row's `follows = [share, middle]` says so, `middle` the vowels' usual loudness (-27 dB), and `ends` how long a hiss takes to fall.
**An h is dark.** Between 2.5 and 3.5 kHz a sung one lies 14 dB under its vowel; ours went through the singer's formant whole and lay up to
11 dB over it, the loudest noise of a line. The rows for s, z, ʃ, f, ç, x, and h that mend all this cost no words (+0.03 ± 0.02 at most, on
the 24 lines), and the owner chose them.

**The ɹ, measured once more without the aligner's labels** ("merrily" in the round, 15 singers): 80 ms long, middle half 70 to 90, and 3.9 dB softer
than its vowels (1.9 to 5.2). Ours 100 ms and 2.6 dB, on notes a tenth longer. Not plainly off, and the row won on clear words: it stays. But over
2.3 kHz ours dips by 32 dB where theirs dips by 11 (9 to 14).

**Consonants in quick notes: `share` stays 0.65** (27 December). Do not try it again without better labels of notes under 0.25 s. 1,296 groups of consonants between two vowels
by 19 trained singers, learning part only; the share of the note under consonants:

| the table's lengths / the note | sung | ours |
|---|---|---|
| 0.2-0.3 | 0.27 | 0.25 |
| 0.3-0.4 | 0.38 | 0.35 |
| 0.4-0.5 | 0.44 | 0.45 |
| 0.5-0.6 | 0.48 | 0.54 |
| 0.6-0.7 | 0.47 | 0.65 |

- Theirs level off near 0.48, but few places in three songs say so: one song 0.58, another 0.32. And `align.py` gives no vowel under 80 ms, so in a note of 0.16 s it can find no
  more than half under consonants, whatever was sung. The only labels by hand there, one man's 34 notes of 0.12 to 0.2 s, say 0.61.
- Sung with other shares (four singers of a scene and a fifth voice, alone; 578 crowded notes for the dB, 78 German phrases for the words):

| `share` | a note's mean under its loudest moment | against its neighbours | Whisper | the recogniser that spells |
|---|---|---|---|---|
| 0.65 | -3.3 dB | -4.6 dB | | |
| 0.56 | -3.1 | -4.0 | +0.02 ± 0.02 | -0.06 ± 0.03 |
| 0.48 | -2.8 | -4.0 | -0.07 ± 0.03 | -0.15 ± 0.05 |
| 0.40 | -2.5 | -3.5 | -0.14 ± 0.04 | -0.26 ± 0.06 |
| trained singers | -2.8 | about -3 | | |

- So as deep as real ones costs words. Most of what a quick note at a breath's beginning lacks is the performer's: 8 to 9 dB of 16 to 18 in the worst place.
- Compare with the performance held still. Another share moves the notes by some milliseconds, the performer draws anew, and one word came out 5 to 7 dB louder by that alone.

## Measuring

| | |
|---|---|
| `align.py` | labels for songs whose text is known, by a small net taught with hand-labelled singing. **Not for r:** in a held vowel two nets put it 0.8 to 1 s off, both alike. The other sounds where two nets agree do stand where a sound is (92 to 100 %; l in English 74 %, ɹ doubtful) |
| `laid.py` | writes this layout's numbers for the phrases of the game's own test (`crates/ascmearc-music/src/laid.toml`): run it when a rule here changes that the game is to follow |
| `ends.py`, `steps.py`, `colour.py` | the end of a word; the pitch through a consonant; its bands and course: sung ones, and ours |
| `beats.py` | how often, how fast, how deep, and how wide a tongue-tip r beats |
| `lengths.py` | whether the length of a consonant can be told from more than the table. On a song unseen a net is no better than the table (72 to 80 % off, 73); on singers unseen it seems to be (39 %), since it knows the three songs by heart |
| `touch.py` | whether the hybrid can learn more at consonants than the rules say: real passages sung again, a song kept back. It cannot: a small net gained 0.2 to -0.2 dB of 6 to 7, a constant for each sound 0.0 to 0.2 |
| `vowels.py` | which mixture of the five vowels a sung vowel is: fitted on half of the singers, judged on the others. Only that of "row" was wrong: it is oʊ, not əʊ |
| `hears.py` | how many words a speech recogniser makes out in sung sentences: `trials.txt` to tune on, `sentences.txt` only to check; `german_trials.txt` and `german.txt` the same for German alone (the second is used once: write new ones next time). English and German, mean of three seeds: 63 and 57 % in the first round, 85 and 84 % now |
| `sure.py` | how probable the same recogniser finds the words that were sung: one table against another, sentence by sentence. Steadier than counting words (a known worse k: -0.62 ± 0.18; seeds differ by 0.15). `soft.txt`: sentences full of s, ʃ, z, h, w, v, l, m, n, to tune on |
| `sure2.py`, `letters.py` | the same by another family of recogniser, wav2vec 2.0, which spells and knows no words by heart: "Row, row" by real women -0.24, by ours before the trial rows -2.1. And which letters it hears |
| `sung.py`, `sung_songs.py`, `near.py` | how far a consonant is from sung ones. It hardly knows θ from ð or n from ŋ, and has no sung ɡ |
| `search_words.py`, `search_vowel.py`, `agree.py` | consonants' numbers, or a vowel's mixture, searched on how clearly their own letters are heard, and held near the sung ones; what three seeds agree on. `tune_soft.txt`, `tune_rest.txt`: to tune on. `english.txt` has judged once, its first 20 lines and its last 24: write new ones next time |

`--louder 25.84` asks the hybrid for more than it ever learned, as all samples before 2026-12-26, 01:40, did by a fault;
it sounds like full force, and is what was judged good.

## Vowels from real sung words, for the free voice (2026-12-26 11:20, before any training)

`free` knew five vowels, sung on scales, and had to fade one spectrum into another for all others. `../singer/said.py` gives it thirteen more
inputs (ɑ æ ʌ ɔ ə ɛ ɪ i ʊ u e o a), each beginning as the table's mixture, and lets it learn them from sung words: about three hours of one speaker's
sung syllables, labelled by hand, and the songs of the same singers as before, labelled by `align.py`. Only the vowels are heard; the consonants
stay as `sung_words.py` makes them. ɜ, y, ø, ʏ, œ, ɐ have no lessons and stay mixtures.

*Test.* From `free-e5` at 20,000 steps, 8,000 more, seed 1: `free-w1` with 3 songs and 2 of the one speaker's excerpts in each batch of 16, `free-w0` the same without (`--without`). One run of each, no
choice between checkpoints. 36 new sentences (`untouched.txt`, 24 English, 12 German), three seeds, the seven women's blend, the trial table. Judged by
Whisper's log probability of the true words and by the letter recognisers', a sentence's mean over the seeds. **The words are clearer if in English `free-w1` lies over
`free-w0` by more than two standard errors with both judges**, in German is not under it by more than two with either, and the old lessons' validation distance is no more
than 0.02 above `free-w0`'s. 

*Amended 11:20, still before any training.* The one speaker has places of his own among the singers and is in no voice we sing with. His share is an eighth, where one of twenty singers has a
twentieth: he alone sings ɑ æ ʌ ə ɔ ɪ ʊ as such. So the yes needs besides: the other singers' bands (0.2 dB), noise (3 dB, or no farther from the real than `free-w0`'s) and jumps (at most twice
the real, or no more than `free-w0`'s) as the four conditions ask; and on the five old vowels the women's blend has not moved from `free-w0` towards the man by more than a tenth of the way (the change's
share along the line between their bands). Both begin at `free-e4-rest` and not at `free-e5`, which came out worse (too much noise over 6 kHz); as that one they learn
without the guard, and no takes are kept back beyond the split's own. If the gain lies between two and three standard errors, both are trained again with seed 2, and both seeds must show it.

**Result (13:25): no.** `free-w1` over `free-w0`, log probability: English +0.003 ± 0.078 (Whisper) and +0.032 ± 0.098 (letters), German -0.156 ± 0.098 and -0.048 ± 0.137. It fails besides on
the drift: the women's old vowels moved 18 % of the way to the one speaker (10 allowed), and their bands are 1.51 dB off, against 1.24 without words. Movement and jumps hold, and noise is no
farther off than `free-w0`'s. By training's own distance it did learn (sung words 2.77 to 0.84); that did not make a word clearer. So real vowels were not what `free` lacked, or not in this way.
`free-e4-rest` stays.

What may have been in the way, for whoever tries again (found by others while it ran): of the songs' 24.5 minutes of vowels an estimated 10 to 19 % bear a wrong name (`align.py` puts an r in a held note most
of a second off, and two nets make the same mistake: do not trust their agreement there); between the heard vowels the network was given the real dips of level and voice, which no curve of ours has;
ɑ æ ʊ u ɪ came from one speaker alone, and the new inputs never heard the held notes of the others.

## Where the free voice loses words, and a cure (26 December, 14:40)

Real singers, unaccompanied, are written down whole by Whisper: 11 women, actors, on two plain sentences (132 takes) 100 % of the words, 15 trained singers on "Row, row" 98.5 %. `free` on the actors' tune and
their own lengths of note: 75 ± 7 % as we wrote the words, **99 ± 1 % with the r after vowels ("are", "door") that they sing** (log probability -1.49, theirs -1.50). By letters a gap stays: 84 % against 96 %,
-0.77 ± 0.09 against -0.38, most of it in "ds" and "gs" ("kings" for "kids"). (No German to compare.)

`free` against `plain` with today's tools, 36 sentences, three seeds: English 79 against 89 % of the words, but **German 85 against 73**. One part swapped at a time, share of the English gap closed
(Whisper / letters, log probability): plain's consonants, joined in 20 ms, 0 and 47 %; breath 12 dB down in the vowels, nothing; peaks as sharp as plain's, 9 and -11 %; glides twice as quick 39 and 7 %, slower
worse; **plain's colour in the vowels 98 and 129 %**. It lies above 1.1 kHz and in the vowels between the five that `free` learned. But all of it takes from `free` what it does better in German (-0.22 ± 0.06).

**Half of it does both** (criteria before; chosen from five ways of taking a part): English +0.20 ± 0.07 and +0.34 ± 0.06, German -0.04 ± 0.03 and +0.07 ± 0.05; on 18 other sentences English +0.12 ± 0.04 and
+0.24 ± 0.06, German +0.06 ± 0.03 and +0.06 ± 0.07. That is: both mouths sing the vowel, the difference of their spectra (partial by partial to 5.5 kHz, smoothed over 11 frames, without its middle) is halved and laid on
`free`. **The owner chose it by ear** ("sounds less like paralyzed lips"): it is on in `sung_words.py` (`[colour]` in `../singer/singers.toml`, `--colour 0` for none). It is computed now from the two mouths' numbers and no
longer measured on two sounds, so it holds for low voices too, and each frame stays as loud as `free` sang it. For the three maids and for Wotan they found it better as well. Its words, on the 36 sentences and today's consonants (Whisper / letters): sopranos English
+0.21 ± 0.07 and +0.35 ± 0.07, German -0.07 ± 0.03 and +0.08 ± 0.05; three men together English +0.08 ± 0.04 and +0.15 ± 0.04, German +0.05 ± 0.06 and +0.03 ± 0.06. It adds no leap and gives the limiter nothing to do.
The maids' scene with all they have chosen is the reference: `../scenes/rheingold.toml` and `rheingold.py` make the same file again, sample for sample.

**The r after a vowel** (rule before the run): 23 English lines, `free`, three seeds, with it against without: Whisper +0.33 ± 0.10, letters +0.15 ± 0.09, words 86 for 76 %. The recognisers learned mostly from
Americans, but the owner chose it by ear too: it is the rule ("Spelling English in sounds").

**Which part of the sound parts us from a real one?** 54 pairs, a real take and ours on the same words, laid on each other sound by sound; consonants, the 50 ms beside them, vowels' colour, pitch, timing and loudness
swapped one at a time. It cannot be told so: every part of either voice spoils the other, the real one's in ours too, so what is heard is the joining. By eye, then measured: between "d" and "z" our mouth opens for a moment
(700 to 2500 Hz: -23 dB; a hand-labelled singer, 286 cases: -35), "g" has a burst of its own before "z" (-16 for -41), and z's voice is 9 dB too strong. Mended, first the opening, then all three, it lies
on that singer's course, and **words are no clearer** (24 new lines full of clusters: English -0.07 ± 0.05 and -0.04 ± 0.03, then -0.11 ± 0.06 and -0.09 ± 0.04). So nothing was changed.

## Does the mouth move enough? (26.12, 17:29, before anything is measured)

A listener on a trial in Finnish: "the jaw was not moving at all"; earlier on English: "paralyzed lips".

**1. Do our vowels in words lie closer together than real singers'?**

- **Material:** the learned singers' songs with words, the vowels two labellings put at the same place (0.04 s), 18 singers, at the pitch they are sung. Ours sings the same takes: the same singer's place, pitch, loudness, and brightness, once each step of the way.
- **The span:** each vowel's middle spectrum in 28 bands without its loudness, its mean by singer and vowel; the span is the root of the mean square distance of the vowels' means from their own middle (dB a band). This holds at any pitch. Beside it, below key 60, the first two formants in hertz.
  y, æ, ø are in none of these songs: their places are held against published ones, and nothing is said of them before that.
- **Too little** if ours over real is at most 0.85 and surely under 1 (2 standard errors, the singer the unit). Where it is lost is read off the steps: the network on the words' vowels without glides, the plain mouth's half, the glides and consonants (vowels under 0.25 s against over 0.4 s).
- **Loudness by vowel:** how much louder real open vowels are than closed ones in words, against ours.
- **A rule, if there is too little,** set on these takes alone, once: each vowel moved away from the middle by what the span lacks. It holds if (1) the span comes within 0.1 of the real; (2) on sentences not used for it, English and German, neither recogniser is worse by 2 standard errors; (3) no leaps: the 99.9th hundredth
  of the change in 30 ms, in loudness and seven bands, at most 1 dB over today's.

**2. The lengths of Finnish** were to be asked too, and are not: the songs to sing are stage German (told 17:30, nothing measured). So the question is German's: long and short a, e, ɛ, i, o, u, ö, ü, ä, and the weak ə. Recognisers judge German alone, and English must not lose.

Then one German pair for the ear; the owner's chosen scene stays the reference.

**The answer (26.12, 17:38): the vowels do not lie too close together.** 1178 vowels a, e, i, o of 19 singers, real over ours, span in dB a band: real 4.34, ours in words 4.71, **1.08 ± 0.02**; with ɛ and ə 1.06 ± 0.02; in long vowels 1.02 ± 0.02, in short ones 1.21 ± 0.06: real singers move *less* in short
notes than ours. With the tool's own loudness and brightness for each vowel 1.11 ± 0.03. Real open vowels are 1 to 3 dB louder than i, ours 2. So nothing is stretched. Weakest of the measured: ɛ, 0.71 to 0.85 of its real distance along the real direction, and ə.

**But ö, ü, and ə have hardly a second resonance.** No learned singer sings them, so they were held against published German places (24 readers' corpora, both sexes; the five taught vowels carry one mouth over to the other). The plain mouth's ø, œ, y, ʏ stand where they should within 0.1 to 1 Bark. The free voice, given a front and a back
vowel at once, fades one spectrum into the other: neither's second resonance is left, and none stands between. How far it stands over the valley below it, dB, men / women:

| | i | e | ø | œ | y | ʏ | ə |
|---|---|---|---|---|---|---|---|
| plain | 33 / 25 | 30 / 24 | 21 / 15 | 21 / 17 | 25 / 18 | 24 / 18 | 14 / 8 |
| free | 34 / 20 | 18 / 23 | 1 / 0 | -1 / 4 | 13 / 4 | 6 / 5 | -5 / 0 |
| today, half of plain's colour | 31 / 21 | 21 / 22 | 5 / 7 | 4 / 8 | 14 / 9 | 13 / 9 | 1 / 4 |

**One rule by number, written before it is sung:** where a front and a back taught vowel are mixed the share of plain's colour rises from half to all, by how even the mixture is (`mixed`); all other vowels stay as the owner chose them. An earlier trial gave *all* in-between vowels the whole of it and nothing to the rest, and cost German 0.21; this one leaves ɪ, ɛ, ʊ, ɔ alone.
It holds if (1) the second resonance of ø, œ, y, ʏ stands at least three quarters as high as plain's; (2) on 52 German lines (`final_de.txt` and those of `untouched.txt`) and the 24 English of `untouched.txt`, three seeds, neither recogniser is worse by 2 standard errors in either language, nor on the German lines that hold ö or ü taken alone;
(3) no leaps, as above. It is not set a second time.

**The rule sung (26.12, 18:04): two of three hold, the first by the women's voices only; the ear chose it, so `mixed` is 1.**

1. *The second resonance*, share of plain's height, women / men: ø 0.92 / **0.72**, œ 0.85 / **0.65**, y 0.88 / 0.86, ʏ 0.89 / 0.86 (0.75 asked). Before: 0.2 to 0.6. ə, not asked: 0.72 / 0.61, before 0.5 / 0.05.
2. *The recognisers*, log probability, three seeds, the line the unit: holds.

| | lines | Whisper | letters |
|---|---|---|---|
| German | 52 | -0.014 ± 0.009 | +0.033 ± 0.019 |
| of them with ö or ü | 9 | +0.013 ± 0.034 | **+0.141 ± 0.060** |
| English | 24 | -0.002 ± 0.016 | **+0.068 ± 0.023** |

   The 43 German lines without ö or ü, looked at afterwards: Whisper -0.020 ± 0.009, letters +0.010 ± 0.018. There only the ə differs.
3. *Leaps:* at most 0.26 dB more in any band. Holds.

For the ear: Flosshilde's lines from the reference scene ("hütet", "büßt", and nine ə), alone, `mixed` 0.5 against 1.

**The ends of breaths, and the breath of p, t, k (2026-12-26).** After a breath's last n, m, l, or r the voice takes 0.1 s to fade, and the
mouth had gone back to the vowel by then: "Bangen" ended in "nə", its middle band (0.6 to 3 kHz) up to 25 dB up again. The mouth now stays. After a last t or s
there was no such thing. The breath after p, t, k has a little hiss over 3.5 kHz. Log probability on the 24 lines seen before, two draws:

| | Whisper, quick | letters, quick | Whisper, even | letters, even |
|---|---|---|---|---|
| the mouth stays | +0.044 ± 0.022 | +0.023 ± 0.010 | +0.006 ± 0.005 | +0.005 ± 0.011 |
| and the breath's hiss | +0.013 ± 0.012 | +0.006 ± 0.013 | +0.011 ± 0.008 | -0.017 ± 0.022 |

So the first helps a little and the second does no harm; no more is claimed for it.

## The clearer vowels, taught to the voice itself (2026-12-26, before any training; #4413)

**The question:** can the voice's network sing the clearer vowels by its own weights, so that the plain mouth beside it (`coloured` in
`../singer/sung_words.py`, `[colour]` in `singers.toml`) goes for vowels? It is to copy what the ear chose, not to better it: no word is expected to become
clearer. Real sung vowels were tried above and did not help; there is no sung German to learn from, and no ö or ü in what there is.

*Inputs.* Beside the five vowels of the old lessons a place for each vowel of the table that is a sound of its own: a e i o u ɛ ɔ ɪ ʊ ə ɐ e̯ y ʏ ø œ æ ʌ ɜ (ɑ is a).
Each begins as the table's mixture. The breath's place comes with it if the common list has one by then.

*Lessons.* Half of each batch the old real ones, with the five old places, unchanged. Half made by our own tools: today's voice with `coloured` at
`share` 0.5 and `mixed` 1, for every singer's place and the blends in use, held notes and glides from one vowel to another, over each voice's whole range. No recording is in them.

*Runs.* From `free-e4` at 20,000 steps, 8,000 more, seeds 1 to 3, one at a time. All are told, none is chosen by its result.

*Changed before any judging:* the first run was stopped after 4,500 steps. Its lesson compared the filters at every frequency, and between the partials, where no voice sounds, the
teacher's changes with every pitch: nobody can learn that. Now the partials alone are compared, and the breath by bands. The rate is 1e-3, falling over the last two fifths.

*It passes if all four hold*, the mean of the three seeds against today's tools (the plain mouth beside the voice):

1. **Words.** 40 new German and 24 new English lines, written before the first run and used once, by women and men: neither recogniser is worse by two standard errors in
   either language, the line the unit.
2. **Colour.** Each vowel, women and men, low, middle, and high: no more than 1 dB from today's in the mean over seven bands.
3. **The old voice.** On the real validation takes the distance is no more than 2 % over `free-e4`'s, and no singer's bands have moved towards the mean of all by more than a tenth of
   the way between.
4. **No leaps.** The 99.9th hundredth of the change over 30 ms, of the loudness and of each band, is no more than 1 dB over today's.

"küsst", "Paar", "Stern", "webendem" are sung and told, and decide nothing. If it fails, `coloured` stays as one small function. No second set of numbers is tried on the same lines.

**The answer (2026-12-26, 22:10): no, after one seed of three.** `coloured` stays, as one small function.

| Part | Seed 1 | |
|---|---|---|
| 1. words, German | Whisper +0.059 ± 0.047, letters **-0.241 ± 0.062** | fails |
| 1. words, English | -0.019 ± 0.045, -0.057 ± 0.047 | holds |
| 2. colour, 1 dB allowed | 78 of 120 places over it; the worst y, a low woman's, **4.62** | fails |
| 3. the old voice | +0.9 % (2 allowed); no singer moved more than 4 % (10 allowed) | holds |
| 4. leaps | at most 0.6 dB more (1 allowed) | holds |

Seeds 2 and 3 were planned and not run: the worst place is a mean of three distances, none under 0, so it cannot come under 4.62 / 3 = 1.54 dB. Whether the
words would have failed in the mean of three is not known. The lesson's own error hardly fell over the last 2,000 steps (1.40 to 1.38 dB; the old vowels' 0.34 to
0.26), while the rate fell too. Whether time, the lesson, or the network's form holds it there is not known. `clear.txt` is used up.

**Why did the lesson stay 1.4 dB off its own teacher?** (written before the run) The lists first. Both read the same pitch, loudness, brightness, vowel, and
singers' shares. The pupil is not told: the plain mouth's own places for the singers, which it must learn, and nothing else that varies.
Two looks. *Room:* the pupil's last numbers (80 for the mouth, 12 for the first partials, 2 for the pulse) are set straight to each frame of the teacher, with no
network before them; what is left is what its form cannot say. *Pull:* seed 1 again with the made lessons alone (`--alone`), all else the same. New vowels under 1.0 dB at
the end: the old lessons pull against them. Over 1.3: they do not, and it is the room, an input, or the way of teaching. Between: a part of each.

**The answer (26.12, 22:34): the form can say it; the middle of the network does not get there, and the old lessons are a small part of why.**

| | Vowels from the teacher's, dB | |
|---|---|---|
| the last numbers set by hand, no network before them | **0.01** | the form has room (one batch of 8; the second did not run, by a fault of the script) |
| made lessons alone | **1.22** | the old voice is forgotten meanwhile: 1.89 |
| made and real lessons, seed 1 | 1.38 | the old voice 0.26 |

By the rule, between 1.0 and 1.3: a part of each. The real lessons cost 0.16 dB; 1.2 dB stay without them, though nothing the teacher reads is kept from the pupil. So the seven layers of 144
numbers do not work it out in 8,000 steps; whether they are too narrow or taught too briefly is not known. One seed. *To change:* a middle twice as wide, on made lessons alone first, which costs
the game more for every voice; or longer teaching. The last round's lessons need no change by it.

## What the last round must reach beside this (#4413)

- From G5 up the voice is as loud as it is asked to be, with no `lift` from `[reach]`: the game has no such rule. Under F sharp 3 less breath and less chance stay data until lessons mend them.

## Where the sung scenes stand, for whoever goes on (27 December, 09:25; #4404)

**The branches.** `first-scene-4404` holds the sung scenes: the gold, Alberich, the Rhinemaidens, Valhalla, the bridge. It has `main` up to da88a7705 and stays off `main` until pieces
there may be sung: `cargo xtask music --check` refuses the five with "nobody sings in our pieces", and says nothing else against them. `farewell-4404` is Wotan's farewell; its gain and the lane
under Wotan are not done. `singers-told-4404` is #4480, a draft. `strings-told-4404` is the smaller version of it.

**Weak beginnings.** Today's performer begins a breath's quick notes 6 to 13 dB under its held one. The written loudness is laid on after the performance, so a cue on a note lifts that
note alone and draws nothing anew. Rules that held in three places:
- +6 dB on the first note; +3 on the other quick ones up to the held note, or +6 where they too are weak. Then back. +9 was too much.
- Judge it with the orchestra under the voice. Alone, a recogniser levels the loudness out and hears no gain.
- Over the orchestra Whisper is surer of the words at all three (0.4, 0.5, and 2.3 more). The recogniser of letters is not (none, 0.3 and 0.7 less). The owner has not heard them yet.
- Loge's bar 87 and "Nur wer der Minne" are not weak in the performer. A cue has nothing to lift there.

These cues are for this performer. With another one, measure the places again before keeping any of them.

**The singers' next performer.** Two seeds that were told the words, and one "ah" in their place, missed their bar for movement, on the validation takes too, so today's stays. What the
game has to tell such a one is in #4480 (marks from *mf*, the hairpin's flag, the rests) but for the 18 numbers of the words. `../live/game_file.py` writes a checkpoint as the game's
file. The game's performer agreed with `../curves/example.py`'s breath within 0.001 semitones and 0.007 dB, the numbers of the words taken from the example.

**#4480.** It waits for the strings' seeds 12 to 14. If they are kept, `strings-told-4404` has what they need: the upper quarter and the flag. It was cut down in a hurry: a test in
`section.rs` lacks the fields `upper` and `moves`, and nothing was run after that. If they are not kept, both branches go.

**Still to do**
1. The divided strings change Alberich's scene again soon (up to 3 dB softer in bars 98 to 317), and Valhalla's cellos in 74 to 90. Merge that, then measure how far the singers stand over the orchestra. In the gold
   the same change gave them 0.6 dB, and no gain had to move.
   Alberich's piece gain changes with it (-2.5 to -2.0): keep this branch's own, and check with it that bars 167 to 170 are not under -32 LUFS for over 8 s.
2. The artists' places (`gain` in artists.toml, how in its comment) are to be measured again after any new lessons.
3. The Farewell's gain and lane. `apart` 0.06 is to be judged by ear.

## Why quick syllables lose their words (28 December, 06:36; written before anything was heard)

*Asked by the coordinator; reading only, no teaching.* In the game's own voices a hoard's quick shouts come out with 59 % of the letters wrong, where longer notes give 25 to 36. **Material:** 24 phrases of the game's scenes, 20 of Alberich's and 4 of Freia's, most syllables 0.09 to 0.2 s,
each sung alone by the game's own code, four draws each. **Judges:** Whisper (letters wrong, a phrase at most 1, weighed by letters), and the speller (log probability a letter, and what it writes with no knowledge of words). The unit is the phrase, its mean over the draws; ± is the standard error over phrases of the paired difference.
**One thing changed at a time:** the words twice and three times as slow; the slow ones pressed together to the quick length afterwards, and the quick ones pulled apart to the slow one (that parts the judge's trouble with speed from the voice's); vowels with no glide between them; the plain mouth's colour
whole; consonants with more room (`share` 0.8), or with less, twice their length in the table, 6 dB louder; the performer's loudness held still, its pitch the written one, 8 dB down at the start of each syllable; an octave's third lower. And real readers of German at their own pace and at the same number of syllables a second.
**A part counts as a cause** if changing it wins at least a fifth of the way from quick to slow with both judges, by more than two standard errors; what is found so is tried together once.

**What is read so far (28 December, 07:26; not finished).** Letters wrong by Whisper / by the speller.

| | | |
|---|---|---|
| the game's 24 quick phrases | 57 / 57 % | |
| the same, twice and three times as slow | 27 / 43, 21 / 42 | |
| 30 German readers at their own 0.15 s a syllable (picked where the first and last word were found, so a kind figure) | 19 / 18 | |
| our Alberich on the readers' words, as quick; at 0.3 s; at 0.45 s | 70 / 53, 31 / 31, 18 / 28 | |
| at 0.3 s, consonants 0.45 as long; long ones and short vowels | 48 / 49, 48 / 35 | the squeezed consonants carry most of the loss |
| only the stops so short; only the hisses; only hums, l, r | 37 / 35, 40 / 36, 44 / 40 | all kinds share in it |
| quick, with speech's rhythm (a weak syllable 0.6 of the others) | 66 / 48 | helps a little |
| quick, five semitones lower; an octave | 54 / 50, 52 / 52 | helps a little |

Within 7 points of today's by Whisper and 3 by the speller, one at a time: no glide between vowels, the plain mouth's colour or none, even loudness, the exact pitch, a dip at each syllable, consonants 6 dB louder, their edges quicker or slower, their dB 0.7 or 0.5 of the table's, each 12 ms wider, share 0.8. Worse: consonants twice as long (69 / 57), share 0.5 (63 / 60).
Against the readers on the same words our colour changes more abruptly (the sharpest tenth of 20 ms steps 8.3 dB, theirs 6.1) and the highs lie 8 dB lower.
**The question has become wider:** a listener finds the quick singing like a machine, and one singer bad in any colour. Is it the singer or the music, the performer or the voice and mouth?

**What is read (28 December, 09:30).** Letters wrong, Whisper / speller, ± the standard error over 29 passages, paired. The passages are the readers', each syllable at the reader's own time (0.16 s in the middle).

*The pace, not the singer.* The owner's lines (4.0 to 4.7 syllables a second, 62 to 72 % of the notes under 0.2 s; the liked ones 1.1 to 2.4 and 0 to 18 %): Alberich 69 / 56, Wotan 64 / 55, Loge 62 / 54; 2.5 times slower 28 / 45 and 29 / 47.
Wotan's Farewell 28 / 43, at a third of its length 72 / 64.

| performance (pitch, loudness) | voice and mouth | |
|---|---|---|
| the reader's | the reader's, through a vocoder | 26 / 18 |
| **our performer's** | the reader's | 29 / 21 (+2 ± 5, +3 ± 2) |
| a machine's: exact keys, one loudness | the reader's | 23 / 21 |
| our performer's | ours | 59 / 48 |
| **the reader's** | ours | 58 / 45 (-1 ± 4, -3 ± 3) |
| a machine's | ours | 59 / 47 |

*The performer costs no words.* Its steps between quick neighbours on one key are 2.0 dB (median), 2.9 in the sound; ten men's on "merrily" 2.1, the readers' 4.4. The 6.5 dB seen before are not found. Its pitch in quick notes moves as real men's with vibrato (3.7 semitones a second, 4.3). Told "a song" its steps grow to 3.2;
no manner makes words clearer. What is true of it: its loudness has nothing to do with the words (correlation with the reader's syllables -0.07; two draws of its own 0.66), and its men's lessons have 1,660 pairs of quick notes and none on one key. Words cannot tell whether that sounds like a machine; an ear can.

*The consonants with their joints cost them.* The reader's sounds on our lengths and pitch 35 / 31. Swapped by segments, against a control with the same mixed colours (60 / 38): the reader's consonants alone 76 / 62, with 15 ms to each side 68 / 46, with 30 ms 50 / 35. So the vowels' middles are good enough.
In ours a vowel stands 17 dB over the consonant before it and is reached in 15 ms, in the readers' 10 dB and 25 ms. Slow singing pressed to the quick length is as bad as quick singing (63 % by the speller, 57): ours does nothing at speed but squeeze.

*Not mended by hand.* Consonants less deep, wider, and with the mouth's own times, together, eight settings: all worse (68 to 81 / 52 to 60). Nor by the readers' long-run colour (61 / 53) or a smoother envelope (72 / 66).

*Limits.* The readers speak, they do not sing; nobody's quick sung German with words is at hand. The swaps go through a vocoder that costs ours 14 points by the speller.

## A network for the mouth's way through consonants (28 December, 09:05; the bars, written before the teaching)

**Why `touch.py` learned nothing.** Not the time it was given. On its *own* lessons it came only from 6.2 to 5.7 dB: it could turn nothing but the table's few numbers (five resonances and their dB, hiss, tilt, opening), inside the table's own windows, so the table's shape and joints stayed. It had 290 cuts from 253 s
of slow song by three women; in the song kept back several sounds had never been taught. Its loss was a mean over 15 ms, longer than half a joint. A constant for each sound won as much as the net: it had learned no neighbours.
**What differs.** The network (`signs in, 48 bands of the envelope and of the noise's share out`, 200 times a second, the game's own kind) draws the mouth's change freely, vowels, joints, and consonants alike. It hears each sign with its neighbours and the time each has, and the vowel envelope that lies under it. It answers in dB *against the
speaker's own vowels*, so the voice stays the singer's. Lessons: 15.6 h of low-voiced German readers, quick speech.
**It can learn a consonant.** Three minutes of one reader, 1,200 steps: 14.4 dB with nothing done, 8.1 at consonants with each sign's mean way, **2.9** by the network (7.0 and 2.85 over all sounds). Three other minutes of the same reader stop at 6.0, so what is needed there is more lessons.
**The aligned times** (three states a sound, taught from the speller's word times) against what the sound itself shows: a hiss begins or ends within 5 ms (half of them) of a fixed place, 1 to 2 % are over 20 ms off; m 5 ms, 6 to 10 %; t 5 to 10 ms, 13 to 17 %; n before a stop is the worst, 22 %.
**The cost**, a dummy with its two filters in the game's code: 96 nodes and 5 layers 0.7 to 1.3 % of one thread a singer, 208,000 weights. A singer with today's consonants costs 3.1 %, without words 1.7: the new part takes the place of 1.4.

**Speakers.** 22 are learned from, 2 are kept (when to stop, which size), 3 are sealed and opened once, at the end. The readers of the 29 passages are others again, and nothing is learned from them.

**The bars.** Letters wrong, Whisper / speller, Alberich's voice, at the readers' own times:
1. The 29 passages: 40 / 35 or better (today 59 / 48).
2. 30 fresh passages of the sealed readers: today's voice beaten by both judges by more than two standard errors, and within 6 points of bar 1's figures.
3. Slow lines: the Farewell by Wotan as written no worse than today (28 / 43) by more than two standard errors.
4. Joints: a vowel 8 to 13 dB over its consonant, reached in 20 to 30 ms, the largest 5 ms step at most 6 dB.
5. No clicks: no step in the sound larger than today's voice has outside its stops.
6. Still the singer: in the vowels' middles the envelope goes less than 10 % of the way from his own to any learned reader's, and the mean change there is under 1 dB in every band.
7. Cost: a singer with words at most 3.5 % of one thread in `voice-bench`.
Not covered by these: the readers' r is spoken in the throat, not rolled, and their recordings end at 8 kHz. Both need an answer before anything ships.

**Two bars more (09:35, still before the teaching).** The owner heard today's voice and the same voice with a real reader's melody and loudness: both sound "in an awful hurry", and the second is worse besides. The letters hardly told them apart (59 / 48, 58 / 45), so they are not enough.
Every syllable of the 29 passages that is 0.1 to 0.21 s long, the same windows in every sound (± the standard error over passages, paired with today's):

| | today | our voice, the reader's melody | the reader, our melody | the reader, both his | the reader as recorded |
|---|---|---|---|---|---|
| the share of a syllable in which the mouth stands still | 0.20 | 0.20 (± 0.01) | 0.09 (± 0.01) | 0.11 (± 0.01) | 0.08 (± 0.01) |
| its quickest tenth over its mean | 1.96 | 1.97 (± 0.01) | 1.71 (± 0.03) | 1.78 (± 0.03) | 1.72 (± 0.04) |
| way travelled, dB a second | 279 | 275 (± 2) | 292 (± 8) | 284 (± 8) | 304 (± 7) |
| off the written note, semitones | 0.63 | 2.07 (± 0.14) | 0.82 | 3.06 | 3.07 |

*The hurry, as far as it can be measured:* ours does no more than a reader in the time, it does it in leaps. It stands, jumps, and stands; a real mouth is under way nearly all the time. Both of our sounds share this and no reader does, whatever the melody.
*Strong and weak syllables* (58,000 of 27 readers, 0.11 to 0.21 s): a stressed vowel gets 70 ms, an unstressed one 53; ours 59 and 58. But the readers' weak vowels are hardly further from their full place (5.8 dB, strong 5.2): they are shorter, not much paler.
*What the reader's melody added* is speech's pitch, 2 semitones off the notes. The network never touches the pitch, and its lessons hold neither melody nor loudness: each vowel's own loudness is taken off first. It is also told which vowels are stressed (ˈ and ˌ; the readers' from a dictionary).

8. Hurry, on the performer's own sung curves: still at most 0.13 of a syllable, the quickest tenth at most 1.80 times the mean, on the 29 passages; on the sealed ones within 0.02 and 0.05 of that.
9. The song kept: no further off the written note than today by more than 0.1 semitones, and the loudness inside a vowel's middle within 1 dB of the performer's.
Neither proves that it sounds unhurried: the owner's ear decides, on a real phrase of the hoard. The measure was found on these passages, so the sealed ones count for more. Our tempo is a cause of its own: the hoard goes 1.35 to 1.6 times as quick as two published recordings.

**The lengths too (28 December, 09:50; written before the teaching of either network).** *What was found.* Between two vowels the consonants may take 0.65 of the note; past that all but the stops shrink to 0.8, then everything alike, and a diphthong's end takes its time from the same share. In the hoard 66 % of the gaps want more than
they may have, and 57 % at the recordings' tempo; "dem schwei-" gets 0.19 of its length there, the sch 28 ms. Letters wrong (speller) by the time each sound has (gap / (consonants + 1); 30 passages at three tempi): 55 % under 0.045 s, falling to a level 25 to 28 % from 0.1 s on. A bend, no step. Readers (118,000 gaps) share it otherwise:
clusters of three or more get 0.76 of the gap, a hiss stays 65 to 95 ms, a t before a consonant goes to 15 to 30 ms or is dropped. *Lengths against movement* (corrected below: his sounds brought his vowels too), gaps under 0.055 s a sound: the reader's sounds on our lengths cost 15 ± 4 / 13 ± 3 points against his own; our sounds on his lengths win nothing (-1 ± 4 / -4 ± 4); his sounds for ours -35 ± 5 / -35 ± 5. So both are needed.
*The loudness's restlessness* (105 dB a second in "merrily", nine men 58) is the consonants' too: without them ours has 52.

**Two networks.** The lengths' (48 nodes, 2 layers, one step a sound) gives each sound of a gap, the vowel and a diphthong's end too, its share of the note; the shares add up to 1, so nothing is capped after it. The movement's then draws the mouth through them. Two, because the lengths are settled before there are frames.
Lessons for the lengths: the readers' gaps to 0.5 s; hand-checked sung lines at 0.6 s, and the same with the vowel held longer, for slow notes. What the aligner puts at its floor (20 ms) is taught only as "no longer than this". Tight clusters weigh three times.

**The bars from here on.** Bars 1 to 9 stand, with these changes; every passage at the recordings' tempi (#4566), a pass at a slower one is no pass.
- Bar 1 and 2 (letters) are met with the network's own lengths, not the readers'.
10. Tight gaps (under 0.055 s a sound) alone: letters wrong at most 60 % of today's by both judges, on the 29 passages and on the sealed ones.
11. Game phrases, letters wrong no worse than today's by either judge in any, and better by more than two standard errors over all: the hoard's bars 17 to 67 at 3/8 = 92, a passage of `rheingold_alberich` and one of `rheingold_curse` at their new, quicker tempi, "Dünste" and "-ste".
12. Hurry at both 0.16 and 0.22 s a syllable: the mouth still at most 0.10 of it (readers 0.05, today 0.15 and 0.17).
13. Loudness in "merrily" at most 78 dB a second, in the men's range and half way or more to their mean.
14. Gone for the networks' voices: `weaken` with `weak_stop`, `share`, `least`, the pace factor. The trial must run without them.
15. Cost: bar 7 counts both networks together.

**A big, clean voice (28 December, 11:25; bars written before the next teaching).** *What went wrong.* A network that also moved the vowels' colours towards the readers' halved the wrong letters (hoard, bars 37 to 52 with orchestra: 46 / 62 → 24 / 34), and the owner heard "a very small voice in a cloud of soft static". Alone, on the same 85 vowel stretches, its vowels were
6 dB louder than today's, 13 dB at 750 Hz and 15 at 2.4 to 3 kHz; the noise between the partials rose from -27.6 to -23.9 dB. One thing at a time: its noise on vowels alone brings the static, its colours alone the thinness; its consonants bring neither. Loudness was held by the mean of 48 bands and not by power, so it was not held;
put back by power, the vowels still bend by 4 to 5 dB. A speaker's vowels do not fit an opera singer, and a judge that learned from speech does not hear that.
**Bars, on the voice alone and beside the letters; one missed and it goes to nobody.**
16. Vowels, by thirds of an octave from 150 Hz to 4 kHz: within 2 dB of today's.
17. The noise between the partials: no more than 1 dB over today's in any of the five bands from 300 Hz to 8 kHz.
18. The loudness of vowels, by power: within 1 dB of today's on the mean, within 2 for each vowel.
19. Against kept lines of real men SINGING words, quick and slow: the movement and spectrum no further from theirs than today's. No speech judge has a say in it.
20. Pairs to listen to have the same orchestra, sample for sample.
What the vowels should be in quick sung words is learned from sung words or left alone.

**After the owner heard it (28 December, 12:35).**
- *Corrected.* "The movement alone is worth 35 points" was wrong: those swaps moved the reader's vowels with it. His movement on our own vowels gives 45 / 39 (today 51 / 45); with vowels moved to the readers' mean pattern as well, 19 / 23. The vowels carry most of what the letters gain, and those are the vowels that ruin the voice (above).
- *The ear against the letters.* The two networks with the singer's own vowels stand level with today's by the letters (the hoard with orchestra, 48 / 54 against 46 / 62) and hold bars 16 to 18 (-1.0 dB at 1200 Hz, +0.2, +0.1). The owner heard "a clear improvement". So the letters are a weak judge: they praised the voice that was ruined and did not see the one that was better. They are reported, and decide nothing alone.
- *How weak* is not known yet: three real singers of the same bars with their orchestra go through the same judges. One passage of one of them so far: 31 to 73 by Whisper, 54 to 97 by the speller, from phrase to phrase.
- *Bar 14, longer.* Gone as well: `follows`, `ends`, and the shares by which a sound was mixed into its vowel. `clearer` stays: it moves the singer's own vowel, not a consonant.
21. **Stops that close.** A d between vowels falls less than 6 dB in 49 % of ours, 16 % of the readers', 4 % of a trained singer's. To be brought to the readers' at least. Missed so far.
22. **Slow notes.** A single l, m, n, or v on a note over 0.6 s no shorter than today's (75 to 117 ms). Missed so far: 48 to 78 ms. A likely cause: the lessons for slow notes were lines at 0.6 s with only the vowel drawn out, so the network was taught that a consonant does not grow with its note. Lessons from notes that were really held come first; no least length is laid on top.
- *Cleaning the recordings before the lessons* was dropped before any was tried: published work warns against it.
- *A fault found in the game's own code of it:* "zu mir" was said "z-m-u-ir", where a very short first note's own consonants go on into it. Mended, with a test that fails without the mend.

**The hisses (28 December, 13:15).** *What the owner heard:* windy hisses in both of a pair. *The cause, shown by a swap:* the network gave a noise as a share of the vowel's own spectrum, so the singer's resonance at 2.5 to 3 kHz shone through every s and ʃ. With readers' vowels under the hisses alone it is gone; heard blind, the swap was the better of the two; its s was still not good.
*The change:* the network's 48 shares are now 48 strengths, the noise's own beside the vowel's loudness, and no colour of the vowel's is in them. *Bars.* The first numbers were set with the swap, before any teaching; after it was heard, and after the first net had been measured, they were made stricter: no worse than the swap.
On the hoard's bars at 3/8 = 92, the voice alone, medians:
23. 1.5 to 3.5 kHz against 4.5 to 7.5: s at most -13.6 dB (first -11), ʃ 3 to 8. No peak at 2.5 to 3 kHz in an s beyond the readers' own.
24. s beside its vowel: at most -17.4 dB (first -14).
25. Stops, hums, and vowels no worse than with the net the owner heard.
*The first net, by readers alone:* s -10.4 (the net the owner heard -4.5, readers -10.7) and -16.4 beside its vowel (-12.7), both missed; ʃ 6.5 (11.0), met; the peak is gone. Readers' s is itself duller than sung ones (German -19.4, trained men -12.2), so sung lines are taught beside the readers next.

**Letters are no bar for sung words with an orchestra (28 December).** Three published singers of the same bars, with theirs: wrong by Whisper / speller 44 / 66, 42 / 67, 31 / 54 (bars 2254 to 2272) and 44 / 70, 47 / 67, 34 / 56 (to 2281). Ours: today's 43 / 58 and 42 / 57, the network's 47 / 57 and 51 / 58. Real singers are no better, so the judges compare only two of our own versions.

**Held hums (bar 22).** The cause was as thought. Trained singers' own held notes (280 gaps over 0.9 s) were added, and "the vowel drawn out" is no longer taught for l, m, n, v, ŋ, and j.

**The r.** The readers' r is made at the back; the stage's is the tongue's tip. No lessons have it yet, so an r keeps its old place, beats, and length, and the network has no say in it. To go when sung lessons teach it.
