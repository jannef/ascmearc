//! Hidden locations: the legend's `hidden`, what the player
//! sees before (nothing: the plain terrain, in every view and dump) and after a reveal, the
//! reveal by a quest at each of its stages and by the dev action, a reveal before the overworld
//! is made, saves, replays, and the content checks. The fixture is the built-in content with a
//! hidden barrow in the Wildlands' Mirefen leading into the Depths, revealed by the hermit's
//! second quest.

use crate::content::RevealWhen;
use crate::dump::{self, Layer};
use crate::test_support::{
    Scene, last_text as last, refused_files, refuses, scene, stand_and_look, texts, times_said,
};
use crate::world::*;

const OVERWORLD: &str =
    include_str!("../../../../../assets/campaigns/showcase/levels/overworld.toml");
const QUESTS: &str =
    include_str!("../../../../../assets/campaigns/showcase/data/quests/showcase.toml");

/// The hidden barrow's cell: a swamp cell of the Mirefen.
const BARROW: Pos = Pos::new(50, 43);
/// A swamp cell north of it, from where the player sees it by day.
const NEARBY: Pos = Pos::new(50, 41);
const LEGEND: &str = r#""2" = { terrain = "swamp", hidden = { id = "old_barrow", terrain = "dungeon_entrance", to = "depths:1", name = "the Old Barrow" } }"#;
const WHERE: &str = "The old barrow lies in the Mirefen, south of the Sallow Plains.";

/// The Wildlands with the hidden barrow at [`BARROW`] (and `legend` in its legend).
fn overworld_with(legend: &str) -> String {
    let (head, rest) = OVERWORLD.split_once("map = '''\n").expect("a map");
    let (map, tail) = rest.split_once("'''").expect("the map ends");
    let mut rows: Vec<Vec<char>> = map.lines().map(|l| l.chars().collect()).collect();
    let (x, y) = (BARROW.x as usize, BARROW.y as usize);
    assert_eq!(rows[y][x], 's', "the barrow lies in the swamp");
    rows[y][x] = '2';
    let map: Vec<String> = rows.into_iter().map(String::from_iter).collect();
    let tail = tail.replacen("[legend]\n", &format!("[legend]\n{legend}\n"), 1);
    format!("{head}map = '''\n{}\n'''{tail}", map.join("\n"))
}

/// The Wildlands with the barrow hidden in them, and the hermit's `depths` quest's target line
/// and `more`, if any.
fn wilds(more: &str) -> Scene {
    let target = "target = \"depths:3\"";
    scene("")
        .file(
            "campaigns/showcase/levels/overworld.toml",
            &overworld_with(LEGEND),
        )
        .file(
            "campaigns/showcase/data/quests/showcase.toml",
            &QUESTS.replacen(target, &format!("{target}{more}"), 1),
        )
}

/// [`wilds`], the quest revealing the barrow `when` (none: it reveals nothing).
fn content(when: Option<RevealWhen>) -> Arc<Content> {
    let reveals = when.map_or(String::new(), |when| {
        format!(
            "\nreveals = {{ location = \"old_barrow\", when = \"{}\" }}\nwhere = \"{WHERE}\"",
            when.id()
        )
    });
    wilds(&reveals).content()
}

/// A run of `scenario` on the fixture content.
fn run_of(scenario: &str, when: Option<RevealWhen>) -> World {
    World::new(content(when), scenario, None).expect("run")
}

/// A run on the overworld, standing in sight of the barrow.
fn beside_the_barrow() -> World {
    let mut w = run_of("world", Some(RevealWhen::Given));
    stand_and_look(&mut w, NEARBY);
    assert!(
        w.perception().is_visible(BARROW),
        "the barrow's cell is in sight"
    );
    w
}

fn glyph(world: &World, layer: Layer, at: Pos) -> char {
    let rows = dump::layer_rows(world, layer);
    rows[at.y as usize]
        .chars()
        .nth(at.x as usize)
        .unwrap_or(' ')
}

#[test]
fn the_legend_hides_a_location_on_the_overworld() {
    let content = content(None);
    let overworld = content.overworld_of("showcase").expect("an overworld");
    let swamp = content.terrain_id("swamp").expect("swamp");
    assert_eq!(overworld.terrain[BARROW], swamp);
    assert!(overworld.stairs.iter().all(|s| s.pos != BARROW));
    let (at, hidden) = content
        .hidden_location("showcase", "old_barrow")
        .expect("hidden");
    assert_eq!(at, BARROW);
    assert_eq!(hidden.to.as_deref(), Some("depths:1"));
    assert_eq!(hidden.name, "the Old Barrow");
    assert_eq!(content.terrain(hidden.terrain).id, "dungeon_entrance");
}

#[test]
fn a_hidden_location_never_reaches_perception_or_the_dumps() {
    let w = beside_the_barrow();
    let swamp = w
        .content()
        .terrain(w.content().terrain_id("swamp").expect("swamp"))
        .glyph;
    for layer in [Layer::View, Layer::Memory] {
        assert_eq!(glyph(&w, layer, BARROW), swamp, "{}", layer.name());
    }
    assert_eq!(w.perception().leads_to(BARROW), None);
    let known = dump::layer_rows(&w, Layer::Locations).join("\n");
    let json = dump::json(&w, &[Layer::View, Layer::Memory, Layer::Locations], false).to_string();
    for text in [known.as_str(), json.as_str()] {
        assert!(!text.contains("old_barrow"), "{text}");
        assert!(!text.contains("Old Barrow"), "{text}");
    }
    // Ground truth knows it: the dev `truth` layer draws its entrance.
    assert_eq!(glyph(&w, Layer::Truth, BARROW), '>');
}

#[test]
fn a_step_onto_a_hidden_location_is_a_step_into_the_swamp() {
    // And `>` comes down onto the swamp's square.
    let mut w = beside_the_barrow();
    stand_and_look(&mut w, BARROW.step(Dir::N));
    w.apply(&Action::Move(Dir::S));
    assert_eq!(w.player_pos(), BARROW);
    assert!(
        !texts(&w).iter().any(|m| m.contains("way into")),
        "{:?}",
        texts(&w)
    );
    w.apply(&Action::Descend);
    assert_eq!(last(&w), "You explore the swamp.");
    assert_eq!(w.state.current_level, crate::content::SURFACE);
}

/// A run on the overworld, the barrow out of sight, revealed by the dev action.
fn revealed() -> World {
    let mut w = run_of("world", Some(RevealWhen::Given));
    assert!(!w.perception().is_visible(BARROW));
    w.apply(&Action::Reveal("old_barrow".into()));
    w
}

#[test]
fn the_dev_reveal_marks_a_location_out_of_sight_on_the_map() {
    let w = revealed();
    assert_eq!(last(&w), "The Old Barrow is marked on your map (dev).");
    for layer in [Layer::Memory, Layer::Truth] {
        assert_eq!(glyph(&w, layer, BARROW), '>', "{}", layer.name());
    }
    let known = dump::layer_rows(&w, Layer::Locations);
    let line = format!("({}, {}) the Old Barrow", BARROW.x, BARROW.y);
    assert!(known.contains(&line), "{known:?}");
    let json = dump::json(&w, &[], false);
    let known = json["known_locations"].as_array().expect("locations");
    assert!(known.iter().any(|l| l["name"] == "the Old Barrow"));
}

#[test]
fn a_revealed_location_keeps_its_names_word_through_a_save() {
    let w = revealed();
    // The link keeps the name's lexicon word, not its English.
    let link = (w.state().current().stairs_at(BARROW)).expect("the revealed way in");
    let name = crate::content::place_word::hidden("overworld", "old_barrow");
    assert_eq!(link.name, Some(name.into()));
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    for w in [&w, &loaded] {
        let leads = crate::test_support::leads_to(w, BARROW);
        assert_eq!(leads.as_deref(), Some("the Old Barrow"));
    }
}

#[test]
fn a_second_reveal_and_one_of_nothing_change_nothing() {
    let mut w = revealed();
    refuses(
        &mut w,
        "reveal:old_barrow",
        "The Old Barrow is no secret any more.",
    );
    refuses(
        &mut w,
        "reveal:nowhere",
        "There is no hidden location `nowhere`.",
    );
}

#[test]
fn a_revealed_location_is_a_way_in_like_any_other() {
    let mut w = revealed();
    stand_and_look(&mut w, BARROW.step(Dir::N));
    w.apply(&Action::Move(Dir::S));
    assert_eq!(times_said(&w, "The way into the Old Barrow is here."), 1);
    w.apply(&Action::Descend);
    assert_eq!(w.state.current_level, "depths:1");
    assert_eq!(times_said(&w, "You enter the Old Barrow."), 1);
}

#[test]
fn a_reveal_before_the_overworld_is_made_waits_for_it() {
    // The showcase starts in the hall: the overworld is not made yet.
    let mut w = run_of("showcase", Some(RevealWhen::Given));
    assert!(!w.state.levels.contains_key("overworld"));
    w.apply(&Action::Reveal("old_barrow".into()));
    assert!(w.state.revealed.contains("old_barrow"));
    w.travel("overworld", None).expect("overworld");
    let level = w.state.current();
    let entrance = w
        .content()
        .terrain_id("dungeon_entrance")
        .expect("entrance");
    assert_eq!(level.terrain[BARROW], entrance);
    assert_eq!(level.terrain.remembered(BARROW), Some(entrance));
    assert!(level.hidden.is_empty());
    let link = level.stairs_at(BARROW).expect("a way in");
    assert_eq!(link.to.as_deref(), Some("depths:1"));
}

/// The hermit's quests, the rats done, with the player beside the hermit: the way to him.
fn at_the_hermit(when: RevealWhen) -> (World, Dir) {
    beside_the_hermit(run_of("showcase", Some(when)))
}

fn beside_the_hermit(mut w: World) -> (World, Dir) {
    w.state.quests =
        crate::test_support::quests(r#"{"records": {"rats": {"stage": "done", "completed": 1}}}"#);
    w.state.quests.rebuild(&w.content);
    let hermit = hermit_pos(&w);
    let player = w.state.player;
    let far = Pos::new(-50, -50);
    w.state.actors.get_mut(&player).expect("player").pos = far;
    let level = w.state.current_level.clone();
    let at = (w.free_cell_within(&level, hermit, 1, |_| true)).expect("room beside him");
    stand_and_look(&mut w, at);
    let toward = (Dir::ALL.into_iter()).find(|&d| at.step(d) == hermit);
    (w, toward.expect("beside him"))
}

/// Where the hermit stands.
fn hermit_pos(w: &World) -> Pos {
    let hermit = w.content().creature_id("hermit").expect("hermit");
    let of_kind = |a: &&Actor| a.creature == hermit;
    (w.state.actors.values())
        .find(of_kind)
        .expect("the hermit")
        .pos
}

fn ask(world: &mut World, dir: Dir, topic: &str) {
    world.apply(&Action::Ask {
        dir,
        topic: topic.into(),
    });
}

const MARKS: &str = "The old hermit marks the Old Barrow on your map.";

#[test]
fn a_quest_reveals_its_location_at_its_stage() {
    for when in [RevealWhen::Given, RevealWhen::Done] {
        let (mut w, toward) = at_the_hermit(when);
        let revealed = |w: &World| w.state.revealed.contains("old_barrow");
        ask(&mut w, toward, "quest-depths");
        assert_eq!(revealed(&w), when == RevealWhen::Given, "{when:?} given");
        w.travel("depths:3", None).expect("depths:3");
        w.travel("hub", None).expect("hub");
        let at = hermit_pos(&w);
        stand_and_look(&mut w, at.step(toward.opposite()));
        ask(&mut w, toward, "quest-depths");
        assert!(revealed(&w), "{when:?} done");
        // Marked once, after the hermit's words.
        let all = texts(&w);
        let marked: Vec<usize> = (all.iter().enumerate())
            .filter(|(_, m)| *m == MARKS)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(marked.len(), 1, "{when:?}: {all:?}");
        assert!(
            all[marked[0] - 1].starts_with("The old hermit says:"),
            "{all:?}"
        );
    }
}

#[test]
fn the_quest_log_says_where() {
    let (mut w, toward) = at_the_hermit(RevealWhen::Given);
    ask(&mut w, toward, "quest-depths");
    let log = crate::test_support::quest_log(&w);
    assert_eq!(
        log[0].objective,
        format!("The old hermit wants you to reach the Depths 3. {WHERE}")
    );
    // The offer and its `accept` line, then the mark.
    let said = texts(&w);
    let n = said.len();
    assert!(
        said[n - 2].ends_with(
            "The old way in opens in the Barrowdowns, out past the courtyard. Take your \
             lantern.\""
        ),
        "{said:?}"
    );
    assert_eq!(said[n - 1], MARKS);
}

#[test]
fn reveals_survive_a_save_and_replay_exactly() {
    let w = run_of("world", Some(RevealWhen::Given));
    let (w, _) = crate::test_support::replays_and_saves(w, "wait reveal:old_barrow wait");
    let content = w.content().clone();
    // A save naming a location this content does not have is refused.
    let mut state = w.state().clone();
    state.revealed.insert("nowhere".into());
    assert!(matches!(
        World::from_state(content, state),
        Err(WorldError::InconsistentState(_))
    ));
}

/// The Wildlands' file.
const WILDS: &str = "campaigns/showcase/levels/overworld.toml";

#[test]
fn a_bad_hidden_location_is_refused() {
    let hidden = |terrain: &str, id: &str, at: &str, to: &str| {
        let hidden = format!(
            r#"hidden = {{ id = "{id}", terrain = "{at}", to = "{to}", name = "The Barrow" }}"#
        );
        let entry = format!(r#""2" = {{ terrain = "{terrain}", {hidden} }}"#);
        overworld_with(&entry)
    };
    let way = "dungeon_entrance";
    refused_files(&[
        (
            WILDS,
            hidden("mountains", "barrow", way, "depths:1"),
            "only on walkable",
        ),
        (
            WILDS,
            hidden("swamp", "barrow", "swamp", "depths:1"),
            "is no way up or down",
        ),
        (
            WILDS,
            hidden("swamp", "barrow", "nothing", "depths:1"),
            "unknown terrain `nothing`",
        ),
        (
            WILDS,
            hidden("swamp", "barrow", way, "nowhere"),
            "unknown level `nowhere`",
        ),
        (
            WILDS,
            hidden("swamp", "bar:row", way, "depths:1"),
            "hidden location `bar:row`",
        ),
    ]);
}

#[test]
fn a_hand_made_level_may_hide_a_location_too() {
    let pit = "terrain = \"floor\", hidden = { id = \"pit\", terrain = \"stairs_down\", \
               to = \"hub\", name = \"The Pit\" }";
    let loaded = scene("####\n#@9#\n####").legend('9', pit).load();
    assert!(loaded.is_ok(), "{:?}", loaded.err());
}

#[test]
fn a_quest_reveals_only_a_location_the_overworld_hides() {
    let reveals = |location: &str| wilds(&format!("\nreveals = {{ location = \"{location}\" }}"));
    let refused = reveals("nowhere").refusal();
    assert!(
        refused.contains("no hidden location `nowhere`"),
        "{refused}"
    );
    assert!(reveals("old_barrow").load().is_ok());
}

#[test]
fn a_quest_reveals_every_location_of_its_list() {
    // A second hidden location on the plain north of the barrow, and the hermit's second quest
    // revealing both as it is given (`reveals` as a list).
    let second = r#""3" = { terrain = "plains", hidden = { id = "old_mound", terrain = "dungeon_entrance", to = "depths:1", name = "the Old Mound" } }"#;
    let overworld = overworld_with(&format!("{LEGEND}\n{second}"));
    let (head, rest) = overworld.split_once("map = '''\n").expect("a map");
    let (map, tail) = rest.split_once("'''").expect("the map ends");
    let mut rows: Vec<Vec<char>> = map.lines().map(|l| l.chars().collect()).collect();
    let (x, y) = (NEARBY.x as usize, NEARBY.y as usize);
    assert_eq!(rows[y][x], '.', "the mound lies on the plain");
    rows[y][x] = '3';
    let map: Vec<String> = rows.into_iter().map(String::from_iter).collect();
    let w = wilds("\nreveals = [{ location = \"old_barrow\" }, { location = \"old_mound\" }]")
        .file(
            "campaigns/showcase/levels/overworld.toml",
            &format!("{head}map = '''\n{}\n'''{tail}", map.join("\n")),
        )
        .world_of("showcase");
    let (mut w, toward) = beside_the_hermit(w);
    ask(&mut w, toward, "quest-depths");
    assert!(w.state.revealed.contains("old_barrow"));
    assert!(w.state.revealed.contains("old_mound"));
    let said = texts(&w);
    assert_eq!(
        said[said.len() - 2..],
        [
            MARKS.to_string(),
            "The old hermit marks the Old Mound on your map.".to_string()
        ]
    );
}
