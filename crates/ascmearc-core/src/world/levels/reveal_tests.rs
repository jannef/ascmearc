//! Hidden locations (#327): the legend's `hidden`, what the player
//! sees before (nothing: the plain terrain, in every view and dump) and after a reveal, the
//! reveal by a quest at each of its stages and by the dev action, a reveal before the overworld
//! is made, saves, replays, and the content checks. The fixture is the built-in content with a
//! hidden barrow in the Wildlands' Mirefen leading into the Depths, revealed by the hermit's
//! second quest.

use crate::action::parse_actions;
use crate::content::{ContentFiles, RevealWhen};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::test_support::{builtin, last_text as last, run as act, texts};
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

/// The built-in content with the barrow hidden in the Wildlands and the hermit's `depths`
/// quest revealing it `when` (none: it reveals nothing).
fn files(when: Option<RevealWhen>) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert(
        "campaigns/showcase/levels/overworld.toml",
        &overworld_with(LEGEND),
    );
    let when = when.map(RevealWhen::id);
    if let Some(when) = when {
        let reveals = format!(
            "target = \"depths:3\"\nreveals = {{ location = \"old_barrow\", when = \"{when}\" }}\n\
             where = \"{WHERE}\""
        );
        files.insert(
            "campaigns/showcase/data/quests/showcase.toml",
            &QUESTS.replacen("target = \"depths:3\"", &reveals, 1),
        );
    }
    files
}

fn content(when: Option<RevealWhen>) -> Arc<Content> {
    Arc::new(Content::load(&files(when)).expect("content"))
}

/// A run of `scenario` on the fixture content.
fn run_of(scenario: &str, when: Option<RevealWhen>) -> World {
    World::new(content(when), scenario, None).expect("run")
}

/// A run on the overworld, standing in sight of the barrow.
fn beside_the_barrow() -> World {
    let mut w = run_of("world", Some(RevealWhen::Given));
    put_player(&mut w, NEARBY);
    assert!(
        w.perception().is_visible(BARROW),
        "the barrow's cell is in sight"
    );
    w
}

fn put_player(world: &mut World, at: Pos) {
    let id = world.state.player;
    world.state.actors.get_mut(&id).expect("player").pos = at;
    world.perceive(&mut Vec::new());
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
    let mut w = beside_the_barrow();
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
    // Stepping onto it is a step into the swamp, and `>` explores the swamp's local area.
    put_player(&mut w, BARROW.step(Dir::N));
    w.apply(&Action::Move(Dir::S));
    assert_eq!(w.player_pos(), BARROW);
    assert!(
        !texts(&w).iter().any(|m| m.contains("way into")),
        "{:?}",
        texts(&w)
    );
    w.apply(&Action::Descend);
    assert_eq!(last(&w), "You explore the swamp.");
    assert_eq!(w.state.current_level, "local:50,43");
}

#[test]
fn the_dev_reveal_marks_it_and_it_leads_on() {
    let mut w = run_of("world", Some(RevealWhen::Given));
    let before = w.state_hash();
    // Far away: the overworld's memory gets the entrance though it is not in sight.
    assert!(!w.perception().is_visible(BARROW));
    w.apply(&Action::Reveal("old_barrow".into()));
    assert_eq!(last(&w), "The Old Barrow is marked on your map (dev).");
    assert_ne!(w.state_hash(), before);
    assert_eq!(glyph(&w, Layer::Memory, BARROW), '>');
    assert_eq!(glyph(&w, Layer::Truth, BARROW), '>');
    assert_eq!(
        crate::test_support::leads_to(&w, BARROW).as_deref(),
        Some("the Old Barrow")
    );
    let known = dump::layer_rows(&w, Layer::Locations);
    assert!(
        known.contains(&"(50, 43) the Old Barrow".to_string()),
        "{known:?}"
    );
    let json = dump::json(&w, &[], false);
    let names: Vec<&str> = (json["known_locations"]
        .as_array()
        .expect("locations")
        .iter())
    .filter_map(|l| l["name"].as_str())
    .collect();
    assert!(names.contains(&"the Old Barrow"), "{names:?}");
    // The link keeps the name's lexicon word, not its English, and reads the same after a save
    // and load.
    let link = (w.state().current().stairs_at(BARROW)).expect("the revealed way in");
    let name = crate::content::place_word::hidden("overworld", "old_barrow");
    assert_eq!(link.name, Some(name.into()));
    let loaded = crate::save::decode(&crate::save::encode(&w), w.content().clone()).expect("loads");
    assert_eq!(
        crate::test_support::leads_to(&loaded, BARROW).as_deref(),
        Some("the Old Barrow")
    );
    // A second reveal changes nothing (but what the player is told); an unknown id is refused.
    let quiet = |w: &World| {
        let mut state = w.state().clone();
        state.messages = Default::default();
        state
    };
    let before = quiet(&w);
    w.apply(&Action::Reveal("old_barrow".into()));
    assert_eq!(last(&w), "The Old Barrow is no secret any more.");
    w.apply(&Action::Reveal("nowhere".into()));
    assert_eq!(last(&w), "There is no hidden location `nowhere`.");
    assert_eq!(quiet(&w), before);
    // Walking there, it is the way in, and `>` enters the Depths.
    put_player(&mut w, BARROW.step(Dir::N));
    w.apply(&Action::Move(Dir::S));
    assert!(texts(&w).contains(&"The way into the Old Barrow is here.".to_string()));
    w.apply(&Action::Descend);
    assert_eq!(w.state.current_level, "depths:1");
    assert!(
        texts(&w).contains(&"You enter the Old Barrow.".to_string()),
        "{:?}",
        texts(&w)
    );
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
    let mut w = run_of("showcase", Some(when));
    w.state.quests =
        serde_json::from_str(r#"{"records": {"rats": {"stage": "done", "completed": 1}}}"#)
            .expect("quests");
    let hermit = w.content().creature_id("hermit").expect("hermit");
    let at = (w.state.actors.values())
        .find(|a| a.creature == hermit)
        .expect("the hermit")
        .pos;
    let level = w.state.current_level.clone();
    let player = w.state.player;
    let d = (Dir::ALL.into_iter())
        .find(|&d| {
            let p = at.step(d);
            w.state.current().is_walkable(&w.content, p)
                && (w.state.actor_at(&level, p)).is_none_or(|a| a.id == player)
        })
        .expect("room beside him");
    put_player(&mut w, at.step(d));
    (w, d.opposite())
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
        let (mut w, toward) = {
            let hermit = w.content().creature_id("hermit").expect("hermit");
            let at = (w.state.actors.values())
                .find(|a| a.creature == hermit)
                .expect("the hermit")
                .pos;
            put_player(&mut w, at.step(toward.opposite()));
            (w, toward)
        };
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
    let mut w = run_of("world", Some(RevealWhen::Given));
    let mut replay = Replay::new(&w);
    for action in parse_actions("wait reveal:old_barrow wait").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let content = w.content().clone();
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    // A save naming a location this content does not have is refused.
    let mut state = w.state().clone();
    state.revealed.insert("nowhere".into());
    assert!(matches!(
        World::from_state(content, state),
        Err(WorldError::InconsistentState(_))
    ));
}

#[test]
fn a_run_without_reveals_keeps_its_state_as_before() {
    // The hidden location lies in the overworld's state (it is ground truth), but nothing about
    // reveals is saved until one happens.
    let mut w = run_of("world", None);
    act(&mut w, "wait move:N");
    let json = serde_json::to_string(w.state()).expect("json");
    assert!(!json.contains("\"revealed\""));
    // The built-in Wildlands hide nothing.
    let builtin = World::new(builtin(), "world", None).expect("run");
    let json = serde_json::to_string(builtin.state()).expect("json");
    assert!(!json.contains("\"hidden\""));
}

/// The content error loading `files` gives.
fn error(files: &ContentFiles) -> String {
    Content::load(files).expect_err("refused").to_string()
}

#[test]
fn content_checks_hidden_locations_and_reveals() {
    let with = |legend: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(
            "campaigns/showcase/levels/overworld.toml",
            &overworld_with(legend),
        );
        files
    };
    let hidden = |terrain: &str, at: &str, to: &str| {
        format!(
            r#""2" = {{ terrain = "{terrain}", hidden = {{ id = "barrow", terrain = "{at}", to = "{to}", name = "The Barrow" }} }}"#
        )
    };
    for (legend, says) in [
        (
            hidden("mountains", "dungeon_entrance", "depths:1"),
            "only on walkable",
        ),
        (hidden("swamp", "swamp", "depths:1"), "is no way up or down"),
        (
            hidden("swamp", "nothing", "depths:1"),
            "unknown terrain `nothing`",
        ),
        (
            hidden("swamp", "dungeon_entrance", "nowhere"),
            "unknown level `nowhere`",
        ),
        (
            hidden("swamp", "dungeon_entrance", "depths:1").replace("barrow\"", "bar:row\""),
            "hidden location `bar:row`",
        ),
    ] {
        let message = error(&with(&legend));
        assert!(message.contains(says), "{legend}: {message}");
    }
    // A hand-made level may hide one too (Gimmwīc's crystal portal, #1446).
    let mut files = ContentFiles::builtin();
    let arena = include_str!("../../../../../assets/campaigns/showcase/levels/arena.toml")
        .replacen(
            "[legend]\n",
            "[legend]\n\"9\" = { terrain = \"floor\", hidden = { id = \"pit\", terrain = \
         \"stairs_down\", to = \"hub\", name = \"The Pit\" } }\n",
            1,
        );
    let arena = arena.replacen("map = '''\n#", "map = '''\n9", 1);
    files.insert("campaigns/showcase/levels/arena.toml", &arena);
    Content::load(&files).expect("a hidden location on a hand-made level");
    // A quest reveals a location the overworld hides.
    let mut files = files_with_quest_reveal("nowhere");
    assert!(
        error(&files).contains("no hidden location `nowhere`"),
        "{}",
        error(&files)
    );
    files = files_with_quest_reveal("old_barrow");
    assert!(Content::load(&files).is_ok());
}

/// The fixture with the hermit's `depths` quest revealing `location`.
fn files_with_quest_reveal(location: &str) -> ContentFiles {
    let mut files = files(None);
    let reveals = format!("target = \"depths:3\"\nreveals = {{ location = \"{location}\" }}");
    files.insert(
        "campaigns/showcase/data/quests/showcase.toml",
        &QUESTS.replacen("target = \"depths:3\"", &reveals, 1),
    );
    files
}

#[test]
fn a_quest_reveals_every_location_of_its_list() {
    // A second hidden location on the plain north of the barrow, and the hermit's second quest
    // revealing both as it is given (#1785: `reveals` as a list).
    let second = r#""3" = { terrain = "plains", hidden = { id = "old_mound", terrain = "dungeon_entrance", to = "depths:1", name = "the Old Mound" } }"#;
    let overworld = overworld_with(&format!("{LEGEND}\n{second}"));
    let (head, rest) = overworld.split_once("map = '''\n").expect("a map");
    let (map, tail) = rest.split_once("'''").expect("the map ends");
    let mut rows: Vec<Vec<char>> = map.lines().map(|l| l.chars().collect()).collect();
    let (x, y) = (NEARBY.x as usize, NEARBY.y as usize);
    assert_eq!(rows[y][x], '.', "the mound lies on the plain");
    rows[y][x] = '3';
    let map: Vec<String> = rows.into_iter().map(String::from_iter).collect();
    let mut files = ContentFiles::builtin();
    files.insert(
        "campaigns/showcase/levels/overworld.toml",
        &format!("{head}map = '''\n{}\n'''{tail}", map.join("\n")),
    );
    let reveals = "target = \"depths:3\"\nreveals = [{ location = \"old_barrow\" }, \
                   { location = \"old_mound\" }]";
    files.insert(
        "campaigns/showcase/data/quests/showcase.toml",
        &QUESTS.replacen("target = \"depths:3\"", reveals, 1),
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let mut w = World::new(content, "showcase", None).expect("run");
    w.state.quests =
        serde_json::from_str(r#"{"records": {"rats": {"stage": "done", "completed": 1}}}"#)
            .expect("quests");
    let hermit = w.content().creature_id("hermit").expect("hermit");
    let at = (w.state.actors.values())
        .find(|a| a.creature == hermit)
        .expect("the hermit")
        .pos;
    let level = w.state.current_level.clone();
    let player = w.state.player;
    let d = (Dir::ALL.into_iter())
        .find(|&d| {
            let p = at.step(d);
            w.state.current().is_walkable(&w.content, p)
                && (w.state.actor_at(&level, p)).is_none_or(|a| a.id == player)
        })
        .expect("room beside him");
    put_player(&mut w, at.step(d));
    ask(&mut w, d.opposite(), "quest-depths");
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
