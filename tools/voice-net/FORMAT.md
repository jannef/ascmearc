# Scores and curves: what the two halves of the voice net hand each other

The performer (`curves/`) sings a score as curves; the singer makes sound of curves. Both read the same
files, made from VocalSet 1.2 (Wilkins, Seetharaman, Wahl, Pardo; CC BY 4.0; not in the repository) in one
folder, `shared-features`:

- **`split.csv`**, a row for each recording: `id`, `file`, `singer` (f6), `section` (arpeggios, scales, long,
  excerpt), `key` (c or f; a song's name), `vowel` (a e i o u, or song), `manner`, `group`, `part`, `why`.
  A group is one phrase (singer, section, key, vowel) and stands in one part, whatever the manner. Parts:
  `train`, `val`, `test`, `unused` (no steady pitch: fry, trills, whispers, breath, speech; or an unclear
  name; or the same bytes as another), and `sealed`: what #4384 seals or reserves, with its whole group
  unless #4384 itself gives that file another part. **No sealed file is ever opened.** #4384's validation
  takes are `test`. Of the soprano f6 no "ee" is in training.
- **`curves/<id>.npz`**, float32, 100 frames a second, frame k centred at k/100 s of the file: `key` (the
  sounding pitch in MIDI numbers, NaN where none), `level` (dB, 60 Hz to 12 kHz, a Hann window of 1024
  samples at 44.1 kHz), `bright` (dB, 1.5 to 12 kHz over 60 Hz to 1.5 kHz), `voiced` (0 or 1), `harm`
  (0 to 1: how alike the sound is to itself a cycle later).
- **`scores/<id>.json`**, for the takes whose notes were found: `id`, `singer`, `manner`, `vowel` (ah eh ee oh
  ooh, song), `end` (s), `tuning` (semitones over A440, one for the take), `notes` (`[on, off, key]`,
  seconds and whole MIDI numbers), `says` (`[at, vowel, over]`), `loud` (`[s, dB]`). A joined note begins
  where the pitch has gone half the step; the first, where the level comes within 25 dB of the loud notes'.
- **`aligned.csv`**: which takes have a score, and why the others have none.

The performer's own output has the same two forms; its `level` is in dB from the note as written.
