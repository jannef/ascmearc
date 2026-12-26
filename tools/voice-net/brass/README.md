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

## The horn's first answer (26.12, 19:01): the tone nearly, the attack and the noise not

Eight chorale parts of one player, 50 breaths; three more are held out (two parts, and one of another player). **b+one** is b through one filter for the whole
instrument, learned from the *other* songs; it was added after the rule, as the harder test.

| | asked | a, today | b | b+eq | b+eq+n | b+one+n | the clarinet's network |
|---|---|---|---|---|---|---|---|
| colour in time, dB | ≤ 5.5 | 6.1 | 5.4 | 3.1 | **3.0** | 3.1 | 3.5 |
| colour at rest | ≤ 3 | 8.8 | 8.9 | 1.6 | **1.4** | 1.8 | 2.0 |
| noise, held notes (three bands) | within 3 | -17 -11 -19 | -17 -12 -24 | -15 -12 -19 | -4.3, 0.5, -2.3 | -4.2, 0.4, -1.7 | |
| noise, changes | within 3 | -7 -9 -21 | -11 -14 -26 | -8 -15 -20 | **-5.5 -7.7 -6.6** | -6.0 -6.5 -7.5 | |
| starts | ≤ 0.34 | 0.68 | 0.75 | 0.77 | **0.52** | 0.51 | |

By the letter it fails: the noise at changes and the starts. But unlike the clarinet's, the horn's **tone is right with one fixed filter**: +12 dB at 450 to 800 Hz, -20 to -28 dB from 3 to 8 kHz. Today's
horn is simply too bright and too thin.

The real horn here: a step takes 17 ms (a quarter over 29, a tenth over 59: lips do glide), a breath's first note 50 ms to rise; held notes lie 0.105 half-tones off; at a start the noise over 5 kHz
stands 8 dB higher against the tone than in the note's middle, in b 3 dB lower.

## Second and last try of the cheap way: written before it is run

These takes are all of a middle loudness (nine tenths within 11 dB), and brass is loud and soft. So, on single notes of two other collections, softest to loudest and over the whole range:

1. **Loud and soft.** b through one filter *for each collection* (another room, another horn), the player's curves given. It holds if the colour at rest stays at most 3 dB (middle note) in each loudness
   and in low, middle, and high keys apart. If only the way brightness follows loudness is wrong, one number for that may be fitted on half the notes and judged on the other half.
2. **Attack and change**: the noise of the lips laid on at each start and change, one burst, its height and length measured on the eight chorale parts, judged there: starts ≤ 0.34, each noise at changes within 3 dB.

Both hold: no network for the horn, the patch with a performer. One fails: the network, by the clarinet's recipe, and the cheap one stays as the low setting.

### Its answer (26.12, 19:04): the cheap way fails in loud and soft, so a network

71 single notes, the player's curves, one filter for each collection; colour at rest, dB, 3 allowed:

| keys | loud, first collection (43) | second collection (28): softest | next | next | loudest |
|---|---|---|---|---|---|
| low | 3.6 | 5.0 | 5.1 | 5.0 | |
| middle | 3.1 | 7.1 | 5.2 | 4.5 | 5.5 |
| high | 4.0 | 5.1 | 5.0 | 5.6 | 4.6 |

It fails everywhere, the first collection narrowly. Two things are wrong: a soft note has 14 to 28 dB too much at 1 to 2 kHz and the loudest up to 22 dB too little (the patch opens far too little with loudness), and at one loudness the
low notes want 5 to 10 dB more top, the high ones as much less. One number would mend the first only, so none was fitted, and point 2 was not tried. **The patch with the fixed filter stays as the candidate for the low setting**: within a middle loudness it is good.

Its numbers. The filter, dB at Hz (`brass.py lay`, the middle of 50 breaths, one player and room):

| 60 | 84 | 119 | 167 | 235 | 330 | 464 | 652 | 917 | 1289 | 1812 | 2548 | 3582 | 5037 | 7082 | 9957 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 14 | 15 | 7 | 4 | 0 | 3 | 11 | 12 | 7 | 0 | -6 | -18 | -23 | -28 | -28 | -21 |

The noise, dB under the whole sound in 200-600, -1200, -2000, -3000, -4500, -6000 Hz: -41 -38 -48 -58 -65 -74 at key 59 (3 more at 63, 1 less at 55), growing by 0.25 dB for each dB of loudness.

## The network: criteria, written before it is taught

Lessons: chorale parts, one player at a time (horn 1 player, 8 parts; trumpet, flugelhorn, baritone, trombone, tuba about 60), and single notes from soft to loud (horn 2 players, trumpet 4, trombone 3, bass trombone 1, tuba 2). Every player
with every instrument is a place of its own. Every sixth single note is kept out, and one whole song of every instrument (*corrected later: not of the trombone, whose eight parts were all learned*). Held out as well: the other horn player's take, played with the first one's place.

Two are taught, one seed each, 10,000 steps, with calm filters and the pitch curve as the clarinet's: **brass**, all of it, the horn's music counted four times; **horn**, the horns alone, the music five times.
On the horn's kept song (two parts), by the player's own curves:

1. colour in time and at rest both under b+one+n's (the patch through the filter learned from the eight parts, with its noise) on the same takes;
2. each of the six noises within 3 dB; 3. starts at most half of a's, movement at most 0.1 over b's; jumps at most what the recording's count allows; 4. no frame over 12 dB above the asked loudness;
5. on the horn's kept single notes, colour at rest at most 3 dB in the soft, the middle, and the loud third, each.

**brass is taken unless it is worse than horn by more than 0.3 dB** in "all" on the kept song or on the kept single notes. The one taken gets a second seed.

## The performer told how loud, and no rule after it (#4413): criteria (26.12, 19:38, before it is taught)

The owner wants no corrections in code between the performer and the sound: each is taught, or is a cue of the score, or data of the instrument; and all networks are taught once more with one common list of inputs. So for the brass
`../clarinet/tuning.py` is **not** used and nothing takes its place. What our performers never knew is the written loudness; this one is told it (`teach.py`, LOUD=1), with the single notes among its lessons, for they alone reach from pp
to ff. One seed: it is to show what the last round's list needs. The one begun before, not told and without the single notes, runs on as the comparison and is judged raw as well.

On the horn's kept song, two parts, by the network that is taken, **one draw, not the truest of 16**:

1. movement at most half way between a's and what the player's other breaths have against these; 2. starts under a's; 3. each noise at most 1 dB further off than by the player's own curves; 4. colour at rest at most 0.5 dB over the same;
5. jumps as the recording's count allows; no note a half-tone astray, the middle one within 0.1 (real spread 0.105); 6. the loudest frame under 12 dB over the asked; 7. the middle step between 12 and 24 ms (real 17);
8. told pp, mf, ff (-7, 0, 10.5 dB) between three players, none over half: the notes' loudness within 2 dB of what is told, and ff at least 12 dB brighter than pp (a real horn: 18).

What fails is named with its cause (not told, or too little to learn from): that is the list. If 16 draws are needed to hold a bound, that is a failure of point 5, told as such.

The eight, the prelude's canon and one test: all eight hold the same five notes (keys 46, 51, 55, 58, 63, three seconds each), against one of them alone and one copied eight times. `../instruments/many.py`'s numbers: eight are louder than
one by 7 to 11 dB (9 for eight strangers, 18 for copies); the partials' agreement lies below one player's, and rise and fall and width above it, each in at least four of the five notes; every note within 0.3 half-tones of its key; the
file passes `limit.py`. Each player's seat, moment and size are cues and data, not corrections.

## All brass in one network: its answer (26.12, 19:51; horns alone is still being taught)

The horn's kept song by the player's own curves, two draws, and 19 kept single notes:

| | asked | brass, draw 1 / 2 | |
|---|---|---|---|
| 1 colour in time, at rest | under 3.24, 1.74 | 3.02 / 2.92, 1.47 / 1.41 | holds |
| 2 each noise within 3 dB | 3 | furthest 1.6 / 2.0 | holds |
| 3 starts; movement; jumps | 0.39; 0.31; 4 | 0.28; **0.75 / 0.72**; 0 | movement fails |
| 4 loudest frame over the asked | 12 | 7.1 / 10.3 | holds |
| 5 kept single notes at rest: soft, middle, loud | 3 | 3.00, 2.73, **4.60** | loud fails |

*Movement* fails by two of its twelve parts. The tremble: 0.9 cents in the middle, 3.6 in one of ten, where the player has 0.4 and 0.8: many times the real spread and still nothing an ear can hear. And the pitch before a step to the next
note: it leaves early, by 30 cents in the middle where the player goes 3 to 5. That one is real.
*Loud*: two of the six notes, keys 60 and 64 of one player's ff, are 12 and 14 dB off; the other four 2 to 3. So the tone does follow from soft to loud, but not everywhere: that player has few ff notes about there.
The other horn player, by the first one's place: colour as the patch with the learned filter (3.46 against 3.34 in time), starts and noise far better.

### The told performer's first look, and a second try (26.12, 20:00, written before it is run)

Raw, one draw, by brass-1: starts 0.44 (under 0.79), each noise and the jumps hold, the loudest frame 6.9 dB, **no note a half-tone astray, the middle one 0.084 off** without any rule. Failing: movement 1.11 (0.81 asked), colour at rest
2.10 (1.97), and **the tone hardly follows what is told**: loudness -3.6, 2.0, 9.4 dB, brightness only 2.6 dB from pp to ff.

Cause: each phrase begins from mezzo-forte's brightness and goes by small steps, and no lesson changes its loudness on the way. So the curves now say how the player *departs* from what the told dynamic makes usual (`teach.usual_there`),
with one measured number for each instrument, how much brighter for each dB. That is data of the instrument, not a correction of a drawn curve. The same eight points, two seeds; point 8 is no longer the network's own feat, and counts only
as a check that nothing is lost.

### Its answer, and the eight horns' first try (26.12, 20:08)

By brass-1, raw, one draw. Seed 1: told -7, 0, 10.5 dB it plays -3.3, 2.5, 10.3, and is **15 dB brighter at ff than at pp** (2.6 before). Movement 1.14 (0.81 asked) and colour at rest 2.23 (1.97) fail, soft notes come 3.7 dB too loud (2 asked),
one note of 121 is a half-tone astray; starts 0.44, noise, jumps and the loudest frame (7.1) hold. The network itself has 0.75 of that movement, by the tremble no ear hears.

*The eight, held in unison*: 9.3 to 10.8 dB over one (strangers 9, copies 18); agreement of the partials 0.91 to 0.99 for one, -0.01 to 0.15 for eight; rise and fall 0.4 against 5 dB; width greater in all five. **All hold, without a rule.**
*The canon*: 416 notes, the middle one 0.097 half-tones off, but **47 over 0.3**, and the worst eight half-tones: quick notes after the leap from key 39 to 46. No chorale has such leaps so low: too little to learn from.

**The cure is in the lessons** (`teach.py`, SHAPES=6): the same music an octave lower to half one higher, its steps up to twice as wide, up to two and a half times as quick. One try, two seeds. It holds if, with both, of the canon's notes at
most 3 % lie over 0.3 half-tones off and none over 0.5, and on the kept song neither movement, starts, nor colour at rest is worse by more than a tenth than above.

## The verdict (26.12, 20:16): horns alone, and what the last round needs

**Horns alone against all brass**, by the player's own curves, two draws, equal steps:

| | asked | all brass | horns alone |
|---|---|---|---|
| "all", kept song / kept single notes | the decision: 0.3 | 3.36 / 4.15 | **2.95 / 3.34** |
| 1 colour in time, at rest | under 3.24, 1.74 | 3.02, 1.47 | 2.66, 1.11 |
| 2 noise, the furthest of six | 3 | 2.0 | 1.6 |
| 3 starts; movement; jumps | 0.39; 0.31; 4 | 0.28; **0.75**; 0 | 0.21; **0.32**; 0 |
| 4 loudest frame over the asked | 12 | 10.3 | 5.4 (kept single notes 10.5) |
| 5 single notes at rest: soft, middle, loud | 3 | 3.00, 2.73, **4.60** | 2.88, 1.82, **3.34** |

By the rule **horns alone is taken** (0.4 and 0.8 dB better). By the letter it fails two bounds narrowly: movement by 0.01, loud notes by 0.34 dB. The other horn player by the first one's place: 4.22 against 3.95, there all brass is better.
The second seed is below. Weights: `horn-1-10000-rest.pt` on the training machine, made by the steps above.

**The performer with wider lessons** (seed 1 / 2): of the canon's 416 notes 23 / 21 lie over 0.3 half-tones off, 5 %, where 47 did; 3 % were asked, and none over 0.5, where the worst are 0.6 / over 1.5: **fails**, though halved. On the
kept song movement 1.11 / 1.18, starts 0.33 / 0.31, colour at rest 1.89 / 2.11: nothing lost. Soft notes still come 4 dB too loud.

**The eight horns** (horns alone, wide-1, one draw, no rule after it): in unison 7.5 to 12.1 dB over one, two of five just outside 7 to 11; agreement 0.8 to 0.99 for one, -0.01 to 0.17 for eight. One horn eight times it is not.
**Not good yet**: at one mark the performer's notes spread over 19 dB of brightness (5 to 95 %), the chorale player's over 8, so now and then one horn stands out (one at 80 s, 13 dB brighter than the middle).

**For the last round's common list** (each fault with its cause):

1. *Not told*: what brightness is usual at each key. Single notes change colour with the key (0.3 to 0.6 dB a half-tone), and the performer takes that for the player's whim. Take it away from the curves with the loudness, as data of the instrument.
2. *Not told finely enough*: loudness evened over 1.5 s leaves soft notes 4 dB too loud; the strings take each note's own away and stray 1.6. But then the notes of one mark lie nearer (1.3 dB) than a soloist's (4): phrasing needs a place in the score.
3. *Too little to learn from*: quick wide leaps, and everything low. Wider shapes halve the fault; made-up lines are the next step.
4. A network for each kind, or a larger one for all: at equal steps the horn loses 0.4 dB by sharing.

## Trombones, Wagner tubas, trumpets, tuba: one network together, or one each? (26.12, 20:29)

Written while the first figures were being computed and before any was read. A first look, no polishing, one seed.

**brass** has already heard every one of them, each player with a place of its own, so it is asked first: trumpet, trombone and tuba, each on its kept song by the player's own curves and on its kept single notes, beside today's patch
(a, b) and the patch through a learned filter (b+one+n) on the same takes. For one kind the shared network **does** if

1. colour in time and at rest are both under b+one+n's; 2. starts are at most half of a's; 3. each noise is within 3 dB; 4. kept single notes at rest are at most 3 dB in the soft, middle and loud third.

Movement is told and not counted: horns alone cured it there, so a failure says "teach by itself", not "cannot".

- All four hold: the kind goes into a shared network in the last round.
- Anything fails: that kind is taught alone, one run, and judged by the same four. Alone is taken if it mends what failed or is over 0.3 dB better in "all".
- The *Wagner tuba* has no recording of its own. It is played by horn players with horn mouthpieces, so it stays the horns' network's, darker by data; nothing here can say how near that is.

### First answers (26.12, 20:33)

*Trumpet*, by **brass**, its kept song and 47 kept single notes: colour in time 3.74 and at rest 2.40 (b+one+n 4.23, 3.80), starts 0.25 (a 2.37), noise within 3 dB but for held notes at 3 to 6 kHz, **-4.8**; single notes 2.52, 2.51, **3.22**.
Fails narrowly at two points, so by the rule it is taught alone once.

*Trombone* has no kept song, so its music is judged on two learned parts and says only what cannot be done; its kept single notes count.

*Muted and stopped horns* change inside a part in three pieces. Decided: a second voice for those bars, once there is such a sound, and no slur or breath may cross the change (not checked yet). Until then 4 dB softer, as now.

*Trombone and tuba by **brass** (26.12, 20:35)*. The trombone on two parts it had learned, the tuba on its kept song and 19 kept single notes:

| | asked | trombone, learned music | tuba |
|---|---|---|---|
| 1 colour in time | under b+one(+n)'s | **2.72**, theirs 2.72 | **2.84**, theirs 2.70 |
| 1 colour at rest | the same | 1.34, theirs 2.23 | 1.47, theirs 2.89 |
| 2 starts | half of a's | 0.31 of 0.45 | **0.59** of 0.41 |
| 3 noise, the furthest band | 3 dB | **3.1** | **7.4** (held, 1.2 to 3 kHz) |
| 4 kept notes: soft, middle, loud | 3 dB | not judged yet | **3.14**, 1.75, 2.15 |

The tuba's breath cannot be measured between its partials, so its filter side has no noise laid on. All three kinds fail by the letter, trumpet and trombone narrowly. So each is taught alone once; the trombone then keeps one song (`t34`) out, which **brass** had learned,
so on that song the comparison leans towards **brass**.

### Horns alone, the second seed (26.12, 20:42)

| | asked | seed 1 | seed 2, two draws |
|---|---|---|---|
| colour in time, at rest | under 3.24, 1.74 | 2.66, 1.09 to 1.11 | 2.65 / 2.67, 1.06 / 1.07 |
| noise, the furthest band | 3 dB | holds | 2.2 / 2.8 |
| starts | 0.39 | 0.21 | 0.17 / 0.19 |
| movement | 0.31 | **0.32** | **0.32 / 0.38** |
| kept single notes: soft, middle, loud | 3 dB | 2.88, 1.82, **3.34** | 2.90, 1.93, **4.00** |
| the other horn player, "all" | told only | 4.22 | 4.31 |

The same in everything, with the same two misses: so it is the material and not the seed. Note by note, both seeds: the loud notes from key 60 up are the bad ones (3.1 to 8.5 dB at keys 60, 62, 65, 68), those at 43 and 57 are right (1.3 to 2.5); one soft
note at 64 is as far off (9.4, 7.9). So the upper register of single notes is the weak place, loud above all; the likely cause is too few lessons there, not shown yet. The last round counts them more, which will show it. Seed 1 stays in use.

*The trombone's kept notes by **brass** (26.12, 21:17)*: 45 notes of three players, 2.18, 2.28, 2.21 dB in the soft, middle and loud third: point 4 holds. The trombone thus misses only by a tie in colour in time and 0.1 dB in one noise band, on music it had learned.
