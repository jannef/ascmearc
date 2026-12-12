# Hearing

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/04-perception.md. Keep it current with the code, as CLAUDE.md says.

Hearing lives in `ascmearc-core/src/noise.rs`. `noise::noise(content, level,
actor, burden, Act)` is the one place an action's loudness is decided (creature `footsteps` ×
terrain `step_noise` percent (of the terrain a talent's `terrain_as` with `noise` sounds it as,
`MovementMods::sounds_as`: Cold-blooded's quiet wading) × the burden's `footsteps()` percent for `Act::Step`, the door's
`toggle_noise` for `Act::OpenDoor`/`CloseDoor`, `VOICE_NOISE` for `Act::Mutter` and for
`Act::ThrowVoice(at)`, which is made on that cell, not the actor's, `HOWL_NOISE` for `Act::Howl`
(Hound's bay, #270: `SoundKind::Howl`, "a howl", `h` in the sound layer; `noise::hearers` tells
the howler who hears it), `ROAR_NOISE` for `Act::Roar` (a dragon's breath, #1099:
`SoundKind::Roar`, "a roar", `r`), the type's `cry` loudness for `Act::Cry(kind)` (a creature's
idle cry, #1128, `world/creatures/aura.rs`: `SoundKind::Buzzing` "buzzing" `z`, `Giggle` "giggling" `g`,
`Hiss` "a hiss" `s`, `Rattle` "a rattle" `l`, `Scream` "a scream" `y`, `Wail` "a wail" `w`, and
the existing `Banging` and `Howl`; a voice-like noise no stealth quietens; `SoundKind`'s new
variants sit after `Roar`, its creature sounds; `SoundKind::Shatter`, "a crash of glass", `j`, is a flask breaking (`world/health/flask.rs`, #1223:
the flask's `noise`, `SHATTER_NOISE` 30 by default, made on the cell where it breaks with no
maker; the thrower's own action spends what they hear, so an unseen break of their own is told
"You hear a crash of glass."); `SoundKind::Heartbeat`, "a heartbeat", `q`, is no noise: Sense the quick's
`senses` status pushes it straight onto the player's heard list, faint, with no check,
`world/magic/spell_rule.rs::heartbeats`, docs/dev/spells.md "Small rules"), `SONG_NOISE` (80) for `Act::Sing` (a song, `world/skills/song.rs`, #870: a
voice where the singer stands, untouched by stealth; the Lullaby, #873, asks
`World::heard_by(Act::Sing)` before the noise is made, as War cry does, and checks the hostile
hearers), the talent's `noise` (60) for `Act::Cackle` (Cackle, `world/classes/witch.rs`,
#904: a voice where the cackler stands, untouched by stealth); `make_noise` passes the actor's
`Load::penalty`):
a new noisy action gets an `Act` variant there, and its call site in the feature's module (the makers are `world/turn/hearing.rs`) is one
`self.make_noise(actor, Act::…)` where the action happens. `World::make_noise_at` delivers it at once (`World::spread_noise`, `world/turn/hearing.rs`) to
every other actor on the level it arrives at, not deaf (`noise::hearers`; `propagate`: integer Dijkstra,
10 a step, 14 diagonally, plus terrain `muffle`, stopped once every listener's loudness is final,
`propagate_to`; solid terrain blocks unless it has a muffle, and
so does terrain with `blocks_sound`, one light and sight pass: none built in, it is there for
mods, #2480; a wall torch set in its wall is solid, `wall_sconce`, #2492; `TerrainDef::muffle`
is `None` for all of them),
each of whom sees who made it or makes the hearing check ("The hearing check" below); heard, a
`Heard { kind, at, source, loudness, volume, seen }` goes onto `Actor::heard`. A creature's list is what it heard
since it last acted and is cleared as it acts in `World::creature_turn` (the AI reads it there
before clearing: it goes to look at the `at` of the newest one whose maker it did not see, `ai.rs::noise_to_look_into`,
`docs/dev/creatures.md` "The unseen"); the player's is cleared in `World::run_turn` once the player has acted, and
becomes `PerceptionView::sounds()` (`noise::perceive`: those whose `source` cell the player does not see, the cell of one the player does not
see for being unseen counting as not seen: an invisible duergar's hobnails, the fighting where
an unseen blow came from, `world/creatures/unseen.rs`; kind, stage, and the picked `at`, never the actor; a walker's several steps within one turn are one sound). In
`noise::noise` the thief's talents (#244) quiet the player (the mover's Stealth is no part of
the loudness: it is Quiet, a term of the check): Silent tread's `silent_unburdened` (no footsteps while the burden is
Unburdened) and `attack_noise_percent` (attacks, the one percent they take). `World::hear` logs news
(`noise::news` against `WorldState::recent_sounds`) as messages, which stop a rest, but a calm
kind's (`SoundKind::calm`: footsteps, a door opening or closing, a heartbeat; #1779, so walkers in a
town do not stop every rest and craft) as notes, which do not: by the kind alone, never by who made
it (voices are said with their words by `World::say_mutters` instead, as notes). The app draws
`PerceptionView::sounds()` in `ui/sounds.rs` (a still `◌` marker, always: it is information; the
ripple only with `glyph_animation`), and there too where the player's own thrown voice sounded
(`Event::VoiceThrown` in the last outcome, as a loud sound). Throwing one's voice (#235), Bluff's
use (#3132), is `world/turn/voice.rs` (`World::throw_voice`, `[throw_voice] range` of `data/rules/tuning.toml`; tests `world/turn/voice_tests.rs`): refused
on the overworld, at the player, out of reach, or at a cell not `sees_actors_at` or solid; else
one `make_noise(player, Act::ThrowVoice(at))`, so the AI's listening step sends creatures with
enemies that do not see the cell there. Sounds carry at most `noise::MAX_REACH` (30) cells, under
`VIEW_RADIUS`, which keeps rest batching (`out_of_view_for`) exact (a const assert guards it).

Listening at a door (#1026, `world/skills/listen.rs`): `Ability::Listen` (the Listen skill's use: the
skill with the `listen` effect, listed as it in its place) sends `Action::Listen(dir)` (`listen:E`),
refused with no time without the skill or a closed door (a terrain with `opens_to`) that way.
Else it sets `WorldState::listening` (`noise::Listening { at, keener }`, `keener` = `[listen] keener` of
`data/rules/tuning.toml`, roll points; never saved, cleared as `World::apply` ends), marks
`Use::Listen` (100 % in `skills/`), and spends a wait's time. While it is set, `noise::hearers`
marks `Reached::by_door` for a sound whose loudest path reaches the player by the door cell (the
field's loudness there less one step at least what reaches them), and the check adds `keener` to
their roll; `World::hear` tells every sound of the turn, news or not, or "You hear nothing beyond
the door." Tests: `skills_tests.rs`.

## The hearing check

The design is `docs/design/stealth.md` §5; the rule's home is spec/04-perception.md "Hearing".
`world/turn/hearing.rs` (tests `hearing_check_tests.rs` on the built-in content, `hearing_tests.rs`
on a fixture without the rules):

- **Who listens**: `noise::hearers` returns a `noise::Reached { id, loudness, by_door }` for every
  actor but the maker that the noise arrives at (loudness left above 0) and that has `ears`
  (`CreatureDef::ears`; none: deaf). Other rules that ask who a noise reaches use it as it is, with
  no check: War cry's and Intimidate's `World::heard_by`, Hound's bay (`sign_picks.rs`), a heard
  aura (`aura.rs`).
- **Calm sounds of one's own side** (#3272, `docs/design/creature-hearing.md`): `spread_noise`
  skips a listener when `World::pays_no_heed` holds: an awake creature, a `SoundKind::calm` noise,
  and a maker that is a creature `notice::hostile` says is not hostile to it. It hears nothing of
  it, as if its check had failed, with no draw. The player, sleepers (`wakes_to` stays), and every
  noise of the player's are untouched, so Stealth's training and dens are as before. It was made
  as a saving: in `delf` 91 % of the hearing checks were kobolds hearing kobolds.
- **Seen**: a listener that sees the maker of a noise made where the maker stands or beside it
  (`sees_maker`: the player by `Perception::shows`, a creature awake by `World::sees_now`) hears
  it at the source, `Volume::Loud`, `seen`, with no check and no draw.
- **The check** (`World::hearing_odds`, `World::hears`): 2d12 + Willpower modifier + `Actor::listen`
  (`ears` + the Listen skill's `listen` + the talents' `listen`, Keen ears, Tracker) +
  the door's `keener` against `[notice] base` + the passive: the maker's Dexterity modifier (none
  without a maker), its Quiet (`Actor::quiet`: Stealth's `quiet` + the talents' `quiet`, Light step, Skulk,
  Silent tread, Heavy-footed) for `Footsteps`, `DoorOpened`,
  `DoorClosed` only, `NoticeRules::distance` of the cells travelled ((loudness at the source −
  at the listener) / 10: a closed door's muffle 30 is 3), `HeardRules::loudness` of the loudness
  at the source, and `busy` (`notice::busy`, the maker excepted). One keyed draw pair
  `hear/<listener>/<maker key, or the cell>`. Failed: nothing is kept.
- **The stage** is `HeardRules::stage` of the margin (`[heard] clear`, `loud`; `check::band`).
  **The pick** (`World::guess`): `noise::guess_cells` (the source; the plus for clear, the 3×3 for
  faint; cells that pass sound unmuffled, a diagonal only round an open corner) less the
  listener's cell and every cell where it sees someone standing (`sees_standing`); one keyed draw
  `guess/<listener>/<turn>` when more than one is left. `Heard::at` is the picked cell, so the
  snapshot is a function of the state (a snapshot recomputed from a save draws nothing).
- **Training**: a step of the player's that a creature's check missed (`spread_noise` returns it)
  marks Stealth's `sneak` use.
- **Sleepers** wake on a hearing at their den's `swarm.wake` stage or louder (`"loud"`; any outside
  a den; `World::wakes_to`, `world/creatures/den.rs`).
- **Mutters** (`talk.rs::say_mutters`): the player's `Heard` of the voice, by its `source`: the
  words are lost on a faint hearing, kept on clear and loud, from the picked cell's direction.
- **Heartbeats** (Sense the quick, `spell_rule.rs::heartbeats`): no check, heard faint, each at a
  cell `World::guess` picks.
- **Performances** (`perception/played.rs`): no draw in the snapshot; `noise::steady` is the stage
  the check's terms give with the middle roll of 2d12 (13), heard when that makes it.
- **The overworld lookout** (`encounter.rs::sleepers_lookout`): Willpower + `Actor::listen`, at
  most `MAX_ENCOUNTER_BONUS`.
- Without `[notice]` and `[heard]` (fixtures), whoever a noise arrives at hears it loud at its
  cell, with no draw.

The wiki's tables: `xtask/src/wiki/hearing.rs` (`hearing-check.md`, `hearing-chances.md`, the
design's §5.2), the creatures' Listen in `creatures.rs`; the worked example in `wiki/src/hearing.md`
is checked by `examples.rs`.
