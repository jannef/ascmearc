//! Mining (#1389, `world/crafting/mine.rs`): only the trained break anything out of a
//! wall they dig through, on a dungeon branch's floor; what comes out is drawn by rarity at the
//! floor's danger, mithril and adamantium only deeper than any bounded branch goes; a branch's
//! `ores` leaves out the others; Smelt makes the ore's ingot at an anvil; replays verify.

use super::rigged::{natural_for, rig_recipe};
use crate::action::parse_actions;
use crate::combat::roll_natural;
use crate::content::MaterialId;
use crate::content::{ContentFiles, Mined};
use crate::geom::Dir;
use crate::magic::loot::pick_weighted;
use crate::object::Stack;
use crate::replay::Replay;
use crate::skills::{SkillId, Trained};
use crate::test_support::{builtin, rig};
use crate::world::*;

/// The built-in content with a one-floor branch `mine` of `generator` at danger `danger`, its
/// `ores` line if given, nothing living there, and every band of `data/mining.toml` certain to be
/// tried (so a test sees the check and the table, not the chance); a dwarf warrior starts on its
/// floor with a pick-axe in the pack.
fn content(generator: &str, danger: u8, ores: &str) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    let branch = format!(
        "\n[[dungeon]]\nid = \"mine\"\nname = \"Mine\"\ndepth = 1\n[dungeon.level]\n\
         generator = {{ kind = \"{generator}\" }}\nsize = [60, 30]\n{ores}\ndanger = {danger}\npopulation = [\"rat\"]\n\
         population_count = 0\n"
    );
    let dungeons = format!(
        "{}{branch}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    let mining = include_str!("../../../../../assets/data/mining.toml")
        .replace("chance = 5\n", "chance = 100\n")
        .replace("chance = 20\n", "chance = 100\n")
        .replace("chance = 40\n", "chance = 100\n");
    files.insert("data/mining.toml", &mining);
    files.insert(
        "scenarios/mine.toml",
        "name = \"Mine\"\nstart_level = \"mine:1\"\ncarry = [\"pick_axe\"]\n\
         character = { race = \"dwarf\", gender = \"male\", class = \"warrior\" }\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
}

fn skill(w: &World, id: &str) -> SkillId {
    w.content.skill_id(id).expect(id)
}

/// The player trained in `id` at `value` (`None`: untrained).
fn train(w: &mut World, id: &str, value: Option<u16>) {
    let id = skill(w, id);
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
    if let Some(value) = value {
        all.push((
            id,
            Trained {
                value: u8::try_from(value).unwrap_or(u8::MAX),
                marks: 0,
            },
        ));
    }
    *skills = all.into_iter().collect();
    drop(edit);
}

fn wall(w: &World) -> crate::content::TerrainId {
    w.content.terrain_id("wall").expect("wall")
}

/// The wall north of the player.
fn north(w: &World) -> Pos {
    w.player_pos().step(Dir::N)
}

/// Rigs the strike of the next [`World::mine`] of `wall` on the player's floor, whose branch
/// allows `ores` (`None`: every ore): its check to come to `margin`, and its pick of the table
/// at the floor's danger to fall on the first row `wanted` (a vein picks nothing).
fn rig_strike(
    w: &mut World,
    wall: crate::content::TerrainId,
    ores: Option<&[MaterialId]>,
    margin: i32,
    wanted: impl Fn(&Mined) -> bool,
) {
    let content = w.content.clone();
    let rules = content.mining().expect("mining.toml");
    let hardness = content.terrain(wall).breaks.expect("it breaks").hardness;
    let band = *rules.band(hardness).expect("a band");
    let natural = natural_for(
        margin,
        w.craft_check(rules.stat, rules.skill),
        band.difficulty,
    );
    let vein = rules.vein_of(wall).is_some();
    let danger = content.floor_danger(&w.state.current_level, w.player_level());
    let table = rules.at(danger, ores);
    let row = (table.iter())
        .map(|&(i, _)| i)
        .find(|&i| wanted(&rules.finds[i].what))
        .expect("a row of the table");
    rig(w, "mine/player", |r| {
        (vein || r.chance(u32::from(band.chance)))
            && roll_natural(r) == natural
            && (vein || pick_weighted(r, &table) == Some(&row))
    });
}

/// An ore row of metal `id`.
fn ore_of(w: &World, id: &str) -> impl Fn(&Mined) -> bool + use<> {
    let metal = w.content.material_id(id).expect(id);
    move |what| *what == Mined::Ore(metal)
}

/// What lies on `at` now.
fn found(w: &World, at: Pos) -> Vec<Stack> {
    w.ground_truth().0.objects_at(at).to_vec()
}

/// The metal of an ore stack.
fn metal(w: &World, s: &Stack) -> String {
    let rules = w.content.mining().expect("mining.toml");
    assert_eq!(s.object, rules.ore);
    let m = s.parts(&w.content)[0].material;
    w.content.material(m).id.clone()
}

/// The mine of danger 5, every ore allowed, the player trained in Mining at `skill` (`None`:
/// untrained).
fn shallow(skill: Option<u16>) -> World {
    let mut w = World::new(content("rooms", 5, ""), "mine", Some(1)).expect("world");
    train(&mut w, "mining", skill);
    w
}

/// Untrained, a check that would be made breaks nothing out, and nothing is said.
#[test]
fn the_untrained_break_nothing_out_and_nothing_is_said() {
    let mut w = shallow(Some(10));
    let (at, wall) = (north(&w), wall(&w));
    let iron = ore_of(&w, "iron");
    rig_strike(&mut w, wall, None, 0, iron);
    train(&mut w, "mining", None);
    let said = w.messages().len();
    w.mine(at, wall);
    assert!(found(&w, at).is_empty());
    assert_eq!(w.messages().len(), said, "nothing is said");
}

/// Trained, a check made breaks out the row the draw picks, and says so.
#[test]
fn the_trained_break_out_what_the_draw_picks() {
    let mut w = shallow(Some(10));
    let (at, wall) = (north(&w), wall(&w));
    let iron = ore_of(&w, "iron");
    rig_strike(&mut w, wall, None, 0, iron);
    w.mine(at, wall);
    let found = found(&w, at);
    assert_eq!(found.len(), 1);
    assert_eq!((metal(&w, &found[0]), found[0].count), ("iron".into(), 1));
    let line = w.messages().iter().last().expect("a line").text.clone();
    assert_eq!(line, "You break out a lump of iron ore.");
}

/// Failed, nothing, and nothing is said: the player never knew there was a chance.
#[test]
fn a_failed_check_breaks_nothing_out_and_says_nothing() {
    let mut w = shallow(Some(10));
    let (at, wall) = (north(&w), wall(&w));
    let iron = ore_of(&w, "iron");
    rig_strike(&mut w, wall, None, -1, iron);
    let said = w.messages().len();
    w.mine(at, wall);
    assert!(found(&w, at).is_empty());
    assert_eq!(w.messages().len(), said, "nothing is said");
}

/// One lump more for each `more_every` of the margin, at most `most`.
#[test]
fn bigger_margins_break_out_more_lumps_up_to_the_most() {
    let rules = builtin().mining().expect("mining").clone();
    assert_eq!((rules.more_every, rules.most), (6, 3));
    for (margin, lumps) in [(5, 1), (6, 2), (11, 2), (12, 3), (13, 3)] {
        let mut w = shallow(Some(200));
        let (at, wall) = (north(&w), wall(&w));
        let iron = ore_of(&w, "iron");
        rig_strike(&mut w, wall, None, margin, iron);
        w.mine(at, wall);
        assert_eq!(found(&w, at)[0].count, lumps, "margin {margin}");
    }
}

#[test]
fn a_hand_made_level_gives_nothing() {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/cellar.toml",
        "name = \"Cellar\"\nmap = '''\n#####\n#.@.#\n#####\n'''\n[legend]\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
    );
    files.insert(
        "scenarios/cellar.toml",
        "name = \"Cellar\"\nstart_level = \"cellar\"\n\
         character = { race = \"dwarf\", gender = \"male\", class = \"warrior\" }\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let mut w = World::new(content, "cellar", None).expect("world");
    train(&mut w, "mining", Some(200));
    // No draw is made off a branch: one strike says it.
    let (at, wall) = (north(&w), wall(&w));
    w.mine(at, wall);
    assert!(found(&w, at).is_empty());
}

/// A branch's `ores` leaves the other ores out of its table; stone still comes out: the list is
/// of ores only.
#[test]
fn a_branch_s_ores_leave_out_the_others() {
    let content = builtin();
    let rules = content.mining().expect("mining");
    let copper = content.material_id("copper").expect("copper");
    let table = rules.at(5, Some(&[copper]));
    let ores: Vec<_> = (table.iter())
        .filter_map(|&(i, _)| match rules.finds[i].what {
            Mined::Ore(m) => Some(m),
            _ => None,
        })
        .collect();
    assert_eq!(ores, [copper]);
    assert!(
        (table.iter()).any(|&(i, _)| matches!(rules.finds[i].what, Mined::Piece(_))),
        "stone"
    );
}

/// The table holds mithril and adamantium only from their danger on.
#[test]
fn mithril_and_adamantium_are_drawn_only_from_their_danger() {
    let content = builtin();
    let rules = content.mining().expect("mining");
    let holds = |danger: u32, id: &str| {
        let m = content.material_id(id).expect(id);
        (rules.at(danger, None).iter()).any(|&(i, _)| rules.finds[i].what == Mined::Ore(m))
    };
    assert!(!holds(59, "mithril") && holds(60, "mithril"));
    assert!(!holds(79, "adamantium") && holds(80, "adamantium"));
}

/// Deep, a check made on a branch of mithril breaks out mithril, named by its metal.
#[test]
fn deep_rock_gives_mithril_ore_named_by_its_metal() {
    let content = content("rooms", 90, "ores = [\"mithril\", \"adamantium\"]");
    let mut w = World::new(content, "mine", Some(3)).expect("world");
    train(&mut w, "mining", Some(10));
    let (at, wall) = (north(&w), wall(&w));
    let ores = ["mithril", "adamantium"].map(|m| w.content.material_id(m).expect(m));
    let mithril = ore_of(&w, "mithril");
    rig_strike(&mut w, wall, Some(&ores), 0, mithril);
    w.mine(at, wall);
    let found = found(&w, at);
    assert_eq!(found[0].describe(&w.content), "a lump of mithril ore");
}

#[test]
fn mithril_and_adamantium_lie_deeper_than_any_bounded_branch() {
    let content = builtin();
    let rules = content.mining().expect("mining.toml");
    let first = |name: &str| {
        let m = content.material_id(name).expect(name);
        rules
            .finds
            .iter()
            .find(|f| f.what == Mined::Ore(m))
            .expect(name)
            .danger
    };
    let (mithril, adamantium) = (first("mithril"), first("adamantium"));
    assert_eq!((mithril, adamantium), (60, 80));
    for def in content.dungeons() {
        if def.endless.is_some() {
            continue;
        }
        for depth in 1..=def.depth {
            let id = match def.portal {
                Some(_) => format!("{}@1:{depth}", def.id),
                None => format!("{}:{depth}", def.id),
            };
            let danger = content.floor_danger(&id, crate::content::MAX_LEVEL);
            assert!(danger < mithril, "{id}: {danger}");
        }
    }
    // Grundlēas reaches them.
    assert!(content.floor_danger("grundleas:80", 1) >= adamantium);
    // Every branch's ores are ores of the table.
    let names: Vec<_> = rules
        .ores()
        .map(|m| content.material(m).id.clone())
        .collect();
    for def in content.dungeons() {
        for m in def.plans().flat_map(|p| p.ores.iter().flatten()) {
            assert!(names.contains(m), "{}: {m}", def.id);
        }
    }
}

#[test]
fn bad_files_are_refused() {
    let text = include_str!("../../../../../assets/data/mining.toml");
    for (from, to, says) in [
        ("skill = \"mining\"", "skill = \"digging\"", "unknown skill"),
        ("stat = \"strength\"", "stat = \"luck\"", "unknown stat"),
        ("ore = \"iron\"", "ore = \"oak\"", "unknown material"),
        ("ore = \"iron\"", "ore = \"oak\"", "unknown material"),
        ("ore = \"iron\"", "ore = \"ruby\"", "no ore"),
        ("ore = \"copper\"", "ore = \"iron\"", "twice"),
        ("rarity = 40", "rarity = 0", "`rarity`"),
        ("more_every = 6", "more_every = 0", "`more_every`"),
        ("most = 3", "most = 0", "`most`"),
        ("hardness = 400", "hardness = 0", "rise"),
        ("chance = 20", "chance = 101", "above 100"),
        ("gem = true", "gem = true\nore = \"tin\"", "exactly one"),
        (
            "gem = true",
            "gem = true\nvein = { fg = \"#ffffff\", size = [1, 2] }",
            "only an ore",
        ),
        ("size = [4, 10]", "size = [0, 10]", "vein `size`"),
        ("size = [4, 10]", "size = [5, 4]", "vein `size`"),
        ("count = [1, 3]", "count = [0, 3]", "`count`"),
        ("wall = \"wall\"", "wall = \"floor\"", "no wall that breaks"),
        ("wall = \"wall\"", "wall = \"stonework\"", "unknown terrain"),
        (
            "[veins]\nchance = 20",
            "[veins]\nchance = 101",
            "`chance` above 100",
        ),
    ] {
        let bad = text.replacen(from, to, 1);
        assert_ne!(bad, text, "{from}");
        let mut files = ContentFiles::builtin();
        files.insert("data/mining.toml", &bad);
        let error = Content::load(&files).expect_err(from).to_string();
        assert!(error.contains(says), "{from}: {error}");
    }
    // A vein without the `[veins]` table.
    let bad = text.replacen(
        "[veins]\nchance = 20\ncount = [1, 3]\nwall = \"wall\"\n",
        "",
        1,
    );
    assert_ne!(bad, text);
    let mut files = ContentFiles::builtin();
    files.insert("data/mining.toml", &bad);
    let error = Content::load(&files).expect_err("veins").to_string();
    assert!(error.contains("needs a `[veins]` table"), "{error}");
    // A branch naming an ore the table has no row for.
    let mut files = ContentFiles::builtin();
    let dungeons = format!(
        "{}\n[[dungeon]]\nid = \"bad\"\ndepth = 1\n[dungeon.level]\ngenerator = {{ kind = \"rooms\" }}\nsize = [40, 20]\n\
         ores = [\"steel\"]\ndanger = 1\npopulation = [\"rat\"]\n",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    let error = Content::load(&files).expect_err("steel").to_string();
    assert!(error.contains("no ore row"), "{error}");
}

/// A vein of copper looks like the wall it is cut from, in its own colour.
#[test]
fn a_vein_is_its_wall_in_its_own_colour() {
    let content = content("rooms", 5, "ores = [\"iron\"]");
    let copper = content.terrain_id("vein_copper").expect("a copper vein");
    let def = content.terrain(copper);
    assert_eq!(def.name, "vein of copper ore");
    let wall = content.terrain(content.terrain_id("wall").expect("wall"));
    assert_eq!(
        (def.glyph, def.bg, def.breaks),
        (wall.glyph, wall.bg, wall.breaks)
    );
    assert_ne!(def.fg, wall.fg);
}

/// The mine whose rock holds only iron, the player trained in Mining at `skill` (`None`:
/// untrained), and the copper vein's terrain.
fn veined(skill: Option<u16>) -> (World, crate::content::TerrainId) {
    let content = content("rooms", 5, "ores = [\"iron\"]");
    let copper = content.terrain_id("vein_copper").expect("a copper vein");
    let mut w = World::new(content, "mine", Some(1)).expect("world");
    train(&mut w, "mining", skill);
    (w, copper)
}

#[test]
fn a_vein_gives_the_untrained_nothing() {
    let (mut w, copper) = veined(None);
    let at = north(&w);
    w.mine(at, copper);
    assert!(found(&w, at).is_empty());
}

/// Trained at the least, a vein gives its ore on a failed check too: one lump (copper, though
/// the branch's own rock holds only iron: the vein says what it is).
#[test]
fn a_vein_gives_one_lump_of_its_ore_on_a_failed_check() {
    let (mut w, copper) = veined(Some(1));
    let at = north(&w);
    rig_strike(&mut w, copper, None, -1, |_| true);
    w.mine(at, copper);
    let found = found(&w, at);
    assert_eq!(found.len(), 1);
    assert_eq!((metal(&w, &found[0]), found[0].count), ("copper".into(), 1));
    let line = w.messages().iter().last().expect("a line").text.clone();
    assert!(line.contains("copper ore"), "{line}");
}

/// A check made sets a vein's count as the margin sets any find's.
#[test]
fn a_vein_gives_more_lumps_by_the_margin() {
    let (mut w, copper) = veined(Some(1));
    let at = north(&w);
    rig_strike(&mut w, copper, None, 6, |_| true);
    w.mine(at, copper);
    assert_eq!(found(&w, at)[0].count, 2);
}

/// A mountain of the `walk` scenario's surface is a rock chunk (docs/design/continuous-world.md
/// §9.2): a vein dug through there gives its ore as on a branch's floor, the rock's ore unlimited.
#[test]
fn a_vein_in_a_mountain_gives_its_ore() {
    let mut w = crate::test_support::world("walk");
    let (mountain, hills) = (
        crate::chunk::Chunk::new(52, 4),
        crate::chunk::Chunk::new(52, 5),
    );
    let middle = |c: crate::chunk::Chunk| Pos::new(c.origin().x + 60, c.origin().y + 60);
    crate::test_support::stand_at(&mut w, middle(hills));
    w.refocus();
    train(&mut w, "mining", Some(1));
    let copper = w.content.terrain_id("vein_copper").expect("a copper vein");
    let at = middle(mountain);
    assert_eq!(w.place_at(at), "rock");
    w.mine(at, copper);
    let found = found(&w, at);
    assert_eq!(found.len(), 1);
    assert_eq!(metal(&w, &found[0]), "copper");
}

/// A forge room with an anvil north of the player, a dwarf craftsperson carrying `ore`.
fn forge(seed: u64) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_forge.toml",
        "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n#####\n#.A.#\n#.@.#\n\
         #####\n'''\n[legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"A\" = \"anvil\"\n",
    );
    files.insert(
        "scenarios/test_forge.toml",
        "name = \"T\"\nstart_level = \"test_forge\"\n\
         character = { race = \"dwarf\", gender = \"female\", class = \"craftsperson\" }\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let mut w = World::new(content.clone(), "test_forge", Some(seed)).expect("world");
    w.edit_player().inventory.set_stacks(Vec::new(), &content);
    w
}

fn copper_ore(w: &World, count: u32) -> Stack {
    let rules = w.content.mining().expect("mining");
    let copper = w.content.material_id("copper").expect("copper");
    super::mine::ore(&w.content, rules, copper, count)
}

/// The ore says its metal in every language, its own (iron) too, though in English its name
/// says it already.
#[test]
fn the_ore_says_its_metal_iron_too() {
    let w = forge(1);
    let rules = w.content.mining().expect("mining");
    let iron = w.content.material_id("iron").expect("iron");
    let iron = super::mine::ore(&w.content, rules, iron, 1);
    let copper = copper_ore(&w, 1);
    assert_eq!(iron.describe(&w.content), "a lump of iron ore");
    let fi = w.content.shown_language("fi").expect("fi");
    let said = |s: &Stack| fi.phrase(&s.made_phrase(&w.content), "nom", w.content.lexicon());
    assert_eq!(said(&iron), "rautamalmikimpale");
    assert_eq!(said(&copper), "kuparimalmikimpale");
}

/// A smelt made at its check's edge makes the ore's ingot from one lump.
#[test]
fn smelt_makes_the_ore_s_ingot_at_an_anvil() {
    let mut w = forge(1);
    let content = w.content.clone();
    train(&mut w, "metalcraft", Some(1));
    let scores = crate::stats::PerStat::splat(10);
    w.edit_player().stats = crate::stats::Stats::new(scores, scores);
    let ore = copper_ore(&w, 2);
    assert_eq!(ore.describe(&w.content), "2 lumps of copper ore");
    w.edit_player().inventory.push(ore, &content);
    rig_recipe(&mut w, "smelt", &[Some(0)], 0);
    for action in parse_actions("craft:smelt:a").expect("parse") {
        w.apply(&action);
    }
    let inv = w.state.player().inventory.clone();
    assert_eq!(inv[0].count, 1, "one lump smelted");
    assert_eq!(inv[1].describe(&w.content), "a copper ingot");
}

/// Smelt is not listed for one untrained in Metalcraft (not `anyone`).
#[test]
fn smelt_is_not_listed_for_the_untrained() {
    let mut w = forge(1);
    train(&mut w, "metalcraft", None);
    let smelt = w.content.recipes().id("smelt").expect("smelt");
    let rows = super::craft::recipe_rows(
        &w.content,
        w.lore(),
        w.state.current(),
        w.state.player(),
        None,
        w.content.recipe(smelt).skill,
    );
    assert!(rows.iter().all(|r| r.id != smelt));
}

fn run_actions(w: &mut World, text: &str) {
    for action in parse_actions(text).expect("parse") {
        w.apply(&action);
    }
}

/// The first floor cell of the player's level (row by row) beside a wall that breaks, and the
/// way to that wall.
fn beside_a_wall(w: &World) -> (Pos, Dir) {
    let level = w.state.current();
    let (floor, wall) = (w.content.terrain_id("floor"), w.content.terrain_id("wall"));
    (0..level.height())
        .flat_map(|y| (0..level.width()).map(move |x| Pos::new(x, y)))
        .filter(|&p| level.terrain_at(p) == floor)
        .find_map(|p| {
            [Dir::N, Dir::E, Dir::S, Dir::W].into_iter().find_map(|d| {
                let q = p.step(d);
                (level.breaks_at(&w.content, q) && level.terrain_at(q) == wall).then_some((p, d))
            })
        })
        .expect("a floor cell beside a wall")
}

/// Digging through a wall hands it to mining: the wall crumbles, then the find is broken out.
#[test]
fn digging_through_breaks_ore_out() {
    let mut w = World::new(content("caves", 5, ""), "mine", Some(1)).expect("world");
    run_actions(&mut w, "equip:tool:a");
    let (at, dir) = beside_a_wall(&w);
    crate::test_support::stand_at(&mut w, at);
    let wall = at.step(dir);
    let dig = format!("dig:{dir}");
    crate::test_support::rig_trial(
        &mut w,
        |w| run_actions(w, &dig),
        |w, ()| !found(w, wall).is_empty(),
    );
    run_actions(&mut w, &dig);
    let lines: Vec<String> = w.messages().iter().map(|m| m.text.clone()).collect();
    let crumbles = (lines.iter())
        .position(|l| l.contains("crumbles"))
        .expect("crumbled");
    assert!(
        lines[crumbles + 1].starts_with("You break out "),
        "{lines:?}"
    );
}

#[test]
fn digging_through_replays() {
    let content = content("caves", 5, "");
    let mut recorded = World::new(content.clone(), "mine", Some(1)).expect("world");
    let (at, dir) = beside_a_wall(&recorded);
    let mut replay = Replay::new(&recorded);
    for action in
        parse_actions(&format!("equip:tool:a goto:{},{} dig:{dir}", at.x, at.y)).expect("parse")
    {
        recorded.apply(&action);
        replay.push(&action, &recorded);
    }
    assert!(
        (recorded.messages().iter()).any(|m| m.text.contains("crumbles")),
        "dug through"
    );
    let replay = Replay::from_json(&replay.to_json()).expect("parses");
    let played = replay.run(content).expect("replay verifies");
    assert_eq!(played.state(), recorded.state());
}
