# Can the voice sing live? A trial (2026-12-26)

`free-e4-rest` (`../singer/README.md`) in plain Rust, block by block, as the thread that renders ahead would call it. Nothing here
ships. Weights and curves come from `export.py` as files and stay out of the repository.

**Yes.** One voice costs under 1 % of a thread on an M5 and about 1.3 % on a Ryzen 9 5900X, twelve 10 and about 15 (estimated from a run on a busy machine). The browser's machine
costs a little more. The sound is PyTorch's, and it is **the same to the bit** on ARM, x86-64 and wasm.

    python export.py CHECKPOINT SHARED DATA maidsown_woglinde woglinde     PyTorch sings on the processor; its chance is written down
    cargo run --release -- prove DATA/weights.bin DATA/X.song DATA/X.torch OUT      the same here
    python compare.py DATA/X.torch OUT.y                                   band by band
    bash runs.sh target/release/live DATA [live.wasm]                      the timings

## How it works

- `net.rs`: 8 frames (40 ms) at a time. Each of the seven layers keeps its own past, so nothing is counted twice; the answer comes 254 frames late.
- `sound.rs`: five transforms of 2048 a frame, the folds' pulse, the breath, and the guard (`hybrid.guarded`), which looks 10 frames ahead.
- `math.rs`, `fft.rs`: our own exponential, sine and transform. The one dependency, `libm` (MIT), makes tables and one logarithm.
- In all the song must be known **1.33 s ahead**, which a score is. It is read ahead, not waited for: see "first sound".

## Is it the same voice?

The three maids, 10.6 s each, the same curves and the same chance (measured):

| | the network's 146 numbers | 23 bands, 100 Hz to 20 kHz: levels apart | taken from each other, what remains |
|---|---|---|---|
| all three | 0.000008 apart at most, of 7 | 0.003 dB at most | 71 to 88 dB under the voice |

What remains comes from single samples. As the pitch rises past a step, the highest partial (at 19.8 kHz) is left out one sample sooner or later, as
PyTorch's 32-bit rounding falls. In single moments a band under the lowest partial, where next to nothing sounds, is up to 3 dB off by it. With that count
in 64 bits on both sides, 119 dB under the voice remains (measured on one song).

## What it costs

**Measured**, one thread, a share of real time. The worst block is of 40 ms; at 40 ms the sound would stop.

| | 1 voice | 3 voices | 12 voices | worst block of 12 | first sound, 1 and 12 |
|---|---|---|---|---|---|
| M5 Pro, a fast core | 0.8 to 0.9 % | 2.4 % | 9.6 % | 4.0 ms | 8, 71 ms |
| M5 Pro, a slow core (background class) | 2.8 to 3.7 % | | 35 to 43 % | 21 ms | 25, 300 ms |
| M5 Pro, wasm with SIMD in node 26 | 0.9 % | 2.7 % | 10.8 % | 4.5 ms | 7, 80 ms |
| *Ryzen 9 5900X, AVX2, busy machine* | 1.3 % | 3.8 % | *15 %* | | 7 ms |
| *the same, SSE2 alone, as the game is built* | 1.7 % | 5.3 % | *20 %* | | 12 ms |
| *the same, wasm with SIMD in node 26* | 1.8 % | 5.1 % | *20 %* | | 19 ms |

The Ryzen's rows are **not the final word**: one short run each while other work ran on the machine (load 6 to 8), which makes them too high if
anything; those for 12 voices are computed from them, four times the 3. When the machine is idle, one command gives them all:

    bash run-linux.sh && bash runs.sh target/x86-64-v3/release/live DATA live.wasm      (`target/x86-64` for SSE2)

`live.wasm` is made by `RUSTFLAGS="-C target-feature=+simd128" cargo build --release --lib --target wasm32-unknown-unknown`.

- *First sound*: the time to work through the 1.33 s before it, at once. The performer's curves come on top (computed: 10 M multiplications a second of song, nothing).
- *Memory*: 2.5 MB of weights, shared by all, and 0.87 MB a voice (counted).
- *A cold cache*, 64 MB walked through before every block: no slower on the M5 (0.8 %).
- Two thirds of a voice is the network, one third the making of sound.

**An old laptop** (two cores, AVX2, about 2015) is an **estimate**: half the clock of the Ryzen, and half as many sums a cycle, so 3 to 4 times its
cost; the M5's slow core, measured, is a second opinion.

| | 1 voice | 3 | 12 | 1 with words | 3 with words |
|---|---|---|---|---|---|
| old laptop, estimated | 4 to 5 % | 12 to 15 % | 45 to 60 % | 8 to 10 % | 24 to 30 % |
| its browser, estimated | 6 to 8 % | 18 to 24 % | 70 to 95 %: no | 12 to 16 % | 36 to 48 % |

**Words** need the second network and its filters today. Computed, not built: 32 M more multiplications a second in the network, and about 260 M operations in
filters that move 800 times a second. That is as much again as the voice: **count a voice with words as two.** `plain` also reads a whole breath
both ways before its first sound; for 10 s of song that is 15 to 60 ms of work, to be cut in pieces.
The clearer vowels (`coloured` in `../singer/sung_words.py`) need the plain mouth's numbers, which words need anyway, and little more: a stand-in with the same sums took 0.03 % of an M5's
thread a voice at 440 Hz and 0.08 at 82 (measured 2026-12-26). They look 5 frames ahead.

## Everything at the maximum

What if every real player had a network of their own? Measured on 2026-12-26 with `crowd` and `runs-max.sh`, 10 s of music a run. **Stand-ins:** the
violin's and the clarinet's networks have the voice's shape, so the voice's weights and the singers' performer play all instruments here.

**The load**, counted from the pieces' notes at their densest bar. A player's network runs from 1.33 s before the note, and that is counted.
A singer with words counts as two voices and one performer; the choir is 12 real singers. *Wagner's strings*: 64 players, where the piece's `players` say fewer.

| | bar | notes at once | networks (strings, woodwinds, brass, singers) | performers | today's synth (harps, drums, plucked) | with Wagner's strings |
|---|---|---|---|---|---|---|
| Vorspiel | 113 | 37 | 95 (64, 14, 17, 0) | 95 | 0 | the same |
| Funeral march | 45 | 60 | 51 (21, 13, 17, 0) | 51 | 21 | 94 |
| Valhalla | 164 | 51 | 40 (8, 15, 17, 0) | 40 | 13, elsewhere 31 | 96 |
| Hagen's call with its choir | 119 | 43 | 69 (14, 14, 17, 24) | 57 | 3 | 119 |

Valhalla's densest bar has no singer. The lament (95 to 110) has at most four, eight voices, over a thin orchestra.

**Voices on threads**, M5 Pro (6 fast cores and 12 others), load 1 to 2 before the runs. Share of real time, and the slowest block of 40 ms:

| voices | 1 thread | 2 | 4 | 8 | 16 | memory |
|---|---|---|---|---|---|---|
| 1 | 0.8 %, 0.4 ms | | | | | 3 MB |
| 8 | 6.3 %, 2.6 ms | 3.3 %, 1.4 ms | 1.7 %, 0.7 ms | 1.2 %, 0.7 ms | | 9 MB |
| 16 | 12.5 %, 5.2 ms | 6.6 %, 2.7 ms | 3.4 %, 1.4 ms | 2.3 %, 1.0 ms | 1.5 %, 0.7 ms | 16 MB |
| 32 | 25 %, 10 ms | 13 %, 5.5 ms | 6.7 %, 2.8 ms | 4.3 %, 1.8 ms | 2.7 %, 1.2 ms | 30 MB |
| 64 | 51 %, 21 ms | 27 %, 11 ms | 14 %, 5.5 ms | 8.0 %, 3.4 ms | 5.1 %, 2.2 ms | 57 MB |
| 128 | **102 %, 47 ms** | 53 %, 21 ms | 27 %, 11 ms | 16 %, 6.5 ms | 9.4 %, 4.0 ms | 111 MB |

- **The caches do not fill up**: on one thread a voice costs 0.77 % alone and 0.80 % among 128. More threads cost more each (0.84 % on 4, 1.0 % on 8, 1.2 % on 16), as
  the slower cores join.
- **Threads change no bit.** Voices are summed in their own order, whoever sang them: one hash for each number of voices on 1, 2, 4, 8 and 16 threads, and with 8 voices in one step.
- **In a game's rhythm it costs more.** Where each block waits for its own 40 ms, the cores fall asleep between: 95 voices on 8 threads take 25 % of the time
  instead of about 12, worst 13 ms; on 16 threads one block was late in six runs (96 voices, 49 ms). Eight blocks at once, as the ring of 0.3 s allows: 17 %. Few busy threads are better than many sleepy ones.
- **wasm, one thread**: 0.89 % a voice; 64 voices 57 %, 96 voices 86 % (worst 35 ms), 128 voices 114 %: it breaks at about 110, with no performer beside it.

**The performer costs more than the voice.** 1.30 % of a thread a player alone, 1.49 % each with four at work, 1.92 % with eight; 1.8 % in wasm. That is with 6.1
draws a breath on average; were all 16 needed, 3.4 % (computed). The longest breath takes 170 ms, 212 with four at work, 274 with eight. It works
ahead, so no block waits for it. The start of the Vorspiel (computed): 95 first breaths and 1.33 s of run-up are 5 s of work, 0.7 s on 8 threads.
The violin's performer has 219,875 weights: 0.19 % a player alone, 4.9 draws a breath, the longest breath (31 s) 184 ms (measured in #4393's work with its real weights, on
long notes only: fast passages may need more draws). The cuts below were reckoned with 0.23 %. Its instrument network, real weights: 0.79 %, as the stand-in.

**What each passage costs.** A passage *fits* if it takes at most half of what the game can spare (all cores less two, for drawing and simulation) and no block is late.
100 % is one thread fully busy. M5: from the runs on 8 threads. Browser: from the wasm runs, one thread. Laptop: **estimated**, four cores, SSE2, 2.8 times the M5's cost (too low for the performer: see the Ryzen below), a budget of one core (100 %).

| | M5, budget 800 % | browser on the M5, one thread | four-core laptop, estimated | the same after cuts 1 to 3 |
|---|---|---|---|---|
| Vorspiel | 280 %: fits | 260 %: no | 550 %: no | 85 % |
| Funeral march | 160 % (94 players: 280 %): fits | 150 %: no | 320 %: no | 100 %: barely |
| Valhalla | 125 % (96: 290 %): fits | 115 %: no | 250 %: no | 100 %: barely |
| Hagen's call | 180 % (119: 330 %): fits | 165 %: no | 360 %: no | 115 %: not quite |

In a game's rhythm add up to half again on the M5. If all 16 draws were always needed: the Vorspiel 570 % there (computed). Synth, hall and mixer are in these figures at under 10 % of an M5 thread:
the *whole* pieces on today's synth at Max, as the game renders them ahead, average 38, 29, 8 and 14 % (measured, `music --bench-ahead`).

**The Ryzen 9 5900X, idle** (12 cores, 24 threads; `runs-max.sh`, load 0.7 before the first run). SSE2 is how the game is built today.

| | M5 | Ryzen, AVX2 | Ryzen, SSE2 |
|---|---|---|---|
| a voice, one thread | 0.79 % | 1.16 % | 1.60 % |
| 128 voices on 1, 4, 8, 16 threads | 102, 27, 16, 9.4 % | 161, 37, 20, 13 % | 206, 53, 27, 19 % |
| their slowest block | 47, 11, 6.5, 4.0 ms | 66, 17, 10, 6 ms | 84, 27, 12, 10 ms |
| 95 voices in a game's rhythm, 8 threads | 25 %, 13 ms | 18 %, 8 ms | 23 %, 14 ms |
| the big performer alone | 1.30 %, longest breath 170 ms | 2.67 %, 356 ms | 2.79 %, 369 ms |
| with all at work | 1.92 % (8) | 3.2 to 4.7 %, 4.0 on average (16), 957 ms | 3.3 to 4.9 %, 4.2 on average (16), 996 ms |
| a voice with 96 and 64 nodes | 0.59, 0.49 % | 1.00, 0.91 % | 1.23, 1.06 % |
| in whole numbers | 0.71 % | 1.07 % | 1.31 % |
| wasm, one thread | 0.89 % | 1.66 %: breaks at about 60 voices | |

The passages reckoned as above, from voices on 8 threads and performers with all 16 at work (harps and drums 20 %, estimated):

| | Ryzen, AVX2 | Ryzen, SSE2 | with Wagner's strings, SSE2 |
|---|---|---|---|
| Vorspiel | 500 % | 560 % | the same |
| Funeral march | 290 % | 320 % | 570 % |
| Valhalla | 230 % | 255 % | 580 % |
| Hagen's call | 315 % | 355 % | 650 % |

All fit half of the 22 threads left (1100 %), and no block was late with 95 or 119 voices on 4 threads or more. Two threads of one core are not two cores, though: against half of
the 10 cores left (500 %) the Vorspiel, and anything with Wagner's strings, is too much on SSE2. Performers must begin a second ahead there, not 0.3 s.

**The same bits**: every fingerprint is the M5's, voices from 1 to 128 on 1 to 16 threads, eight in one step, whole numbers, the performer, and wasm, in both builds.

**Is 2.8 times the M5 right for the laptop?** For the voices, yes: the Ryzen's SSE2 build costs 2.0 times the M5, and 2.8 makes a laptop's core 1.4 times slower than this desktop's. For the big performer
it is too low: alone 3.0 (2.1 times 1.4), and with several at work up to 4.5, as its 4.9 MB of weights are read by all at once. The laptop's Vorspiel is then 580 to 770 % rather than 550. No verdict
changes: none fits as it is. After the three cuts, about 90, 105, 105 and 120 % instead of 85, 100, 100 and 115, as small networks gain less on SSE2. Only a real laptop can settle it.

**What to cut first**, where it does not fit:

1. *The instruments' performers*: the violin's small network for all, still the truest of up to 16 draws, as one draw in four strays by semitones. More than half of everything goes at a stroke (Vorspiel on the M5: 280 to about 130 %, estimated). Singers keep theirs.
2. *The sections*: two real players a section, the others as shadows (0.02 % each); the choir 4 real. Vorspiel 95 to 43 networks, Hagen's call 69 to 49.
3. *Smaller networks for instruments*: 96 nodes cost 0.59 % a voice, 64 nodes 0.49 %, instead of 0.79; the table takes 64. They must be trained and heard.

The browser on the M5 then needs 35 to 50 % of its thread (estimated): more than the third the game allows its music there. The laptop's own browser does not manage these passages even then (estimated).

**Tricks tried**, 96 voices on one thread:

| | a voice | bits |
|---|---|---|
| as it is | 0.79 % | |
| 8 voices in one matrix step (`--together 8`) | 0.81 %: nothing gained; on 16 threads worse, as the shares are coarser | the same |
| weights and nodes' values in whole numbers of 12 bits, stored in 16 (`--whole 1`) | 0.71 %, a tenth less; half the memory for weights | others, 55 dB under the sound; one hash on ARM, SSE2, AVX2 and wasm |
| the network at half the frames | about 0.58 % (estimated); 0.4 % if the filters could do so too | others: each second frame drawn between its neighbours lies 28 dB under the sound (another chance in the network: 11 dB). Needs a network trained for it |

Half the frames would give most of the three. The matrices are only a third of a voice (computed from the smaller networks): the making of sound is 0.36 %, the rest of the network 0.17 %.

**Not known yet**: a real laptop, the game running beside it, and how two draws or one sound for the wind players.

## Choirs

Twelve heard, on the M5 (measured):

| | share of a thread |
|---|---|
| 12 real voices | 9.6 % |
| 6 real, 1 copy each | 7.0 % |
| 4 real, 2 copies each | 6.2 % |
| 6 real, 1 shadow each | 4.9 % |
| 4 real, 2 shadows each | 3.4 % |
| 12 real, on a network a quarter the size (72 nodes, never trained) | 6.2 % |

- A **copy** sings the network's finished frames with her own pitch, breath, start and mouth's size: 0.37 %, near half a voice.
- A **shadow** is the finished sound, late by 20 to 30 ms and wandering in pitch: 0.02 %, nothing. How it sounds nobody has heard; it shares its original's vibrato, which gives it away.
- A smaller network saves a third of a voice at the most, as the making of sound stays. It is not worth a training for speed alone.

| real voices for a tenth of one thread | vowels | with words |
|---|---|---|
| M5 | 12 | 6 |
| Ryzen (from the busy run) | 7 | 3 |
| old laptop (estimated) | 2 | 1 |
| browser on a fast machine | 10 (M5) | 5 |
| browser on an old laptop (estimated) | 1 | 0 to 1: at a tenth it is over |

At a quarter of a thread, two and a half times as many. So: 12 real on a fast machine, 4 real and shadows on an old one, by the sound's quality tier.

## How large may the network be?

One voice on the M5 (measured, weights of no meaning): the sound's 0.35 %, and 0.6 % for each million weights.

| nodes | 48 | 72 | 96 | 144 (`free-e4`) | 208 | 288 | 416 | 576 | 1152 |
|---|---|---|---|---|---|---|---|---|---|
| million weights | 0.08 | 0.16 | 0.28 | **0.62** | 1.3 | 2.4 | 5.0 | 9.4 | 37 |
| M5, % | 0.44 | 0.51 | 0.58 | **0.8** | 1.2 | 1.9 | 3.4 | 6.1 | 23 |

For three voices on an old laptop at a quarter of its thread, about 1.3 million weights (estimated). Where only fast machines sing, 5 million. So the
network may double without a thought; quality, not speed, should choose its size.

## The same bits everywhere

It has them already, tested: one hash of the whole song from ARM NEON, SSE2, AVX2 and wasm, on two machines. No fixed point is needed. The rules that give it:

- only `+ - * /` and the square root, which Rust rounds as IEEE 754 says on every machine; no platform's `exp` or `sin` (`math.rs`);
- each sum in one order. The network's matrices are laid so that a lane is a whole output, so 4 lanes or 8 make the same sums;
- no fused multiply-add. It would save 10 to 20 % (`--features fused`, measured) and cost the guarantee: wasm has none that is sure.

*What is truly needed:* nothing of it for the rules, saves, or replays, as music is not part of the simulation. It serves the music's own tests (a piece's hash
is the same at any number of threads and on the web) and lets a faster machine's code be chosen at run time without another sound. As it is
nearly free, keep it. A song's hash changes with the weights and with the output's rate.

*Fixed point or fewer bits* (measured on one maid): 16 bits a weight are not to be told from 32 (70 dB under the voice, as before). 8 bits: bands within 0.11 dB, what remains 37 dB
under the voice, and the file 0.6 MB in place of 2.5. 6 bits: up to 0.5 dB off. Whole-number arithmetic might make the network two times faster (a guess), so a voice a third
cheaper; not worth its trouble.

## What a product would need besides

- The web makes its music **on the audio thread**, 128 samples (2.7 to 2.9 ms) at a time. A voice's block of 40 ms takes 0.4 ms on the M5 there and 0.7 ms on the Ryzen: one voice a call would do, all at once not. Better
  in the worker, as the desktop's `audio-ahead` thread does.
- The network knows 44.1 kHz only. At 48 the frames' spacing and the tables must be made anew (not tried), or the sound be turned to the other rate.
- AVX2 chosen at run time: the game is built for plain x86-64.
- One network with words, in place of two.

**Open: the rule by pitch.** Since this trial `sing.py` sings `free` with less breath and a calmer chance under F#3, and makes up missing loudness over G5 (`[reach]` in `../singer/singers.toml`, `at_key` and `lifted` in `../singer/hybrid.py`). `live` has none of it: its low men and high sopranos sound as before the rule, and `export.py` switches it off to compare like with like. It comes in when the network that also sings words is settled. The loudness needs a frame's own strength averaged over a quarter of a second, 0.12 s ahead: more waiting, next to no work.

## The performer live

`src/performer.rs` draws a breath's curves as `../curves/net.py` does, up to 16 times, and keeps the truest draw (`../curves/breath.py`). Its numbers are
PyTorch's within 0.00001. Its chance is our own, so the draws are others than PyTorch's; they are as true (of 520 notes under 0.2 s 2.9 % over 50 cents off,
PyTorch's 6.7 % of 104).

    python export_performer.py RUN DATA NOTES.json
    cargo run --release -- perform DATA/performer.bin DATA/breaths.bin
    node wasm.mjs live.wasm DATA/performer.bin DATA/breaths.bin perform 20

**The same bits**: seed for seed the same hash on ARM, on x86-64 (SSE2 and AVX2), and in wasm. What the score knows (`knows`, a logarithm and a
few steps) is still read from the file and must be written here too, before it is used.

**Measured**, one voice, 30 breaths of a song and a scene (100 s of singing), a share of one thread:

| 1.22 million weights | up to 16 draws |
|---|---|
| M5 Pro, a fast core | 1.3 % (the longest breath 171 ms) |
| M5 Pro, wasm with SIMD in node | 1.8 % |
| *Ryzen 9 5900X, SSE2, the machine full of other work* | *5 to 7 %, too high* |
| *the same, AVX2* | *4 to 6 %, too high* |

Four draws are made at a time, and none after one with nothing astray, as it would win in any case: 6.1 on average. The work comes in one piece, a
breath at a time, so it belongs ahead on the thread that renders, not in a block.

## The limiter in the game (a rule for the port, not built)

`../singer/limit.py` takes its bounds from the middle of the notes sung, which the game does not know ahead. It needs no file: the
middle is a fixed number for each singer. On four of ours (three maids, Siegfried; 2026-12-26) the notes' middle, as the mean power of
the network's samples in dB, lies 54.8 dB under the singer's usual loudness (`usual` in `../singer/sing.py`, the mean of the five
vowels), from 53.6 to 56.4. So the port stores for each singer `middle = usual - 54.8` and lets the mean power over 0.1 s go to
`middle + 16` and a sample's to `middle + 23`, looking 50 ms ahead (55 with the 5 ms the gain needs to come down). The song's marks (`loud`) do not move the bound: the loudest 0.1 s of
the four is 9 to 12 dB over the middle, so ff at +2.5 still passes. `guarded` stays before it: that one holds a frame to the loudness asked.
