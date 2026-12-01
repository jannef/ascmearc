# Music

Scores for the game's own synthesiser, as text (ABC notation 2.1). Nothing reads this directory yet:
the content loader, the ABC parser and the performance layer are the music work of #2304.

## The rule: public domain only, our own transcription

Owner, 2026-12-01 (#2303):

- Only original compositions and public-domain works.
- A public-domain work is transcribed **by us from an old score**: a first edition or another
  engraving from before 1929. Never a modern edition.
- **Never** a MIDI file, a MusicXML file or anyone else's transcription, not even to check a note.
- Every file records exactly which scan it was read from: host, link, publisher, year, plate number
  and pages.

A score here is the score as printed, at sounding pitch, one voice per printed part. The reduction
onto synth channels (patches, swells, loop points) is a separate performance file.

## `rheingold_vorspiel.abc`

Richard Wagner (1813-1883), *Das Rheingold* (WWV 86A), the prelude: 136 bars in 6/8 on one E-flat
major chord. 37 voices, 136 bars each.

**Source.** B. Schott's Söhne, Mainz, undated study score ("Orchester-Partitur", 19 cm, with
Frederick Jameson's English and Alfred Ernst's French text; catalogued as 1890, about 1900), plate
**27001a**. Scan: Sibley Music Library, Eastman School of Music, University of Rochester,
<https://hdl.handle.net/1802/16222>, file `39087011225515vol._201.pdf` (volume 1). The same scan is
IMSLP #731441. Score pages 1-29 (PDF pages 9-37) hold bars 1-131; score pages 30-31 (PDF pages
38-39) hold bars 132-136. From score page 8 on, each system runs across two facing landscape pages.

The 1873 Schott first edition (plate 20800, IMSLP #33405) could not be fetched: IMSLP and the
Bayerische Staatsbibliothek both turn automated downloads away. The study score is Schott's own
later engraving of the same full score.

**Status: a draft.**

- Bars 1-131 are transcribed. **Bars 132-136 are not**: they stand as rests in every voice, and
  ties and slurs that run on into bar 132 are cut at the end of bar 131.
- The second, independent proofreading pass against the scan has **not** been done.
- The readings to recheck are listed in the file's header. In short: the tie groups of the held
  pedal notes after bar 60; ledger-line notes in the cellos and violas where the semiquaver waves
  are densest; the bars where two winds share a staff (bassoons 1-2, flutes 1-2, oboes 1-2 from
  bar 112); first violins in 130; the trombones' new notes from bar 130.

**How it was read.** Page by page from renders of the scan, with a small reading aid that finds
staff lines and filled note heads in the image and prints each head's staff position; every pitch
was then set against the page itself. The aid reads the scan only. A checker confirms that every
voice has 136 bars, every bar fills 6/8, slurs balance and no tie lands on a different note.

**Conventions.**

- Sounding pitch throughout; the header lists each instrument's printed transposition.
- `K:Eb`; the prelude uses no accidentals.
- `% bar N` at the end of every line of four bars.
- The score has no metronome mark, only "Ruhig heitere Bewegung"; the `Q:` value is ours.
- Printed text such as "immer p" and "sehr zart" is an annotation (`"^immer p"`).
