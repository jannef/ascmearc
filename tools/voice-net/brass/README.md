# Brass: horns first

Part of #4393 and #4403. Development only: nothing here is in the game, no recording and no weights are in the repository.

**The standard for every sound network taught from now on: `--noise 3`** (`../singer/gaps.py`), whatever the instrument. Without it the common distance asks for too much noise under low notes, and the network puts noise where partials belong ("The cause", near the end). And every sound network is judged by a sweep over all its keys (`sweep.py`, `hiss.py`) with two halves: the noise under the partials, and the whole band's strength beside the real player's.

**And read at the game's own places, every instrument** (the coordinator, 27.12.): a recorded player's own place with that player's own curves is the easiest question; the game's players stand between them and hold still notes. So the noise and the balance of the lowest partials (`held_low.py`, 6 dB) are read there too. Where only the places are at fault, others are tried first (`places_low.py`, `unlike.py`, `reseat.py`): they are data. Before a teaching, the lessons are looked through for a missing low end (`lowcut.py`) and slipped labels (`slips.py`).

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

### Each alone (26.12, 22:02): the trumpet

| | asked | shared | alone |
|---|---|---|---|
| colour in time, at rest | under 4.23, 3.80 | 3.74, 2.40 | 3.38, 1.65 |
| "all" | told only | 4.44 | **3.76** |
| starts | 1.18 | 0.25 | 0.23 |
| noise, the furthest band | 3 dB | **-4.8** (held, 3 to 6 kHz) | **4.2** (changes, 1.2 to 3 kHz) |
| kept notes: soft, middle, loud | 3 dB | 2.52, 2.51, **3.22** | 2.70, 2.52, 2.57 |
| movement (b has 0.24); jumps | told only; 6.3 | 0.45; 4 | 0.26; 0 |

Alone is taken: 0.7 dB better in "all", and it mends both misses. It brings one of its own, noise at note changes 1.2 dB over the bound.

### Each alone (26.12, 22:25): the trombone

On the song `t34`, 31 seconds, which the shared network **had learned** and this one had not; notes: 45 kept ones, new to both.

| | asked | shared | alone |
|---|---|---|---|
| colour in time, at rest | under 2.70, 2.12 (`b+one`) | 2.54, 1.24 | 2.30, 0.96 |
| "all" | told only | 2.86 | **2.56** |
| starts | 0.52 | 0.34 | 0.24 |
| noise, the furthest band | 3 dB | **3.7** (held, 1.2 to 3 kHz) | **3.7** (changes, 1.2 to 3 kHz) |
| kept notes: soft, middle, loud | 3 dB | 2.18, 2.28, 2.21 | 1.70, 2.18, 2.23 |
| movement (b has 0.34); jumps | told only; 3 | 0.85; 0 | 0.35; 0 |

Alone is taken: better although the test leaned the other way. Its one miss is the trumpet's too: a little too much noise where notes change, at 1.2 to 3 kHz (3.7 and 4.2 dB). The horns alone do not have it (-1.0 to -1.6), so it is not the method as such; the cause is open.
One short song and one seed.

### Each alone (26.12, 22:55): the tuba, and the verdict

Kept song `u74` (40 s) and 19 kept single notes:

| | asked | shared | alone |
|---|---|---|---|
| colour in time, at rest | under 2.70, 2.89 (`b+one`) | **2.84**, 1.47 | **2.74**, 1.29 |
| "all" | told only | 3.19 | 3.07 |
| starts | 0.41 | **0.59** | 0.37 |
| noise, the furthest band; the mean miss | 3 dB; told only | **7.4**; 1.9 | **5.9**; 3.1 |
| kept notes: soft, middle, loud | 3 dB | **3.14**, 1.75, 2.15 | 2.56, 1.76, 2.37 |
| movement (b has 0.33); jumps | told only; 3 | 0.60; 0 | 0.31; 0 |

Alone mends starts and soft notes, not colour in time (by 0.04 dB) nor the breath noise at 1.2 to 3 kHz in held notes, which both have too much of; its noise is on the whole a little further off. The rule did not say what happens when half is mended. Today's patch
has "all" 7.43 and starts 0.82, and misses that noise by 32 dB.

**Verdict: one network each**, horn, trumpet, trombone, tuba. For trumpet and trombone it is clear; for the tuba it is the better of two near ones, and a shared network for one instrument alone would make no sense. Each is one seed.
The Wagner tuba is played by the horns' network.

## Where the tuba's breath and the trumpet's noisy changes come from (26.12, 23:14)

*Not the meter.* Its pitch floor is each instrument's own; for the tuba 60, 45, and 35 Hz give the same figures within 1 dB, and no note is read an octave off.

**The tuba's held noise is asked for by the lesson.** It is as much too strong on takes the network was taught with (1.2 to 3 kHz, mean power: +3.5 dB) as on the kept song (+3.2): no lack of material.
The lessons' distance looks through five windows of 256 to 4,096 samples. Several partials of a low note fall into each short window and beat there by their phases, which the network is not told. More noise hides that they beat otherwise.
On made-up tones of known noise, everything else right, the distance is least with so many dB too much noise:

| | phases unknown, today's windows | 2,048 and 4,096 only | phases right, today's windows |
|---|---|---|---|
| tuba, 50 Hz / 74 Hz | 5 / 4 | 3 / 1 | 0 / 0 |
| trombone, 140 Hz | 3 | 1 | 0 |
| horn, 120 Hz / 300 Hz | 4 / 1 | 1 / 1 | 0 / 0 |
| trumpet, 440 Hz | 0 | 0 | 0 |

**A better cure** (`../singer/gaps.py`, made for men's low notes): over held notes under 350 Hz the noise is judged by itself, between the partials, in windows of 16 cycles along the pitch, and the common distance teaches it nothing.
On the same made-up tones it is least at 0 dB for every one: 42, 50, and 74 Hz, 100, 120, 140, and 300 Hz, also with a pitch 3 cents unquiet. Trumpet notes over 350 Hz keep the common distance, which is right there.
- With its 256 samples a cycle it holds only up to 4.8 kHz at 42 Hz, while the common distance is shut out up to 9: nobody would teach the noise between. So the tuba takes 512, bands from 35 Hz, and windows that lie within the note down to 40 Hz.
- It reaches held notes only: of the tuba's phrases 64 %, trombone 84, horn 93, trumpet's low ones 91, of single notes 86 to 95. The shorter notes learn as before.

The cleaner the sound, the more today's distance adds; vibrato (15 or 30 cents either way) changes it by 1 dB at most, and the new measure asks for 0 everywhere. dB too much by today's distance:

| noise under the whole | 65 Hz | 98 | 185, 220 | 262 | 300 | 370 |
|---|---|---|---|---|---|---|
| 35 dB | 3 to 4 | 2 | 1 | 0 to 1 | 0 | 0 |
| 45 dB | 6 to 7 | 4 to 5 | 2 | 1 | 1 | 1 |

*Asked (26.12, 23:45, before its first step), if the same cure holds for the men's voices in their own trial:* does the tuba, taught as the trials' one (same lessons, seed, and steps) but with `--noise` in the tuba's setting, breathe as the recording does?
It passes if, on the kept song and against the trials' tuba, the held noise at 1.2 to 3 kHz is at least 2 dB nearer the recording, starts are no worse by more than 0.05, and colour in time by no more than 0.1 dB. Then all sound networks of winds and brass learn so.
If the voices' trial fails, the tuba is tried with long windows alone instead, as written before:

*Asked (26.12, 23:15, before its first step):* does the tuba, taught as the trials' one (same lessons, seed, and steps) but with the windows 2,048 and 4,096 alone (`--windows`), breathe as the recording does? It is made-up evidence so far, and the short windows also teach the beginnings. The first job of the last round.
It passes if, on the kept song and against the trials' tuba, the held noise at 1.2 to 3 kHz is at least 2 dB nearer the recording, starts are no worse by more than 0.05, and colour in time by no more than 0.1 dB.
Then tuba, trombone, and bassoon learn so, and the others as before. If the starts or the colour suffer, or the noise does not come nearer, it is dropped.

**The trumpet's and the trombone's changes** (1.2 to 3 kHz, mean power): trumpet +2.8 dB on learned takes, +4.5 on the kept song, trombone +0.8 and +2.9. So the greater part of the trombone's and near half of the trumpet's is what the network does not carry over to a song it has not heard:
the trumpet has 607 s of phrases, by one player, the trombone 274 s. The network of all brass, with more phrases, had less of it on the trumpet.
A part of the trumpet's is added after the training: the standing noises are chosen on steady notes only, and those chosen raise the middle of the changes' noise from +2.5 to +4.7 dB on the kept song.

*Asked, before its result:* chosen with the changes counted too (the old score + half the mean miss of the three change bands, on the same learned takes p11 and p12), do the trumpet's standing noises bring the changes at 1.2 to 3 kHz on the kept song at least 1.5 dB nearer, with no held band more than 1 dB further off?
If so, all winds and brass choose theirs so in the last round. If not, it stays as it is.

*Answer (26.12, 23:54): no, dropped.* Counting the changes picks the same set of the 49 as the old score does when both are played with the calming on; the set in use differs only because it was chosen without it.
On the kept song that other set has 1.3 dB less noise at the changes by the middle (+4.7 to +3.4) and 0.7 by mean power (+4.5 to +3.8), where 1.5 were asked; no standing noises at all give +2.5 and +3.8. So the trumpet's noisy changes are mostly the network's, not the choice's.

## All the brass together: Valhalla's opening (26.12, 23:25)

Bars 1 to 14, 38 s, `group.py band`: 14 voices, each a player of its own, by the trials' networks and one performer (wide-1), one draw, no rule after it. The four Wagner tubas are played by the horns' network; the bass trumpet by the trombones', for it goes down to key 48 and the trumpets' has heard none under 51.
The contrabass tuba stands half between two players: the third's recordings have 15 dB more hiss.
Each group is as loud as our patches for the same voices. The music's files are the game's of the day, the renderer some hours older.

| notes over 0.3 half-tones off, over 1 | |
|---|---|
| horns and Wagner tubas | 11 of 209, none |
| trumpets | 14 of 74, 2 (both 80 ms or shorter) |
| trombones and bass trumpet | 7 of 164, none |
| contrabass tuba | 4 of 38, 1 |

The tuba's one is heard: at 23.1 s it slides for a second down to its low B flat (key 34) after a wide leap, 5 half-tones too high in between. Low notes and wide leaps are what the performer has least of, and what the last round's lessons bring.

## The last round, winds and brass: what is asked (26.12, 22:28, before its first step)

*The best there is today* is, on the same takes, which no network of this round has heard (song 7 of every instrument, the clarinet's song 4, the trombone's song 3, every sixth single note): for clarinet, horn, trumpet, trombone, and tuba **the network of the trials**;
for flute, piccolo, oboe, English horn, and bassoon, which have none, the game's patch played by the score (**a**). Two bars, kept apart (set by the coordinator 26.12, 22:56, before the round's first step; it was the patch for all before):

- **To pass**: no worse than the best of today in *every* number below, beyond the noise of the measurement, and nothing broken. What fails this does not replace the trials' network, which then ships: no failure of the instrument.
- **The aim**: the stricter numbers asked so far. Each miss is told with its cause.

*The noise of the measurement*, from two seeds and two draws of the horns' network, which are the same thing made twice: "all" and both colours 0.1 dB, starts 0.05, movement 0.06, each noise band 1 dB, each third of the kept notes 0.7 dB.
Clarinet, horn, trumpet, trombone, tuba are played by the trials' networks with the curves those were taught with.

**Sound networks**, by the player's own curves: horn, trumpet, trombone, tuba, clarinet, flute with piccolo, oboe with English horn, bassoon. Two fresh seeds, both must pass.

| | to pass | the aim |
|---|---|---|
| colour in time, at rest, "all" | each no worse than today's best | in time and at rest under the patch's through its learned filter with noise |
| each of the six noises | no further off than today's best | within 3 dB |
| starts | the same | half of the patch's |
| movement | the same | 0.1 over the patch's by the same curves |
| kept single notes at rest: soft, middle, loud | each no worse than today's best | 3 dB |
| broken: loudest frame; jumps | 12 dB over the asked at most; as the recording's count allows | the same |

The bassoon and the piccolo have no music: kept single notes alone, against the patch on the same notes. The Wagner tuba has no recording: it is played by the horns' network and judged by nobody's numbers.

**Performers**, one for the winds, one for the brass, raw, one draw, by the network that passed. Three seeds, at least two must pass; the one used is the middle one by movement.

| | to pass | the aim |
|---|---|---|
| movement, starts, on every instrument's kept song | each no worse than the trials' performer (clarinet, horn), under the patch's for the others | half way from today's to a real player's |
| kept song: notes a half-tone astray | none | none |
| the horns' canon and the forest bird: notes over 0.3 half-tones off | 5 %, none over 1 half-tone | 3 % |
| the middle step from note to note | 12 to 24 ms | the same; quick notes on their key by half their length |
| told pp, mf, ff: loudness | within 4 dB, in the right order | within 2 dB |
| told pp to ff: brightness, horn and trombone | 12 dB brighter | the same |
| broken: loudest frame; jumps | as above | as above |

If a kind fails and the rest pass, that kind keeps the best it has today.

*How a note is played* (inputs 9 to 12): one brass seed is taught with the short notes' labels and one without, before the three. They stay only if the starts on the kept songs get better by 0.05 and movement no worse by 0.05.

What this round has that the trials had not: brightness over the moving edge; the loud high notes counted twice; quick low notes among the transposed lessons; the bassoon's beginnings from its single notes.
**Stop and resume, shown** (27.12, 00:05): a sound network killed dead after step 1,000 went on from its saved state to 3,000. Training distance 0.884, 0.816, 0.783, 0.747 at 1,500 to 3,000, where the run never stopped had 0.884, 0.815, 0.779, 0.748;
the watched one 0.612 at the end against 0.599. Two runs of one seed differ by as much before any stop (0.815 and 0.802 at step 500). At most 500 steps, about a minute, are lost. A first test had stopped only after its last step, and showed nothing. 
A performer killed after step 400 and gone on to 800 ends with the same weights, bit for bit, as one never stopped (on the processor, 00:15). Before that a fault was mended in `../curves/train.py`: gone on with `--from`, it wrote its starting weights over the best so far.

Stopping: a job that is not finite, or whose watched distance at 5,000 steps lies over the trial's at 2,500, is stopped and told.
Not so where the noise is taught another way (long windows, or `../singer/gaps.py`): the watched distance itself prefers too much noise on low notes, and would count against the cure. Such a job is stopped only if it is not finite; the last step's weights are kept, as always here (26.12, 23:42, before the tuba's trial).

**How it runs** (27.12, before its first step): `../winds/last.sh ready` makes the lessons on the processor, `go` runs all jobs in order, and `../winds/last.py` judges each by the tables above; every verdict is a line of one file. One marked line switches the noise cure on.
Details the tables left open, settled now: a performer's three seeds fail too if the middle one by movement is itself the one that failed. English horn is judged with the oboe, by the same network. The loud high notes are the loudest third of the notes over a take's middle key.

### The tuba's trial, as it will run (27.12, 01:22, before its first step and before its noise was split)

The cure is now `--noise 3` (`../singer/gaps.py`: its measure teaches breath and tone). For men's low notes that alone was too little: their network draws its moving chance 200 times a second, the partials tremble by it, and that is noise too.
With the chance slowed to about 20 times a second as well, they came within 1.2 dB. For the low strings the chance is under 1 dB of it.
Which it is for the tuba is read first from the trial's network as it stands, on the held notes it learned: as it is, without breath, with the moving chance still, with neither; played as we play it (the tone's filters calmed over 150 ms) and without that.
*Rule*: if holding the chance still takes 2 dB or more from the noise at 1.2 to 3 kHz (middle of all its held windows, played as we play), the trial is taught with the cure **and** the slowed chance; otherwise with the cure alone. One trial, not two. Its bars stay as written above.
If it passes, all winds and brass of the last round learn in the same way.

*The split* (27.12, 01:35). 21 learned takes, held notes, noise between the partials over the recording's, dB at 0.2 to 1.2 and 1.2 to 3 kHz, played as we play:

| key | as it is | no breath | chance still |
|---|---|---|---|
| under 36 | +13.1, +7.9 | -5.7, -17.2 | +13.1, +7.8 |
| 36 to 41 | +2.6, +1.8 | -9.8, -18.9 | +2.5, +1.8 |
| 41 to 46 | +0.2, -3.3 | -9.0, -25.2 | -0.6, -3.7 |
| 47 to 50 | -0.1, -4.5 | -12.7, -32.1 | -1.3, -5.5 |
| 51 to 54 | +1.5, -2.5 | -17.8, -30.2 | +0.4, -3.3 |
| 55 to 59 | +4.2, -5.0 | -17.4, -26.8 | +3.3, -5.7 |

It is the breath: the chance has at most 1 dB at 1.2 to 3 kHz. So by the rule the trial learns with the cure alone. The excess sits in the lowest notes, under key 41; above them this measure finds too little noise at 1.2 to 3 kHz, not too much.
Without our calming of held notes the chance does count: at 0.2 to 1.2 kHz 1 to 7 dB over what it is when still. The calming is a rule laid on the network; `--slowed` may do the same by learning, and so take its place. Not asked in this trial.
A first run of this split was worthless: it read the pitch at the wrong speed, and the recording itself measured as white noise. The script now stops when that happens.

### The tuba's trial: missed (27.12, 02:38)

10,000 steps with `--noise 3`, from 01:46 to 02:31, all else as in `tuba-1`. The kept song, 8 breaths:

| | tuba-1 | with the cure | asked |
|---|---|---|---|
| held noise, 1.2 to 3 kHz | +5.9 | -2.2 | 2 dB nearer: yes, 3.7 |
| colour in time | 2.74 | 2.46 | no worse by 0.1: yes |
| starts | 0.37 | 0.46 | no worse by 0.05: **no**, 0.09 |

So it is missed, and this network ships nowhere. The miss is no accident of the draw: over eight draws the starts are worse in every pair, 0.36 before and 0.50 after on average. Two of the new network's eight draws also have a movement of 1.0 where the others have 0.3; why is not looked into yet.
Beside the bar: "all" 3.07 to 2.93, colour at rest on the song 1.29 to 1.61, on the single notes 2.26 to 1.91. It overshoots: at 0.2 to 1.2 kHz from 2.5 dB too much to 4.4 too little.

Decided by the coordinator: the cure still goes into the last round, since it answers what the trial asked (the noise 3.7 dB nearer, colour and "all" better). Two fresh seeds, judged by the round's own bar; if the tuba misses it there, today's stays. Before that the overshoot is looked into.

### The calming, and the slowed chance in its place (27.12, 01:36, before the round; decided with the coordinator)

Held notes are played with the tone's filters calmed over 150 ms. That is a rule laid on the network, and #4413 wants such rules learned or gone. The last round's sound networks therefore learn with the cure *and* the slowed chance (`--noise 3 --slowed`), if the cure passes on the tuba.
*The speed*: 20 a second was measured on men's partials. Real winds and brass are measured first in the same way: held notes under 350 Hz, each partial's strength every two cycles less what all partials do together, its movement's power by rate; the floor is what is left at the fastest rates.
20 stays unless real partials of winds or brass stand 3 dB or more over that floor from 27 to 36 a second; then the speed is the upper edge of the last band where they do. One number for all of them.
*The calming*: every network of the round is played twice, with the calming and without, and both are judged by the bar. If it passes without, and no row is worse than with it by more than the measurement's noise, that kind is played without the rule. If all kinds do, the rule is deleted.

*Measured* (27.12, 01:39), learned takes, notes under 350 Hz; dB over the floor (64 to 90 a second):

| a second | baritone | flugelhorn | horn | trombone | trumpet | English horn | oboe | flute | bassoon | clarinet | middle |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 20 to 27 | 3.5 | 6.0 | 8.1 | 5.0 | 7.1 | 6.3 | 5.6 | 4.4 | 10.2 | 4.6 | 5.8 |
| 27 to 36 | 2.8 | 3.6 | 8.3 | 3.3 | 4.0 | 4.0 | 5.2 | 3.4 | 9.2 | 3.8 | 3.9 |
| 36 to 48 | 1.0 | 2.4 | 5.3 | 2.8 | 1.7 | 1.9 | 3.1 | 1.5 | 8.5 | 2.7 | 2.6 |

So the speed was to be 36 a second (**wrong, see below: it is 20**). The rule had not said whose movement decides if the kinds differ; it is read by the middle kind. By the horn or the bassoon alone it would be faster. The tuba's notes are too low to read so high.

**The 36 was the measure's own fault** (27.12, 07:43, found by the strings' work, before any network but the tuba was taught with it). A window of four cycles every two weakens what moves near its limit, so the floor looked too low. Tones whose partials do not move at all, in steady noise, stand 1.7 to 3.4 dB over that floor at 27 to 36 a second.
With that taken off at each note's own pitch (notes of 240 to 350 Hz, the only ones that reach the floor's band), dB:

| a second | baritone | flugelhorn | horn | trombone | trumpet | English horn | oboe | flute | bassoon | clarinet | middle |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 20 to 27 | 1.4 | 3.5 | 5.7 | 2.1 | 5.2 | 4.8 | 3.1 | 1.6 | 6.1 | 1.5 | 3.3 |
| 27 to 36 | 1.3 | 1.6 | 7.3 | 1.1 | 2.7 | 2.3 | 2.8 | 0.9 | -0.8 | 0.7 | 1.5 |

The rule asked for 3 dB from 27 to 36 a second. The middle kind has 1.5, so by the rule 20 stays; only the horn moves faster. The tuba of seed 3 and its control were taught with 36, both alike, so what the control says of the cure holds.
*Decided with the coordinator, before any of them was taught:* **20 for every kind still to come**, the horn too; the tuba's second seed has 36 as its first, so the pair stays a pair. The horn's own partials would have asked for more: if the horn fails its bar, this is the first thing to look at.
The lower strings measure theirs with the same fault taken off, and choose by it: 48. The two scripts agree on still tones of 312 to 350 Hz within 0.4 dB (2.2 to 2.6 here and 2.3 there at 20 to 27 a second, 2.1 to 2.2 and 1.6 to 1.9 at 27 to 36, 1.4 to 1.6 and 1.3 to 1.5 at 36 to 48).

### Eight draws (27.12, 02:43, before the round; decided with the coordinator)

One draw decides nothing: today's tuba has 0.25 to 0.51 at the starts from draw to draw. So the kept songs are played by eight draws, of the new network and of today's, and the bar compares the means; the worst draw is told beside each mean, and jumps and the loudest frame are the worst draw's. Single notes stay at one draw.
A performer's eight draws are eight curves, each by a draw of its own. Of today's performers (horn, clarinet) there is one play only, and it stands for them.

*The ruler changed after the tuba's trial.* In two of the new tuba's eight draws movement read 1.0 instead of 0.3: three frames of one low note (key 33) were read an octave too low, where the sound has nothing at half its pitch (80 dB under its strongest partial). `../instruments/hear.py` now drops runs of at most 8 frames
that lie 11 to 13 half-tones off the note. It is no fault of the network's, and the trial's verdict does not rest on it.

### The copies in other paces (27.12, 03:20, before the round)

The strings' performers swing too little, partly because the copies of their lessons cut the peaks off. Ours are made at paces from 0.4 to 1.1, so they were measured, held notes of the lessons against three copies of each:

| | winds: lessons | copies till now | `between` | brass: lessons | copies till now | `between` |
|---|---|---|---|---|---|---|
| level swing, dB | 0.75 | 0.63 | 0.64 | 0.70 | 0.63 | 0.64 |
| tremble, cents | 0.41 | 0.32 | 0.38 | 0.58 | 0.58 | 0.66 |
| overshoot, cents | 7.1 | 5.4 | 6.2 | 21.8 | 16.6 | 18.6 |

The round takes `between` (`../instruments/teach.py`). A vibrato made quicker with the pace is no matter here: 2 held notes of the winds' lessons and 5 of the brass's have enough of one to be timed. A way that kept every swing at its own speed was tried and was no better, so it is not in the code.
What still is missing in the level's swing is not explained; a part must be which notes are counted, for a note squeezed under 0.7 s is no longer among them.

### Why the cure's starts and movement read worse (27.12, 04:01, before the round)

Studied on learned music (three takes, eight draws of each network) and single notes; the kept song's draws were only read again.

*Movement* was the ruler's fault (above). Of 16 plays of the learned takes none breaks out: 0.23 to 0.27 today's, 0.30 to 0.33 the new one's, whose brightness swings a little farther from the players' (1.42 against 0.97 spreads).

*Starts*, 0.31 today's and 0.43 the new one's in the mean on the learned takes. It is not that breath and tone come apart: the new network's level lies within 1.2 dB of the recording from 40 ms before a note to 140 ms into it, today's within 2.2, and the tone alone runs with the whole. The calming has no part in it either.

- The hiss at a start is measured against the same note's middle. At the attack the new one is right (-54.0 dB under the whole, players -54.1, today's -51.5); in the middle it hisses 2.4 dB too much (-60.7 against -63.1; today's 2.0). So this miss, the only one that stands in all eight draws (0.34 against 0.20), belongs to the held note, 60 dB under it.
- The rise counts back to where the sound was last 20 dB under the note. There are eight such notes, and in some the rest before the note lies just at 20 dB, so the count jumps by over 100 ms from draw to draw: 0.15 to 1.43 from one network. This makes most of the mean's swing.
- At joins the new one dips 0.7 dB less than today's, and both less than the players (14.9, 15.6, 16.8 dB).
- On the two takes of single notes it did not learn, its level at the start is farther off than today's (1.9 to 2.9 dB against 1.0 to 1.9), and so it is later in the note. That is 16 notes, too few to say more; the round's kept notes will tell.

What is not known: why the new one was worse in all eight pairs of the kept song at the rise and the dips too. The bar stays as it is written. If an instrument misses by its starts alone, the verdict tells which of the three measures did it.

### The bar's allowance, measured anew (27.12, 01:42, before the round's first step; decided by the coordinator)

"No worse than today's best" allowed 0.1 dB of colour, 0.05 at the starts, and 1 dB for each noise band, taken from the horn's two seeds alone. Tried on networks whose answer is known, it failed the horn's own second seed (one noise band, 1.3 dB) and the clarinet's
(colour at rest 0.27 dB, starts 0.09, two noise bands 1.3 and 1.8 dB), which were made in the same way as the first. A network as good as today's would have failed. The allowance is now what these pairs differ by:

- both colours and "all" 0.3 dB; starts 0.1 (0.05 since the steadier reading, next section); each noise band 2 dB; movement (0.06) and each third of the single notes (0.7 dB) as before.

This comes from two pairs only. Against its looseness: of two seeds that pass, the better one ships (fewer numbers worse than today's); if both are worse than today's in more than half of the numbers, the coordinator is asked, and today's stays until then.

**Movement over 24 draws** (27.12, 01:43, before the round): the figure wanders by 0.013 to 0.023 from three draws to the next (found on the strings), as much as seeds differ. So the middle seed, and whether performers are told how a note is played, are decided by the curves' movement over 24 draws on the kept songs (`../curves/judge.py`), not by one draw.
The bar itself stays on the sound of one draw, with its allowance. The vibrato's rate, depth and swing in loudness are told beside it: the strings' performer plays the swing too small.

### The starts, read more steadily; and one control (27.12, 04:15, before the round's first step)

*The reading.* The rise counted back to 20 dB under a note's body and jumped with the rest before it. Five readings were tried on today's tuba alone (learned music, eight draws): the old one moves by 0.055 from draw to draw and does not see attacks made slower (0.22 and 0.13);
how far the level lies under the body from 50 ms before a note to 150 ms after it (`near.slowness`) moves by 0.008, sees them (0.13 and 0.84), and counts 102 notes for 59. It takes the rise's place in our "starts", on both sides alike.
*Its allowance.* Networks taught alike differ by 0.04 (horn) and 0.01 (clarinet) in it, one draw each, so 0.05 for sound networks, not 0.1. Of performers there is no such pair; theirs stays 0.1. The trial's tuba has 0.31 against today's 0.21: it still misses.
Both, the reading and the 0.05, were set after the trial had been seen, and at 0.1 the trial's tuba would just have passed. The reason for them stands without it. From here on neither changes until the round is judged (agreed with the coordinator).

*Is it the cure?* The trial was already the control, for one seed: same lessons, seed, steps and code. Each start's level against the recording's, a play's own loudness taken off, eight draws (`last.py control`; its window chosen on today's tuba by attacks made slower, its rule written before this pair was read by it):

| | starts | with the cure | without | difference |
|---|---|---|---|---|
| never learned (the kept song, two takes of single notes) | 61 | 1.85 dB | 1.79 dB | +0.07 ± 0.20 |
| learned | 78 | 1.80 dB | 1.77 dB | +0.03 ± 0.12 |

A first run without the loudness taken off read nonsense (the proof's recordings lie at another gain) and a second, in windows of 6 ms, ripple; both are void. **This corrects the section on the causes above:** that the cure's starts were nearer in learned music and farther off on notes never learned was the loudness of the whole notes
(on one kept take it plays 2 dB too softly throughout), not their starts. The calming has no part in the starts (kept song 0.48 with, 0.49 without).

*Worse as a crowd, though each start is as near* (27.12, 04:16): the signed difference tells why. How slowly a note comes (the reading above, ms), ours less its own recording's, eight draws:

| | notes | players | with the cure | without |
|---|---|---|---|---|
| the kept song | 44 | 57 | -7.1 ± 5.2 | -1.2 ± 4.6 |
| learned music | 102 | 48 | -11.1 ± 2.3 | -3.4 ± 1.8 |
| kept single notes | 17 | 48 | +1.1 ± 1.9 | +3.3 ± 3.5 |

In music the cured network's notes come too soon or too quickly, nearly all in one direction (15 of 102 learned ones are slower than the player's; 33 without the cure). Today's miss both ways and cancel in the crowd. In learned music it also makes a slow beginning less slow (0.76 of the player's differences are left, 0.94 without).
Whether the sound begins earlier, rises quicker, or the rest before it is less quiet is not told apart, nor why the cure does it.

*The control in the round* (asked by the coordinator): the tuba's seed 3 once more without `--noise 3`, all else alike, `--slowed` too. What will be concluded:

1. The level's miss at unlearned starts is greater with the cure by 0.3 dB or more, and by more than its error: the cure costs them. Winds and brass that miss on their starts keep today's network, and the lower strings hear so before their run.
2. It is less than 0.3 dB for certain, and "starts" on the kept song within 0.05: the trial's starts were chance.
3. It is less than 0.3 dB for certain, but "starts" worse by more than 0.05: the cure does not spoil a start by itself but changes how alike the starts are among each other. The bar decides, as written. This is how the trial's pair reads.
4. Anything between: undecided, told as such; the bar decides.

One seed of each; it cannot tell what another seed would do.

**The control's verdict (27.12, 07:37): outcome 2, it is not the cure.** Seed 3, eight draws:

| | players | with the cure | without |
|---|---|---|---|
| the level's miss, 61 starts never learned, dB | | 1.62 | 1.49 |
| the same, 78 learned, dB | | 1.52 | 1.52 |
| the kept song: starts | | 0.23 | 0.28 |
| of them slowness, dip, noise at a start | | 0.17, 0.40, 0.11 | 0.22, 0.40, 0.21 |
| how slowly a note comes, ms, signed: the kept song | 57 | -0.2 ± 4.4 | -1.6 ± 4.3 |
| the same, learned music | 49 | -6.1 ± 1.9 | -4.5 ± 1.9 |
| dips at joins, dB, signed: the kept song, 17 | 16.8 | +1.6 ± 1.5 | -1.5 ± 1.8 |
| hiss over 5 kHz less the whole, the kept song: attack, middle, dB | -57.2, -66.3 | -55.4, -64.0 | -52.8, -61.2 |

At starts never learned the cure costs 0.13 dB, give or take 0.12: for certain less than the 0.3 that was asked, though perhaps not nothing. The trial's notes that came too soon in the kept song do not come back; whether the slowed chance or the seed did that, these two networks cannot say. Whether this tuba passes the bar is another question, answered in its turn.

### Connected playing for trumpet and trombone (27.12, before any result)

The trumpet's noise at its changes of note is 2.8 dB too strong on what it learned and 4.5 on what it did not. Is it short of real changes? Joined changes from one key to another, learned: trumpet 499 in music and 966 in one player's scales; trombone 128 in music, some 50 between single notes; horn 168; tuba 67.
So the trumpet is not short of joined notes as such: two thirds of what it has are slow scales of one player. The trombone is.

What we hold and had not used for them: the flugelhorn's music (509 joined changes) and two baritones' (508). No other take of trumpet or trombone is left in the collections kept. One more open collection has both, but gives its files to no program; a person would have to fetch it.
Joining single notes ourselves would teach a change that nobody played; lines made by a rule teach the performer, not the sound.

The trumpet's network therefore hears the flugelhorn too, the trombone's the baritones, each as a player with a place of its own, twice as often as single notes (the instrument's own music five times). They never sound in the trumpet's place.
*Rule*: both seeds must pass the bar above with the relative's music. If one fails, both seeds are taught without it, and judged by the same bar. Told beside it, deciding nothing: whether the noise at the changes, 1.2 to 3 kHz, came 1.5 dB nearer to the recording.
A reason for doubt, known before: the one network for all brass heard them too, and had less of this noise by 1.3 to 3 dB, but a worse colour (4.44 against 3.76 dB).

### How a note is played: not told (27.12, 09:58)

Two performers of the brass, alike but for the telling. Starts 0.827 told, 0.639 not; movement 0.310 told, 0.291 not. So the performers are not told.

### The clarinet, seed 3, with the cure (27.12, 10:40): fails

Eight draws. Held noise at 3 to 6 kHz +3.3 dB (today's network 0.2, 2 allowed beside it) and soft single notes 3.66 dB (today 2.91, 0.7 allowed). The rest holds: all 4.05 (4.09), starts 0.18 (0.26), movement 0.22 (0.19). Without the calming movement is 0.54, so the clarinet needs that rule.

*Is it hiss?* **No: the noise is right, the upper partials are too weak.** The bar reads noise over the tone in the same band. Read apart at 3 to 6 kHz, less the recording, nine takes of the kept songs' player, dB:

| | tone under 350 Hz, over | noise under 350 Hz, over |
|---|---|---|
| seed 3, the cure | -4.3, -2.3 | -0.5, -0.4 |
| today's | -1.5, -0.9 | -0.5, -0.1 |
| today's recipe, second seed | +1.6, +1.8 | +0.1, +1.0 |

("Over" is 350 to 520 Hz; higher up the same way.) The calming plays no part in it: 0.1 dB. The tubas of the control, alike but for the cure, have their upper partials alike too, so the cure does not weaken them there; above 350 Hz it teaches nothing, and the clarinet's are weak there as well.
What is left is the draw of the seed, for two seeds of one recipe lie 3 dB apart here, or the changed lessons.

*Asked of seed 4, same recipe (written 27.12 before its first step):* are the partials weak again? **Weak** is a tone at 3 to 6 kHz more than 2 dB under the recordings by `../winds/apart.py`, both under 350 Hz and from there up.

- Weak in both: the lessons or the cure are to blame, and nothing more is taught before it is known which.
- Weak in neither: it was the seed's draw, and the round goes on as it is.
- Weak in one only: not decided, and told so.

The bar is not changed by this, and seed 3's miss stands. From now on every verdict tells tone and noise apart beside it.

*The answer* (27.12, 11:50): **seed 4 passes** (all 3.69 dB, today's 4.09; starts 0.19, 0.26; movement 0.24, 0.19; noises within the bar; the calming is needed), seed 3 had failed, so today's clarinet network stays. The tone at 3 to 6 kHz is 4.4 dB under below 350 Hz (seed 3 4.3) and 1.1 from there up (2.3): weak in one range only, *not decided*. Above it was the seed's draw. Below both seeds agree, and only there does the cure act; the slowed chance is new in both too.

*One control* (11:53, the coordinator's yes, written before its first step): seed 4 again without `--noise 3`, nothing else changed (`last.sh without clarinet 4`). By `apart.py`, tone at 3 to 6 kHz under 350 Hz: **within 2 dB of the recordings blames the cure; still more than 3 dB under clears it; between the two nothing is decided and it is not asked again.** It is no third draw and never goes into the game. The bassoon, mostly under 350 Hz, waits for it; the oboe is taught with the cure, its low notes told apart.

*The control's answer* (27.12, 12:21): **the cure is to blame.** Without `--noise 3` seed 4's tone at 3 to 6 kHz under 350 Hz is 0.3 dB under the recordings, with it 4.4; from 350 Hz up +0.1 and -1.1; its noise is no farther off (-0.3 and -1.4 dB at 3 to 6 kHz under 350 Hz). One seed, one instrument; the tubas' pair had shown no such loss. The control does not go into the game.

*The bassoon* (12:23, the coordinator's yes, before its first step): seed 3 **without** `--noise 3`, with `--slowed 20`, judged by the bars it has had since the round was written; one passing seed is enough. Its noise between the partials under 350 Hz is told apart, so that it is known what leaving the cure out costs there.

*The oboe's answer* (27.12, 13:16; seed 3, with the cure): **passes**, oboe and English horn, one seed as agreed. All 4.30 and 4.30 dB (today's patch 9.89, 11.14), starts 0.24 and 0.18 (3.64, 2.74), movement 0.24 and 0.26 (1.77, 1.69), noises within 3 dB. It passes without the calming too, but movement is then 0.35 and 0.57, so by the rule the calming is needed. Tone and noise apart: the tone at 3 to 6 kHz is 3.8 dB under the recordings below 350 Hz (500 windows, few) and 2.3 from there up; noise within 2.4 everywhere. That is the clarinet's weakness again, and there the cure was to blame; for the oboe it was not tried without.

*The bassoon's answer* (27.12, 13:37; seed 3, **without** the cure): **passes** its bar, its kept single notes against the patch: soft 2.83, middle 3.30, loud 3.33 dB (patch 9.43, 9.40, 8.16), and needs no calming. But that bar does not hear noise by itself, and there leaving the cure out costs much: under 350 Hz the noise is 8.5, 6.9 and 6.2 dB over the recordings (0.2 to 1.2, 1.2 to 3, 3 to 6 kHz), above it 8.0, 6.1, 2.8. Nor is its tone at 3 to 6 kHz whole: 5.2 dB under, 3.3 above 350 Hz. So a weak tone up there is not always the cure's doing.

### Soft notes: a cue for the horn's performer (27.12, 11:38, before it is tuned)

The horn's performer plays soft marks 4 dB too loud. Told -20 to +13 dB in ten steps it answers smoothly, both seeds alike within 0.3 dB, and stays as well in tune at every step; but its range is two thirds of what it is told: for -7 it must be told -12.6, for 0 it must be told -2.7.
So what it is told for each of our marks is a table (`group.py`, `TELL`), a cue's number of the instrument; nothing is laid on what it plays.

*Tuned* on the horn's lines in all our pieces but three; *judged once* on those three: the Rhine journey, the gold's scene, the change of scene after it. One draw, each voice at a place of its own. **It holds if** on the three

1. in each of four ranges of the wanted dynamic (under -5, -5 to 0, 0 to 6, over 6 dB; 20 notes or more of 0.15 s or longer) the middle note is within 1.5 dB of what the mark stands for;
2. notes over 0.3 half-tones off the key are no more than without the table, by half a percent at most.

A lane of the score is not told: it belongs to the mix, as in the game.

*The answer* (27.12, 11:43; the truest of four draws, as the game plays; the table as tuned: -15.1, -10.6, -1.0, 15.5, 17.0): **the first holds, the second does not.**

| wanted, dB | notes | off without the table | with it |
|---|---|---|---|
| under -5 | 87 | +3.2 | +0.5 |
| -5 to 0 | 952 | +2.0 | +0.4 |
| 0 to 6 | 578 | +0.1 | +1.2 |
| over 6 | 1328 | -1.9 | +1.5 |

Over 0.3 half-tones off: 11.6 % of 3,347 notes, 10.7 % without it, half a percent more was allowed; over a whole one 0.3 and 0.2 %. The coordinator takes it all the same, for the quiet beginnings. The three pieces are opened now.

### Quick notes and repeats beside real players (27.12, 11:44; learned and validation takes, each take's own tuning taken off)

| notes over 0.3 / over 0.5 half-tones off | real brass | horn, tuning pieces | horn, pieces aside | real winds |
|---|---|---|---|---|
| under 0.12 s | 61 / 36 % (36 notes) | 32 / 9 | 29 / 13 | 32 / 16 (37) |
| 0.12 to 0.25 s | 19 / 11 % (122) | 13 / 2 | 20 / 3 | 11 / 6 (114) |
| 0.25 s and longer | 2.4 / 0.5 % (4,775) | 3.1 / 0.1 | 6.1 / 0.8 | 1.0 / 0.3 (3,246) |

Few real quick notes, 14 of them a horn's, and perhaps loosely marked: the horn's performer is not shown to be worse than players there; its long notes are.

Repeated notes under 0.3 s, the gap before the second: horn's performer 11 to 12 dB in the middle, 4 to 5 % under 3 dB; the clarinet's 4 dB, **47 % under 3 dB**. Real, notes of 0.3 to 0.6 s: 14 to 15 dB, 1 %, lowest 20 ms before the new note (517); under 0.3 s 13 to 14 dB, 12 to 16 % (44). The network follows what it is asked: the fault is the clarinet's performer's, whose lessons had six such notes.

## The performers of winds and brass: plan and bars (27.12, 11:46, before anything is taught; the coordinator's yes)

1. *Two performers*, winds and brass, each told its instrument and how loud. Both begin from the horn's (`wide-1`).
2. *The winds first, then the brass* whatever the winds' verdict. If the brass misses, the horn goes in with `wide-1` and the cue above: this round never holds the horn up.
3. *Lessons*: the real ones as they are, no altered copies (`more` = 0), and made lines: runs, broken chords, repeats, short notes with rests, leaps up to 24. A quick repeat has the closing and opening of a real one of 0.3 to 0.6 s, its held middle shortened; a pitch changes over in as long as at one of the family's own joined borders. **How players repeat at 0.15 s and faster nobody here has heard: there the lessons are a guess, and it is said wherever a result is told.**
4. *Bounds*: 24 semitones for the leap told and for its own distance. The horn's stretched copies had halved its misses, so if leaps get worse, their absence is the first suspect.
5. *Vibrato* is not made: two of five flute players have it in their lessons. The flute's places lie mostly between those two, none over half.
6. *Three seeds each, two must pass all bars, the middle one by movement (24 draws) is used.* Fewer than two: stop, no fourth seed.

**Bars**, on our lines, the truest of four draws:

- *Repeats* under 0.3 s, each instrument: the middle gap 11 to 18 dB, at most 12 % under 3 dB, its lowest point in the middle within 40 ms of the border.
- *In tune* (over 0.3 / over 0.5 half-tones): 0.12 to 0.25 s at most 19 / 11 % for the brass, 10 / 6 % for the winds; 0.25 s and longer over 0.3 at most 2.4 % and 1.0 %. In the Ride, the horn call, and Hagen's call no instrument worse than today's performer.
- *Soft marks*: within 1.5 dB in the four ranges above on the three pieces kept aside (opened once before), first without a table, then with one.
- *Movement and starts* on the kept songs: no worse than today's by more than 0.06 and 0.1.
- *The flute's held notes* (over 0.6 s), in the finished sound: loudness swings by 0.6 to 1.0 dB in the middle, at 4.5 to 5.3 a second.

*The recipe* (11:49, before anything is taught). `quick.py` puts the made lines together out of the lessons' own pieces, in the performer's own frame: borders, starts, ends, held stretches, by the same player where there is one, else the instrument, else the family; no performer plays them. 3,000 a family, seed 1, kinds: again 0.3, runs 0.2, figures 0.2, short with rests 0.15, groups with leaps 0.15; clarinet and flute (horn) three times as often as the rest, trumpet, trombone, tuba twice. Any dynamic is told, -13 to +14 dB, and the curves depart from it as real ones do.
`FAMILY=winds LOUD=1 REACH=24 MADE=winds.npz SHARE=0.5 teach.py train.py`, seeds 1 to 3, from `wide-1`; the winds' lessons `shared-w`, the brass's `shared-l` (as `wide-1`). A tenth of the made lines is for the exam.
A first look at 300 lines each: repeats under 0.15 s 13 dB (clarinet), 15 (flute), 9 (horn), 0 to 3 % without a gap; notes of 0.12 to 0.25 s over 0.5 half-tones off 0.1 to 1.5 %. Bassoon has no real repeat of its own and borrows the other winds'.

*The winds' answer* (27.12, 12:04): **none of the three seeds passes; the teaching stops here.** Our lines, the truest of four draws, no rule, no cue; seeds 1 / 2 / 3:

| | bar | clarinet | flute |
|---|---|---|---|
| repeats: gap, dB | 11 to 18 | 14.2 / 14.7 / 13.7 | **18.8 / 18.3 / 18.9** |
| repeats under 3 dB | 12 % | 4 / 3 / 4 | 2 / 2 / 2 |
| 0.12 to 0.25 s, over 0.3 / 0.5 | 10 / 6 % | 4.1 / 1.2, 4.8 / 2.0, 3.8 / 1.4 | 5.8 / 1.4, 5.9 / 2.0, 4.6 / 0.9 |
| 0.25 s and longer, over 0.3 | 1.0 % | **4.6 / 4.1 / 4.6** | **4.2 / 5.1 / 4.9** |
| the Ride, over 0.3 | today's 5.0, 5.1 % | 3.1 / 3.2 / 3.0 | 4.0 / 3.8 / 3.8 |
| Hagen's call, over 0.3 | today's 0.0, 0.5 % | **3.2 / 2.1 / 3.5** | **4.2 / 3.8 / 1.4** |
| softest marks, dB off | 1.5 | **-3.0 / -3.0 / -2.9** | -0.9 / **+1.8** / +0.1 |
| -5 to 0 dB, dB off | 1.5 | -1.1 / -1.3 / -1.4 | **-1.9** / -0.7 / -1.3 |

Movement, starts, the other winds, and the flute's vibrato were not measured. At 0.15 s a note and faster (clarinet 189 repeats, flute 50) the lessons are a guess.

*What it did*: the repeats are cured, in every seed. *What is left*: long notes, most after a leap of 4 and more, land 0.35 to 0.4 half-tones off and stay there.

*"Today's" was no performer alone.* `../clarinet/piece.py` lays three correcting rules on what the clarinet's performer draws (`tuning.py`). Without them it has 12.8 % of the long notes and 40.8 % of the Ride's over 0.3 (seed 2, without any rule: 4.1 and 3.2). So the figures for our clarinet lines told before this are the rules', not the performer's.

*A stricter choice among the draws* (a study on seed 2's clarinet after the verdict; no bar changes by it): a note may stray 0.5 half-tones at no cost when the truest of four is picked (`../curves/breath.py`, `STRAY`). With 0.2 the long notes over 0.3 are 1.7 %, the Ride's 2.2 %, repeats 15.4 dB. Hagen's call stays at 2.1 %. It is the choice there is, no correction of what is played, and costs nothing.

*Two bars were pooled over the winds and fit neither instrument.* Real long notes over 0.3: clarinet 0.3 %, flute 2.8 %; real flutes' gap at repeats of 0.3 to 0.6 s 20 dB (28 notes), so ours is like theirs. Found after the verdict, which stands.

*Why long notes land off* (27.12, on the processor). Not the lessons: after leaps of 8 and more 5 % of the made lessons' long notes are over 0.3 half-tones off at 40 to 90 ms and none in the middle; the performer on the same notes 56 and 15 %, with half the chance 48 and 7. Asked at many distances where it would go next, it lands the less exactly the farther it stands: 0.09 off (middle) from 0.7 to 1.5 half-tones, 0.61 from 3 to 5, 2.6 from 8 to 12, and makes up the rest in steps that end 0.1 to 0.3 short. It hears the distance (`REACH`), but only through layers that flatten large numbers. A likely reason, not proven; a part is that players take differently long.

*The cure tried: `STRAIGHT=1`* (12:10, before its first step; the coordinator's yes). The last layer is handed the distance still to go as well (`teach.straight`), one number, learned like the rest; a performer without it has noughts there and plays the same bits (checked). One seed (1) of the winds' recipe, nothing else changed, `run/straight-1`. On the made lines kept for the exam, long notes joined to the one before after 5 half-tones and more, 8 draws, no choice among them (`leaps.py`): the three old seeds have 34.5, 32.8, 34.8 % over 0.3 at 40 to 90 ms and 12.8, 10.6, 9.5 % in the middle. **It works if both means at least halve: at most 17.0 and 5.5 %.**

- *If so*, the old seeds are not judged again. The round is this seed and two more (2, 3) of the new recipe; the choice of the truest draw and the cues are settled on pieces already seen; bars for each instrument from its own real players are pushed before anything unseen is drawn; the judging is on **the oboe's lines of all our pieces and `rheingold_morning`**, which no seed has played (they often double the clarinet's tune). Two of three must pass.
- *If not*, the three old seeds are judged a last time, on the same unseen lines.

**The bars for each instrument** (12:15, before any unseen line is drawn; they take the place of the pooled ones above, whoever is judged). In `bars.py`, from the instrument's own real players (`REAL`):

| | clarinet | flute |
|---|---|---|
| gap at repeats under 0.3 s: the middle half of real ones of 0.3 to 0.6 s | 15 to 21 dB (77) | 15 to 25 (28) |
| of them under 3 dB; the lowest point | 12 %; within 40 ms | the same |
| 0.12 to 0.25 s, over 0.3 / over 0.5 half-tones | 10 / 6 % (its own 23 notes would allow 22 / 9) | 6.5 / 2.2 % (46) |
| 0.25 s and longer, over 0.3 | 0.3 % (1,044) | 2.8 % (894) |
| the same, a whole half-tone | none | none |
| marks, each of four ranges, with the cue | 1.5 dB | 1.5 dB |
| kept songs, finished sound (`kept.py`, 8 draws): movement, starts | today's performer *with its four rules* + 0.06, + 0.1 | today's patch, the same |
| held notes over 0.6 s, finished sound | | loudness swings 0.6 to 1.0 dB in the middle, at 4.5 to 5.3 a second |

Beside today's performer by piece is dropped: its figures were its rules'. The truest of four draws with 0.2 half-tones free (`group.py`, `FREE`; the game's `stray`): settled on seen pieces with the old seeds, whose clarinets' long notes over 0.3 went from 4.1 to 4.6 % to 1.9 to 2.0 (seeds 1 and 2). Cues are tuned on seen pieces for the performer to be judged. If only the clarinet's long notes miss, and none by a whole half-tone, the owner hears a pair and decides (the coordinator).

*A first look at the kept songs* (old seed 2, no verdict): the clarinet's movement 0.74, today's 0.58, starts 0.59 and 0.57; flute 1.09 and 0.33, its patch 2.18 and 1.67. What the clarinet has too much of is the slide from note to note (2.7 to 3.0, today's 1.2, which a rule halves). A performer that cannot land in one step slides longer.

*The trial's answer* (27.12, 12:20): **it works.** `straight-1`: 8.6 % over 0.3 at 40 to 90 ms (at most 17.0 asked, the old seeds 34) and 4.0 % in the middle (5.5; 11.0), 1,008 notes. So the old seeds are not judged again, and seeds 2 and 3 of this recipe are taught (12:22).

*For the game's player*: the last layer has one column more, the distance in semitones to the note that is due, as the first of the nine numbers it hears, **held within 24**, not scaled. Columns: what the notes tell and the manner, the distance, the nodes. Two bounds are the performer's own and belong into its file: a leap told is held within 24 (12 in older ones), then divided by 6 as ever; the distance heard within 24 (**8** in older ones: 14 stands in the code, but all nine numbers are held within 8 after it; the other eight still are). `example.py` makes a small performer of made-up weights and its answers, `straight.json`; `../live/game_file.py` writes such a performer as a file of kind 4, with both bounds and whether its last layer has the distance, read from its `how.json`; `wide-1` has the old bounds (wide were its lessons) and stays of kind 2.

*How these performers are told loudness* (the same for the horn's; not as the violins'): two numbers a note, this one's dynamic and the next one's, in tens of dB, from our mark by the instrument's table (`TELL`). What it draws is its departure from that, so the dynamic is laid back on, eased over a tenth of a second, with `BRIGHTER` times as much brightness; the draws are picked by pitch alone; and in the mix the sound is brought from the real dynamic to our mark's. `example.py` has it in numbers (`dynamic`, `laid`).

*Settled on seen pieces* (27.12, 12:31, with seed 1, before anything unseen is drawn). `bars.py tell` tunes the table in three rounds, for each performer by itself: all four ranges come within 0.3 dB, clarinet -7.5, -3.9, 1.0, 11.6, 15.1, flute -14.5, -4.9, 0.6, 9.1, 13.8. **Four draws, as everybody has in the game**, not eight. The clarinet on all seen pieces, four sets of draws, 3,700 notes of 0.25 s and longer in each:

| | 4 draws | up to 8 |
|---|---|---|
| over 0.3 half-tones off | 0.5, 0.1, 0.2, 0.4 % (0.3 allowed) | 0.0, 0.1, 0.1, 0.1 % |
| a whole half-tone off | 1, 1, 0, 2 notes | 1, 0, 0, 0 |
| gap at quick repeats (15 dB asked) | 14.5, 14.8, 14.7, 14.5 dB | 14.1, 14.3, 14.5, 14.5 |

None of the five is heard alone: the Vorspiel's waves at 164 (it hardly sounds), 168 and 252 s and the Rhine journey at 11.5 and 175 s, among 17 to 27 winds and brass. A second four would be drawn for 7 to 9 % of the clarinet's phrases, 18 to 20 % of its music, and make those wait twice as long before their first note (four cost 1.5 to 2 % of a thread: 20 ms for a phrase of a second, 2 s for the longest, of 114 s). The flute passes every bar with four. The bars stay.

**Short notes after wide leaps: one bar more** (12:50, before anything unseen is drawn, but after seed 1 was counted on seen pieces). The game's player found it: `wide-1` on a phrase of six notes, 200 times, the truest of four draws; the fifth is 0.15 s long after a fall of 16 half-tones:

| that note, half-tones off | middle | nine tenths under | worst |
|---|---|---|---|
| `wide-1`, horn, in the game | 0.46 | 2.68 | 8.27 |
| the same in Python | 0.52 | 3.06 | 8.18 |
| the winds' new recipe (`straight-1`), clarinet, in Python | 0.03 | 0.14 | 0.44 |

So the game's player is right, `wide-1` is not good enough, and the horn waits for the brass's round, taught by the new recipe.

`short.py` counts notes under 0.25 s, 8 half-tones and more from the one before and at most half a second after it, by the middle of their second half:

| | 0.12 to 0.25 s: notes | over 0.3 | over 1 | under 0.12 s: notes | over 0.3 | over 1 |
|---|---|---|---|---|---|---|
| real winds | 16 | 12.5 % | 0 | 12 | 16.7 % | 0 |
| real winds and brass | 23 | 21.7 % | 0 | 18 | 33 % | 0 |
| `straight-1`, clarinet, three sets of draws | 68, 72, 71 | 7.4, 8.3, 11.3 % | 2.9, 4.2, 4.2 % | 36, 35, 33 | 14, 20, 12 % | 5.6, 2.9, 6.1 % |
| `straight-1`, flute | 37 | 2.7 % | 0 | 40 | 30 % | 12.5 % |
| `winds-1`, clarinet | 69 | 20.3 % | 4.3 % | 36 | 13.9 % | 2.8 % |

*The bar*, for clarinet and flute alike, over three sets of draws together: of the notes of 0.12 to 0.25 s **at most 12.5 % over 0.3** half-tones, and **at most 2.4 % over a whole one**: no real player's of 41 was, and one in 41 is the least such a count can tell. Under 0.12 s, where the lessons are a guess, it is told and not judged. By it seed 1's clarinet would miss on the seen pieces (8 of 211 a whole one off, 3.8 %), its flute pass. The far ones do not come from long phrases, where one draw must be right everywhere: 5 of 42 in phrases of one note, 6 of 105 in those of 40 and more. Four of them are single notes of 40 to 90 ms after a rest in Alberich's scene, which hardly sound at all.

*Always the same notes?* (`again.py`, `straight-1`, ten sets of draws of the seen lines, each line of each set with a chance of its own; in the three sets above some lines shared theirs.)

| | clarinet, 0.12 to 0.25 s | flute | clarinet, under 0.12 s | flute |
|---|---|---|---|---|
| notes, times played | 73, 730 | 38, 380 | 30, 300 | 38, 380 |
| over 0.3 half-tones off | 9.5 % (7.5 to 11.8) | 7.4 (5.1 to 10.4) | 15.0 (11.4 to 19.5) | 33 (29 to 38) |
| over a whole one | 2.3 % (1.5 to 3.7) | 1.3 (0.6 to 3.0) | 7.7 (5.2 to 11.2) | 14.7 (11.5 to 18.7) |
| misses fall on; by chance alone they would | 15 notes; 13 to 17 | 4; 4 to 5 | 11; 13 to 19 | 29; 26 to 33 |

In brackets the 95 % range. **From 0.12 s up it is chance, not certain notes**: hardly one misses twice in ten. All 17 of the clarinet's fall short of the way, in 16 the middle of the second half 12 to 51 % of the leap before the key and one silent; none lands on the old note or passes the new one. Now and then the way over is too slow for so short a note. Ten of the 17 are slurred, 16 are loud or middling, and leaps over the old bounds are not among them. Under 0.12 s one thing is not chance: **a single note of 60 to 75 ms after a rest of a third of a second (Alberich's scene) stays silent in a quarter of its draws**; and the flutes' of 60 ms in the storm land anywhere, before and past the key.

*How the unseen lines are judged* (13:06, before the first is drawn): all bars by one set of draws, but the short notes after leaps by ten sets together, the share against the bar (12.5 and 2.4 %), its range told beside it. Seeds 2 and 3 are taught (13:00); each seed's tables are tuned on the seen lines first.

**The winds' verdict** (13:41): **none of the three seeds passes; the teaching stops here.** The unseen lines (the oboe's of all pieces, and the morning), no rule on the curves, four draws; seeds 1 / 2 / 3:

| | bar | clarinet | flute |
|---|---|---|---|
| gap at quick repeats, dB | 15 to 21; flute 15 to 25 | **14.8 / 14.7 / 14.0** | 17.2 / 15.9 / 16.7 |
| 0.12 to 0.25 s, over 0.3 half-tones | 10 %; 6.5 | 0.6 / 0.5 / 1.3 | 0.7 / 0.9 / 0.8 |
| 0.25 s and longer, over 0.3 | 0.3 %; 2.8 | 0.3 / **0.4** / **0.6** | 0.3 / 0.8 / 0.7 |
| of these a whole half-tone off (some 2,750) | none | **2 / 1 / 1** | **1 / 3 / 6** |
| after leaps, 0.12 to 0.25 s, ten sets: over 0.3 | 12.5 % | 7.9 / 6.0 / 6.8 | 5.7 / 4.9 / 6.4 |
| the same, over a whole one (95 % range) | one in 41 | **2.8** (1.9 to 4.2) / 1.1 (0.6 to 2.1) / 2.4 (1.6 to 3.7) | 1.3 (0.7 to 2.4) / 1.2 (0.7 to 2.2) / 2.3 (1.5 to 3.5) |
| marks, the farthest of four ranges, dB | 1.5 | +1.2 / **+1.5** / +1.5 | **-4.5 / -4.3 / -4.7** |
| kept songs, finished sound: movement | today's + 0.06: 0.64; patch 2.18 | **0.79 / 0.76 / 0.80** | 1.14 / 1.12 / 1.13 |
| starts | 0.67; 1.67 | 0.62 / 0.48 / 0.59 | 0.39 / 0.36 / 0.35 |
| told: under 0.12 s after leaps, over a whole half-tone | | 13 / 14 / 11 % | 13 / 20 / 11 % |

- *The flute's marks* miss by the letter, and the bar was the wrong one for borrowed lines. Its loudness goes by the register, some 6 to 7 dB under the mark at keys 60 to 69 and 2 to 4 over it above 85, as real flutes' does (7 to 14 dB from low to high); its tables were tuned on its own lines, which lie higher. On the oboe's (middle key 74) it is 3.8 dB too soft, of which its keys explain 3.0 to 3.2 and 0.4 to 0.6 are left. The morning's own flutes, 32 notes: 1.0 / 3.0 / 2.7 dB too soft, 0.3 over / 1.0 / 0.3 under what the keys explain.
- *The long notes a whole half-tone off*: 14 in all, none alone, 11 to 28 winds and brass beside each. They are the oboe's notes; in the two instruments' own music (seen pieces) the flute had none in one set, the clarinet none to two.
- *The clarinet's movement*: today's performer has 0.58 with its four rules, one of which halves the slides; the same cause as with the old seeds.
- Under 0.12 s the lessons were a guess, and it shows.

**The brass's round** (13:43, before its first step; the coordinator's yes, though the winds missed). The winds' new recipe (`STRAIGHT=1 REACH=24 LOUD=1 FAMILY=brass MADE=brass.npz SHARE=0.5`), lessons `shared-l`, from `wide-1`, seeds 1 to 3, `run/brass-N`. Four draws, 0.2 free, no rule on the curves. Two of three must pass, instrument by instrument; the middle one by movement is used.

The tables (`bars.py tell`) are tuned on each instrument's own lines of all pieces but three; judged is on those three, the Rhine journey, the gold's scene and the change of scene after it. Short notes after leaps are too few there and are counted on all its lines, ten sets.

| | horn | trumpet | trombone | tuba |
|---|---|---|---|---|
| gap at repeats under 0.3 s, dB | 10 to 16 | 10 to 20 | 15 to 22 | 12 to 21 |
| of them under 3 dB; the lowest point | 12 %; within 40 ms | the same | the same | the same |
| 0.12 to 0.25 s, over 0.3 / over 0.5 half-tones (the family's; its own are too few) | 19 / 11 % | 19 / 11 | 19 / 11 | 19 / 11 |
| 0.25 s and longer, over 0.3 | 1.9 % | 1.3 | 3.4 | 10.2 |
| the same, a whole half-tone | none heard alone; every one named | the same | the same | the same |
| short notes after leaps (0.12 to 0.25 s): over 0.3 / over a whole one | 21.7 % / one in 41 | the same | the same | the same |
| marks, each of four ranges of 20 notes or more, **on its own lines alone** | 1.5 dB | 1.5 | 1.5 | 1.5 |
| kept songs, finished sound: movement, starts | today's + 0.06, + 0.1 | the same | the same | the same |

From the real players' own recordings, sealed ones left out. Of short notes after leaps all real brass has 7, three of them over 0.3; so winds and brass stand together there (5 of 23), and it stays a rough bar. That a whole half-tone off counts only where it is heard alone is new, and was set after the winds had one to six such notes in tuttis.

*The bassoon once more* (the same yes): seed 3 again **with** `--noise 3`, nothing else changed. Its bar as before, and noise and tone apart beside the seed without. Right is what passes and has noise and tone within some 3 dB under 350 Hz; if neither is, the bassoon stays on its patch for this round.

*That seed 2 was picked for the winds' pairs* was decided after the judging, by its results: the owner's ear judges it, no number of ours does.

**Why the clarinet's movement misses** (13:56, on the processor; nothing taught). Movement is the mean of twelve parts. Seed 2 has 0.76, today's performer with its four rules 0.58: a sum of 2.2 more over the twelve. The slide has 1.3 of it (2.48 for 1.21), then tremble 0.6, the pitch's drift 0.4, the vibrato's depth 0.3: what the four rules smooth. First pitch and joins are better than today's.

But the slide is hardly the performer's fault. The real player's own curves, played by the same network:

| the kept song played from | movement | slide | tremble |
|---|---|---|---|
| the real curves as they are, a value each 10 ms | 0.19 | 0.39 | 0.28 |
| the same through the performer's steps of 20 ms, straight between (a perfect performer) | 0.46 | 2.07 | 0.78 |
| seed 2 | 0.76 | 2.48 | 0.89 |

The way between two joined notes (10 to 90 % of it) takes a real clarinet 15 ms, the same curves through the steps 30, seed 2 26. So **the steps of 20 ms double the way, whoever plays**, and no lesson at this step can teach it shorter. Without that the slide would cost some 0.14 less, and seed 2 would stand near 0.62, inside the bar of 0.64 (reckoned from the two rows, not measured). The old rule "the way in half the time" mended the steps, not the performer. What is left to the performer is drift and vibrato where a clarinet has none: 0.65 and 1.13, a perfect one 0.08 and 0.25.

*The flute's vibrato in the finished sound* (kept song, 8 draws, 440 held notes over 0.6 s): loudness swings 0.46 / 0.45 / 0.53 dB (seeds 1 to 3) at 5.2 a second, the player's own 0.96 at 5.1. Asked were 0.6 to 1.0: **misses**, half as deep as it should be, at the right speed.


**The steps, and another way of drawing between them** (27.12, 14:27 to 14:40, on the coordinator's order; nothing taught). On learned takes, two a player, not on the kept songs. A step is the mean of two values 10 ms apart, and until now the curve went straight from mean to mean. Where the pitch leaps, that mean itself says between which two values it leapt, and there the leap goes back (`between.py`, `LEAPS=1`); all else stays drawn as before. Distances from the recording in the finished sound, 0 is best:

| | 10 ms steps | straight | leaps put back | the grid begun at each note |
|---|---|---|---|---|
| horn: slide, movement | 0.14, 0.34 | 0.20, 0.32 | 0.13, 0.32 | 0.19, 0.32 |
| violin: slide, movement | 0.13, 0.18 | 0.28, 0.19 | 0.11, 0.16 | 0.23, 0.18 |
| clarinet, in a first form of the rule | 0.29, 0.24 | 1.67, 0.38 | 0.28, 0.25 | 1.24, 0.33 |
| the clarinet's performer, seed 2, six draws, the first form | | 1.78, 0.55 | 0.68, 0.45 | |
| the horn's performer, seed 1, six draws | | 0.28, 0.52 | 0.23, 0.54 | |

The first form let the pitch turn back where two leaping steps follow each other (58, 61, 59.5, 68.5), which is the usual case; now the two share the way between them. The check file for the game showed it. A leap is 0.7 half-tones and more over two steps, one way. The horn's dip before a step grows with its performer, 0.74 to 0.92. Keeping each step's own mean everywhere mends the slide as well, but the performers then tremble more (clarinet 0.36 to 0.61). `pick.json` (`pick_example.py`) holds the drawing and the pick below in made-up numbers for the game.

*The flute's shallow swing is the performer's*: 0.46 dB in its curves already, the player's 0.96; the steps cost 0.06 of it, the sound network nothing. It waits for the next teaching.

**Notes that never sound** (14:17). The truest of four draws was picked by pitch alone, and a silent note has a pitch in the curves too. A note whose loudest step, past its first fifth, stays more than 14 dB under its asked loudness now counts as an octave off (`group.py`, `SOFTEST`). The bound is the lessons': of some 6,600 learned notes 20 lie under it, most wholly silent, so probably in the score and never played (8 of the clarinet's 957, 9 of the flute's 903). From them the performers learned their silences. The next lessons leave them out (`teach.py`); then the rule goes. A first bound, silence in the note's middle, was a guess and let two such notes through.

*In our own pieces* (seed 2, that pick, ten sets, the old drawing): of 73,588 clarinet, 46,962 flute and 57,896 oboe notes of 0.12 s and longer 45, 22 and 18 lie over a whole half-tone off, and 2, 1 and 0 are silent; none of them has three voices or fewer beside it. Of the shorter ones (35,072, 38,588, 46,164) 98, 187 and 268 are off and 47, 127 and 114 silent; nine of all those have three voices or fewer beside them, all of 23 to 63 ms: Alberich's scene at 448.7 and 449.7 s (first clarinet), the forging at 115.7, 116.9 and 117.5 s (each wind once or twice, the other two sounding the same key).

**The kept songs with the leaps put back** (14:42, once, seed 2, eight draws). The clarinet: movement 0.76 to **0.67, its bar 0.64: still a miss**, by 0.03; starts 0.48. Its slide is mended, 2.48 to 1.14, better than today's performer with its rule (1.21). What is left is a vibrato (1.18) and a drift (0.65) that a clarinet has not, and tremble (1.14, before 0.89): the performer's, for the next teaching. The flute passes: 1.12 to 1.10, starts 0.36.

*Once more with the leaps put back* (14:55, one set): of 7,343, 4,713 and 5,791 longer notes 3, 2 and 1 off, none silent; of the shorter ones 13, 36 and 33 off or silent, one of them with fewer than four voices beside it (the forging, 116.3 s, oboe, 65 ms). Three sets were planned; the count was in the way of the hand-over, so one was run.

*What the game gets* (`ship.py`): the performer's file is made by `../live/game_file.py`, the players' places, tables and constants by `../winds/ship.py`.

### The next teaching of winds and brass: one list (27.12, 14:56; not begun, and not before the brass's judging, the bassoon and the horn's dip are done)

One teaching for all of it. What each fault would need in the lessons; the needs are proposals, none is tried.

| What it is to mend | How it stands | What the lessons would need |
|---|---|---|
| Notes that never sound | 20 of some 6,600 learned notes are in the score and not in the recording | Leave them out, by the measure of `group.loudest`, cutting the breath there. Then `group.unheard` goes |
| The clarinet's held notes sway and tremble | vibrato 1.18, drift 0.65, tremble 1.14 on the kept song; a perfect performer 0.25, 0.08, 0.78 | First find out whether it takes them from the other winds, whose lessons it shares, or from its chance: the same held notes at the flute's and at the clarinet's place, and with less chance. Then more held clarinet notes, or fewer of the others' |
| The flute's swing is half as deep | 0.46 dB, the player's 0.96, in the performer's curves already | More weight on the held notes of the players with a vibrato; the ones without pull it down. Its place in the blend is to be looked at first, which needs no teaching |
| The gap between repeated notes | the clarinet's 14 to 15 dB, 15 to 21 asked | Repeated notes from the players' own recordings, more of them under 0.3 s |
| Short notes after leaps | over 0.3 half-tones off in 1 to 3 % as counted over all, up to 8 % of the hardest | Real ones: 23 in all the lessons. The made lessons teach the pitch, but nobody's way there |
| The bassoon's high notes are too noisy | from 350 Hz up, 1.2 to 3 kHz, soft: the noise 26 dB under the partials, the player's 32, the patch's 40 | The figure stands with the wrongly read notes left out (26.2 against 32.2) |
| The bassoon's performer loses its key too often | 5.7 of a thousand longer notes over a half-tone off or silent, the clarinet's 0.7 | It learned from single notes alone: phrases of a real bassoon, or if none may be used, the other winds' music moved down to its keys and played at its place |
| Some single notes are labelled an octave off | 245 of 5,803 held ones, the flute's worst: 97 of 550; the music's takes none | Teach from the corrected copies ("Wrong octaves", below) |
| The bassoon's phrasing | learned from single notes, no music | Real phrases of a bassoon, if any may be used |
| Notes of 0.15 s and shorter | a guess, in all of it | The same: there are hardly any to learn from |

Its bars are set and pushed before its first step, from real players, as this round's were.

**The bassoon with the cure** (15:10). Passes its bar: soft notes 2.75 dB off, middle 3.33, loud 4.04 (its patch 9.43, 9.4, 8.16); no calming needed. Tone and noise apart, at 0.2 to 1.2, 1.2 to 3, 3 to 6 kHz:

| | under 350 Hz: tone | noise | 350 Hz and over: tone | noise |
|---|---|---|---|---|
| without the cure | +0.2, -1.8, -5.2 | +8.5, +6.9, +6.2 | +0.6, -0.5, -3.3 | +8.0, +6.1, +2.8 |
| with it | -0.3, -0.1, +2.6 | -2.1, -3.4, -0.9 | -1.7, -2.1, +2.2 | +4.2, +7.0, -1.4 |

Right was "within some 3 dB under 350 Hz": it is, the -3.4 at the edge of it. From 350 Hz up it has up to 7 dB too much noise, which nobody had asked about.

*Before its performer is counted* (15:12): the bassoon's performer (seed 2 of the winds) had single notes to learn from and no music, so no recording can judge its phrases. It goes into the game only by the count the other winds had, five sets, the silent notes in the pick, the leaps put back: no note of 0.12 s and longer over a half-tone off or silent with three voices or fewer beside it; of all such notes no more off or silent than the clarinet's 0.7 in a thousand; and its marks within 2 dB of what is asked. Else it stays on its patch.

*Two more things asked of the bassoon* (the coordinator, 15:13, before either was looked at). **Its noise from 1.2 to 3 kHz**: how far the noise between the partials lies under the partials there, in held notes, the softest third of them and all, for the network, the player and the patch. It stands out if in the soft notes it lies more than 3 dB nearer to its partials than the player's *and* nearer than the patch's; then it is not handed over before the coordinator has said so.
**Its phrases** have no player to be held to, so they are held to the clarinet's (seed 2 of the winds) and the horn's (seed 3 of the brass) on the bassoon's own lines, only breaths with every note between keys 50 and 72, which all three reach: the slide's time, a held note's swing of loudness and of pitch, and how much of its written length a note under 0.25 s sounds. Each of the bassoon's middles should lie between the two others' or no farther outside than they lie from each other, or than 10 ms, 0.3 dB, 5 cents and 10 % of the length, whichever is more. What fails is told and named; it is no bar from real players.

*The brass's judging, cut shorter* (15:14): the ten sets count only the short notes after leaps, so a seed that misses another bar on the pieces kept aside is not drawn ten times more. No verdict changes by it, since a missed bar is missed. Those seeds' figures rest on one set of draws of the three pieces, not on ten of all lines.

*The bassoon's noise, looked at* (15:16). How far the noise lies under the partials at 1.2 to 3 kHz, soft held notes: under 350 Hz the player 21 dB, the network 26, the patch 35 (one kept take); from 350 Hz up, over all takes with high notes, the player 32, the network 26, the patch 40 (one note). So **from 350 Hz up it misses the bar**, by 6 dB under the player's; below it is cleaner than the player. Our parts lie up there for 6 % of their sounding time, 3 % soft. The coordinator lets it go in with that told, if the count and the phrases are clean.

### Wrong octaves (27.12, 15:26)

Said wrongly at first: that four bassoon notes were read an octave off. Those four are low notes read far too high (22 to 35 half-tones), so they are no lesson at all. But the octave slip is there as well, in the single notes of every wind and brass instrument: high ones read an octave too low. `octave.py` finds them in the original recordings, by the partials: a label is doubtful where its odd multiples are missing (read too low), or where there are strong partials between them (too high); the key is then the highest of which every strong partial is a multiple.

| Lessons | Held notes | Wrong | of them put right | left out |
|---|---|---|---|---|
| flute, piccolo, oboe, bassoon: single notes | 1,116 | 144 | 123 | 21 |
| clarinet: single notes and scales | 2,199 | 23 | 18 | 5 |
| horn, trumpet, trombones, tuba: single notes | 2,488 | 78 | 58 | 20 |
| all music takes, winds and brass | 6,539 | 0 | | |

*By instrument*, put right and left out: flute 91 and 6, piccolo 4 and 0, oboe 8 and 4, bassoon 20 and 11, horn 10 and 10, trumpet 16 and 0, trombones 20 and 6, tuba 12 and 4. Left out is a note whose label is broken by something else than whole octaves, or has no key that fits; from 16:02 on it is silent in the lessons' sound too, so that no sound network learns a tone nobody asked for (`octave.py`).

*The proof beside the test itself* is the takes that climb by half-tones: leaps of ten half-tones and more between neighbours fall from 10 to 7 (winds), 3 to 0 (clarinet), 16 to 5 (brass), and the steps of one half-tone grow (245 to 250, 32 to 35, 369 to 378). The leaps that stay were not looked at one by one: some takes have real ones.

**Today's networks were taught with the wrong labels.** Their finished sound was looked at with the same test: 0 of 323 held notes of the clarinet, flute and oboe in our own pieces sound an octave from what was asked, and 0 of 100 kept single notes (bassoon with them). In the kept songs 16 of 1,304 are doubtful, none by an octave. So nothing in use is taken back; what the slip cost the high notes' tone isn't known, and the next teaching will show it. The corrected lessons are new copies beside the old ones, which stay as those networks learned them.

**The bassoon's count: it misses, and stays on its patch** (27.12, 15:42). Five sets of draws of all its lines, leaps put back, silence in the pick. Of 27,419 notes of 0.12 s and longer 149 lie over a half-tone off and 6 are silent: **5.7 in a thousand, the bar 0.7**. None has three voices or fewer beside it, so that bar holds. The marks pass (0.2 to 0.5 dB). No note is wrong in more than one set of five: it is chance, not a place it cannot play. Most lie in the Rhine journey (96 of 4,558) and the Rhinegold's prelude (22 of 2,717), at all keys and lengths.

*Its phrases pass* beside the clarinet's and the horn's (535 breaths): slide 20 ms like both; swing of loudness 0.36 dB (0.23 and 0.40), of pitch 1.2 cents (0.7 and 2.2); short notes sound 73 % of their length (81 and 81, 10 allowed).

So its sound is ready and its performer isn't. The sound network waits with the performer for the next teaching.

## The second teaching: bars, written before its first step (27.12, 15:45)

*What is taught.* First the performers, winds and brass, three seeds each, by the recipe of the first (`straight`, half of the lessons made lines, begun from the same earlier performer), with three changes: the corrected labels, the breaths with an unplayed note left out (`teach.unplayed`), and made lines cut from these lessons. Then the sound networks of flute, bassoon and oboe, one seed each, the same recipe on the corrected labels; the other five only if those three get better.

*Quick notes after wide leaps, for the brass.* Its own music holds 16 (a fourth and more, under 0.4 s, joined): too few to count more often, for they would be learned by heart. They are taken out of the lessons, with those among the single notes, and judged by. Instead 1,000 of 4,000 made lines have such places from other instruments' real music, moved to the player's keys (`moved.py`): 132 places, **126 of them a violin's**, for the winds' music has six. The times, the steps, and the way of the pitch are theirs, all else the player's own. This is more than work on labels, so one seed (`leaps-1`) is taught beside the three without it.

*Bars.* Two seeds of three must keep them. An instrument in the game is replaced only by one that is better by these and no worse in the count.

| Bar, by the finished curves unless told | Judged by | What chance does to it |
|---|---|---|
| Notes of 0.12 s and longer over a half-tone off or silent: at most 0.7 in a thousand, each instrument for itself | horn 48,800 notes (5 sets), bassoon 27,400 (5), trombone 22,500 (10), trumpet 18,800 (10), tuba 17,800 (30), clarinet, flute, oboe 5 sets each | at the bar itself 34 ± 6 notes for the horn, 13 to 19 ± 4 for the others: a true 1.0 may pass now and then, 1.5 hardly. Wrong notes come in clusters, so it is somewhat wider |
| None of them with three voices or fewer beside it | the same | one is enough to miss |
| Horn: no wrong or silent note in a hundred plays of the horn call | 100 plays | a fault in every hundredth play would pass one time in three; none in 100 says only "under 3 in 100" |
| The same count without the silent-note rule; if it misses only so, the rule stays | the same | the same |
| Clarinet: movement at most 0.64 | kept song, 2 parts, 8 draws; 23 held notes with a swing | ± 0.06 |
| Flute: swing of loudness 0.75 to 1.25 of the player's on the same notes | kept song, 52 held notes, 8 draws | the player's own 1.25 dB ± 0.07 |
| Repeated notes: the gap 15 to 21 dB (clarinet), the others as in the first round | clarinet and flute some 840 repeats in our pieces, bassoon and oboe fewer; trumpet 17, trombone 6 on the pieces kept aside, so there all our pieces are used | under 0.3 dB for clarinet and flute |
| Leaning before a step: the middle within 5 cents of the player's, one in ten within 12 | horn: 42 steps, the player 3 and 13 cents; trumpet: 86 steps, 9 and 35 | horn ± 1.5 and ± 4, trumpet ± 3 and ± 12: the second figure is weak for the trumpet |
| Quick notes after leaps, ten sets: the first round's bars | 8 to 40 places an instrument | ± 5 of a hundred: it can tell half from double, no more |
| The brass's own notes after leaps, kept out: how far off, and the way there, beside the player's | 16 in music for all four kinds with baritone and flugelhorn, under 5 an instrument | told only, no bar: chance decides it |
| Marks within 1.5 dB in the four ranges (bassoon 2) | 27 to 2,000 notes a range | under 0.5 dB where there are 100 notes |
| `leaps-1` is followed by two more seeds if it has fewer wrong quick notes after leaps than each of the three without it, and no other figure worse beyond chance | as above | one seed: it may be luck, hence two more |
| Sound networks (by the player's own curves): against today's network on the kept single notes, corrected labels, and the kept song: no worse in any figure by more than 0.3 dB, better in one; tone and noise told apart | flute 55 held single notes and 1 song part, oboe 27 and 1, bassoon 18 and none | ± 0.3 dB on the song; the bassoon's 18 notes say little |
| Bassoon: noise under the partials, 1.2 to 3 kHz, over 350 Hz, soft: within 3 dB of the player's 32 | all takes with high notes, most of them learned | ± 1 dB, guessed; learned takes flatter it |

*Borrowed performers* (set at 15:41, before the count): the bassoon's lines by the clarinet's performer moved up 19 half-tones, else by the horn's moved up 2; the same count and marks as the bassoon's own. If one passes, the bassoon takes it and gets no lessons from the others' music.

*The bassoon's answer* (16:25): **the horn's performer passes, moved up two half-tones** (`group.py --borrow`, seed 1 of the first round), with the pick over the whole breath. It was the second candidate; the clarinet's, moved up 19, missed (1.6 in a thousand, two marks 1.9 and 2.3 dB too loud).

| five sets, 285 lines | wrong of the longer notes | with three voices or fewer beside it | marks, the four ranges |
|---|---|---|---|
| its own performer | 155 of 27,419, 5.7 in a thousand | none | 0.2 to 0.5 dB off |
| the clarinet's | 43, 1.6 | none | up to 2.3 |
| the horn's, with the horn's table of loudness | 6, 0.2 | none | 1.3 to 1.9, all too soft |
| **the horn's, a table of its own, other draws** | **13 of 27,398, 0.5** | none | 0.9 and 0.1 |

The last row counts: the third had been the choice's own. The change of brightness from note to note is like a real horn's in the chorales (middle 3.4 dB for 3.8, upper tenth 9.9 for 10.1). How much brighter a louder note gets is the bassoon's own (0.3 dB for each dB), not the lender's.

What it is not: *the phrases are a horn's*, never held against a real bassoon, for there is no bassoon music among the lessons, only single notes. The sound still has too much noise between its partials above 350 Hz, as told above. The bassoon gets no lessons from others' music now.

*Held back after all* (16:33): its sound hisses on three keys. In the gold's three nearly bare notes (381.9, 382.9, 385.9 s; eight draws, the whole orchestra with and without the first bassoon, 1.2 to 3 kHz between everybody's partials) the noise rises by 1.1 dB at most in the first two, but at the A4 by 3.3, 7.7 and 12.7 dB in three draws. `sweep.py`, held notes key by key: at 68 to 70, loud and bright, the noise is as strong as the partials (2 dB over them at worst); at 73 and 74 it lies 6 to 13 dB under them; everywhere from 58 to 67 at least 24. The average told above, 26 dB, had hidden it. Those keys are 1 % of the bassoon's time in our pieces.
Two low notes had been read as 70.9 and 71.6 and stood in its lessons so: their own partials would be noise to the network. That is a guess until the network taught on corrected labels is swept.
**A bar more for the new one, set before it is taught**: on no key from 34 to 74 (58 to 74 at first; widened at 17:06, still before its teaching, for every network swept is too noisy under its lowest notes), at two loudnesses and five brightnesses, does the noise lie less than 15 dB under the partials at 1.2 to 6 kHz, or, where the real players are noisier themselves, over 6 dB nearer than their worst tenth (`hiss.py`); nothing is laid on its breath to keep it (below). If it misses, the bassoon stays on its patch. A sweep like this belongs to every sound network's judging from now on, against what the real player does there.

## Picked in stretches: every eight notes instead of once a breath (27.12, 15:55; `stretch.py`)

*Why.* The bassoon's lines by the clarinet's performer, moved up 19 half-tones, miss their bar too: 43 wrong of 27,419 longer notes, 1.6 in a thousand (0.7 asked; its own 5.7). In both the wrong notes gather in long lines without a rest: of the first ten notes of a breath 0.5 in a thousand are wrong (its own 2.4), of all later ones 3.7 (12.5). The truest of four draws is picked once for a whole breath, and in a line of sixty notes every one of the four has a wrong note somewhere.

*What.* The four are picked anew after every eight notes, at the beginning of the ninth, and all four go on from the one that was picked, with its memory. The work is the same. With one stretch for the whole breath the old curves come out bit for bit. Eight was set before any count, and no other number is tried.

*Who it is judged on*: bassoon (own and borrowed performer), clarinet, flute, oboe, horn, the violins, cellos and basses. The singers stay as they are. **Written before any of them has been counted**; it becomes the one way for all of these if every point holds, and the pick over a whole breath goes:

1. *Fewer wrong notes*: longer notes over a half-tone off or silent, five sets, not more for anyone, and fewer for all together. Violins: the quick notes of the Ride within 50 cents, by the written note's middle in the curves, four sets of both parts; not fewer, told beside the 85 % that were asked. (Most of the Ride's misses have another cause, found earlier: the lessons' quick notes slide. So this need not mend it.)
2. *What they do well stays*: in our own lines, only breaths of more than eight notes: slide, swing, depth of vibrato, tremble, leaning before a step, level at a join, length of short notes. The middle of each no farther from the old way's than two sets of the old way lie apart, or 5 % of it, whichever is more. Marks within 0.5 dB of the old way's; the gap between repeated notes within 0.5 dB.
3. *No seam*: at the beginning of every ninth note the bend in pitch (less the written step), loudness and brightness from one 20 ms step to the next, against the other notes of the same draws and against the same notes drawn the old way: the middle and the upper tenth within 10 %, or within what chance does by resampling the breaths.
4. *The first sound*: how much of a breath must be drawn before its first note may sound, old and new, by our pieces' breaths; the game's own time is measured in the game.

The kept songs decide nothing here: their breaths have eight notes or few more, and come out nearly as before.

*A wrong note counts first* (16:36; decided with the coordinator, **set before it is tried**). The measure of the pick sums how far each note lies off beyond 0.2 half-tones, so one note wrong by 1.2 counts less than three notes off by 0.6. In a hundred plays of the horn call, by the old seeds 1 and 3, 25 and 21 of 17,057 longer notes are still wrong with the pick every eight notes, and most of these in one draw of four. First it is counted, stretch by stretch: how often all four draws hold a wrong longer note, and how often a clean one was passed over. If it is mostly the second, one change is tried: **the draw with fewer wrong longer notes wins** (0.12 s and longer, over a half-tone off or silent), and only among equals the sum decides. It holds for all who play, is judged by the four points above, and nothing else is tried.

*The horn call, counted so* (16:43; a hundred plays each by the old seeds 1 and 3, picked every eight notes):

| | seed 1 | seed 3 |
|---|---|---|
| stretches picked with a wrong longer note | 25 | 21 |
| of these all four draws wrong | 3 | 2 |
| of these a clean draw passed over | 22 | 19 |
| wrong of 17,057 longer notes once a wrong note counts first | 3 | 2 |

So the measure was the cause, and the change is taken (`group.wrong`, `--first`). The notes left are 0.16 s long at most. All who play are now drawn with both changes beside the old way; the counts begun with the first change alone were stopped.

*The strings with the first change alone*, five sets: quick notes within 50 cents, Ride 70.3 to 73.0 % (85 asked; most of what misses comes from the lessons' slides, for the violins' next teaching), Storm violins 93.9 to 94.9, cellos 75.0 to 78.9, basses 75.3 to 78.4, Farewell all a little more. No seam. Two bars missed: the cellos' longer notes, 3 wrong of 3,467 where the old way had none, which stays a bar for both changes together; and in the Ride the violins lean 5.0 cents before a step instead of 4.1. **That one is missed and accepted by the coordinator** (16:47): nobody hears a cent there.

*The sweep of the winds* (16:41; `sweep.py`, `hiss.py`): flute, oboe and clarinet have no key that hisses; the noise lies at least 22, 20 and 16 dB under the partials (1.2 to 6 kHz; five brightnesses). At its softest and dullest the clarinet comes to 14 on keys 56 and 57, where the real player's worst tenth is 12 and 13.

*The bars for wrong notes, wider* (the coordinator, after the owner's word: "just get it close, it's fine if they make some mistakes"; 16:53): longer notes off or silent up to about 3 in a thousand, short ones now and then, the horn call too; what may not happen more than about once in a hundred plays is a wrong note of half a second and more with little beside it. The horn goes in with the new pick, of the first round's seeds; the second round's performers replace one only if clearly better. Trombone, trumpet and tuba: the new performers judged once, the nearest taken, its misses told. Noise, marks and seams stay as they are.

*The horn's seeds with the new pick*, the pieces kept aside: all three pass everything (gap at repeats 10.7, 12.8, 12.4 dB; of 3,117 notes of 0.12 s and longer none a half-tone off; marks within 1.4). **Seed 1**, for it plays the bassoon too.

*The sweep of what is in the game, and the horn* (16:55 to 17:06), against the real players on the same keys:

| | |
|---|---|
| violins | no key misses, 20 dB at the nearest |
| cellos | none misses; low notes some 8 dB nearer than the real cello's middle |
| basses | 29 to 37, 41 and 43 miss: 0 to 12 dB where the players have 14 to 24. With 12 dB less breath at 40 and under, none from 50 up, only 29 to 31 miss |
| horn | 38 to 44 miss (and 34): 5 to 14 dB, the players 24 to 27. With 10 dB less at 44 and under, none from 52 up, **none misses** |
| Rhinemaidens | Wellgunde at 55 to 59 and Flosshilde at 55 miss by 1 to 2 dB; hardly a real singer there to compare |

It is breath and not trembling partials: calming the moving chance does nothing, and 10 dB less breath give 10 dB. A rule on top (`breath`, as the singers have it), to be taught away.

*Corrected* (17:12): **no less breath, neither for the basses nor for the horn.** Heard as a whole, from 1.2 to 6 kHz, partials and noise together, the network from the real players' own curves is as strong as they are, and with less breath it is not (`dB` of the note's strength):

| first 80 ms / 150 to 300 ms of a stroke | player | as it is | with less breath |
|---|---|---|---|
| basses, 95 strokes at key 44 and under | -35.1 / -28.4 | -31.7 / -27.6 | -40.4 / -32.8 |
| their 10 short ones | -22.5 / -26.3 | -20.5 / -23.0 | -27.2 / -30.8 |
| horns, 40 at 46 and under | -31.3 / -25.5 | -31.9 / -27.0 | -34.6 / -30.0 |

The noise stands where partials should be; without it there is a hole. So the sweep's bar has a second half: the noise under the partials *and* the whole band beside the player's; a cue is allowed only if neither gets worse.

*The cause* is the one found for the tuba ("Where the tuba's breath ... come from", above): the common distance cannot part a low note's partials in its short windows and asks for too much noise. The cure (`--noise 3`) takes it away. The same sweep, middle of all loudnesses and brightnesses:

| dB under the partials, key | 34 | 36 | 38 | 40 | 42 | 44 | 46 |
|---|---|---|---|---|---|---|---|
| bassoon without the cure / with it | 0 / 32 | 1 / 31 | 2 / 36 | 3 / 33 | 6 / 35 | 10 / 34 | 13 / 36 |
| basses without (in the game) / with (`strings-noise-1`) | 2 / 24 | 4 / 25 | 8 / 26 | 12 / 26 | 16 / 27 | 18 / 26 | 20 / 25 |

One fault, one cause: the horn, the trombone, the trumpet, the cellos and the basses of today were taught without it.

**The answer: the pick every eight notes, a wrong longer note first, holds for all who play** (17:16), five sets, off or silent of the notes of 0.12 s and longer:

| | once a breath | now | of |
|---|---|---|---|
| bassoon, by the horn's performer | 13 | 2 | 27,398 |
| clarinet | 23 | 4 | 36,809 |
| flute | 12 | 6 | 23,482 |
| oboe | 10 | 2 | 28,923 |
| violins (Ride; Farewell; Storm) | 54; 1; 2 | 12; 0; 0 | 2,490; 3,378; 596 |
| cellos (Farewell; Storm) | 0; 0 | 1; 1 | 3,035; 432 |
| basses (Farewell; Storm) | 1; 5 | 1; 1 | 400; 772 |

Quick notes of the strings within 50 cents: Ride 71.3 to 74.1 % (85 asked), Storm violins 93.9 to 94.9, cellos 75.0 to 78.9, basses 75.3 to 78.3. No figure of the way they play leaves its bar but the violins' lean in the Ride (accepted, above); no seam anywhere. The cellos' two are within the wider bar. The horn on its own lines is still being counted; the same performer passes on the bassoon's.
It is now the lab's one way for players (`group.true`, `stretch.py`); `stretch.json` is made for the game's player to be held against.

*The horn's sound once more, with the cure* (17:16, the coordinator's yes, written before its first step): one seed, seed 3, `--noise 3 --slowed 20`, 10,000 steps, single notes with corrected labels, behind the flute, bassoon and oboe in the queue. A fault of sound with a known cause, no chase after stray notes. Today's horn goes into the game now and doesn't wait. The new one replaces it only if
1. it passes `last.py`'s judging as the other sound networks do;
2. the sweep: no key from 34 to 78 misses, and at 38 to 44 the noise lies at least 10 dB farther under the partials than today's (5 to 14 dB): that is "clearly better at the bottom";
3. the whole band, 1.2 to 6 kHz, on strokes at 46 and under, first 80 ms and 150 to 300 ms: at most 1 dB farther from the player than today's (0.6 and 1.5 dB off).

The trombone the same way only if it misses its bar at the low notes.

*The basses with the cure* (17:16; the coordinator's condition is that noise, whole band, attack of short strokes and colour are each no worse than now; these figures are mine, set before the whole-band ones are read. Known already: the sweep at the two recorded players' middle, 18 dB or more on keys 28 to 52, and the run's own verdict). `strings-noise-1` as a run failed, by the violas and cellos; taking its basses alone is a new decision. They replace today's only if
1. *noise*: no key from 28 to 67 misses, at the game's own eleven places too, not only at the recorded players';
2. *whole band and attack*, the test above (key 44 and under): all strokes and the short ones, first 80 ms and 150 to 300 ms, each at most 0.5 dB farther from the player than today's;
3. *colour*: kept takes' colour in time as judged in `../instruments/README.md` (holds), and brightness at the game's places within 0.5 dB of today's distance from what is asked.

Known against it and told whatever comes: the middle rise of learned bass notes is 60 ms, today's 85, the real one 75.

*The basses' answer* (17:26): **one figure misses, and they are taken all the same: an exception the coordinator accepts (17:27), not a pass.** One seed; the bars above were pushed before these figures were read, and stay as they are for the next ones.

| | today | with the cure |
|---|---|---|
| keys that miss, of 14 from 28 to 67, at the game's six places | 2 to 4 | 0 |
| first 80 ms, off the player: all / short strokes | 3.4 / 2.0 dB | 1.2 / 0.5 |
| 150 to 300 ms: short strokes | 3.3 | 0.6 |
| **150 to 300 ms: all strokes** | 0.8 | **2.4** (1.3 allowed) |
| brightness off what is asked, middle of the places, keys under 40, 40 to 47, from 48 | 2.7, 3.8, 2.8 | 2.0, 1.3, 1.5 |

*The singers' sweep*: Fricka misses nowhere. Donner and Loge, with the breath the game gives low notes, miss at 38 by 2 to 5 dB, Donner at 44 by 1. Wotan, Alberich and Froh, swept without that breath, miss at 38 to 44 only, by 1 to 9 dB; the game's breath takes up to 9 dB off there. No real singer to compare on those keys. Left as they are.

*The flute's sound on corrected labels*: **fails**, 5 jumps where 4.7 are allowed (the one in use passed); everything else is as good or better. The one in use stays.

*The trombone's, trumpet's and tuba's sound, key by key* (17:36): the tuba (taught with the cure) and the trumpet miss nowhere (nearest 11 and 12 dB). **The trombone misses** at 34 (3 dB, 5 allowed; at 35 to 38 it holds by 1 to 4 dB), and at 67 and 71 to 74 (3 to 12 dB, where the players have 24 to 35).
So by the rule above it is taught once more, behind the horn: one seed, seed 3, `--noise 3 --slowed 20`, 10,000 steps, single notes with corrected labels (its high keys may be the bassoon's fault again). Bars, before its first step: `last.py`'s judging; no key from 34 to 74 misses; the whole band on strokes at 50 and under at most 1 dB farther from the player than today's. If it misses, today's stands and its misses are told.

The whole band beside the players, off by at most 1.0 dB in the first 80 ms for all three; at 150 to 300 ms the tuba +1.1 dB (short notes +1.4), the trumpet -0.8 (+0.7), the trombone -2.1 (-1.6).

*The horn on its own lines* (17:52), five sets: longer notes off or silent 9 the old way, **4 with the new pick**, of 48,797, each in another breath; all short ones 42 and 42 of 6,718. How it plays is the same in every figure, no seam. With that the pick's table above is whole.

*A rule less* (18:19, the owner): how near a player stands to one of those the network learned from no longer counts, so "none over half" is no bar any more. Places are chosen by sound alone; the players of a section must still differ from each other, for the sound's sake. What is handed over keeps its places, and `group.py shares` stays as it draws them, for another draw would seat everybody anew.

*The bassoon's new sound* (18:35; corrected labels, seed 3): **passes.** Its notes lie 3.48, 3.04 and 3.05 dB from the recordings, soft, middle and loud (today's patch 8.2 to 9.4); the calming is not needed. No key of 41 from 34 to 74 misses, the nearest at 19 dB. The whole band against the players: first 80 ms +0.9 dB, 150 to 300 ms +1.9; the short notes +0.5 and +3.7 (the held-back one +2.8 and +3.0). It goes in with the horn's performer, whose count on its lines is 2 of 27,398.

*The oboe's sound on corrected labels* (19:33): **passes, but is no better,** so the one in use stays. New and in use: all 4.29 and 4.30 dB, starts 0.27 and 0.24, movement 0.23 and 0.24; the English horn 4.17 and 4.30, 0.22 and 0.18, 0.19 and 0.26. One thing speaks for it: the oboe itself is as calm without the calming (0.22; in use 0.35), only the English horn needs it (0.26 for 0.19). Worth remembering for the English horn and when the calming is to go.
So of the three on corrected labels one goes in, the bassoon's.

*The horn's lowest partials* (20:01; the coordinator found them missing in the game). The network in use gives the first partial 27 to 46 dB under the strongest at keys 34 to 39, where a player recorded over the full range has 17 to 20; from 40 to 44 it is within 1 to 6 dB (`partials.py`). **The lessons are at fault:** of one player nearly nothing under 130 Hz was recorded (first partial 71 dB down at 60 to 80 Hz, 52 at 80 to 100; the other 19 and 17), and that player has most of the low notes. The muted horn the same, 35 dB down at 100 to 130 Hz.
And some labels were read too low by a twelfth or an octave: only every third or second partial sounds in those notes. `octave.py` looked for the octave alone.

The horn's teaching, begun 19:33, was stopped after 13 minutes for this. Its lessons now:
- without those two players' notes under key 48 (`nolow.py`; 128 s, the rest of their notes stay), so the lowest notes rest on one player, some four to eight seconds a key;
- 35 s of labels put right (`relabel.py`). Four loud notes of under a second, slipped in a quarter of their length or less, were left as they were.

It is taught behind the trombone, by the bars above and one more, **the partials' balance**, written before its first step: keys 34 to 46 one by one, soft and louder half, the first and the second partial within 6 dB of the full-range player's; and no key's first partial over 6 dB under both its neighbours'. `last.py`'s judging holds it against recordings that are partly low-cut themselves; where that decides, it is told.

**Before anything is taught, from now on:** `lowcut.py` (whose low end is missing) and `slips.py` (labels an octave or a twelfth too low) over the lessons. Once over all in use:
- *missing low end:* only that horn, the muted horn, and one bassoon player under 60 Hz (key 34 alone; the network gives 20 dB there, so nothing is lost). Low strings, violins, the other winds and brass, and the singers have none; what falls there falls for every player of the kind;
- *labels:* trombone and bassoon none; trumpet 48 s of 6,572, tuba 29 s of 2,435, the horn as above. The trumpet's and tuba's networks sound at the octave asked all the same (odd partials beside even ones, every key from 60 to 80 and 28 to 52), so they stay; the labels are put right before they are taught again.
The rest of the labels (20:07): singers 0.1 s of 5,656; oboe 5 of 4,432; flute 8 of 4,638; clarinet 44 of 9,710, all at labels 81 to 84, the reader's ceiling; violins 16 of 2,304; low strings 67 of 4,579 and 64 of 1,180. They are put right before the next teaching of each.

*The lowest partials of the others* (20:07), each network from its players' own curves, soft and louder half:
- *trombone in use:* the first partial 5 to 14 dB weaker than the players' at 34 to 39, 3 to 11 at 40 to 44, within 3 from 45 on. Its recordings hold their low end, so here the lessons are not the cause;
- *bassoon, taught with the cure:* 0 to 9 dB stronger than the players' at 35 to 44, nowhere missing;
- *tuba, taught with the cure:* within 5 dB from 27 to 33 and from 35 to 40, 1 to 9 dB stronger at 34, 39, 41 and 42; the second partial up to 9 dB weak at 28, up to 8 at 31 and 32.

The two that are too weak without a fault in the recordings, or beyond it, were taught without `--noise 3`, the two with it are not weak: a guess that the cure helps here too, which the trombone's new sound will show.
**Its bar for this,** written while it is being taught (some 1,500 steps of 10,000) and before anything of it was heard or measured: at keys 34 to 46, soft and louder half, the first partial at most 6 dB weaker than the players', the second within 6 dB; no first partial over 6 dB under both its neighbours'. If it is only better than today's here and misses the bar, that is told, not called a pass.

*Do the slipped labels sound?* (20:11) **No.** The networks in the game, every place of theirs, held notes, soft and loud (`odd.py`): clarinets 76 to 96, flutes 66 to 98, violins 57 to 95, violas 48 to 80, cellos 40 to 76. On no key is the octave asked for in doubt: the strongest odd partial lies at most 9 dB under the strongest even one (in a slipped note 30 and more), and nothing under the pitch comes within 29 dB. So no new teaching; the labels are put right when each is taught again anyway. The basses are being tested by whoever brings them in.

*The trumpet's lowest partials*, 52 to 62: the first within 4 dB of the players', but 8 dB weak on the loud half of 52; the second within 3. Nothing to hold it back for.

*The trombone's new sound* (21:04; seed 3, the cure, corrected labels, the baritone's music beside the trombone's own): **fails, so today's stands,** as written before. By `last.py`: all 3.12 dB off the recordings (today's 2.56), colour of held notes 1.83 (0.95), loud single notes 2.73 (2.02), and 4 to 5 dB too little noise at 0.2 to 1.2 kHz. Its own bars:
- *noise, key by key:* 1 of 41 keys misses, 74 (14 dB, 15 asked), where today's misses at 34, 67 and 71 to 74: the cure does what it is for;
- *lowest partials:* the first is no longer weak at 34 to 39 (2 dB under to 7 over the players', but 6 under on the loud half of 38), today's 5 to 14 under. **It misses the bar all the same:** at 40 softer (-14), 42 softer (-13), 43 louder (-8), and the second partial by 7 to 12 dB on the loud half of 38 to 41, 43 and 44;
- *the whole band* was not read to its end: decided without it.

What made the rest worse is not known. Two things changed at once, the cure and the baritone's music, and one seed can't part them. No further teaching (one seed was agreed).

*Who plays trumpet, tuba and trombone* (21:04), judged once, five new performers on our own lines; nearest first, no further round. Every one misses the trombone's quick repeats (six notes in all our lines) and its marks.

| | clean-1 | clean-2 | **clean-3** | leaps-1 | brass-1 (the horn's, in the game) |
|---|---|---|---|---|---|
| trumpet, all bars but marks | pass | pass | **pass** | pass | pass |
| trumpet, marks at the worst (1.5 dB allowed) | 1.5, misses | 1.6 | **1.3, passes** | 2.4 | 1.5, passes |
| tuba, marks | 1.7 | 1.7 | **1.3, passes** | 2.3 | 2.4 |
| trombone, gap of quick repeats (15 dB asked) | 14.3 | 12.2 | **11.3** | 11.7 | 9.4 |
| trombone, marks | 2.5 | 2.4 | **2.6** | 2.5 | 1.9 |
| longer notes off or silent: trumpet of 9,604; tuba of 2,945; trombone of 11,343 | 0; 1; 0 | 1; 0; 0 | **1; 0; 4** | 0; 1; 0 | 0; 0; 3 |
| the same without the silence's rule | 2; 1; 9 | 4; 1; 4 | **1; 0; 11** | 0; 1; 5 | 1; 0; 8 |

The tuba's lines have no quick repeats, so that bar can't be judged there. **clean-3 plays all three**: the only one that passes on two. The trombone's marks are off on the two pieces kept aside; on the 48 lines its row was fitted on they are within 0.2 dB. The coordinator accepts both misses.
On the horn's own lines clean-3 has one note a whole half-tone off, where none is allowed and the horn's own performer has none; so the horn and the bassoon keep theirs (21:07: brass-1 played on the same 17 kept lines passes every bar, with no note a whole half-tone off and marks at most 1.4 dB off; the count of clean-3 on all horn lines was therefore ended before it was through). All three are handed over with today's sounds.

*The trombone's second and last try* (21:07, the coordinator's yes, written before its first step): the cure without the baritone's music (`trombone-plain`), the same seed 3, all else the same, so that only that one thing differs. Behind the horn. The same bars: `last.py`'s judging; no key from 34 to 74 misses; the whole band on strokes at 50 and under at most 1 dB farther from the player than today's; the first partial at 34 to 46 at most 6 dB weaker than the players', the second within 6 dB, no first partial over 6 dB under both its neighbours'. If it fails, today's stands and this round is over for the trombone.

*What a miss weighs: today's patches by the same bars* (21:07; `patch_low.py`, held notes, one player, soft and loud):

| | horn's patch | horn's network in the game | trombone's patch | trombone's network handed over |
|---|---|---|---|---|
| keys that miss for noise | 0 of 45 | 38 to 44, and 34 | 0 of 41 | 34, 67, 71 to 74 |
| first partial, 34 to 46, against the players' | **15 to 21 dB too strong, on every key** | 8 to 28 too weak at 34 to 39, near from 40 on | **6 to 22 too strong,** but at 39 softer (+3) | 3 to 14 too weak at 34 to 44 |
| second partial | 1 weaker to 11 stronger, over 6 on half the notes | up to 12 stronger at 34 to 38 | 4 weaker to 10 stronger, over 6 on 3 of 26 | up to 14 weaker at 34 to 39 |

So the patch hisses nowhere, for it has hardly any breath, and it misses the partials' bar nearly everywhere, in the other direction: its low notes stand on their lowest partial as no player's do. The bar held the network to what the patch never came near. The horn's players here are the one recorded over the full range.

*The same at the game's own places* (21:09, `held_low.py`): **worse than the table above says.** That table has each recorded player's own place and curves; the game's players stand between them, and hold still notes at the usual brightness.
- *horn:* the first partial 12 to 42 dB too weak at 34 to 39 on all four places, and still 2 to 17 at 40 to 46; the second up to 17 too weak on loud notes;
- *trombone:* the first 7 to 29 dB too weak at 34 to 39 and 2 to 18 at 40 to 44, near from 45 on; the second up to 17.
So on the first partial the networks are about as far from the players as the patches, the other way round, and not nearer.

*For the horn's new sound, therefore, before it is judged* (it is at some 4,000 of 10,000 steps): the partials' bar is read twice, with the full-range player's own curves and at four places of the game's kind (`ship.py`). It passes the bar if both hold; if only the first does, that is told as a miss, and places nearer the full-range player are tried before anything is taught again: places are data, chosen by sound. In the trombone's second try the same.

*Other places for the trombone in use* (asked by the coordinator, read 21:30; the network stays, only rows of data change). Every recorded player's own place was tried, and thirteen between them. The cleanest player's place has 23 to 32 dB between partials and noise at 67 and 71 to 74, where today's four miss, and its first partial is among the nearest. So all four sit near it, each with 15 to 30 hundredths of another.

| | today's four | the new four |
|---|---|---|
| keys that miss the noise's bar, of 41 | 6 on each (34, 67, 71 to 74) | 34 on each, and 35 by a hair on one |
| first partial over 6 dB off, 34 to 46, of 26 | 18 to 21 | 11 to 14 |
| second partial | 7 to 12 | 8 to 9 |
| how unlike two of them are, dB over 16 partials | 0.4 to 1.7 | 0.6 to 1.5 |
| louder, plain and as the ear weighs | | 0.6 to 0.7, 1.2 to 1.3 dB |

Still 8 to 19 dB too weak on several keys from 34 to 39: that is the network's. The colour over key 46 at the new places was not held against the players. The wrong notes cannot change: the performer is the same.

**These places were taken back** (21:33) when the colour above key 46, which had been left open, was held against the players (`colour_at.py`: partials 1 to 12 of held notes at keys 47 to 74, two loudnesses, every recorded player counting alike): 8.6 dB off the players' mean, where today's four are 6.0 (a recorded player is 8.4 off the others' mean), and 6.0 from the nearest player, where today's are 4.8. At most 0.5 dB farther was allowed. It is not the place but the usual brightness that comes with it: the cleanest player's few recordings are the brightest.

*Places in between* (21:42), the usual brightness told 2 to 6 dB lower: **they hold, and go in.** 6.2 from the mean, 5.0 from the nearest; the noise misses at 34 on all four, at 72 on two, at 35 and 73 on one each (6 keys on each before); first partial over 6 dB off in 11 to 16 of 26 (18 to 21); second in 7 to 12, as before; two of them 0.7 to 1.6 dB unlike each other; 0.6 dB louder as the ear weighs. A darker note has fewer soft partials for noise to stand out against, but its low partials are weaker: 2 to 6 dB is the compromise between the two, chosen on these very measures.


*The horn in use, the same way* (21:44; a fallback, should tonight's new sound fail). Four places near the one player whose recordings have their low end, the usual brightness told 2 to 3 dB lower: the first partial over 6 dB off in 14 to 15 of 26 (26 of 26 today), the second in 3 to 6 (4 to 9), the noise up to 3 dB farther below the partials at 38 to 43 but still missing at seven keys (8 today; read with the brightness unlowered, on two of the four), the colour at 47 to 78 as today's (6.2 from the mean, 5.4 from the nearest, both sets), 1 dB softer. Keys 34 to 39 stay far too weak at every place: that is learned, and no place mends it.

*The horn's new sound* (seed 3, taught to 21:56; its own bars read 22:10, the verdict of `last.py` still to come). **The noise is cured, the lowest partials are not: it misses its bar.**

| first partial, dB off the full-range player | the network in use | the same, other places | the new sound | the new, other places |
|---|---|---|---|---|
| readings over 6 dB off, 34 to 46, at the game's places, of 26 | 26 | 14 to 15 | 26 | 26 |
| keys that miss the noise's bar, of 45 | 8 | 7 | **0**, the nearest 20 dB | **0**, the nearest 20 dB |
| second partial over 6 off, of 26 | 4 to 9 | 3 to 6 | 17 to 18 | 15 |

With the full-range player's own curves the new sound's first partial is 9 to 32 dB too weak on every key from 34 to 46, where the one in use is right from 40 on. The colour at 47 to 78 is as today's (6.1 from the players' mean).

*Why, as far as it can be seen* (`first_by.py`, the lessons counted by key and player). With the low-cut recordings gone, keys 34 to 49 rest on 68 s of one player among 1,900 s of lessons, under 4 in 100; and the next keys above, 50 to 55, come nearly all from players whose own first partial is 15 to 26 dB down there, where this one's is 10 to 12. So the few low lessons lose against their neighbours'. Not shown: whether the noise's own measure adds to it. *What it suggests:* excerpts of low notes drawn several times as often, as the singers' high notes are (`--high`). No teaching is begun for it.

*The verdict* (22:07 to 22:10): by the old bars the new sound passes (all 2.97, today 2.94; loud notes 2.43, today 3.34; the calming is needed). No outward push at loud notes: tone and noise there lie within 0.8 dB of the player's. The whole colour of keys 34 to 46 (`colour_at.py`) is 4.8 dB off the player's, at the other places 4.1; the one in use 3.7, **at the other places 3.1**. So **today's network with the other places goes in** (the fallback; the noise there misses at 7 keys, 8 before), and the new sound does not.

*Two checks before another teaching* (the coordinator's; 22:18, on the processor):
1. *Slipped octaves* (`octaves.py`, held against the sound): of 643 stretches of a tenth of a second at keys 34 to 48 none. Above, 30 of 2,300 at 57 and 59 an octave low, and 6 stretches at 55 and 58 a twelfth. That is not it.
2. *What the lesson charges* (`first_cost.py`, 48 excerpts, the first partial of both draws turned): the lesson is least at the player's own strength, so it points the right way, but 20 dB too little costs **1.3 in 100** of it (-0.1 in the shortest window, 3.5 at the most, in 2048). Its windows count places evenly in hertz, and the first partial of 80 Hz is some 7 of 2,049. **That is it**: the lessons hardly hear it, and only 4 in 100 of them are low.

*The next teaching, written before its first step:* the same lessons, seed, and steps, with two things more. `--tone 0.3`: the first eight partials' own strengths under held notes below 350 Hz, read as the noise is (`gaps.partials`, sixteen cycles along the pitch); there 20 dB too little costs 0.57, doubles the measure, and is thirty times the common distance's price. `--low 6 50`: excerpts under key 50 six times as often. It passes if, first, at the game's places, the first and second partial at 34 to 46 are within some 6 dB (no more than 3 of 26 readings over, and no key's first out between two good neighbours), no key misses the noise's bar, and the colour at 34 to 46 and 47 to 78 is at most 0.5 dB farther than the fallback's; then `last.py` as ever. If it still misses, the fallback stays for this round.

*The trombone's second try* (`trombone-plain-3`: the cure without the baritone, all else as in the first; 23:20, own bars 23:39). **It passes** `last.py`: all 2.54 (today 2.56), soft, middle, and loud notes 1.84, 2.14, 1.78 (1.95, 2.82, 2.02), no noise worse; the calming is needed. The first try had only the baritone's music more and failed by its colour (3.12), so that music did the harm and not the cure (one seed each).

Read at the game's places it had more room than the sound in use, for no place hisses badly. Eleven places were tried, then four taken near the two players whose first partial is strongest (60 to 80 hundredths of one, the rest of three others), the usual brightness 3 to 6 dB lower than theirs:

| | the sound in use, places in between | **the new, its own places** |
|---|---|---|
| keys that miss the noise's bar, of 41, on each player | 1 to 3 | **0**, the nearest 17 dB |
| first partial over 6 dB off, 34 to 46, of 26 | 11 to 16 | 9 to 13 |
| second partial | 7 to 12 | 0 to 1 |
| colour from the players' mean, 47 to 74; 34 to 46 | 6.2; 3.3 | 5.7; 2.9 |
| two of them unlike each other, dB | 0.7 to 1.6 | 0.6 to 1.9 |
| loudness against what is told (`asked_at.py`), 34 to 41 | 3 to 9 dB too soft | within 1 dB |

It misses the partials' bar by its letter (6 dB on every key; up to some 14 dB off at the lowest), and is nearer than the one in use on every line, so it replaces it with that told.

**The horn's next teaching** (`--tone 0.3 --low 6 50`; taught 28.12., 01:06, read 01:08 to 01:32): **it missed two of its bars, and was taken all the same.** By the rule above, written before its first step, the horn in use would have stayed. The coordinator decided against that rule, after the results were known, because the horn in use is up to 22 dB worse
at the very keys the teaching was for. The bars stand as they were written. What it missed:

1. *The low partials:* at the game's places the first partial is over 6 dB off in 10 to 13 of 26 readings and the second in 3 to 6, where 3 were allowed. No key is out alone between good ones; the first grows weaker evenly downwards. All other places that were tried are counted here: with the lessons' own four 2 to 8 and 8 to 10 are off,
with 14 single places 9 to 14 and 1 to 8, with one more set of four, brighter, 9 to 11 and 2 to 4, and that set's colour above key 46 is farther off (6.6 dB from the nearest player). None holds both.
2. *The starts of notes* (`last.py`): 0.24, where 0.23 was allowed and the horn in use has 0.18. A note dips a little more as it begins (0.27 for 0.16).

| at the game's places | the horn in use | **the new** |
|---|---|---|
| first partial less the players', loud, keys 34, 36, 38, 40, dB | -38, -26, -18, -9 | -16, -12, -10, -8 |
| the same, soft | -34, -18, -12, -5 | -13, -8, -7, -3 |
| second partial, loud, the same keys | -6, 0, 0, 0 | **-9, -7, -6, -5** |
| colour, 34 to 46; 47 to 78, dB from the players' mean | 3.1; 6.2 | 1.7; 6.1 |
| keys of 45 that miss the noise's bar | 7 | 0 |
| all; movement (`last.py`) | 2.94; 0.33 | 2.95; 0.22 |

*What it costs,* then: second partials 5 to 10 dB too weak on loud notes at 34 to 40, and the deeper dip. In the two most exposed places, the horns alone at the prelude's start (45 s from the first horn) and the long horn call, both sounds were played on one performance and every note of 0.15 s and more was read: none is wrong or broken in either; of 126
and 129 notes none falls 3 dB deeper after its first rise than in the horn in use, and one of 255 falls by over 6 dB in each. On one marking it is 1.8 dB louder as the ear weighs (39 lines of 20 pieces, -3.5 to +3.9), so its gain is 1.7 where it was 3.5. There is no fourth teaching in this round.

### The trombone's lowest first partial (#4517; 2026-12-28, 08:40: the cause measured, then the bars, before the first step)

**The network does not learn what its lessons hold** (`low_first.py`; first partial, dB under the note's strongest, keys 34 to 39):

| | bass trombone | tenor trombone |
|---|---|---|
| the recording | -14 | -8 |
| the network at that player's own place, the same notes | -26 | -12 |
| off, the middle of all stretches: 34 to 39; 40 to 45; 46 to 50 | -10; -3; +2 | -6; -6; +1 |

- *Not the recordings:* their room sounds as strong at 28 to 70 Hz as at 140 (one other player's does not under 70 Hz, and that one's lowest note is 87 Hz). *Not our filter or levels:* 84 stretches of the bass trombone found again in the untouched files have the same two partials to 0.0 dB. *Not the labels:* none is slipped (`slips.py`, 27.12).
- *The lesson's price* (`first_cost.py`, 62 excerpts at 34 to 44): 20 dB too little costs 0.7 % of the common distance, and nothing in its two shortest windows. The first partials' own measure (`--tone`) doubles for it, and is least at the player's own strength. And notes under key 40 are some 4 in 100 of all lessons, nearly all by these two players.
- *The horn is another case.* Taught with `--tone` it is within 4 dB of the one full-range player at that player's own place (34 and 35: 6 and 8), and the game's four miss 2 or 3 of 13 readings, at 34 to 36. What is left there rests on 68 s of one player; loud notes can't be read against the player at all. That wants recordings of low horn notes by a second player, not another teaching, so none is begun.

*The teaching:* `trombone-plain-3` once more, the same lessons, seed 3, 10,000 steps, with `--tone 0.3 --low 6 40` beside `--noise 3 --slowed 20`. The key is 40 and not the horn's 50, for under 50 lies a third of the trombone's lessons, and six times that would starve the rest; under 40 it becomes about a fifth, as the horn's did. Two things change at once, so nobody will know which did what.

*Bars*, against the sound in the game, one run, a near miss is a miss. The game's four stand at today's shares and today's brightness; no other places are tried.
1. *what it is for*, `low_first.py`, the game's four, each: at keys 34 to 40 the first partial over 6 dB off, either way, in at most 2 of 13 readings (today 6, 7, 7, 9; first written 5, 6, 5, 8, counted by eye, put right as the teaching began, the bar unmoved), the second in at most 2 (today 1); at 41 to 46 neither in more than today (2 and 0 of 12);
2. *at the players' own places*, 34 to 39: within 6 dB for both players' learned takes; on their kept takes, and for every player at 40 to 46, at most 2 dB farther off than today;
3. *noise:* no key from 34 to 74 misses on any of the four (`sweep.py`, `hiss.py`), as today;
4. *colour* from the players' mean (`colour_at.py`): at most 0.5 dB farther at 34 to 46 (today 2.97) and at 47 to 74 (4.96);
5. *loudness against what is told* (`asked_at.py`): on no key more than 1 dB farther from the middle than today's;
6. *`last.py`'s bars*, today's sound in the game in the place of "today", eight draws.

*Nothing is sealed.* The kept takes (`oIn5`, `tVn5`, `tOn5`, `t34`) were never taught, but have been read before; at keys 34 to 39 they hold 9 s. *The judges were run before the teaching:* today's sound against itself passes with no difference and gives last night's figures again (2.54), and the sound before it reads as it did then (2.56).
If it passes, its file takes today's place, its gain set anew, after the coordinator's yes. If not, today's stays.

*The verdict* (2026-12-28, 09:45; one run): **it misses three bars, so today's trombone stays.** No second try.

| bar | the new sound | |
|---|---|---|
| 1. first partial over 6 dB off, 34 to 40, of 13 (2 allowed) | 1, 2, 2, 1 (today 6, 7, 7, 9) | holds |
| 1. second partial, the same (2 allowed) | 1, 0, **3**, 0 (today 1 each) | **misses** on the third player |
| 1. both at 41 to 46, of 12 | first 0, 0, 0, 1 (today 2 each); second none | holds |
| 2. own places, 34 to 39, learned | bass trombone -4, tenor -1 (today -10, -6) | holds |
| 2. kept takes, at most 2 dB farther | **bass trombone -8 for -3 at key 38, -4 for 0 at key 40**; the others hold | **misses** |
| 2. every player at 40 to 46, learned | at most 2 dB farther (tenor, -4 for -2) | holds |
| 3. noise, 34 to 74 | no key misses, the nearest 18 dB | holds |
| 4. colour, 34 to 46; 47 to 74 | 3.07 (2.97); 4.69 (4.96) | holds |
| 5. loudness, at most 1 dB farther on any key | **1.1 to 1.7 farther at 49, 68, 71, 72, 73** | **misses** |
| 6. `last.py` | passes: all 2.47 (2.54), starts 0.21 (0.22), movement 0.44 (0.40); its single notes 0.3 to 0.6 dB farther off, 0.7 allowed | holds |

- *The cause was right:* heard for itself and met more often, the first partial comes back. At the game's places it was up to 12 dB too weak and is now at most 7.
- *What speaks against it:* on the bass trombone's kept notes it is worse, not better (13 stretches, two keys). And at that player's own place the learned keys 40 to 42 fell to -12, -12, -7 (today -9, -5, -3), just above the key where the lessons stop coming six times as often. That the edge does it is a guess.

*The guess about the edge, tested without teaching* (2026-12-28, 10:20): **it fails, so nothing is taught on it.** Written before: it holds only if the keys just over the edge lost and equally rare ones farther up did not, if the horn (its edge at 50) lost just over 50 as well, and if it explains the kept takes too. First partial, ours less the recording, at the players' own places, four draws, which agree within 1 to 3 dB:
- *trombone:* it looks so for the two players of single notes (bass trombone at 40, 41, 42: -8, -5, -3 to -13, -13, -7; at 43 to 46, met as seldom, at most 2 dB lost), but the chorale's player gained at 40 to 42;
- *horn:* no loss over its edge. Its full-range player went from -7, -4, -3 to -1, 0, 0 at keys 50, 51, 52, which were met no more often than before;
- *the kept takes:* key 38 lies under the edge and was met 3.6 times as often, and is the one that lost most (-3 to -8). It is one note.

How seldom a key is met does not explain it either: 43 to 46 are as rare as 40 to 42.

*What moves as much without any change of recipe:* two seeds of the horn's first teaching (same lessons and recipe, 26.12) differ by 10 to 19 dB in the first partial at keys 37 to 48 at that player's own place, and by at most 4 dB from 50 up. Three teachings of the trombone without `--tone` and `--low` (their lessons and recipes differ in other things) put the bass trombone's first partial at 34 to 39 at -11, +6 and -10, and its kept notes at 38 and 40 at -15 and -17, -7 and -9, -3 and 0. One of them, held to bar 5 against today's sound, misses it on 16 keys. So what the last teaching lost on the kept notes and in loudness is no more than one teaching differs from another, and **what it gained at the trombone's low keys is not shown to be the recipe's either**. Whether `--tone` narrows this spread was not measured: no two seeds were taught with it.

*The odd rows* (10:35). In the table of the horn's two seeds some keys read +20 to +50 dB for both alike. They are the reading, and **the 10 to 19 dB stand without them**:
- *labels too low* (the recording's pitch taken anew, told nothing): 30 stretches of the full-range player in three takes, keys 49, 53, 59 and 60, an octave; 49 of the other player in two takes, keys 48, 55 and 58, an octave or a twelfth. The recording has nothing at such a label, so anything of ours reads as far too strong. It is the slip put right on 27.12.; these lessons are older;
- *no low end:* the other player at 36 to 46, labels right, first partial 49 to 80 dB down: the low cut known since 27.12.;
- *the full-range player at 34 to 48:* 238 stretches, no label off by a half-tone, the first partial there, 13 to 20 dB under the strongest. The 10 to 19 dB are read on 37 to 48 alone.

But both seeds *learned* from those faults, and a player without a first partial beside one with it may widen the spread. So a second look, on lessons put right: `trombone-3` and `trombone-plain-3`, same seed, recipe and trombone lessons, note for note; the first has a baritone's music besides, which holds nothing under key 40. At 34 to 39 the bass trombone's first partial is +2, +6, +7, +6, +7, +8 in the one and -9, -12, -11, -10, -12, -9 in the other: **11 to 19 dB apart.** That is not a seed alone, for more lessons mean other draws and fewer of each; but nothing in it teaches those keys anything else.

**The trombone with a new player's notes, two seeds** (2026-12-28; written before the first step).

*The teaching:* `trombone-plain-3` and `-4`, seeds 3 and 4, the recipe of this morning unchanged (`--noise 3 --slowed 20 --tone 0.3 --low 6 40`, the edge not faded, for that guess failed). The one change is a player more, `tC`: 80 single notes as played, soft, middle and loud, one gain. Notes whose pitch had been put right by machine are left out, all of keys 36, 38 and 42 with them. 67 are learned, 13 of them under key 47 and 5 at 40 and under, so where the fault is it adds little. The game's four keep their places among the old players.

*The bars* are this morning's 1 to 6, none loosened, read against the old players' lessons as then. Beside them:
- **both seeds must hold them all;** a near miss is a miss;
- **the two must agree:** first partial, seed 3 less seed 4, over 6 dB apart on at most one of the ten places of learned takes (bass trombone 34 to 40, tenor 34, 37, 39), and for each of the game's four in at most 2 of the 13 readings at 34 to 40. Else the recipe is not in hand and nothing ships;
- *which one:* the smaller mean miss of the first partial on the kept takes at 34 to 46, each player and key once, the new player's kept notes with them (`one_by_one.py`);
- *sealed,* read once, by that one alone, only if all else holds: ten notes of the new player, from the player's own place. At 34, 41, 43 and 46 the first partial within 6 dB on each, the second on three of them; loudness within 2 dB on nine of the ten.

*What is expected of each:*

| | |
|---|---|
| 1. first partial at the game's places | holds in both, less surely the third player's second partial |
| 2. own places | learned holds; **the bass trombone's kept notes are the likeliest miss**: one note at each of two keys, and nothing here teaches that player more |
| 3. noise; 4. colour | hold |
| 5. loudness | a toss: 1 dB on each of 41 keys is less than teachings have differed by |
| 6. `last.py` | holds |
| the two agree | not known; whether `--tone` narrows the spread is what this shows whatever the bars say |

So both seeds holding all six is less likely than not.

*Too few lessons, or a loss that hardly hears it?* Written before the run, read on the first partial of the learned and the kept notes at 34 to 40, seed against seed:

| Seeds on the kept notes | Learned notes | What it says |
|---|---|---|
| 10 dB and more apart on any of the kept notes there | whatever they do | **the loss**: it lets the partial lie where it falls. The loss is looked at before anybody asks for more recordings |
| within 6 dB of each other, both wrong the same way | both right | **the lessons**: what was heard is learned, and is too little to carry over to a note not heard |
| within 6 dB, both wrong the same way | both wrong the same way | neither alone: the tone's measure pulls to a wrong place, or the network cannot do it; `first_cost.py` with the tone's measure first |
| 6 to 10 dB apart | | says nothing by itself |

The kept notes there are three: the bass trombone's at 38 and 40, the tenor's at 39; the new player's at 39 is told beside them.
