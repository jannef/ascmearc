//! Overworld encounters (`docs/dev/creatures.md`): the
//! roll and its draws, the four outcomes, the pending choice, evading, the positions by outcome,
//! the known party, saves, and replays (the design's §9.3 invariants). The fixture is the
//! built-in content with a table in the showcase campaign: kobolds (hostile), deer (wildlife),
//! and the hermit (peaceful).

use crate::action::Action;
use crate::content::{LevelKind, SURFACE, Trait, local_area_id};
use crate::messages::{english_arg, english_msg};
use crate::test_support::{
    Noticed, builtin, draws, last_text as last, replays_and_saves, run as act, scene, spawn_at,
};
use crate::world::levels::encounter::OUT_OF;
use crate::world::*;

/// Said when an action is refused while an encounter is pending.
const PENDING_REFUSED: &str = "You must decide what to do about them.";
/// The line that acknowledges a party met again.
const KNOWN_LINE: &str = "You remember them: they have crossed your path before.";

const TABLE: &str = r#"
[[table]]
id = "wilds"
[[table.entry]]
id = "kobolds"
name = "a band of kobolds"
weight = 1
group = [{ creature = "kobold", count = "3" }]
[[table.entry]]
id = "deer"
name = "a herd of deer"
weight = 1
stance = "wildlife"
group = [{ creature = "deer", count = "2" }]
[[table.entry]]
id = "hermit"
name = "a hermit"
weight = 1
stance = "peaceful"
group = [{ creature = "hermit", count = "1" }]
"#;

const RULES: &str = include_str!("../../../../../assets/data/encounters.toml");

/// The built-in content with the fixture table, under a clear sky and with nobody hungering;
/// `certain`: every step rolls an encounter (the rates at their highest, the table at 1000 %).
fn content(certain: bool) -> Arc<Content> {
    fixture(certain, 25)
}

/// [`content`], with a rest rolling `rest` percent of the rate when `certain`.
fn fixture(certain: bool, rest: u32) -> Arc<Content> {
    let mut files = scene("").without_weather().without_hunger().files();
    let table = if certain {
        TABLE.replacen("id = \"wilds\"", "id = \"wilds\"\nrate_percent = 1000", 1)
    } else {
        TABLE.to_string()
    };
    files.insert("campaigns/showcase/data/encounters/test.toml", &table);
    if certain {
        let rules = (RULES.lines())
            .map(|l| match l.split_once(" = ") {
                Some(("rate_percent", _)) => format!("rate_percent = {rest}"),
                Some((k, _))
                    if [
                        "road",
                        "plains",
                        "grassland",
                        "forest",
                        "hills",
                        "dense_forest",
                        "swamp",
                    ]
                    .contains(&k) =>
                {
                    format!("{k} = 10000")
                }
                _ => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        files.insert("data/encounters.toml", &rules);
    }
    Arc::new(Content::load(&files).expect("fixture content"))
}

fn world(certain: bool) -> World {
    World::new(content(certain), "world", None).expect("world")
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.text.contains(text))
}

fn party(w: &World) -> Vec<ActorId> {
    (w.state.actors.values())
        .filter(|a| a.id != w.state.player && w.party_of(a.id).is_some())
        .map(|a| a.id)
        .collect()
}

#[test]
fn no_draws_without_an_encounter() {
    // No tables: nothing is drawn on any step, from any stream.
    let mut plain = World::new(builtin(), "world", None).expect("world");
    let rng = draws(&plain);
    act(&mut plain, "move:E*3 move:S*2");
    assert!(plain.state.encounters.is_none(), "no stream is made");
    assert_eq!(draws(&plain), rng, "the gameplay stream is not drawn");
    // Pending: steps are refused and draw nothing.
    let mut w = world(true);
    act(&mut w, "meet:kobolds:drop");
    let (rng, encounters) = (draws(&w), w.state.encounters.clone());
    let at = w.player_pos();
    act(&mut w, "move:E wait");
    assert_eq!(w.player_pos(), at);
    assert_eq!(last(&w), PENDING_REFUSED);
    assert_eq!((draws(&w), w.state.encounters.clone()), (rng, encounters));
}

#[test]
fn a_forced_outcome_on_a_peaceful_party_draws_no_check() {
    let mut w = world(true);
    let rng = draws(&w);
    act(&mut w, "meet:hermit");
    assert_eq!(draws(&w), rng, "no lookouts for travellers");
    let view = w.perception().encounter().expect("pending");
    assert_eq!(english_arg(w.content(), &view.name, "bare"), "a hermit");
    let ids: Vec<_> = view.choices.iter().map(|c| c.id()).collect();
    assert_eq!(ids, ["hail", "pass"]);
    act(&mut w, "encounter:pass");
    assert!(w.state.encounter.is_none());
    assert_eq!(w.state.current().kind(), LevelKind::Overworld);
}

#[test]
fn the_drop_offers_three_choices_and_met_two() {
    let mut w = world(false);
    act(&mut w, "meet:kobolds:drop");
    assert!(said(&w, "You spot a band of kobolds"), "{}", last(&w));
    let v = w.perception().encounter().expect("pending");
    let ids: Vec<_> = v.choices.iter().map(|c| c.id()).collect();
    assert_eq!(ids, ["ambush", "evade", "fight"]);
    act(&mut w, "encounter:hunt");
    assert_eq!(last(&w), "That is not a choice now.");
    let mut w = world(false);
    act(&mut w, "meet:kobolds:met");
    let v = w.perception().encounter().expect("pending");
    let ids: Vec<_> = v.choices.iter().map(|c| c.id()).collect();
    assert_eq!(ids, ["evade", "fight"]);
    // Nothing pending: refused.
    let mut w = world(false);
    act(&mut w, "encounter:fight");
    assert_eq!(last(&w), "There is nothing to decide.");
}

#[test]
fn pass_by_generates_no_level_and_makes_no_actor() {
    let mut w = world(false);
    let (actors, levels) = (w.state.actors.len(), w.state.levels.len());
    act(&mut w, "meet:kobolds:pass");
    assert!(w.state.encounter.is_none());
    assert_eq!(
        (w.state.actors.len(), w.state.levels.len()),
        (actors, levels)
    );
}

/// The level the fight opened on, and the middle of its square (the anchor's).
fn area_of(w: &World) -> (String, Pos) {
    let level = w.state.current();
    (level.id().to_string(), level.middle())
}

#[test]
fn a_chosen_fight_opens_the_area_with_everyone_aware_on_free_walkable_cells() {
    let mut w = world(false);
    let cell = w.player_pos();
    act(&mut w, "meet:kobolds:drop encounter:fight");
    let (id, middle) = area_of(&w);
    assert_eq!(id, crate::content::SURFACE);
    let square = crate::chunk::Chunk::new(cell.x, cell.y);
    assert_eq!(crate::chunk::Chunk::of(w.player_pos()), square);
    let members = party(&w);
    assert_eq!(members.len(), 3);
    let me = w.player_pos();
    let mut cells = vec![me];
    for m in &members {
        let a = &w.state.actors[m];
        assert_eq!(a.level, id);
        assert!(w.state.current().is_walkable(&w.content, a.pos));
        assert!(w.state.current().water_at(&w.content, a.pos).is_none());
        assert!(a.mind.last_seen.is_some(), "aware");
        cells.push(a.pos);
    }
    cells.sort();
    cells.dedup();
    assert_eq!(cells.len(), 4, "one a cell");
    // Between the edge and the middle.
    assert!(me.chebyshev(middle) > 0);
    assert_eq!(w.danger("overworld"), 0, "the overworld keeps danger 0");
}

#[test]
fn a_fight_opens_though_no_cell_is_free_on_the_way_in() {
    let mut w = world(false);
    act(&mut w, "meet:kobolds:drop");
    let pending = w.state.encounter.clone().expect("pending");
    let square = crate::chunk::Chunk::new(pending.cell.x, pending.cell.y);
    assert!(w.make_surface());
    w.anchor_arrival(SURFACE, square.origin());
    let way_in = w.walk_landing(square, Some(pending.side));
    // The way in is the only cell there is, and a deer stands on it.
    let wall = w.content.terrain_id("wall").expect("a wall");
    let around: Vec<Pos> = (w.state.levels[SURFACE].focus().cells())
        .filter(|&p| p != way_in)
        .collect();
    w.set_terrain_on(SURFACE, around.into_iter().map(|p| (p, wall)));
    let deer = spawn_at(&mut w, "deer", way_in, 10, Noticed::ByPlayer);
    (w.state.actors.set_level(deer, SURFACE)).expect("the deer");
    act(&mut w, "encounter:fight");
    assert_eq!(w.state.current_level, SURFACE);
    assert_eq!(w.player_pos(), way_in);
}

#[test]
fn the_player_stands_nearer_the_edge_the_better_the_encounter() {
    let distance = |actions: &str| {
        let mut w = world(false);
        act(&mut w, actions);
        let (_, middle) = area_of(&w);
        w.player_pos().chebyshev(middle)
    };
    let ambush = distance("meet:kobolds:drop encounter:ambush");
    let fight = distance("meet:kobolds:drop encounter:fight");
    let ambushed = distance("meet:kobolds:ambushed");
    assert!(
        ambush > fight,
        "lying in wait nearer the edge: {ambush} {fight}"
    );
    assert!(
        fight > ambushed,
        "ambushed in the middle: {fight} {ambushed}"
    );
    assert!(ambushed <= 2, "ambushed in the middle: {ambushed}");
}

#[test]
fn an_ambushing_party_is_unaware_and_owes_an_action() {
    let mut w = world(false);
    act(&mut w, "meet:kobolds:drop encounter:ambush");
    assert!(said(&w, "You wait in cover."));
    let player = w.state.player;
    assert_eq!(party(&w).len(), 3);
    for m in party(&w) {
        assert!(w.unaware(m, player), "unaware of the player");
        assert!(w.state.actors[&m].energy < 0, "one action behind");
        assert!(w.state.actors[&m].patrol.is_some(), "walking the way");
    }
}

#[test]
fn an_ambushed_player_is_struck_before_noticing_them_with_no_check() {
    let mut w = world(false);
    let turn = w.turn();
    let out = w.apply(&"meet:kobolds:ambushed".parse::<Action>().unwrap());
    assert!(
        said(&w, "You are set upon by a band of kobolds"),
        "{}",
        last(&w)
    );
    assert_eq!(w.state.current().kind(), LevelKind::Outdoor);
    let owed = w.content().meetings().expect("meetings").owed_turns;
    assert_eq!(
        w.turn(),
        turn + u64::from(owed),
        "the party took the player's owed turns"
    );
    // No check and no status: what the party's attacks did aside, nothing begins on the player.
    let flat = (out.events.iter()).any(|e| {
        matches!(e, crate::action::Event::Status { actor, status, began: true }
            if *actor == w.state.player && w.content.status(*status).flat_footed)
    });
    assert!(!flat);
    let said = crate::test_support::texts(&w);
    assert!(
        said.iter()
            .all(|t| !t.contains("surprise") && !t.contains("wits")),
        "{said:?}"
    );
    let player = w.state.player;
    for m in party(&w) {
        assert!(!w.unaware(player, m), "the player knows them all");
        assert!(w.state.actors[&m].pos.chebyshev(w.player_pos()) <= 4);
    }
}

#[test]
fn a_party_got_away_from_is_met_again_and_known() {
    let mut w = world(false);
    let cell = w.player_pos();
    act(&mut w, "meet:kobolds:drop encounter:fight");
    let first = party(&w);
    // Back up to the map's cell.
    let _ = w.travel("overworld", Some(cell));
    assert_eq!(w.player_pos(), cell);
    act(&mut w, "meet:kobolds:met");
    let view = w.perception().encounter().expect("pending");
    let text = english_msg(w.content(), &view.text);
    assert!(text.ends_with(KNOWN_LINE), "{text}");
    act(&mut w, "encounter:fight");
    assert_eq!(party(&w), first, "the same party, placed again");
}

#[test]
fn the_dev_meet_is_refused_off_the_overworld_and_for_an_unknown_entry() {
    let mut w = world(false);
    act(&mut w, "meet:nobody");
    assert!(last(&w).contains("no encounter `nobody`"));
    let mut w = World::new(content(false), "vast", None).expect("a cave");
    act(&mut w, "meet:kobolds");
    assert!(last(&w).contains("no local area"), "{}", last(&w));
}

#[test]
fn a_pending_encounter_survives_a_save() {
    let mut w = world(false);
    act(&mut w, "meet:kobolds:drop");
    let json = serde_json::to_string(&w.state).expect("saves");
    let state: WorldState = serde_json::from_str(&json).expect("loads");
    let loaded = World::from_state(w.content.clone(), state).expect("restores");
    assert_eq!(loaded.perception().encounter(), w.perception().encounter());
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn encounters_replay_exactly_through_each_outcome() {
    let content = content(true);
    for actions in [
        "meet:kobolds:drop encounter:ambush wait*3",
        "meet:kobolds:met encounter:fight wait*3",
        "meet:kobolds:ambushed wait*3",
        "meet:kobolds:met encounter:evade",
        "meet:deer encounter:hunt wait",
        "move:E encounter:pass encounter:evade encounter:fight move:W",
    ] {
        let w = World::new(content.clone(), "world", None).expect("world");
        replays_and_saves(w, actions);
    }
}

#[test]
fn the_dumps_say_what_is_pending_and_who_came_of_it() {
    use crate::dump::{self, Layer};
    let mut w = world(false);
    act(&mut w, "meet:kobolds:drop");
    let text = dump::ascii(&w, &[Layer::Truth]);
    let header = text.lines().next().unwrap();
    assert!(
        header.contains("encounter pending: a band of kobolds (ambush, evade, fight)"),
        "{header}"
    );
    assert!(text.contains("encounter rate here"), "{text}");
    let json = dump::json(&w, &[], false);
    assert_eq!(json["encounter"]["outcome"], "drop");
    act(&mut w, "encounter:fight");
    let text = dump::ascii(&w, &[Layer::Actors]);
    assert!(text.contains("of encounter kobolds"), "{text}");
    assert!(dump::json(&w, &[], false)["encounter"].is_null());
}

/// The certain fixture (a rest rolling `rest` percent of the rate) at `seed`.
fn camp(rest: u32, seed: u64) -> World {
    World::new(fixture(true, rest), "world", Some(seed)).expect("world")
}

#[test]
fn resting_without_tables_a_share_or_the_overworld_draws_nothing() {
    let mut plain = World::new(builtin(), "world", None).expect("world");
    act(&mut plain, "rest*8");
    assert!(plain.state.encounters.is_none(), "no tables: no stream");
    // No share of the rate for a rest: none drawn either.
    let mut w = camp(0, 1);
    act(&mut w, "rest*8");
    assert!(w.state.encounters.is_none(), "a chance of 0 draws nothing");
    assert!(said(&w, "You rest for 1 hour"), "{}", last(&w));
    // Off the map and the walk a rest rolls nothing.
    let mut w = World::new(fixture(true, 25), "vast", None).expect("a cave");
    act(&mut w, "rest");
    assert!(w.state.encounters.is_none());
}

/// The player trained in Survival, standing on the nearest overworld cell of wild land with a
/// local area.
fn forager(w: &mut World) {
    let content = w.content.clone();
    let survival = content.skill_id("survival").expect("Survival");
    let player = w.state.player;
    let me = w.state.actors.get_mut(&player).expect("player");
    let mut skills: Vec<_> = me.skills.iter().filter(|(s, _)| *s != survival).collect();
    let trained = crate::skills::Trained {
        value: 20,
        marks: 0,
    };
    skills.push((survival, trained));
    me.edit(&content).skills = skills.into_iter().collect();
    let campaign = w.state.campaign.clone();
    let level = w.state.current();
    let from = w.player_pos();
    let wild = (level.terrain.iter())
        .map(|(p, _)| p)
        .filter(|&p| {
            crate::world::skills::forage::forage_ground(
                &content,
                (&w.state.campaign, w.state.seed),
                level,
                p,
            )
            .is_some()
        })
        .filter(|&p| content.local_area(&campaign, &local_area_id(p)).is_some())
        .min_by_key(|&p| (p.chebyshev(from), p))
        .expect("wild land near the start");
    w.state.actors.get_mut(&player).unwrap().pos = wild;
}

#[test]
fn camping_replays_exactly() {
    for actions in ["rest*24 encounter:pass rest*2", "rest*12 wait*3"] {
        let (w, _) = replays_and_saves(camp(25, 1), actions);
        assert!(w.state.encounters.is_some(), "{actions}: a rest rolled");
        let whole = crate::test_support::times_said(&w, "You rest for 1 hour.");
        let hours = if actions.starts_with("rest*24") {
            26
        } else {
            12
        };
        assert!(whole < hours, "{actions}: a party came");
    }
}

// Talking past (`talk_past.rs`).

/// The fixture with a flagged entry of kobolds beside the rest (`talk_past = true`).
fn talking() -> Arc<Content> {
    let mut files = scene("").without_weather().without_hunger().files();
    let table = format!(
        "{TABLE}[[table.entry]]\nid = \"talkers\"\nname = \"a band of talkers\"\nweight = 1\n\
         group = [{{ creature = \"kobold\", count = \"2\" }}]\ntalk_past = true\n"
    );
    files.insert("campaigns/showcase/data/encounters/test.toml", &table);
    Arc::new(Content::load(&files).expect("fixture content"))
}

/// A run of the fixture on `seed`, its player Presence `presence` (the rest 14) and Bluff
/// `bluff` (`None`: untrained).
fn talker(seed: u64, presence: u8, bluff: Option<u16>) -> World {
    let mut w = World::new(talking(), "world", Some(seed)).expect("world");
    let content = w.content.clone();
    let skill = w.content().skill_id("bluff").expect("bluff");
    let p = w.player_mut();
    let mut scores = crate::stats::PerStat::splat(14);
    scores[crate::stats::Stat::Presence] = presence;
    p.edit(&content).stats = crate::stats::Stats::new(scores, crate::stats::PerStat::splat(40));
    let mut all: Vec<_> = p.skills.iter().filter(|(s, _)| *s != skill).collect();
    if let Some(value) = bluff {
        all.push((
            skill,
            crate::skills::Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    p.edit(&content).skills = all.into_iter().collect();
    w
}

fn choice_ids(w: &World) -> Vec<&'static str> {
    let v = w.perception().encounter().expect("pending");
    v.choices.iter().map(|c| c.id()).collect()
}

#[test]
fn talking_past_is_offered_only_when_flagged_met_and_trained() {
    let mut w = talker(1, 14, Some(50));
    act(&mut w, "meet:talkers:met");
    assert_eq!(choice_ids(&w), ["evade", "bluff", "fight"]);
    let v = w.perception().encounter().unwrap();
    assert_eq!(v.outcome, EncounterOutcome::Met);
    let json = crate::dump::json(&w, &[], false);
    assert_eq!(json["encounter"]["choices"][1]["id"], "bluff");
    // Not from the drop: the party has not seen them.
    let mut w = talker(1, 14, Some(50));
    act(&mut w, "meet:talkers:drop");
    assert_eq!(choice_ids(&w), ["ambush", "evade", "fight"]);
    act(&mut w, "encounter:bluff");
    assert_eq!(last(&w), "That is not a choice now.");
    // Not untrained.
    let mut w = talker(1, 14, None);
    act(&mut w, "meet:talkers:met");
    assert_eq!(choice_ids(&w), ["evade", "fight"]);
    let rng = draws(&w);
    act(&mut w, "encounter:bluff");
    assert_eq!(last(&w), "That is not a choice now.");
    assert_eq!(draws(&w), rng, "a refusal draws nothing");
    // Not for an entry without the flag.
    let mut w = talker(1, 14, Some(50));
    act(&mut w, "meet:kobolds:met");
    assert_eq!(choice_ids(&w), ["evade", "fight"]);
}

#[test]
fn every_try_at_talking_past_marks_bluff() {
    let mut w = talker(3, 14, Some(50));
    act(&mut w, "meet:talkers:met encounter:bluff");
    let skill = w.content().skill_id("bluff").expect("bluff");
    let marks = w.state.player().skills.get(skill).map_or(0, |t| t.marks);
    assert!(marks > 0, "a mark every try");
}

#[test]
fn talking_past_replays_exactly() {
    // A bard's tries, until one made and one failed are replayed.
    let spec: crate::character::CharacterSpec = "human,bard".parse().expect("a bard");
    let (mut made, mut failed) = (false, false);
    for seed in 0..20 {
        let w = World::with_character(talking(), "world", Some(seed), Some(&spec)).expect("w");
        let (w, _) = replays_and_saves(w, "meet:talkers:met encounter:bluff wait*2");
        made |= said(&w, "You talk your way past.");
        failed |= said(&w, "They are not fooled.");
        if made && failed {
            return;
        }
    }
    panic!("made: {made}, failed: {failed}");
}

/// The player's lantern lit at night, and their party lookout against a kobold lead, the
/// player visible or invisible.
#[test]
fn an_invisible_players_lantern_gives_them_away_to_no_party() {
    let mut w = world(false);
    while crate::daylight::phase(&crate::light::Sun::at(w.state.time, w.content.sky()))
        != crate::daylight::DayPhase::Night
    {
        w.state.time += crate::time::Duration::seconds(3600);
    }
    let kobold = w.content.creature_id("kobold").expect("kobold");
    assert!(!w.content.kind_has(kobold, Trait::Eyeless));
    let checks = w.content.meetings().expect("rules").checks.clone();
    let unlit = w.their_lookout(kobold).expect("a local area here");
    w.apply(&Action::UseTool);
    assert!(w.state.carried_light(w.content()).is_some(), "lit");
    let lit = w.their_lookout(kobold).expect("a local area here");
    // Visible: the lantern takes `light` off what the party needs, by eye.
    assert_eq!(lit, (unlit.0, unlit.1 - checks.light));
    // Invisible: the lantern sheds no light, and the kobold's eyes miss the player: the party
    // keeps watch by ear alone (Willpower + Listen against the difficulty + stalk + rain).
    let invisible = w.content.status_id("invisible").expect("invisible");
    let def = w.content.status(invisible).clone();
    w.edit_player().effects.add(invisible, &def, 50, None);
    let lead = w.content.creature(kobold);
    let ears =
        lead.ears.expect("it hears") + lead.skill_effect(&w.content, crate::skills::Effect::Listen);
    let edge = lead.stats.modifier(crate::stats::Stat::Willpower) + ears;
    let stalk = (w.state.player()).skill_effect(&w.content, crate::skills::Effect::Stalk);
    let by_ear = (edge, checks.difficulty + stalk);
    assert_eq!(w.their_lookout(kobold), Some(by_ear));
    // Lantern out too: the same.
    w.apply(&Action::UseTool);
    w.apply(&Action::UseTool);
    assert_eq!(w.state.carried_light(w.content()), None, "out");
    assert_eq!(w.their_lookout(kobold), Some(by_ear));
}

#[test]
fn with_a_certain_chance_a_step_rolls() {
    let mut w = world(true);
    act(&mut w, "move:E");
    assert!(
        w.state.encounters.is_some(),
        "the stream is made on the first roll"
    );
}

/// The encounter rules with `rate` for every land, whatever else they hold.
fn rated(rate: u32) -> String {
    let lands = "road plains grassland forest hills dense_forest swamp farmland";
    (RULES.lines())
        .map(|l| match l.split_once(" = ") {
            Some((k, _)) if lands.split(' ').any(|land| land == k) => format!("{k} = {rate}"),
            _ => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_turn_on_the_map_is_rolled_by_the_time_it_takes() {
    let hermit = &TABLE[TABLE.rfind("[[table.entry]]").expect("the hermit")..];
    let table = format!("[[table]]\nid = \"wilds\"\n{hermit}");
    let content = scene("")
        .without_weather()
        .without_hunger()
        .file("campaigns/showcase/data/encounters/test.toml", &table)
        .file("data/encounters.toml", &rated(334))
        .content();
    for action in ["move:E", "wait"] {
        let start = World::new(content.clone(), "world", None).expect("world");
        let mut quiet = start.clone();
        let seconds = act(&mut quiet, action)[0].elapsed.as_seconds();
        let chance = quiet.encounter_rate_here().expect("a rate") * seconds * 100;
        // Within a quarter of a basis point of it, on either side.
        let near = OUT_OF / 40_000;
        let met = |least: u64, below: u64| {
            let mut w = start.clone();
            w.state.encounters = Some(crate::test_support::rigged_stream("encounters", |r| {
                (least..below).contains(&u64::from(r.below(OUT_OF)))
            }));
            act(&mut w, action);
            w.state.encounter.is_some()
        };
        assert!(
            met(chance.saturating_sub(near.into()), chance),
            "{action}: under"
        );
        assert!(!met(chance, chance + u64::from(near)), "{action}: at");
    }
}

/// The next draw of `label` (the player's check of an encounter) rolls natural `n`.
fn rolls(w: &mut World, label: &str, n: i32) {
    crate::test_support::rig(w, label, |r| crate::combat::roll_natural(r) == n);
}

/// Met by kobolds who know of the player, and the evading check's natural rigged to `n`.
fn evading(n: i32) -> World {
    let mut w = World::new(content(false), "world", None).expect("world");
    act(&mut w, "meet:kobolds:met");
    rolls(&mut w, "encounter/evade/player", n);
    w
}

#[test]
fn evading_made_loses_them() {
    let mut w = evading(crate::combat::HIGHEST);
    act(&mut w, "encounter:evade");
    assert!(w.state.encounter.is_none());
    assert_eq!(w.state.current().kind(), LevelKind::Overworld);
    assert!(said(&w, "You lose them in"), "{}", last(&w));
    assert!(party(&w).is_empty(), "nothing is made");
}

#[test]
fn evading_failed_opens_the_fight_close() {
    let mut w = evading(crate::combat::FUMBLE);
    act(&mut w, "encounter:evade");
    assert!(w.state.encounter.is_none());
    assert_eq!(w.state.current().kind(), LevelKind::Outdoor);
    assert!(said(&w, "They run you down."), "{}", last(&w));
    let members = party(&w);
    assert!(!members.is_empty());
    for m in members {
        // 3 cells back, spread across, each on the free cell nearest its mark.
        let d = w.state.actors[&m].pos.chebyshev(w.player_pos());
        assert!(d <= 6, "close: {d}");
    }
}

#[test]
fn evading_takes_the_detour_made_or_failed() {
    for natural in [crate::combat::HIGHEST, crate::combat::FUMBLE] {
        let mut w = evading(natural);
        let time = w.time();
        act(&mut w, "encounter:evade");
        assert!(w.time() > time, "natural {natural}: the detour takes time");
    }
}

/// [`fixture`]'s certain table with its kobolds alone, a rest rolling far past the rate: an
/// encounter comes on a rest's first turn, and it is the kobolds.
fn kobolds_camp() -> World {
    let kobolds = &TABLE[..TABLE
        .find("[[table.entry]]\nid = \"deer\"")
        .expect("the deer")];
    let mut files = scene("").without_weather().without_hunger().files();
    let table = kobolds.replacen("id = \"wilds\"", "id = \"wilds\"\nrate_percent = 1000", 1);
    files.insert("campaigns/showcase/data/encounters/test.toml", &table);
    let rules = RULES.replace("rate_percent = 25", "rate_percent = 100000");
    let rules = (rules.lines())
        .map(|l| match l.split_once(" = ") {
            Some(("road", _)) => "road = 10000".to_string(),
            _ => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    files.insert("data/encounters.toml", &rules);
    let content = Arc::new(Content::load(&files).expect("fixture content"));
    World::new(content, "world", None).expect("world")
}

/// [`kobolds_camp`], its run seed rigged so that the sleeper `wakes` in time or not.
fn sleeper(wakes: bool) -> World {
    let mut w = kobolds_camp();
    crate::test_support::rig_trial(
        &mut w,
        |w| crate::test_support::rest_on(w, 24),
        |w, _| w.state.encounter.is_some() == wakes,
    );
    w
}

#[test]
fn an_encounter_stops_a_rest() {
    let mut w = kobolds_camp();
    let time = w.time();
    crate::test_support::rest_on(&mut w, 24);
    assert!(w.state.encounters.is_some(), "the rest rolled");
    let rested = w.time().since(time);
    assert!(rested < crate::time::Duration::hours(24), "{rested:?}");
    assert!(said(&w, "You stop resting after"), "{}", last(&w));
}

#[test]
fn a_sleeper_woken_in_time_meets_them_and_never_has_the_drop() {
    let mut w = sleeper(true);
    crate::test_support::rest_on(&mut w, 24);
    let pending = w.state.encounter.clone().expect("pending");
    assert!(pending.woken, "met in camp");
    assert_eq!(
        pending.outcome,
        EncounterOutcome::Met,
        "asleep: never the drop"
    );
    let view = w.perception().encounter().expect("pending");
    let text = english_msg(w.content(), &view.text);
    assert!(text.starts_with("You wake"), "{text}");
}

#[test]
fn a_sleeper_woken_too_late_is_set_upon() {
    let mut w = sleeper(false);
    crate::test_support::rest_on(&mut w, 24);
    assert!(
        said(&w, "You wake with a band of kobolds upon you!"),
        "{}",
        last(&w)
    );
    assert_eq!(w.state.current().kind(), LevelKind::Outdoor);
    assert!(!party(&w).is_empty());
}

#[test]
fn an_encounter_met_in_camp_must_be_answered_before_resting_on() {
    let mut w = sleeper(true);
    crate::test_support::rest_on(&mut w, 24);
    act(&mut w, "rest");
    assert_eq!(last(&w), PENDING_REFUSED);
}

#[test]
fn a_forage_on_the_overworld_rolls() {
    let mut w = camp(25, 1);
    forager(&mut w);
    act(&mut w, "forage");
    assert!(w.state.encounters.is_some(), "the forage rolled");
}

#[test]
fn an_encounter_cuts_a_forage_short() {
    let mut w = camp(25, 1);
    forager(&mut w);
    crate::test_support::rig_trial(
        &mut w,
        |w| act(w, "forage"),
        |w, _| w.state.encounter.is_some(),
    );
    act(&mut w, "forage");
    assert!(said(&w, "You stop foraging."), "{}", last(&w));
    assert!(!said(&w, "You gather"), "a forage cut short finds nothing");
    let pending = w.state.encounter.as_ref().expect("met");
    assert!(!pending.woken, "a forager is awake");
}

/// A talker (Presence 16, Bluff 50) met by the flagged band, the lead's check rigged to roll
/// natural `n`.
fn bluffing(n: i32) -> World {
    let mut w = talker(1, 16, Some(50));
    act(&mut w, "meet:talkers:met");
    rolls(&mut w, "talk_past/player", n);
    w
}

#[test]
fn talking_past_made_lets_the_player_go() {
    let mut w = bluffing(crate::combat::FUMBLE);
    act(&mut w, "encounter:bluff");
    assert!(w.state.encounter.is_none());
    assert_eq!(w.state.current().kind(), LevelKind::Overworld);
    assert!(said(&w, "You talk your way past."), "{}", last(&w));
    assert!(party(&w).is_empty(), "they let the player go");
}

#[test]
fn talking_past_failed_opens_the_fight_with_them_aware() {
    let mut w = bluffing(crate::combat::HIGHEST);
    act(&mut w, "encounter:bluff");
    assert!(w.state.encounter.is_none());
    assert!(said(&w, "They are not fooled."), "{}", last(&w));
    assert_eq!(party(&w).len(), 2, "the fight opens");
    for m in party(&w) {
        assert!(w.state.actors[&m].mind.last_seen.is_some(), "aware");
    }
}

#[test]
fn talking_past_takes_time_made_or_failed() {
    for natural in [crate::combat::FUMBLE, crate::combat::HIGHEST] {
        let mut w = bluffing(natural);
        let time = w.time();
        act(&mut w, "encounter:bluff");
        assert!(w.time() > time, "natural {natural}: the try takes time");
    }
}

/// Whether the lead sees through a talker of `presence` and `bluff` on natural `n`.
fn sees_through(presence: u8, bluff: u16, n: i32) -> bool {
    let mut w = talker(1, presence, Some(bluff));
    act(&mut w, "meet:talkers:met");
    rolls(&mut w, "talk_past/player", n);
    act(&mut w, "encounter:bluff");
    said(&w, "They are not fooled.")
}

/// The natural the kobold lead needs against a talker of Presence 16 (+3) and Bluff 50:
/// the talk-past difficulty, the Presence modifier, and Bluff's points, less its nerve.
fn needed() -> i32 {
    let w = talker(1, 16, Some(50));
    let content = w.content().clone();
    let me = w.state.player();
    let difficulty = content.feint().talk_past_difficulty
        + me.check_modifier(&content, crate::stats::Stat::Presence)
        + me.skill_effect(&content, crate::skills::Effect::TalkPast);
    let kobold = content.creature(content.creature_id("kobold").expect("kobold"));
    difficulty - kobold.stats.modifier(crate::stats::Stat::Willpower)
}

#[test]
fn the_lead_sees_through_a_talker_on_the_natural_it_needs_and_not_one_less() {
    let n = needed();
    assert!(sees_through(16, 50, n));
    assert!(!sees_through(16, 50, n - 1));
}

#[test]
fn presence_puts_the_bar_higher() {
    // Presence 18 (+4) is one more than 16 (+3): the natural that saw through no longer does.
    let n = needed();
    assert!(sees_through(16, 50, n) && !sees_through(18, 50, n));
}

#[test]
fn bluff_puts_the_bar_higher() {
    // Bluff 200 gives more than 50: the natural that saw through no longer does.
    let n = needed();
    assert!(sees_through(16, 50, n) && !sees_through(16, 200, n));
}

/// A Hearth follower of alignment 0 who tries talking past on natural `n`.
fn devout_bluff(n: i32) -> (World, crate::content::FaithId) {
    let mut w = talker(1, 16, Some(50));
    let hearth = w.content().faiths().id("hearth").expect("the Hearth");
    w.player_mut().rare_mut().faith = Some(hearth);
    w.player_mut().rare_mut().alignment = Some(crate::alignment::Score::new(0));
    act(&mut w, "meet:talkers:met");
    rolls(&mut w, "talk_past/player", n);
    act(&mut w, "encounter:bluff");
    (w, hearth)
}

/// A party talked past is peace made (`Deed::MadePeace`): it pleases a Hearth follower's faith
/// and shifts their alignment by `make_peace`.
#[test]
fn a_party_talked_past_is_peace_made() {
    let (w, hearth) = devout_bluff(crate::combat::FUMBLE);
    let piety = w.state.progress.piety.get(&hearth).map(|p| p.value());
    let alignment = w.state.player().rare().alignment.map(|s| s.value());
    let peace = w.content().alignment().shift.make_peace;
    assert!(piety > Some(0), "{piety:?}");
    assert_eq!(alignment, Some(peace));
}

#[test]
fn a_party_not_fooled_makes_no_peace() {
    let (w, hearth) = devout_bluff(crate::combat::HIGHEST);
    let piety = w.state.progress.piety.get(&hearth).map(|p| p.value());
    let alignment = w.state.player().rare().alignment.map(|s| s.value());
    assert_eq!((piety, alignment), (None, Some(0)));
}

#[test]
fn the_line_of_an_encounter_that_stops_a_rest_is_read_with_its_end() {
    // On the map every turn of a rest is perceived, so the encounter rolled in the turn's own
    // action (`watch_roll`) is said at its stretch's first turn.
    let mut w = kobolds_camp();
    crate::test_support::rest_on(&mut w, 24);
    let messages = w.messages();
    let log: Vec<_> = messages.iter().collect();
    let (line, stop) = (log[log.len() - 2], log[log.len() - 1]);
    assert!(
        stop.text.starts_with("You stop resting after"),
        "{}",
        stop.text
    );
    assert!(
        !line.passing,
        "the reason passes the message line by: {}",
        line.text
    );
}

#[test]
fn a_meeting_after_a_step_on_the_map_takes_the_squares_the_worker_made() {
    let meet = |worker: bool| {
        let mut w = world(false);
        if !worker {
            w.drop_worker();
        }
        act(&mut w, "move:E");
        w.worker_finish();
        act(&mut w, "meet:kobolds:drop");
        act(&mut w, "encounter:fight");
        (w.worker_took(), w.state_hash())
    };
    let ((took, with), (none, without)) = (meet(true), meet(false));
    assert!(
        took >= 9,
        "of the square's focus, {took} came from the worker"
    );
    assert_eq!(none, 0);
    assert_eq!(with, without);
}
