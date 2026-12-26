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
