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
`senses` status pushes it straight onto the player's heard list at their own threshold,
`world/magic/spell_rule.rs::heartbeats`, docs/dev/spells.md "Small rules", and `Exact::All` never places
it exactly), `SONG_NOISE` (80) for `Act::Sing` (a song, `world/classes/song.rs`, #870: a
voice where the singer stands, untouched by stealth; the Lullaby, #873, asks
`World::heard_by(Act::Sing)` before the noise is made, as War cry does, and checks the hostile
hearers), the talent's `noise` (60) for `Act::Cackle` (the witch's Cackle, `world/classes/witch.rs`,
#904: a voice where she stands, untouched by stealth); `make_noise` passes the actor's
`Load::penalty`):
a new noisy action gets an `Act` variant there, and its call site in the feature's module (the makers are `world/turn/hearing.rs`) is one
`self.make_noise(actor, Act::…)` where the action happens. `World::make_noise_at` delivers it at once (`World::spread_noise`) to
every other actor on the level whose `hearing` threshold it reaches (`propagate`: integer Dijkstra,
10 a step, 14 diagonally, plus terrain `muffle`; solid terrain blocks unless it has a muffle, and
so does terrain with `blocks_sound`, one light and sight pass: none built in, it is there for
mods, #2480; a wall torch set in its wall is solid, `wall_sconce`, #2492; `TerrainDef::muffle`
is `None` for all of them),
pushing a `Heard { kind, at, loudness }` onto `Actor::heard`. A creature's list is what it heard
since it last acted and is cleared as it acts in `World::creature_turn` (the AI reads it there
before clearing: a noise from the cell of an actor invisible to it is looked into though the cell
is in sight, `docs/dev/creatures.md` "The unseen"); the player's is cleared in `World::run_turn` once the player has acted, and
becomes `PerceptionView::sounds()` (sources not visible only, the cell of one the player does not
see for being unseen counting as not visible: an invisible duergar's hobnails, the fighting where
an unseen blow came from, `world/creatures/unseen.rs`; kind, `Volume`, and `rough_place`, never the actor; a walker's several steps within one turn are one sound; a listener with
Watchful's `exact_footsteps`, #267, places footsteps at their own cell, and the ranger's Tracker,
`exact_sounds` (#244), every sound: `noise::perceive`'s `exact`, a `noise::Exact`). In
`noise::noise` the thief's talents (#244) quiet the player: Hide in plain sight's `silent_unburdened` (no footsteps while the burden is
Unburdened) and `attack_noise_percent` (attacks, the one percent they take). `World::hear` logs news
(`noise::news` against `WorldState::recent_sounds`) as messages, which stop a rest, but a calm
kind's (`SoundKind::calm`: footsteps, a door opening or closing, a heartbeat; #1779, so walkers in a
town do not stop every rest and craft) as notes, which do not: by the kind alone, never by who made
it (voices are said with their words by `World::say_mutters` instead, as notes). The app draws
`PerceptionView::sounds()` in `ui/sounds.rs` (a still `◌` marker, always: it is information; the
ripple only with `glyph_animation`), and there too where the player's own thrown voice sounded
(`Event::VoiceThrown` in the last outcome, as a loud sound). Throwing one's voice (#235) is
`world/turn/voice.rs` (`World::throw_voice`, `[throw_voice] range` of `data/rules/tuning.toml`; tests `world/turn/voice_tests.rs`): refused
on the overworld, at the player, out of reach, or at a cell not `sees_actors_at` or solid; else
one `make_noise(player, Act::ThrowVoice(at))`, so the AI's listening step sends creatures with
enemies that do not see the cell there. Sounds carry at most `noise::MAX_REACH` (30) cells, under
`VIEW_RADIUS`, which keeps rest batching (`out_of_view_for`) exact (a const assert guards it).

Listening at a door (#1026, `world/skills/listen.rs`): `Ability::Listen` (the Listen skill's use: the
skill with the `hearing` effect, listed as it in its place) sends `Action::Listen(dir)` (`listen:E`),
refused with no time without the skill or a closed door (a terrain with `opens_to`) that way.
Else it sets `WorldState::listening` (`noise::Listening { at, keener }`, `keener` = the
`hearing` effect plus `[listen] keener` 2 of `data/rules/tuning.toml`; never saved, cleared as `World::apply` ends), marks
`Use::Listen` (100 % in `skills/`), and spends a wait's time. While it is set, `noise::hearers`
lowers the player's threshold by `keener` for the sound that reaches them by the door cell (the
field's loudness there less one step), and `World::hear` tells every sound of the turn, news or
not, or "You hear nothing beyond the door." Tests: `skills_tests.rs`.
