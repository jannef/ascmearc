# Music

Scores for the game's own synthesiser, as text (ABC notation 2.1), each beside its performance
file (the same stem, `.toml`; its fields are in `README.toml`). The game loads them with its
content and checks every one (`docs/dev/music.md` "The loader"); `cues.toml` says which piece
plays where. `fixture.abc` is our own, a few bars that keep the loader honest.

## The rule: public domain only, our own transcription

Owner, 2026-12-01:

- Only original compositions and public-domain works.
- A public-domain work is transcribed **by us from an old score**: a first edition or another
  engraving from before 1929. Never a modern edition. One exception, decided by the owner on
  2026-12-31: the melody lines of the star boys' greeting, Herod's ride, star song, and farewell,
  traditional tunes read from the booklet of 2004 that the owner gave (its piano part is not used).
- **Never** a MIDI file, a MusicXML file or anyone else's transcription, not even to check a note.
- Every file records exactly which scan it was read from: host, link, publisher, year, plate number
  and pages.
  The edition is the score's `S:` field, the composer and the year of death `C:`, and who
  transcribed it, when, and under which licence `Z:` (`docs/design/music.md` §3.3); the scan's
  full reference is a comment in the file's header.

A score here is the score as printed, at sounding pitch, one voice per printed part. The reduction
onto synth channels (patches, swells, loop points) is a separate performance file.

## Making the next one

**The *Ring*'s first editions** are all on the Bayerische Staatsbibliothek's servers, open to any client.
A page is `https://api.digitale-sammlungen.de/iiif/image/v2/<id>_<scan, 5 digits>/full/full/0/default.jpg`;
`full/500,/0` gives it 500 pixels wide. The ids: *Rheingold* `bsb11134046`
(scan = page + 14), *Walküre* `bsb11176021`, *Siegfried* `bsb11307367` (scan = page + 14),
*Götterdämmerung* `bsb11326151`.

**Finding a passage:** contact sheets of 12 pages at 500 pixels show the tempo words, the thick and
the thin pages and the stage directions. Read the notes from crops enlarged two or three times.

**Proofreading:** type a second reading from the scan, as printed, and let `cargo xtask music
PIECE.abc --against READING` compare it (`xtask/src/music_compare.rs` has its form). The reading
stays out of the repository.

**As it is played:** given a folder instead, `--against` takes its `p*.txt`, in the order of their names,
as the pages of the scan the piece was typed from, and sets what sounds against them: after ties,
ornaments, and rolls, each typed note must be struck where it stands, and nothing else may sound but a
written ornament's notes (`xtask/src/music_pages.rs`). It finds the accidental that reaches too far and
the roll that turns into a trill, so run it before a piece's PR. For the singers, name
`sung/ID.abc`. Type the pages as printed, and generate the `.abc` from them if you like:

```text
voice Cl1 -2                  # semitones from written to sounding; the pages' other voices are at 0
voice Vl1p 0 Vp               # a voice the score calls Vp (two may share one)
bars 3                        # a system: how many bars
meter 1 6/8                   # from its first bar on, until the next
@Cl1 sig -1                   # a voice and its printed signature: one flat
[p] ( A4:q. [w]G4:e F4 Bn4:s C5 ) | D5:h.- | D5:q r:e /16 C5:q. / |
```

A length (`w h q e s t x`: whole to sixty-fourth, with dots; `bar`; `5/16`) stands until the next one, and an
accidental (`#`, `b`, `n`) to the end of its bar in its octave. `C4` is the middle C, `C4+E4` a chord,
`r` a rest, `R3` three bars' rest, `%` the bar before again, `-` a tie (`~C4+E4`: the C alone is held from the chord before),
`{3 ... }` a tuplet (`{7:4 ... }`: 7 in the time of 4), `/16` a tremolo until `/`, `~C4~E4:h.` one between two
notes, `gr{ ... }` small notes, `[tr Bb]` a trill with its upper note as written, `[tr]` a roll on the one note, `T=F`
a horn's crook (`T=-7` in semitones), `sig N` a change of signature. Every other `[mark]`, slurs, and
lines of words (`w:`, `i:`) are not compared; ` #` starts a remark. A voice a system leaves out rests.

**Traps:**
- A fermata on a tied note's first part holds the whole tied note, and a second one inside it is
  refused. To hold only the end, mark only the last part.
- abcjs scales its times after a `Q:` inside a tune, so a piece with one differs from it and is
  listed in `tests/music/abcjs/differences.toml`.

## Sung lines

Under each line of a singer's music stand two `w:` lines: the words as printed, then the same syllables in the
phonetic alphabet, in the stage German of the works' time (the tongue-tip r, the clear l, "-ig" as `ɪç`). The last is
what is sung. In a piece's own lines `ˈ` stands before a stressed syllable, once in every word of two or more, and `ˌ`
before a half stressed one: the networks are told both. `ʔ`, the folds' firm start, begins a stressed syllable that
begins with a vowel, and a word that begins a breath with one; a small word that follows on another goes without
(`ˈhat ɪç`). `rheingold_rhinemaidens.abc`, `rheingold_alberich.abc`, `rheingold_gold.abc`, `rheingold_morning.abc`,
`rheingold_giants.abc`, `rheingold_loge.abc`, `rheingold_offer.abc`, `rheingold_apples.abc`,
`rheingold_nibelheim.abc`, `rheingold_tarnhelm.abc`, `rheingold_mime.abc`, `rheingold_hoard.abc`,
`rheingold_boast.abc`, `rheingold_serpent.abc`, `rheingold_ransom.abc`, `rheingold_ring.abc`,
`rheingold_rainbow_bridge.abc` and `rheingold_valhalla.abc` have their singers in them. Where there are no networks an
instrument plays each singer's line, each breath one slurred note: a clarinet the Rhinemaidens' and Loge's, an oboe
Freia's, a cor anglais Fricka's and Mime's, a horn Froh's, a trombone Wotan's, a bass trumpet Donner's, a bassoon
Alberich's and Fasolt's, and a contrabass trombone Fafner's.
Those of a piece that is played without them have a file of their own, `sung/ID.abc`, that the game does not
load: a voice a singer, with the bars, meters, and `Q:` fields of `ID.abc`. `sung/fixture.abc` shows the form.
What is our own reading and not the print's stands apart: breaths as `!breath!`, named in the file's header,
and loudness as `[[score.expression]]` in `sung/ID.toml` (`sung/walkuere_farewell` has both).
`cargo xtask sung ID` writes each singer's score on the piece's clock, `cargo xtask music --check`
holds the bars and the clock to the piece's, and both are `xtask/src/music_sung.rs`.

Each of those beside the fixture has its source, its singers, and what plays them today in its header.
**Status: transcribed, reviewed once, and sung by nobody yet**, so no singer has tried the phonetic lines:

| File | Who sings |
|---|---|
| `goetterdaemmerung_hagen_call` | Hagen, the vassals in four parts |
| `rheingold_curse` | Alberich, Loge, Wotan |
| `rheingold_freia` | Fricka, Froh, Loge, Donner, Fasolt |
| `rheingold_measure` | Freia, Fricka, Froh, Loge, Donner, Wotan, Fasolt, Fafner |
| `rheingold_erda` | Erda, Fricka, Froh, Wotan |
| `rheingold_fafner` | Freia, Fricka, Loge, Donner, Wotan, Fasolt, Fafner |
| `siegfried_forest_murmurs` | Siegfried |
| `siegfried_forging` | Siegfried |
| `tavern_set` | the four of "Sumer is icumen in", and the two of its ground |
| `walkuere_farewell` | Wotan |
| `walkuere_magic_fire` | Wotan |
| `walkuere_ride` | Helmwige, Gerhilde, Waltraute, Schwertleite |

## `rheingold_vorspiel.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), the prelude: 136 bars in 6/8 on one E-flat
major chord. 37 voices, 136 bars each.

**Source.** B. Schott's Söhne, Mainz, undated study score ("Orchester-Partitur", 19 cm, with
Frederick Jameson's English and Alfred Ernst's French text; catalogued as 1890, about 1900), plate
**27001a**. Scan: Sibley Music Library, Eastman School of Music, University of Rochester,
<https://hdl.handle.net/1802/16222>, file `39087011225515vol._201.pdf` (volume 1). The same scan is
IMSLP #731441. Score pages 1-31 (PDF pages 9-39) hold the 136 bars; bars 132-136 are on score
pages 30-31. From score page 8 on, each system runs across two facing landscape pages.

The 1873 Schott first edition (plate 20800, IMSLP #33405) could not be fetched: IMSLP and the
Bayerische Staatsbibliothek both turn automated downloads away. The study score is Schott's own
later engraving of the same full score.

**Status: proofread by four independent readers and a final verification.**

- All 136 bars are transcribed. Ties and slurs that run past bar 136 into the first scene are
  closed at 136.
- Independent readers have proofread every bar of every voice against the scan (bars 1-45, 46-90,
  91-131 and 126-136, the last two overlapping), and their corrections are in: wrong notes in the
  cellos, violas, clarinet 1 and English horn; the tie groups of the contrabass trombone and
  trombone 2, which follow the tuba and not trombones 1 and 3; the horns' phrase slurs, re-read arc
  by arc for all eight horns; the woodwind and trumpet slurs; the hairpins; the printed words.
- A final verification re-read the strings' slurs from bar 80, every horn slur from bar 45, the
  brass ties, every hairpin and dynamic in 129-136, the corrected notes and twenty random
  bar-and-voice picks. Its findings are in: one horn 5 slur that joins on the long note of bar 47,
  hairpin ends moved by a semiquaver in the third flute (130), the cellos (133, 135) and the bass
  clarinet (130, 132).
- The strings' slurs are nested as printed, read bar by bar from enlargements of the string staves:
  a bow slur over each group of notes (one a bar in the quavers of 49-80, two a bar of six
  semiquavers each from 81, one over a twelve-note scale) and, over the bow slurs, the longer slur
  wherever the print has one. That reading also corrected the long slurs, which an earlier pass had
  written as running on in every part: the cellos have none from bar 97, the violas none from 113,
  the violins none from 129, and several stand a bar earlier or are one bar long (cellos 89-94,
  violas and second violins 101-112, both violins 121-126).
- The readings still open are listed in the file's header: one trombone note head engraved off its
  line in bar 130, the hairpins' exact ends (read to a semiquaver), one horn slur break and the
  cellos' highest note in 134 and 136, and two dynamics that stand between two staves.

**How it was read.** Page by page from renders of the scan, with a small reading aid that finds
staff lines and filled note heads in the image and prints each head's staff position; every pitch
was then set against the page itself. The aid reads the scan only. A checker confirms that every
voice has 136 bars, every bar fills 6/8, slurs balance and nest no more than two deep, and no tie
lands on a different note. In the
last five bars the scales double each other across the winds and strings, so each reading was also
set against the parts that play the same notes.

**Conventions.**

- Sounding pitch throughout; the header lists each instrument's printed transposition.
- `K:Eb`; the prelude uses no accidentals.
- `% bar N` at the end of every line of four bars.
- The score has no metronome mark, only "Ruhig heitere Bewegung"; the `Q:` value is ours.
- The file holds only what affects the performance, in notation our player can read: no free
  text in the music. The printed words become notation: "immer p" (sempre p) is the `!p!`
  decoration on its note; "1. allein." and "3. allein." (trombones, 47), "(zusammen)" (oboes 1-2,
  98) and "d. 2. Pos. mit der CBP." (113) need nothing, since those parts are their own voices
  already, playing what the words say (the generator checks the doublings note for note). The
  print has no divisi, solo or tutti in these bars. Staff names that only name the instrument are
  the voice names.
- Expressive words ABC has no decoration for live in the performance layer: the header lists them
  as performance notes (bar, voices, word) for the performance file to map. The one in this score
  is "sehr zart" (very tender) in the trumpets and bass trumpet at 113.
- Left out on purpose: the stage directions (bars 1, 126 and 131), the note on the second basses'
  tuning and the player counts ("12 Violoncelle.", "16 erste." and the like). The score exists to
  be played by our synthesiser, and text that cannot change the performance does not belong in it.
  The only text left is the tempo label in `Q:`; the file is plain ASCII.
- Slurs nest (ABC 2.1, section 4.11): `((abc def)|(abc def))` is two bow slurs under one long slur.
- Bar 136 ends in a semiquaver triplet in four voices (`(3c'/d'/e'/`), the file's only tuplet.
- Hairpins (all crescendo, from bar 129 on): `!<(!` before the first note under the wedge, `!<)!`
  after the last (ABC 2.1, section 4.14). A wedge under one held note starts on the note and ends
  after it.
- Where one slur ends on the note that starts the next, the note is written `(x)` (ABC 2.1,
  section 4.11): four places, named in the header.

## `rheingold_rhinemaidens.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), scene 1: the Rhinemaidens at play in the green
depth, straight on from the *Vorspiel*'s last bar, to the last bar before Alberich calls. 48 bars, 26 voices,
the three maidens, and Alberich's upbeat, a minute and a half.

**Source.** The *Vorspiel*'s study score (Schott, about 1900), plate **27001 a**, pages 32 to 41:
Sibley Music Library, <https://hdl.handle.net/1802/16222>. Read again from the first edition (Schott,
[1873]), plate **20800**, pages 16 to 20: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-1,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 30-34).

**Ours:** the tempo value, which is the *Vorspiel*'s (no print gives one here), and the turn: bar 48 dies
away.

**Status: transcribed and read twice by one reader**, every bar of every voice, the singers' too, the
second time from the other print, then **read whole by a second**: no note was wrong; a wedge, the start of six
others, and some slurs were put right. The places the prints leave in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- The plucked cellos and basses are voices of their own (`Vcp`, `CBp`).
- The small notes that end a violin trill are written out, as thirty-seconds taken from the trill.

**Performance.** `rheingold_rhinemaidens.toml`: the *Vorspiel*'s orchestra in its seats; it loops whole.

## `rheingold_alberich.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), scene 1: Alberich comes to the Rhinemaidens, is led on and
mocked by each in turn, hunts them over the rocks, and shakes his fist; straight on from
`rheingold_rhinemaidens.abc`, to the last bar before the light comes down through the water. 329 bars, 38 voices
and the four who sing, eleven minutes and a half.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 20 to 46: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 34-60).

**Ours:** the tempo values, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, then **read by a
second**: two notes, a chromatic run's sign in two bars, and hairpins that came a bar late were put right. The places
the print leaves in doubt are in the file's header.

**Conventions,** besides the Rhinemaidens': plucked violins, violas, and cellos are voices too (`Vp`, `Brp`, `Vcp`);
a section's second half is `Vl2b`, `Br2`, `Vc2` where it is divided.

**Performance.** `rheingold_alberich.toml`: the Rhinemaidens' seats, levels (the plucked strings a little
lower), and tempo; it loops whole. The seam from theirs is in `seams.toml`.

## `rheingold_gold.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), scene 1: the gold wakes in the first sun, the Rhinemaidens
praise it and give its secret away, and Alberich forswears love and tears it from the rock; straight on from
`rheingold_alberich.abc`, to the bar where the flood falls into the deep. 200 bars, 59 voices, ten minutes. The
last four voices sing.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 46 to 77: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 60-91).

**Ours:** the tempo values, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`; then 12 of the 32 pages **read by a second**, who found no wrong note, and
"più f" too soft after a crescendo (175, 176), put right. The places the print leaves in doubt are in the
file's header.

**Conventions,** besides Alberich's: the violins' eight parts at the beginning, by desks, are `V1a`-`V1d` and
`V2a`-`V2d`; from bar 27 a section's halves are `Vl1a` and `Vl1b`, `Vl2a` and `Vl2b`. A drum's roll is `PkR`.

**Performance.** `rheingold_gold.toml`: the seats and levels of the scene before; it loops whole. The seam from
Alberich's scene is in `seams.toml`: oboe 1, English horn, clarinet 1 and the bass trumpet hold their notes over it.

## `rheingold_change.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), the change from scene 1 to scene 2: the flood goes down black
into the depth, turns to mist, and clears, and the horns come softly to the theme of Valhalla; straight on from
`rheingold_gold.abc`, to the last bar before the second scene. 55 bars, 48 voices, two and a half
minutes. Nobody sings in it.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 78 to 83: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 92-97).

**Ours:** the tempo values, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, and what sounds set against the typed
pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the gold's: `V1a`, `V1b`, and `V2a` are the first desks alone, over the halves; `Vc4a`-`Vc4d`
are the cellos in four parts, `Vc1` the six who play at the end.

**Performance.** `rheingold_change.toml`: the gold's seats, levels, and last tempo; it loops whole. The seam from the
gold is in `seams.toml`.

## `rheingold_morning.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), the beginning of scene 2: the castle stands in the morning
light, Fricka wakes Wotan, and they quarrel over what it costs; straight on from `rheingold_change.abc`, to the last
bar before Freia rushes in. 153 bars, 54 voices and the two who sing, eight minutes and a half.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 84 to 96: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 98-110).

**Ours:** the tempo values, the livelier tempo from bar 58, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the change's: `V2p` are the second violins plucked; `Br3` and `Br4` the second half of the
violas, divided once more; `Vc8a` and `Vc8b` the first and second four cellos.

**Performance.** `rheingold_morning.toml`: the change's seats and levels; it loops whole. The seam from the change is
in `seams.toml`: nothing is held over it.

## `rheingold_giants.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 2: Freia runs in, the giants Fasolt and Fafner stamp
after her with their staves and ask for their wages, and Wotan's spear parts them and the gods; straight on from
`rheingold_morning.abc`, to the last bar before Loge appears. 262 bars, 52 voices and the seven who sing, ten minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 96 to 112: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 110-126).

**Ours:** the tempo values, the changes of tempo where the print has no word, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the morning's: `Br4a` to `Br4d` are the violas in four parts, as `Vc4a` to `Vc4d` the cellos.

**Performance.** `rheingold_giants.toml`: the morning's seats and levels; it loops whole. The seam from the morning is
in `seams.toml`: nothing is held over it.

## `rheingold_loge.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 2: Loge comes up from the valley like a flame, talks
himself out of the blame, and tells that nothing in the world is worth as much as woman, but to one who cursed love for
the Rhine's gold; straight on from `rheingold_giants.abc`, to the bar before Wotan answers him. 242 bars, 52 voices
and the seven who sing, eight minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 112 to 127: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 126-141).

**Ours:** the tempo values, the changes of tempo where the print has no word, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the giants': `Vp`, `Vpb`, `V2p`, and `V2pb` are the violins who pluck while the first or the
last four desks bow; `Br5a` and `Br5b`, `Vc3a` and `Vc3b` the violas and the cellos divided by desks, four and two.

**Performance.** `rheingold_loge.toml`: the giants' seats and levels; it loops whole. The seam from the giants is in
`seams.toml`: nothing is held over it.

## `rheingold_offer.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 2: what the gold is worth, and who has forged the ring;
the giants offer to take the gold for Freia, and carry her off as a pledge until evening; straight on from
`rheingold_loge.abc`, to the double bar before the mist falls and the gods grow old. 243 bars, 57 voices
and the eight who sing, ten minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 127 to 142: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 141-156).

**Ours:** the tempo values, the changes of tempo where the print has no word, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides Loge's tale's: `VS` is a violin alone, and the cymbals' soft roll is written out in sixteenths.

**Performance.** `rheingold_offer.toml`: the seats and levels of Loge's tale; it loops whole. The seam from Loge's tale
is in `seams.toml`: nothing is held over it.

## `rheingold_apples.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 2: a pale mist falls, and without Freia's golden apples
the gods grow old; Wotan goes down after Loge to fetch the gold; straight on from `rheingold_offer.abc`, to the bar
before `rheingold_nibelheim.abc`. 130 bars, 56 voices and the five who sing, six minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 142 to 151: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 156-165).

**Ours:** the tempo values, the changes of tempo where the print has no word, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the offer's: `Br3a` to `Br3c` are the violas by pairs of desks, and `Vcp` to `Vcpd` the cellos
who pluck in four parts. The mutes are cues of the performance file (`tone`).

**Performance.** `rheingold_apples.toml`: the seats and levels of the offer; it loops whole. The seams from the offer
and into the descent to Nibelheim are in `seams.toml`: nothing is held over them.

## `rheingold_tarnhelm.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), scene 3's beginning: in Nibelheim Alberich takes the helmet Mime
has forged, vanishes under its spell, beats Mime unseen, and goes off to drive the Nibelungs at their work; straight on
from `rheingold_nibelheim.abc`, to the bar before Loge and Wotan speak. 141 bars, 46 voices
and the two who sing, three and a half minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 161 to 171: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 175-185).

**Ours:** the tempo values, the changes of tempo where the print has no word, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the apples': where the print sets 3/4 against 9/8 (from 121), its quarters are dotted. The
horns' mutes and stopped notes are cues of the performance file (`tone`).

**Performance.** `rheingold_tarnhelm.toml`: the seats and levels of the apples; it loops whole. The seam from the descent
to Nibelheim is in `seams.toml`: it leaves out the descent's last bar, which is ours, for its own turn.

## `rheingold_mime.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 3: Loge and Wotan find Mime moaning on the ground, and
he tells them how the ring drives the Nibelungs, and how he forged the Tarnhelm and lost it; straight on from
`rheingold_tarnhelm.abc`, to the double bar where Alberich comes near again. 186 bars, 44 voices
and the three who sing, not quite five minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 171 to 180: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 185-194).

**Ours:** the tempo values, the changes of tempo where the print has no word, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the Tarnhelm's: where the print sets 2/4 beside 6/8 (from 50), its quarters are dotted. `Vl2b`,
`Vc3`, and `Vcq` are a section's lower part where it divides. The cymbals' roll is written out in thirty-seconds.

**Performance.** `rheingold_mime.toml`: the seats and levels of the Tarnhelm; it loops whole. The seam from the Tarnhelm
is in `seams.toml`: nothing is held over it.

## `rheingold_hoard.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 3: Alberich whips the Nibelungs up out of the cleft with
their gold, sees the strangers, and scatters the crowd with the ring; straight on from `rheingold_mime.abc`, to the
double bar before he turns to Wotan and Loge. 99 bars, 48 voices and the three who sing, two and a half minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 180 to 186: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 194-200).

**Ours:** the tempo values, the steps of the "stringendo.", and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides Mime's tale's: `BkR` is the cymbals where they roll, held as the drums' `PkR` is, and the
tam-tam's roll (`TT`) is one held note.

**Performance.** `rheingold_hoard.toml`: the seats and levels of Mime's tale; it loops whole. The seam from it is in
`seams.toml`: nothing is held over it. The tam-tam (`tam_tam`) and the cymbals' roll
(`cymbals_roll`) are patches of their own.

## `rheingold_boast.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 3: Alberich answers Wotan and Loge, boasts of his hoard
and of what it will buy him, swears that the gods themselves shall serve him, and bids them beware of the night's host;
straight on from `rheingold_hoard.abc`, to the double bar before Wotan's "Vergeh". 199 bars, 49 voices and the three who
sing, five and a half minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 187 to 196: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 201-210).

**Ours:** the tempo values, the second step of the first "ritard.", and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the hoard's: `Vls` is the one violin that plays alone, `Vc1a` to `Vc2b` the cellos' four groups
of three, and `Br4` the violas' fourth and fifth desks.

**Performance.** `rheingold_boast.toml`: the seats and levels of the hoard; it loops whole. The seam from it is in
`seams.toml`: nothing is held over it.

## `rheingold_serpent.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 3: Loge flatters Alberich and asks how he guards the ring
while he sleeps, Alberich tells of the Tarnhelm and turns into a serpent, then into a toad, and is caught; straight on
from `rheingold_boast.abc`, to the end of the first system of page 209. 226 bars, 43 voices and the
three who sing, a little over seven minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 196 to 209: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 210-223).

**Ours:** the tempo values, the letters under the tubas' swells, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the boast's: where the print divides each string section into three staves (83 to 98), `Vl1` and
`Vl2` are the violins who hold their notes and `Vl1b` and `Vl2b` those who shake; the violas' and the cellos' second
halves shake there.

**Performance.** `rheingold_serpent.toml`: the seats and levels of the boast; it loops whole. The seam from it is in
`seams.toml`: nothing is held over it.

## `rheingold_ascent.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), the change from scene 3 to scene 4: Wotan and Loge drag the bound
Alberich up through the cleft, past the smithies, to the open height; straight on from `rheingold_serpent.abc`, to the
double bar before scene 4. 112 bars, 54 voices, not quite four minutes. Nobody sings.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 209 to 217: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 223-231).

**Ours:** the tempo values, the length of the bars from 89 to 104, where the print writes 6/4 and C at once, and the
loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, and what sounds set against the typed
pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the serpent's: the anvils are nine voices an octave above the print, as in
`rheingold_nibelheim.abc`; `Vl3` is the six first and six second violins of 97 and 98.

**Performance.** `rheingold_ascent.toml`: the seats and levels of the serpent, and the way down's anvils; it loops
whole. The seam into it is in `seams.toml`: nothing is held over it. The cellos' and basses' last F is tied into scene 4.

## `rheingold_ransom.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: on the open height Loge mocks the bound Alberich and
names his price, Alberich calls the Nibelungs through the ring, and they heap up the hoard and flee; straight on from
`rheingold_ascent.abc`, to the double bar before Alberich's "Gezahlt hab' ich". 131 bars, 52 voices and the three who
sing, five and a half minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 217 to 228: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 231-242).

**Ours:** the tempo values, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the serpent's: `Vl2b` is the second violins' second half where the print gives them two staves,
and `CB2` the basses' lower line where they have two.

**Performance.** `rheingold_ransom.toml`: the seats and levels of the way up; it loops whole. The seam into it is in
`seams.toml`: the low strings' F is held over it.

## `rheingold_ring.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: Alberich has paid with the hoard, and Wotan asks for
the ring as well, tears it from his finger, puts it on, and has him set free; straight on from `rheingold_ransom.abc`, to
the double bar before Alberich's "Bin ich nun frei?". 129 bars, 48 voices and the three who sing, six
minutes.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 228 to 237: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 242-251).

**Ours:** the tempo values, the return to the tempo at 88, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the hoard's: `Vl1b` is the first violins' second half where they have two notes, and the second
violins are written as two halves throughout.

**Performance.** `rheingold_ring.toml`: the seats and levels of the scene before it; it loops whole. The seam into it is
in `seams.toml`: nothing is held over it.

## `rheingold_curse.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: Alberich is free and lays his curse on the ring; he is
gone, and the mist clears around Wotan; straight on from `rheingold_ring.abc`, to the double bar before "Mässig und sehr
ruhig." 91 bars, 49 voices, five minutes. The orchestra alone; the three who sing are in `sung/rheingold_curse.abc`.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 237 to 244: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 251-258).

**Ours:** the tempo values, the quicker bars where Alberich is alone (48 to 50), and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the ring's: the Nibelungs' beat, in 12/8 beside the others' 4/4, is written in triplets;
`Vl1b`, `Vl1c`, `Vl2b` and `Vl2c` are the violins' later desks where they come in one after another, and the cellos are
three thirds throughout.

**Performance.** `rheingold_curse.toml`: the seats and levels of the scene before it; it loops whole. The seam into it is
in `seams.toml`: nothing is held over it.

## `rheingold_freia.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: the morning brightens, the gods come out of the mist,
and the giants bring Freia back; straight on from `rheingold_curse.abc`, to the double bar before "Langsamer." 56 bars,
33 voices, three minutes. The orchestra alone; the five who sing are in `sung/rheingold_freia.abc`.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 244 to 249: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 258-263).

**Ours:** the tempo values, the return to the first tempo at 50, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the curse's: the violas, the cellos and the basses are two halves throughout.

**Performance.** `rheingold_freia.toml`: the seats and levels of the scene before it; it loops whole. The seam into it is
in `seams.toml`: the fourth horn's last note is held over it.

## `rheingold_measure.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: the giants measure the hoard against Freia, the
Tarnhelm goes on the heap, and Wotan will not give the ring; straight on from `rheingold_freia.abc`, to the double bar
before "Langsam.", where Erda comes. 192 bars, 48 voices, ten minutes. The orchestra alone; the eight who sing are in
`sung/rheingold_measure.abc`.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 249 to 263: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 263-277).

**Ours:** the tempo values, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the scene's before it: the second violins are two halves throughout, the basses one voice; the
two drummers, who take turns, are one voice.

**Performance.** `rheingold_measure.toml`: the seats and levels of the scene before it; it loops whole. The seam into it
is in `seams.toml`.

## `rheingold_erda.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: Erda rises and warns Wotan, "Weiche, Wotan, weiche!";
straight on from `rheingold_measure.abc`, to the double bar before "Lebhaft." 73 bars, 41 voices, five and a half minutes.
The orchestra alone; the four who sing are in `sung/rheingold_erda.abc`.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 263 to 269: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 277-283).

**Ours:** the tempo values, the returns to the tempo at 19, 21 and 23, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Performance.** `rheingold_erda.toml`: the seats and levels of the scene before it; it loops whole. The seam into it is
in `seams.toml`.

## `rheingold_fafner.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), in scene 4: Wotan gives the ring, and Fafner slays Fasolt for it;
straight on from `rheingold_erda.abc`, to the double bar where `rheingold_rainbow_bridge.abc` begins. 143 bars,
52 voices, six and a half minutes. The orchestra alone; the seven who sing are in `sung/rheingold_fafner.abc`.

**Source.** The first edition (Schott, [1873]), plate **20800**, pages 269 to 279: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-1, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 283-293).

**Ours:** the tempo values, the tempi at 83 and 111, and the loop's turn with its rest.

**Status: transcribed and read twice by one reader**, every staff of every page, the singers' too, and what sounds set
against the typed pages by `--against`. The places the print leaves in doubt are in the file's header.

**Performance.** `rheingold_fafner.toml`: the seats and levels of the scene before it; it loops whole. The seams into it
and on into the bridge are in `seams.toml`.

## `wagner_death.abc`

The death scene's music: Richard Wagner (1813-1883), the opening of the
Todesverkündigung from *Die Walküre* (WWV 86B, act 2, scene 4: the Fate motif on the Wagner tubas
and the Death-announcement motif on the trumpet, bass trumpet and trombones), a bridge of ours,
and the close of *Götterdämmerung* (WWV 86D, act 3, scene 3, from "Etwas zurückhaltend", where
the flames have settled, to the last bar). One tune of 30 voices and 23 bars, about two minutes.

**Sources.**

- Bars 1-12: Schott's study score of *Die Walküre* ("Orchester-Partitur", 19 cm, with Jameson's
  English and Ernst's French text; catalogued as 1870, about 1900, the series of the
  *Vorspiel*'s source), plate **27002 b**, score page 491. Scan: University of Toronto, Faculty of
  Music Library, on the Internet Archive as `diewalkre00wagn_0`
  (<https://archive.org/details/diewalkre00wagn_0>, page n504). Checked against the first
  edition (Schott, [1874], full score, plate **21170**, page 221): Bayerische Staatsbibliothek,
  2 Mus.pr. 2859-2, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11176021-9>. The two agree
  note for note in these bars.
- Bars 16-22: the first edition of *Götterdämmerung* (Schott, [1876], full score), plate
  **21953**, pages 614 (from its third bar) and 615. Bayerische Staatsbibliothek, 2 Mus.pr.
  2859-4, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11326151-5>. IMSLP has this edition
  only as Dover's 1982 reprint (#47958), which was not used.
- The BSB marks its scans "No Copyright - Non-Commercial Use Only" (rightsstatements.org
  NoC-NC): the music is public domain and no image of the scans is in the repository; only our
  reading of the notes is. The Internet Archive item states no licence; the edition is from about
  1900.

**Ours:** bars 13-15, the bridge (the Fate motif's two chords as in bars 1-2, a fifth higher, so
that their dominant seventh, G-sharp = A-flat, leads into the D-flat of bar 16; the tubas and the
first pair of timpani, tuned to A-flat), the level the winds enter bar 16 with, and bar 23, the
held pianissimo the loop rests on. The tempo values are ours too.

**Status: proofread by two independent readers.** Every bar from Wagner of every voice was read
against the scans by two readers, one from the last bar backwards and one voice by voice, the
Walküre bars against both editions. Their corrections are in; two findings that the scan
contradicted on a re-read were rejected, and the file's header says which. The readings still
open are listed in the header.

**How it was read.** From renders of the scans, zoomed and with the staff lines labelled by a
small reading aid (the *Götterdämmerung* pages deskewed first: their staff space is about 7
pixels), every pitch checked against the chord sounding with it. No MIDI, MusicXML, recording or
modern edition was consulted.

**Conventions,** besides the *Vorspiel*'s:

- One voice per printed staff: a staff that holds a section's chords (three oboes, the horns two
  to a staff, the bass tubas, the divided strings) is one voice of chords; each harp system's two
  staves are one voice. The transposing parts are spelled in the concert key.
- `K:F#m` for the Walküre and the bridge, `K:Db` from bar 16; `M:4/4`, except bars 16-18, where
  the strings and the first flute are printed in 12/8 against the others' 4/4. The whole
  orchestra is written in 12/8 there, which plays the same: a printed half note is a dotted half.
- Expressive words ABC has no mark for (the strings' tremolo, "poco f", "fp", "più p", the
  fermatas over rests inside a bar a whole-note fermata already holds) are the header's
  performance notes.

**Performance.** `wagner_death.toml`: each voice's patch, looped from bar 16 with
3 s of rest; its header reads each of the score's performance notes.

## The star boys

`star_boys_greeting.abc`, `star_boys_herod.abc`, `star_boys_star.abc`, `star_boys_king.abc`, `star_boys_kneel.abc`,
`star_boys_soldiers.abc`, `star_boys_thanks.abc`, `star_boys_farewell.abc`: *Tiernapojat*, the Finnish Christmas play
of Herod and the three wise men, as the boys of Oulu played it from house to house. The four boys on Holtwīc's green
perform it in this order, round and round (`cues.toml` says who sings and plays what). Each file is a song and the
speeches that follow it, so that whichever comes first begins with a song.

| What | Source |
|---|---|
| The words | **Ours**, in Old English, after Samuli Paulaharju (1875-1944), "Oulun 'tiernapojista'", *Kotiseutu* 1910, no. 8-9, pp. 109-114, on [Finnish Wikisource](https://fi.wikisource.org/wiki/Oulun_%E2%80%9Etiernapojista%E2%80%9D) |
| The tunes of the greeting, Herod's ride, the star song, and the farewell | Traditional, handed down by singing, their makers unknown. **Read from the melody line of a booklet of 2004** that the project's owner gave, the one exception to the rule above: none of the Oulu tunes from before 1929 has been found. The booklet's piano part was not used |
| The tunes of the king's song, the kneeling, the soldiers' song, and the thanks | Traditional, from an old print of Sweden: Adolf Ivar Arwidsson, *Svenska fornsånger* 3, Stockholm (Norstedt) 1842, pp. 250, 515, 248-249, and 522, read from the page images of [the Internet Archive](https://archive.org/details/svenskafornsnge02forngoog). Two are from the Swedish star boys' own play, two from singing games. **They are not the tunes that the boys of Oulu sang to these words**: no print old enough has those. That each goes with its words is ours |
| The speeches' tones, the accompaniment, tempos, and loudness | **Ours**: a speech is recited by its own singer on a tone or two |

Old English has sounds that the singers never learned: `crates/ascmearc-neural/src/speech.rs` lends each the
nearest one they know.

**The parts.** The king from the south is here the King of the Sunlands (Old English
*Sigelhearwena cyning*), a boy with a crown; nothing in the words mocks him. Where the 1910 text has Herod ask why he
is dark, ours asks why his crown shines so, and his song answers that. Herod's boast of the peoples he has fought is of
"all my foes" here.

## `tavern_set.abc`

The tavern's set: what the organist of Godgifu's Gæsthūs plays on a portative organ, three
anonymous medieval pieces in one tune of three voices, played one after another and round again.

| Bars | What | Source |
|---|---|---|
| 1-71 | An estampie from the **Robertsbridge Codex** (London, British Library, Add. 28550, early 14th century, the oldest keyboard music that survives): "Retrove", its first punctus with both endings, two hands | Johannes Wolf (1869-1947), *Handbuch der Notationskunde* II (Leipzig: Breitkopf & Härtel, **1919**), pp. 9-11. Scan: Internet Archive [`handbuchdernotat02wolf`](https://archive.org/details/handbuchdernotat02wolf) (Wellesley College Library), leaves 33, 34, 37 |
| 72 | **Ours**: a bar of rest | — |
| 73-120 | **Saltarello** No. 12 of London, British Library, Add. 29987 (Italian, late 14th century): four partes, each repeated with two endings, one line | Johannes Wolf, "Die Tänze des Mittelalters", *Archiv für Musikwissenschaft* 1 (Leipzig: Breitkopf & Härtel, **1918-19**), appendix, p. 40. Scan: Internet Archive [`ArchivFrMusikwissenschaft011918-19`](https://archive.org/details/ArchivFrMusikwissenschaft011918-19), leaf 56 |
| 121 | **Ours**: a bar of rest | — |
| 122-169 | **"Sumer is icumen in"** (London, British Library, Harley 978, f. 11v, 13th century): the rota's tune once (Cantus I) over the two voices of the pes | W. S. Rockstro (1823-1895), "Sumer is icumen in", in George Grove (ed.), *A Dictionary of Music and Musicians* III (London: Macmillan, **1883**), pp. 766-767. Scan: Internet Archive [`dictionaryofmusi03grov`](https://archive.org/details/dictionaryofmusi03grov) (Harold B. Lee Library), leaves 808-809. Set beside the colour facsimile of the manuscript's page in J. B. Hurry, *Sumer is icumen in* (London: Novello, 1914): [`sumerisicumenin00hurruoft`](https://archive.org/details/sumerisicumenin00hurruoft), leaf 6 |

The tempos are ours too: none of the prints has a metronome mark. The editions are of 1883, 1918-19
and 1919 (the 1928 rule of design §3.3), and the music itself is medieval. The Internet Archive
items state no licence beyond their public-domain marks. No modern edition, MIDI, MusicXML or
recording was consulted; IMSLP was not used.

**Why these editions.** Wolf's are the earliest modern-notation editions of the two dances (the
manuscripts' own notation, a keyboard tablature and Italian trecento notation, would be our own
reading of the sources, which an edition already did); Wolf prints only the first punctus of
"Retrove", so the estampie here is that punctus. Rockstro's Grove score is the one the article
calls "our own score in modern notation" from the manuscript, with its original words; his later
version in Hurry's book "takes liberties both with the words and the music", so it was not used.

**Status: transcribed and proofread.** Each piece was transcribed by one reader and proofread
bar by bar against the scan by another, independent reader, from the last bar backwards (the
saltarello's clef decided again from the glyph; the rota's bars at the page's edge read from the
next cantus, four bars later): no discrepancy was found. The readings still open are listed in
the file's header.

**One tune.** The three pieces are one tune so that the set loops as one piece: `[loop] from =
"1@1"` with 2 s of rest takes the rota's last bar back into the estampie. Inline `M:`, `K:` and
`Q:` fields change the meter, the key and the tempo at each join.

**Conventions,** besides the *Vorspiel*'s:

- Three voices: `Hi` (the estampie's right hand, the saltarello's line, the rota's tune), `Lo`
  (the estampie's left hand, the pes's first voice) and `Pes` (the pes's second voice). A voice
  with nothing to play in a piece rests through it, with the piece's repeats.
- Each print's own pitch, written as printed: the saltarello lies between G3 and G4, as Wolf
  prints it in the alto clef. It **sounds** an octave higher, G4 to G5, by `octave=1` in its
  `K:` (ours, back to 0 at the rota): a portative is a small, high organ, and the one line is
  brighter there, in the register of the other two tunes' melodies.
- Wolf's ornament sign over a note in the estampie (a short zigzag, the tablature's sign) is
  `!pralltriller!`; abcjs plays it as notes, which is the oracle's one listed difference.
- Wolf's editorial bar in each pars of the saltarello (his repetition of the bar before, under a
  corner bracket, "for the regularity of the period") is kept, as printed.

**Performance.** `tavern_set.toml`: every voice on the `portative` (`data/sounds/organ.toml`:
four harmonic partials, a gentle chiff of the octave and the twelfth at the attack, a little
wind), the hands placed close together, the low voices 4 dB under the tune; no cue yet.

## `siegfried_horn_call.abc`

Richard Wagner (1813-1883), *Siegfried* (WWV 86C), act 2, scene 2: Siegfried's long horn call,
which wakes Fafner. 57 bars, 5 voices, about 100 seconds. The horn is alone for 43 bars; the two
tubas wake under its last eleven, the cellos and basses stir once, and the piece turns back to
the horn.

**Source.** The first edition (Schott, [1875], full score), plate **21544**, page 221, from
"Mässig bewegt" to the second bar of the last system. Bayerische Staatsbibliothek, 2 Mus.pr.
2859-3, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11307367-7> (scan 235), marked as the
BSB's others are: no image of it is in the repository. No scan of Schott's study score was found.

**Ours:** the tempo values and the stop after bar 57. The call's last note falls on the first beat of
a phrase of the tubas, so the piece runs to that phrase's end.

**Status: transcribed and proofread by two readers** against the scan at several times its size,
the exported MIDI compared note by note with the first's second reading. The places the print
leaves in doubt are in the file's header; none is a pitch.

**Conventions,** besides the *Vorspiel*'s: `K:F`, the horn's sounding key. The tubas' 4/4 against the
horn's 6/8 ("half = dotted half") is written in 6/8, as `wagner_death.abc` does with 12/8.

**Performance.** `siegfried_horn_call.toml`: the horn in the middle, since the print has it on the
stage; fermatas three times their length ("sehr lang"); looped whole with 3 s of rest; no cue yet.

## `siegfried_forest_murmurs.abc`

Richard Wagner (1813-1883), *Siegfried* (WWV 86C), act 2, scene 2: the Forest Murmurs (Waldweben) as
they stand in the opera, not the concert piece made of them. 97 bars, 31 voices, a little over four
minutes.

**Source.** The first edition (Schott, [1875], full score), plate **21544**, pages 210 to 217, from
"Mässig (wie zuvor)" to the second bar of page 217: the volume of `siegfried_horn_call.abc` (scans
224-231), with the same terms.

**Ours:** the tempo values, the turn from the last bar back to the first, and the instrument of
Siegfried's line, a horn, with its level. It plays only where the orchestra leaves the tune to him
(14-16, 23-24, 28-40).

**Status: transcribed and read twice by one reader**, every bar of every voice, the second time blind,
and the two compared note by note. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- One voice a printed part; the strings' voices follow the line of the music where the print changes
  the players.
- The murmur, printed as pairs of dotted notes, is written out in sixteenths.
- From 68 the print has 9/8, 3/4 and 4/4 at once: all are in 9/8, at their exact lengths.
- The strings' trills are `!trill!`.

**Performance.** `siegfried_forest_murmurs.toml`: the murmur soft and even beneath, and the tune over it
wherever it goes, to the birds of oboe, flute and clarinet; a line over the whole orchestra lifts the
stretches of one or two parts; it loops whole, with no rest; no cue yet.

## `siegfried_forging.abc`

Richard Wagner (1813-1883), *Siegfried* (WWV 86C), act 1, scene 3: the hammer's half of the forging
song, "Schmiede, mein Hammer, ein hartes Schwert!". 90 bars, 29 voices, about three and a half
minutes: the whole orchestra, Siegfried's hammer on the anvil, and his melody.

**Source.** The first edition (Schott, [1875], full score), plate **21544**, pages 142 (third system)
to 151 (second bar), from "Schwer und kräftig, nicht zu schnell" to the bar before "Belebt": the
volume of `siegfried_horn_call.abc` (scans 156-165), with the same terms.

**Ours:** the tempo values, the stop after bar 90, the hammer's octave, and the melody's instrument,
since we have no singer: Siegfried is played on the bass trumpet's patch. Mime, who speaks aside
from bar 37 on, is left out.

**Status: transcribed and proofread by one reader** against the scan at two to three times its
size, every bar of every voice; a second read the melody, the hammer, the cellos and the basses whole
and 575 bars of the other voices. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- One voice per printed staff, its players a chord; a unison of two players is one note.
- The hammer's three printed signs (very strong, weaker, light) are `!ff!`, `!mf!` and `!p!`.
- The strings' tremolo strokes are written out as the sixteenths they stand for.

**Performance.** `siegfried_forging.toml`: the hammer on the `anvil`, beside Siegfried in the
middle; plucked passages played short, as a voice has one patch; looped whole with 2 s of rest; no
cue yet.

## `goetterdaemmerung_funeral_march.abc`

Richard Wagner (1813-1883), *Götterdämmerung* (WWV 86D), act 3: the funeral march for Siegfried,
between the second scene and the third. 76 bars, 44 voices, about seven minutes: the whole
orchestra, with the tubas and six harps.

**Source.** The first edition (Schott, [1876], full score), plate **21953**, pages 520 (third bar) to
534 (end of the first system), from the timpani after "Gruß!" to the bar before "Allmählich etwas
bewegter": Bayerische Staatsbibliothek, 2 Mus.pr. 2859-4,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11326151-5> (scans 534-548).

**Ours:** the tempo values, and the stop after bar 76, where two horns lead on. Nobody sings in the
passage, and nothing is cut.

**Status: transcribed and read a second time by the same reader**, every bar of every voice, the
second time without the first at hand; the two agree. A second reader read 782 of the 3344 bars of
voices independently. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- Oboes, clarinets and bassoons in threes are three voices, one a player.
- Each timpanist is two voices, strokes and rolls. Rolls are `!trill!`, triangle's and drum's too.
- Tremolos and the trills of winds and strings are written out.

**Performance.** `goetterdaemmerung_funeral_march.toml`: struck timpani, cymbals, triangle and tenor
drum on patches of their own; looped whole with 3 s of rest; no cue yet.

## `walkuere_ride.abc`

Richard Wagner (1813-1883), *Die Walküre* (WWV 86B), act 3, scene 1: the Ride of the Valkyries, the
opening of the act. 78 bars and an upbeat, 36 voices, not quite three minutes: the whole orchestra,
and the calls of four Valkyries.

**Source.** The first edition (Schott, [1874], full score), plate **21170**, pages 273 to 294, from
the act's first note to the double bar where the ride comes to rest: Bayerische Staatsbibliothek,
2 Mus.pr. 2859-2, <https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11176021-9> (scans 287-308).

**Ours:** the tempo value, and the calls' instrument, since we have no singers: the four Valkyries
are played on the trumpet's patch. Nothing is cut or added.

**Status: transcribed and proofread by one reader** against the scan, every bar of every voice. An
aid that finds note heads in the image was run over every page and its differences were looked up.
**A second reader typed a sample blind,** more than three quarters of the notes, but few of the winds
in 1-20, and compared it: eight notes were wrong and are mended. The places the print leaves in
doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- Flutes, oboes and clarinets are a voice a player. A horns' staff is one voice, two or four players.
- The strings' tremolo strokes and the winds' and Helmwige's trills are written out; the timpani's
  rolls are `!trill!`.

**Performance.** `walkuere_ride.toml`: the trills and runs lie under the theme in horns, trumpets and
trombones; looped whole with 2 s of rest; no cue yet.

## `rheingold_nibelheim.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), the change from scene 2 to scene 3: Wotan
follows Loge down through the sulphur cleft to Nibelheim, where eighteen anvils beat, and the gods left above call
their farewells. 95 bars and a turn of ours, 46 voices and the four who sing, two and a half minutes.

**Source.** The *Vorspiel*'s study score (Schott, about 1900), plate **27001 a**, pages 350 to 372:
Sibley Music Library, <https://hdl.handle.net/1802/16222>. Read again from the first edition (Schott,
[1873]), plate **20800**, pages 151 to 160: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-1,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 165-174).

**Ours:** the tempo values; bar 96, a held E of the low strings that leads back into bar 1.

**Status: transcribed and read twice by one reader**, every bar of every voice, the second time from
the other print, and **read blind by another**: three naturals were missing, and some twenty dynamics,
hairpins and slurs. The places the prints leave in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- One voice a player; the anvils are nine voices, a staff each of three smaller, two larger, or one very
  large, an octave above the print, as in the forging songs.
- The strings' tremolo between two notes is written out in thirty-seconds; the timpani's rolls are `!trill!`.

**Performance.** `rheingold_nibelheim.toml`: three anvil patches, seated right, left and in the middle;
they grow out of the orchestra, beat alone (73 to 79) and sink under it; it loops whole. It
follows the forging songs in Fyrdelf.

## `rheingold_rainbow_bridge.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), scene 4: Donner gathers the mists ("Heda! Heda!
Hedo!"), strikes the rock with his hammer, and as the storm clears a rainbow bridge spans the valley to
Valhalla. 61 bars and a turn of ours, 50 voices, not quite three and a half minutes.

**Source.** The study score (Schott, about 1900), plate **27001 b**, pages 291 to 323: Sibley Music
Library, <https://hdl.handle.net/1802/16222>, volume 2. Read again from the first edition (Schott,
[1873]), plate **20800**, pages 280 to 296: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-1,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 294-310).

**Bounds.** From the end of Donner's "hell'!" to the bar before Froh's "Pfad!", where the entry of the
gods into Valhalla begins.

**Ours:** the tempo values, and bars 62 and 63, the turn. Its last two voices sing.

**Status: transcribed and read twice by one reader**, every bar of every voice, the second time from
the other print: one length was wrong, and sixteen ties were missing; then **every printed bar read
blind by another**, who found no wrong note or tie and six missing slurs. The places the prints leave
in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- The strings are printed by the desk: a moving desk is a voice, the desks that hold a note are one.
- The low strings' thunder of 36 to 38 has two voices of its own, for the performance file.
- The hammer is the print's one note for it, on an anvil's patch. The thunder has no notes in the print:
  it is the timpani's roll and the low strings.
- The timpani's rolls are `!trill!`.

**Performance.** `rheingold_rainbow_bridge.toml`: the call over the mists, which thicken bar by bar to the
stroke; then the bridge's theme in horns, cellos and violas under six harps; it loops whole, with no
rest. It is heard in and about Wedertorr after the *Walküre*'s storm, and at the tower's top before it.

## `walkuere_farewell.abc`

Richard Wagner (1813-1883), *Die Walküre* (WWV 86B), act 3, scene 3: Wotan's farewell and the sleep, the scene
before the Magic Fire. 91 bars, 42 voices, a little under six minutes: the great song of the whole orchestra, Wotan's
"Der Augen leuchtendes Paar" with a horn for the singer, and the slumber motif from desk to desk.

**Source.** The study score (Schott, about 1900), plate **27002 c**, pages 990 to 1012: University of Toronto,
<https://archive.org/details/diewalkre00wagn_0>. Second print: the first edition (Schott, [1874]), plate
**21170**, pages 426 to 436: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-2,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11176021-9> (scans 440-450).

**Bounds:** from the bar where the orchestra takes over from Wotan's "Gott!" to the bar before "Mäßig
bewegt", the first of `walkuere_magic_fire.abc`.

**Ours:** the tempo values; Wotan's line, which a horn plays from "Der Augen" to "die Gottheit von dir", but
not where the second violins sing it with him (43 to 46), and its *mf*. Nothing is cut or added.

**Status: transcribed and read twice by one reader, then read whole by a second**, every bar of every voice, who
had seen neither reading. The places the prints leave in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- An accidental holds in its own octave only (`propagate-accidentals octave`), as the prints have it.
- From 66 the print divides every string section into two staves, muted and not: a voice each.
- What is plucked has voices of its own; tremolo is written out in thirty-seconds; the timpani's rolls are
  `!trill!`.

**Performance.** `walkuere_farewell.toml`: slow, the tide of the first page up to its crest at 13 and 17, then
down to the song; the sleep is lifted all together. It ends on the low strings alone, who climb into the
Magic Fire, or after 2 s of silence back to the beginning.

## `walkuere_magic_fire.abc`

Richard Wagner (1813-1883), *Die Walküre* (WWV 86B), act 3, scene 3: the Magic Fire Music, the close
of the act. 86 bars, 41 voices, not quite five minutes: Wotan summons Loge, the fire springs up around
the sleeping Brünnhilde, and he goes.

**Source.** The first edition (Schott, [1874], full score), plate **21170**, pages 436 to 457, from
"Mäßig bewegt" to the end of the opera: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-2,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11176021-9> (scans 450-471).

**Ours:** the tempo value, and Wotan's line, which the bass trumpet's patch plays, with its dynamic (a
singer's line has none). Nothing is cut or added.

**Status: transcribed and read twice by one reader** against the scan, every bar of every voice; **then
6392 notes, two in five, read blind by a second**: the double basses stood an octave high in 20 and
21, and 54 ties were missing. The places the print leaves in doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- A staff is one voice, its two to four players the chord; each violin section's two halves are two voices.
- Tremolo strokes, alternating figures and the strings' trills are written out in thirty-seconds; the
  triangle's roll is `!trill!`.
- The harps are spelled as printed, in flats where their pedals want it.

**Performance.** `walkuere_magic_fire.toml`: the slumber and Siegfried motifs over the flicker of
violins, harps and piccolos; a line over the whole orchestra lifts the quiet stretches; it plays from
the start, then loops from 28, where the fire begins, after 2 s of rest; no cue yet.

## `walkuere_storm.abc`

Richard Wagner (1813-1883), *Die Walküre* (WWV 86B), act 1: the storm of the prelude, from the first
bar to the last before Siegmund comes in. 121 bars of 3/2, 45 voices, a little over three and a half
minutes.

**Source.** The study score (Schott, about 1900), plate **27002 a**, pages 1 to 20: University of
Toronto, <https://archive.org/details/diewalkre00wagn_0> (images n14-n33). Read again from the first
edition (Schott, [1874]), plate **21170**, pages 1 to 9: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-2,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11176021-9> (scans 15-23).

**Ours:** the tempo value. Nothing is cut or added.

**Status: transcribed and read twice by one reader**, every bar of every voice, the second time from
the other print, and **read blind by another**: no note was wrong. The places the prints leave in
doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- One voice a player; the double basses are two voices of four, as the print divides them. The
  strings' one plucked chord, in 86, has five voices of its own.
- The strings' tremolo in sixes is written out in triplet eighths; "always on two strings" is one note.
- The timpani's rolls are `!trill!`.

**Performance.** `walkuere_storm.toml`: the low strings' figure over the tremolo, Donner's call in
the brass over all; a line over the whole orchestra lifts the quiet stretches; it loops whole, with no
rest, for its last bars swell into the first; no cue yet.

## `rheingold_valhalla.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), scene 4: the entry of the gods into Valhalla, the
close of the opera. 165 bars, 52 voices, not quite eight minutes: the castle's theme in the tubas under
violins and six harps, the sword's trumpet, the Rhinemaidens' lament, and the bridge's theme in all the brass.

**Source.** The *Vorspiel*'s study score (Schott, about 1900), plate **27001 b**, pages 324 to 379, and
the six harps from its appendix, pages 381 to 397: Sibley Music Library, <https://hdl.handle.net/1802/16222>.
Read again from the first edition (Schott, [1873]), plate **20800**, pages 297 to 320, and its appendix:
Bayerische Staatsbibliothek, 2 Mus.pr. 2859-1,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11134046-6> (scans 311-341).

**Bounds:** from the bar of Froh's last word, where 3/4 and the theme in the tubas begin, to the end of the
opera. Donner's call and the building of the bridge end with the bar before.

**Ours:** the tempo values. Nothing is cut or added. Its last seven voices sing.

**Status: transcribed and read twice by one reader**, every bar of every voice, the second time from the
other print and, but for the six harps, without looking at the first; then **19,390 of its 24,318 notes read
blind by another**: 33 were wrong, 32 of them flats in chromatic runs. The places the prints leave in doubt
are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- An accidental holds in its own octave only (`propagate-accidentals octave`), as the prints have it.
- Two horns, trombones, or woodwinds on one staff are one voice, and so are the three bassoons; each half
  of a divided string section is a voice; plucked strings have four voices of their own.
- Trills and tremolo are written out in thirty-seconds; the timpani's rolls are `!trill!`, a voice of their
  own beside the strokes.
- The Rhinemaidens and the harp behind the stage are in 9/8 against 3/4, written as triplets.

**Its levels** and the rainbow bridge's are written some 5 dB higher than those of the opera's first scene,
which the piece's own gain takes back: a singer needs as much more here.

**Performance.** `rheingold_valhalla.toml`: the tubas over the shimmer, the sword over the tremolo, the
close broadened; it closes on held chords, so it loops whole after 4 s of silence.
It is heard at the top of Steorratorr, once, then 300 s of silence.

## `goetterdaemmerung_dawn.abc`

Richard Wagner (1813-1883), *Götterdämmerung* (WWV 86D), the prologue: the Norns have vanished, the day
greys ("Tagesgrauen") and grows, and the sun rises. 61 bars, 42 voices, a little under four minutes: the
cellos alone, Siegfried's call on far horns, Brünnhilde's tune from the clarinet to the violins, and
the whole orchestra in E flat.

**Source.** The first edition (Schott, [1876], full score), plate **21953**, pages 26 (from the last three
bars of its first system) to 30: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-4,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11326151-5> (scans 40-44).

**Bounds:** from the bar after the first Norn's "Hinab!" to the bar before Brünnhilde's "Zu neuen Thaten".
Nobody sings between them.

**Ours:** the tempo values, and the end's fading, which leads back into the dark. Nothing is cut or added.

**Status: transcribed and read twice by one reader** from the one print. The places the print leaves in
doubt are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- An accidental holds in its own octave only (`propagate-accidentals octave`), as the print has it.
- Every wind player is a voice; the violas and the double basses are two each while they are divided.
- Tremolo and the violas' one trill are written out; the timpani's rolls are `!trill!`, a voice of their own.

**Performance.** `goetterdaemmerung_dawn.toml`: very calm, livelier from 41, broad at the sunrise. After its last
chord and 2 s of silence it begins again.
It is heard at the top of Drȳtorr, once, then 300 s of silence.

## `goetterdaemmerung_rhine_journey.abc`

Richard Wagner (1813-1883), *Götterdämmerung* (WWV 86D), from the prologue into act 1: Siegfried rides
down from Brünnhilde's rock, his horn sounds from below, the Rhine and its maidens' song carry him along,
and the music darkens before the Gibichungs' hall. 258 bars, 48 voices, about six and a half minutes.

**Source.** The first edition (Schott, [1876], full score), plate **21953**, pages 66 (from its fourth bar,
"Ziemlich rasch") to 90: Bayerische Staatsbibliothek, 2 Mus.pr. 2859-4,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11326151-5> (scans 80-104).

**Bounds:** from after the duet to the double bar before act 1. Nobody sings. The ending written for the
concert hall is another hand's, and not used.

**Ours:** the tempo values. Nothing is cut or added.

**Status: transcribed and read twice by one reader** from the one print, then **114 of its 258 bars compared
with the scan by another**: one note was wrong, in two bars. The places the print leaves in doubt are in
the file's header.

**Conventions,** besides the *Vorspiel*'s:

- An accidental holds in its own octave only (`propagate-accidentals octave`), as the print has it.
- Every wind player is a voice; plucked strings have three voices of their own, and the harps one a hand.
- Tremolo and trills are written out; the timpani's and triangle's rolls are `!trill!`.

**Performance.** `goetterdaemmerung_rhine_journey.toml`: fast from the horn call on, by the print's own equations
of the beat; the horn call, the plucked strings and the dark close are lifted. After its last chord and 3 s of
silence it begins again.
It is heard on the shore, the causeway, and the water of Grægsæ, once, then 600 s of silence.

## `goetterdaemmerung_hagen_call.abc`

Richard Wagner (1813-1883), *Götterdämmerung* (WWV 86D), act 2: Hagen calls the vassals to arms with a
steer horn, "Hoiho!", two more answer from the hills, and the men come running. 122 bars, 47 voices,
about two minutes and three quarters: the whole orchestra, and three steer horns on the stage.

**Source.** The first edition (Schott, [1876], full score), plate **21953**, pages 283 to 297 (its fifth
bar): Bayerische Staatsbibliothek, 2 Mus.pr. 2859-4,
<https://mdz-nbn-resolving.de/urn:nbn:de:bvb:12-bsb11326151-5> (scans 297-311).

**Bounds:** from the three bars of climb before the third scene's first call to where the horns' theme
comes back in the call's metre, over the bass that led into it before: a turn back to the call.

**Ours:** the tempo values (the print gives only their proportions, which are kept); the broadening of
the last two bars; Hagen's line, which is the tune of 10 to 47, on the bass trumpet's patch, which no horn
or trombone there sounds like; the vassals' first questions (54 to 88) on the trombone's; their levels.

**Status: transcribed, and read by a second reader** from the one print, every bar of every staff,
without looking at the transcription; no note or tie of it was wrong. The places the print leaves in
doubt, and why the steer horns sound as written, are in the file's header.

**Conventions,** besides the *Vorspiel*'s:

- An accidental holds in its own octave only (`propagate-accidentals octave`), as the print has it.
- Every wind player is a voice, but for horns 5 to 8, two pairs, and the tubas, a voice a staff.
- Trills and tremolo are written out; the timpani's rolls are `!trill!`, a voice of their own.

**Performance.** `goetterdaemmerung_hagen_call.toml`: Hagen's horn (`steer_horn`) near and in the middle,
the two that answer (`steer_horn_far`) at the far left and right; the vassals each from a side of
their own. It loops from bar 4 without a rest.
It is heard while the last duke is fought in Heretogaburg.
