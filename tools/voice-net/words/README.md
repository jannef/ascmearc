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

The time is the table's: the vowel is on the beat, and what stands before it takes at most half of the vowel before.
When there is too little, all but the stops shrink to a half first. Two consonants of one place are one, half as long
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

## On trial

`trial.toml` stands over the shared table with `--trial trial.toml`, until someone has listened. Three seeds; words a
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

## Measuring

| | |
|---|---|
| `align.py` | labels for songs whose text is known, by a small net taught with hand-labelled singing. **Not for r:** in a held vowel two nets put it 0.8 to 1 s off, both alike. The other sounds where two nets agree do stand where a sound is (92 to 100 %; l in English 74 %, ɹ doubtful) |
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

*It passes if all four hold*, the mean of the three seeds against today's tools (the plain mouth beside the voice):

1. **Words.** 40 new German and 24 new English lines, written before the first run and used once, by women and men: neither recogniser is worse by two standard errors in
   either language, the line the unit.
2. **Colour.** Each vowel, women and men, low, middle, and high: no more than 1 dB from today's in the mean over seven bands.
3. **The old voice.** On the real validation takes the distance is no more than 2 % over `free-e4`'s, and no singer's bands have moved towards the mean of all by more than a tenth of
   the way between.
4. **No leaps.** The 99.9th hundredth of the change over 30 ms, of the loudness and of each band, is no more than 1 dB over today's.

"küsst", "Paar", "Stern", "webendem" are sung and told, and decide nothing. If it fails, `coloured` stays as one small function. No second set of numbers is tried on the same lines.
