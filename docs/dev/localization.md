# Localization

The rules the player's text follows are `spec/05-interface.md` "Language". The template syntax,
the forms, and the morphologies are the `ascmearc-lang` crate's rustdoc (`cargo doc -p
ascmearc-lang --open`); Finnish inflection is `ascmearc-fi`'s. This file keeps how the game uses
them, the rules that span modules, and the rulings.

## The layers

- **`ascmearc-lang`** is the message-and-phrase core (MIT OR Apache-2.0): what any program that
  says typed messages in several languages needs, and nothing of the game (#2435).
- **`ascmearc-fi`** inflects Finnish words by Kotus class, typed, with nothing of the game;
  lang's `fi` module builds a `Phrase` from those words and is the one place a form name maps to
  a typed case.
- **The game's layer** is `crates/ascmearc-simulation/src/lang/` (GPL): the log's `Entry`, literal
  lines, lines of data, the repeat mark, and `[race_registers]`. It re-exports the crate whole.

**The crates' manual is their own** (#2450): their README and rustdoc are written for a reader
who has never seen the game, with no game file, issue, design document, or owner in a public doc
comment. A change to the syntax or the forms edits that rustdoc.

**Kept in the core as general**, being constructs of language: the modifiers `Label`,
`Material`, `Part`, and `Made`, the notes `Charges` and `Base`, `Phrase::definite`, `Arg::Key`,
a said line's register and speaker group, the `address` form, and the `of` key of a template
file, reserved for a translation tool's stamp.

**Plural categories** are CLDR's, under the `[plurals]` table of `lang.toml` in CLDR's rule
syntax, read by the crate's own parser, not `icu_plurals` (Unicode-3.0, outside the library's
licences, and every locale's data for a short parser). The rule text here is our own, written
from the language's grammar, never copied from CLDR's data.

## The `fi` module

Finnish nominals inflect by their **Kotus class** (the 1–49 of Kotus's "Nykysuomen sanalista"),
so a translator looks a class up rather than invents one. The module keeps no word tables: a
form is computed from the lemma, the class, and the gradation letter.

- **A refused lexicon entry renders as written** in every form, so one bad entry costs one
  word's grammar; the checker reports it. The module judges a word's shape, not its meaning.
- **Rendering is total**: every stem edit works on `char`s, every lookup has a default, and the
  only `Err` is `FormError::UnknownForm`. The property tests hold it.
- **Not implemented**: classes 31, 36, 37, 45, 46 (numerals, superlatives, `vasen`): such a
  word is spelt out with `forms`. 50–51 (compounds inflecting in front) are written as two
  classed words.
- **Kotus over Wiktionary** where the two assign a class differently.
- **Old English letters count with their plain vowels**: `ā ō ū` back, `ȳ æ ǣ` front, `ē ī`
  neutral ("Līctūnia", "Lytelscræfiä"); a name ending in a macron vowel is long, class 18
  ("Līgetdrȳhyn") (owner review 3).

**The oracle** (`crates/ascmearc-fi/tests/oracle.rs`) holds every case of its words to the English
Wiktionary's declension tables (CC BY-SA 4.0, each entry naming its page and revision): test
data only, never shipped; regenerate it rather than hand-edit it. One known deviation: the
class-22 illative copies the written final vowel, not the pronounced one (`forms` spells it out).

### The Kotus word list

The list (version 1, 2006) is dual-licensed LGPL 2.1 / EUPL 1.1 (verified 2026-11-20 from
`https://kaino.kotus.fi/sanat/nykysuomi/kotus-sanalista-v1.zip`). Reading a local copy with
`cargo xtask lang --suggest fi <path>` is plain use; the list is **never embedded, shipped, or
read by the game**. `--forms fi` prints a word's cases for review (`docs/dev/cli.md`).

### Forms

The game's conventions on the forms (owner reviews 1–3):

- **A translation mirrors the English form**: `{x:the}`, `{x:poss}`, `{x:bare}` → a plain case;
  `{x:a}`, `{x:counted}` → a `counted_` case, so a count shows only where English shows one.
  A plain case of several is the plural with no numeral ("nuolet"); `nom` is never the counted
  phrase.
- **The total object**: what a verb takes whole (a block, a parry, a one-off resultative act)
  is `{what:acc}` or `{what:counted_acc}`; no "Verb: object" colon stands in for a case. The
  player is `sinut`, through the register.
- **A plural subject's verb** agrees through `by = "what.number"` variants where the subject
  can be a stack; a numeral subject keeps the singular verb.
- **A counted phrase in a case declines its numeral** ("kolmeen nuoleen"); digits take none.
- **The player is a pronoun** in every form; the player's things take `-si` with no "sinun".
- **`loc`**: "at" a station is `{station:loc}`; the lexicon marks an interior `loc = "ine"`
  ("vuorisolassa"), else the adessive ("alasimella").
- **Parts and materials**: a part gives its `adjective` form, a material its `compound`; a head
  word for an item made of its parts names no material (`kypärä`). Hardened leather is the
  adjective *karkaistu*. No material has an explicit `gen`: it would hijack the agreeing
  adjective's.
- **Names**: an adjective epithet is part of the name and agrees ("Mustaan Wystaniin"), so such
  a unique is a classed `proper` entry; a title before a name stays as written ("kersantti
  Herrickiin"). A name without a class inflects as a foreign name by its last letter.
- **A prefix affix** is an agreeing adjective; a suffix a genitive before the whole name
  ("karhun liekehtivä pitkämiekka"). A scroll or wand of a spell is the spell's genitive and
  its head ("tulipallon käärö"); a corpse its creature's genitive and `ruumis`; a bane the
  kind's genitive and `surma`.
- **Notes**: the tag words are a notes table's where one exists; a scroll's literal label is the
  clause ", jossa lukee X". A label word (a wand's wood, a potion's colour) is an agreeing
  adjective.
- **A word plural in meaning** (`many`) is counted as any noun; a word with no singular is the
  Finnish lexicon's own `plural_only`, independent of `many`.

## The log

Core logs messages, not English: an `Entry` is an id and its args, rendered when shown, so a
saved log re-renders in any language (`docs/dev/saves.md`). `crates/ascmearc-simulation/build.rs`
generates a `msg::<file>::<ID>` constant per entry of `assets/lang/en/messages/`.

**An id is not text** (#2011): `MessageId` and `Role` implement no `Display`, `ToString`, or
`Deref<Target = str>`, so a function moved from English to an id stops compiling where it was
formatted, instead of showing the id to the player. Keep it so.

**A message that tells of sight** gets a felt twin for the blind, a row of `world/felt.rs`.

## Phrases

A role that names a thing or a creature holds a `Phrase`, built **by value at the `say` site
from what the player perceives**: never an id resolved later, so a line reads the same after the
creature dies, the item is gone, or it is identified. `World::you()` is the player,
`World::phrase_of` any actor, "something" if unperceived (`world/turn/phrase.rs`), `Lore::phrase`
a stack as the player knows it. Never pass English text for a name.

- **The lexicon ids** a phrase's head and words use are listed in the module docs of
  `content/lexicon.rs` (the content's words), `content/data_word.rs` (the data's words beside a
  name), and `content/place_word.rs` (places). A noun or adjective a phrase is built of is a
  lexicon id; a verb, or a part of a sentence written with its own article, is a line of data.
- **Number comes from data**: a phrase is plural by its count or by the lexicon's `many`; a
  proper name or a literal is one thing. Only a `word:` noun, which has no data of its own,
  guesses its number from its spelling.
- **A name in a sentence** asks `{x:the}` or `{x:a}`, never "the {x:bare}" or `{x:counted}`; a
  list row or a label asks `counted` or `bare`. A rare item's name is `Phrase::definite`
  ("the Grim Bite" in a sentence, "Grim Bite, a long sword" in a list).
- **A name shown alone** (a list row, a heading, a status bar segment) is its lexicon id in the
  `label` form, which every language has; a translation's lexicon gives a word its own `label`
  where a capital on the first letter is not one.
- **An ability the data does not name or describe** takes its name from
  `lang/en/lexicon/ability.toml` and its description from `messages/ability_description.toml`.

## Literal lines

Message files list their ids alphabetically, the plain entries first, then the `[id]` tables,
each with a comment naming its roles. Text said as it is written is a **literal line**
(`lang::literal`), only for what is language-neutral ("Language-neutral text").

**Converting a `say` site** (`world/fixtures/door.rs` the small example): an entry per line, the
text exactly as the string was, a role per value; a name is a phrase and the template asks its
form (`{who:the}`, `{what:a}`), a verb that agrees with it is its form too (`hit{actor:s}`); a
line that differs by person beyond a suffix takes variants, and one that differs by a value core
picks from a few is an entry per value, each a whole sentence. Every snapshot reads the same;
the replays' hashes move only where a converted line was said: regenerate them with `replay
--create` and say so in the PR.

## Nested messages

An argument can hold a message (`Arg::Msg`), rendered in the language and register of the line
it stands in. **A line is never half one language**: if the language cannot render a nested
message, the whole line falls back with it. The nested template asks its own forms; it may read
the form of the slot it stands in by variants on `slot` (`by = "slot.form"`), and says its
`else` alone. Two uses:

- **Lines said as one**: `world.lines` says a list of messages in turn.
- **List items that take their own forms**: each item a message whose template picks its form
  by the item's own features (`levels.follower`).

**What stopped a long action** (a rest, a reading, work) is `World::came_msg`, a message of its
own said in the line's `came` role.

**Words core picks** (#1996): a fixed word core chooses from a few (a stat's name, how hurt a
creature looks, a span of time, a compass direction) is a message in `messages/words.toml`,
**never English in Rust**. A word is lower case, as in a sentence; a label asks `Bare`.

## Reasons core composes

Text core composes for a line or a screen (why an ability cannot be used, a talent's refusal and
needs, a spell's reach and roll, what a recipe takes, the craft plan, an item's description, a
sound heard, an epitaph) is **a message, nested where it stands**, never a string built in core.
A list inside one is joined by a message (`reach_listed`, `takes_listed`, `listed`), so the
language owns the separator. Notation every language writes alike (dice, a signed number) is a
text role marked `notation`.

## Language-neutral text

Text a translation cannot reach is an `Arg::Text` or a literal line. Neither is made implicitly
(#2035): `Arg` and `Msg` have no `From<String>` or `From<&str>`, so each is written out and says
what it is: `Arg::id` (an id as the data writes it, in a dev line or a refusal of a typed id),
`Arg::notation`, `Arg::empty`, or `Arg::text` with a reason.

**The guard** (`xtask/src/lang/neutral.rs`, run by `cargo xtask lang --check` and `cargo test -p
xtask`): every such text in core, the CLI, and the app carries a `// lang: <kind>` mark on its
line or right above it. The kinds:

| Kind | The text |
|---|---|
| `typed` | a name or text the player typed |
| `label` | a made-up word the same in every language (a scroll's label), or a fixed `word:` id |
| `error` | an error's own words, shown as written |
| `dev` | a dev-only line |
| `test` | a test helper outside a test file |
| `id` | a content id said as written where the content has no word for it |
| `record` | text a record on disk keeps (the graveyard's, a save summary another version wrote) |
| `todo(#N)` | English still to convert, tracked in issue N |

A fixed `word:<id>` is a lexicon id like any other: a translation gives it its word. Key names
are `{key:…}` args or the app's text, never core's. A dialogue topic's name is a line of data or
a topic the rules make (`TopicName` has no variant for text). Outside the guard: a lucky day's
`title` in a name, and the wiki's tables, which are English by design.

## UI text

**Files**: `assets/lang/en/ui/<module>.toml`, one per screen or UI module, named as its
`crates/ascmearc/src/ui/<module>.rs`; every entry a table, alphabetical. `crates/ascmearc/build.rs`
generates a `UiText` id per entry.

**No widths in the text** (owner, 2026-11-20, #1908): how wide a text may be is a fact of the
panel, column, or hint line that holds it, so the screen code owns it (`Console::print_in` cuts
as a last resort; a paragraph wraps). A stray `width` is an error of `cargo xtask lang`.

**Overflow is found by rendering**: every screen snapshot fails on a line cut or past its panel,
and `cargo test -p ascmearc screens_fit_in_every_language` runs every case in every language.
A line it lists is fixed by a shorter translation or by the layout.

**Converting a screen** (`ui/abilities_screen.rs` the example):

- **A sentence is one entry**, never split to fit rows: its text breaks with `\n`.
- A value is a role; a number `{n:bare}` (digits in every language); `key` is reserved for the
  host's keys. Words around a value go in the entry, layout stays in code.
- **Keys stay as they are** (CLAUDE.md: menu keys are fixed): a fixed key letter is written in
  the text.
- **No grammar in Rust**: no article built in code (pass a `Phrase`), no singular or plural
  chosen in Rust (a `by = "n.number"` variant), no sentence glued from entries (a slot per
  clause).

## The language setting

Core loads every `assets/lang/<code>/` that has a `lang.toml` (a folder without one is refused).
A line renders through the chain: the language shown, then English, which has every id.

- **Only the language shown is held** (#3294): the load parses every language, so a broken
  file still fails it, but keeps only English and the language shown (`Content::show`). A
  language compiled into the binary, with no mod's file over it, is parsed only to be shown:
  core's tests load the same files whole.
- **The setting** is a code, `"en"` by default: **no guess from the system's locale**
  (`docs/dev/settings.md`). `--lang CODE` sets it for a launch; captures are English without.
- **Live switching**: the log holds entries and every screen asks its text as it draws, so a
  switch shows at once, what was said before included.
- **A language's lexicon** (`lexicon/<kind>.toml`) is read over the content's words, so a word
  it lacks is English's, uninflected; English never reads another language's words.

## Lines of data

A line whose text lives in the data, not in `messages/` (a dialogue line, a status's start, a
trap's message, a description), is said by **its key in the data, never its text**:
`<kind>:<id>.<field>[.<n>]` in an `Arg::Said`, so a saved log re-renders in any language and a
later identification cannot reach back into it.

- **English is the data itself**: as the content loads, each line's text is added to English by
  its key. One mechanism serves dialogue and narrator alike (the integrator, 2026-11-20); the
  fallback chain is the overlay.
- **A translation overlays it** with `assets/lang/<code>/data/<kind>.toml` and, for dialogue,
  `dialogue/<file>.toml`, keyed by the data's path (arrays numbered from 0). A key the language
  lacks falls back to English.
- **The keys are made in one place**, `content/data_line.rs`, one function a key, which the
  loader and the `say` sites share, so the two agree.
- **The narrator's lines name no role** but those their key's function passes; the loader
  refuses another.
- **Names kept in saves** (#1999): what a save or the quest log keeps is a key and its args,
  never English. A name the data writes (a quest's, a shop's sign, a month) is a line of data;
  a save summary keeps the race and class by id. The graveyard's file keeps text, as the app
  rendered it, since its format outlives versions.

**Saying a line of data**, worked by `miscast:<id>.seen` (`world/magic/miscast.rs`):

1. In the data, turn the field's placeholders into role slots (`{who}` → `{who:The}` at the
   start, `{who:the}` inside) and say in its README which roles it passes.
2. A function in `content/data_line.rs` gives the key; the loader checks the text names only
   those roles and adds it to English.
3. At the `say` site: `self.say(lang::data_line(Arg::said(key).with("who", phrase)))`.

## Dialogue

Every line a creature says is a line of data of kind `dialogue`, keyed
`dialogue:<scope>.<field>` (the scope its campaign, `data` outside every campaign, and its `npc`
or `creature`). `World::said` gives it with the player and the speaker's register and race.

**No morphology** (owner, #1882): a slot takes the base form only, `name` (or `bare`), or an
article with it, `a`/`the` (function words a register may change), or `address`, each
capitalized by a capital. Gender and number pick whole lines. Every line is given `player`; the
loader refuses another role or form, and `{player:address}` in a dialogue without `address`.
A speech of several lines is one entry with a list in the `lines` form.

**Quests' texts** take the same slots, which a rolled quest fills from its draw; every text is
rendered for every draw at load, so a bad slot is a load error.

## Registers

A register is a dialect inside a language: `[registers.<name>]` in its `lang.toml`, overrides
for **the function words the renderer inserts** (an article, a pronoun, a possessive, a number
word), never for authored text or a noun's form: the authored lines carry the accent. A
speaker speaks their dialogue's own `register`, else their race's from `[race_registers]`, else
`standard`. Every register is declared even with no overrides, so a race's and a dialogue's
register are checked names. A dialogue sets `register` where its speaker's race's is not theirs
(the human patrons and the town's notables `posh`, Gimmwīc's people `cornish`). English's
Geordie and Scouse say `you` as "ye", Brummie "yow"; Scouse's "me" for my has no entry, as the
renderer never inserts "my".

Finnish's registers (the owner's table, 2026-11-20, #1896; #2088):

| Register | Who | Written as |
|---|---|---|
| `posh` | the rich: a person of means, a patron, a wizard | kirjakieli, uncompromising |
| `stadi` | commoners (humans, half-elves, half-orcs) | the old Stadin slangi (below) |
| `pohjalainen` | dwarves, duergar | Ostrobothnian (the inessive keeps its vowel: *sussa*) |
| `turku` | elves | the Turku dialect |
| `savo` | halflings, gnomes | Savo |
| `rauma` | goblins, kobolds, ratfolk | Rauma, laid on thick but followable |
| `vanha_kirjasuomi` | drow | the Old Literary Finnish of Agricola's day |
| `cornish` | the deep gnomes of Gimmwīc | Karelian |
| `viro` | lizardfolk | Estonian, untranslated |

### Stadin slangi

The owner (#2088): "more old fashioned 1920-1950s style". The commoners speak the old slang,
not today's clipped Helsinki speech. Its Swedish and Russian loans come where they fall
naturally, never one stuffed into every line (*diggaa*, *snadi*, *kundi*, *flikka*, *bonjaa*,
*tsiigaa*, *mesta*, *lafka*, *fyrkka*, *duuni*, *stidi*, *kliffa*, *faija*, *mutsi*, *skidi*).
**The case endings are full**: "siltä", "siinä", never the clipped "silt", "siin". What stays
colloquial: *mä*/*sä*, *mun*/*sun*, a plural subject with the singular verb ("ne on"), *ku*,
*et*, the long vowels of *pimeetä*. Every line stays followable for a modern reader. **Speakers
vary inside it** (the owner: "not everyone talks exactly the same in helsinki either"): some
lean heavy on the loans, some speak it plain, and a speaker keeps pet words of their own. A
line that already sounds right for its speaker is left as it is.

## The checker

`cargo xtask lang` (`xtask/src/lang.rs`; CI runs `--check --strict fi`) reads every
`assets/lang/<code>/` with the crate's parsers and reports per language.

- **Errors**: a file that does not parse; a form the language does not list; a role the English
  entry does not pass; variants on a feature no argument has, or with a key the feature never
  takes; more flavour alternatives than English has; an id or key English lacks; a lexicon word
  the module refuses; a form other than the base forms in `dialogue/`; an unknown register; a
  key an entry does not know (a stray `width`); a capital in mid-sentence or a sentence without
  one; in Finnish, a refused name or a word outside the class rule (`xtask/src/lang/rules.rs`);
  and **stale** entries.
- **Warnings**: a missing id, line of data, or word (an error under `--strict <code>`), and an
  English id no source names.
- **Finnish is complete**: English added or reworded is translated in the same PR.
- **The test world stays English**: the showcase is never asked for, so a Finnish dev build
  reads its dialogue, quests, and levels in English.

**The `of` hash** of a translated entry is the six-hex FNV-1a of the English entry's text; an
entry without `of`, or with an old one, is stale. `--stamp <code>` writes the missing ones and
`--restamp` refreshes stale ones, after the translator has read the English change; it edits
lines, so comments and layout stay. Lexicon words carry no `of`.

## Decisions

Rulings made where the design left room, still in force:

- `MessageId` and `Role` own their text: an `Entry` is saved state. Build-time ids come from a
  dependency-free line scan, so core's build script adds no host dependency.
- Items are named by their phrases everywhere (lists, titles, messages): one code path, so every
  snapshot checks the English order. A word the data names without an id is `word:<English>`.
- In tests, fixture files without English read the shipped English.
- The UI text is part of English in the content, not a second language object; screens reach it
  through a static.
- English keeps `{target:a}` and `{work:a}` in dialogue where the article reads naturally.
- Finnish form names are `pl_<case>` and `<case>_<suffix>`, so the list is finite. Every Kotus
  class but those in "The `fi` module" is a table row, so a translator is never blocked on a
  Rust PR.

## Finnish

Owner rulings on the Finnish text (reviews 1–5), each a class of mistake fixed at its root:

- **Terms**: stamina *puhti* ("kestävyys" is resistance); a talent *kyky*; a crystal
  *kristalli*, never "kide"; a spirit weapon is drawn, "vetää esiin"; the crafter's patron
  *mesenaatti*; Vigour *Tarmo*. A command of the abilities menu is a verb ("Pura ansa").
- **A named talent is an object in its case** ("Opit Rusahduksen"); a talent's needs are
  infinitives ("olla berserkki"), not "luokka: …" labels.
- **No "he" after a collective or a single creature** (a party may be "ilves"): such lines are
  reworded. A plural subject with the singular verb is restructured on a singular head outside
  the dialects; calques are restructured into Finnish idiom.
- **Classes**: a two-syllable word in *-a* is class 9 with *a, e, i* in its first syllable, 10 with
  *o, u*; an agent noun in *-aja/-äjä/-oja/-uja/-yjä* is 10, *-oija/-öijä* too, any other
  *-ija/-ijä* 12; a two-syllable long-vowel lemma is 17; a participle before a classed head is
  classed, so it agrees (the regression test is in
  `crates/ascmearc-lang/src/morphology/fi/tests.rs`).
- **Monster names** (owner review 5): where the Finnish D&D translations (1988, 2012, 2022) and
  Juva's Tolkien differ, **the oldest source's word wins, unless it is the English word with a
  Finnish ending and a later source has a genuine Finnish word** (then the oldest genuine one).
  Old Finnish beings where one fits (*hiisi*, *peikko*, *etiäinen*); no foreign word on a
  Finnish head (the annis hag *rautasyöjätär*). The owner's own picks: the imp *pirulainen*, the
  kobold *kärmäläinen*, the balor *balor*.
- **The showcase stays English**: the test world of dev builds.

## Mods

A mod's files under `lang/` are its text (`docs/dev/mods.md` "Presentation and saves"). A language file at a
path the game has **merges by id**, the mod's entries replacing the same ids; at a new path it
adds a file. A content mod's lines of data are keyed by its content ids and overlay the same
way; `lang.toml` is replaced whole. **A text mod** (every file under `lang/`) is left out of
saves, replays, and the fingerprint, and every `lang/` file is out of a content mod's
fingerprint too. The checker lays each mod's `lang/` over the game's and reports what it adds;
a mod rewording English leaves the game's translations of those ids stale, a warning in a
language the mod has no files for. An empty mod is a text mod. The examples are test mods
(`tests/mods/`), never shipped.
