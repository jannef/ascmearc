use super::table::tests::in_builtin;
use super::*;
use crate::geom::{Dir, Pos};
use crate::test_support::{builtin, refused, refused_by, refused_files, scene};

/// The level (`kind`: a `vault`) `text` writes, read alone by the built-in content.
pub(super) fn read_level(kind: &str, text: &str) -> Result<LevelTemplate, ContentError> {
    let (files, content) = (ContentFiles::builtin(), builtin());
    in_builtin(|| {
        let legend = files.get("data/legend.toml").expect("the legend");
        let legend: LegendFile = toml::from_str(legend).expect("parses");
        let legend = (legend.legend.into_iter())
            .map(|(key, entry)| (legend_char("", &key).expect("one character"), entry))
            .collect();
        level::parse_level("test.toml", kind, "test", text, &content, &legend, [1, 1])
    })
    .map(|(level, _)| level)
}

/// [`read_level`] of `map` with `legend` and what follows it.
pub(super) fn mapped(map: &str, legend: &str) -> Result<LevelTemplate, ContentError> {
    let text = format!("name = \"Test\"\nmap = '''\n{map}'''\n[legend]\n{legend}\n");
    read_level("level", &text)
}

/// The vault of `kind` with `map`, read alone.
fn vault(kind: &str, map: &str) -> Result<Vault, String> {
    let text = format!("name = \"Test\"\nkind = \"{kind}\"\nmap = '''\n{map}'''\n");
    let level = read_level("vault", &text).map_err(|e| e.message)?;
    Vault::new(level, &builtin())
}

/// A tool `ct_key` with `fields`, read alone.
fn read_object(fields: &str) -> Result<ObjectDef, ContentError> {
    let text = format!(
        "id = \"ct_key\"\nname = \"key\"\nglyph = \"(\"\nfg = \"#ffffff\"\nclass = \"tools\"\n\
         weight = 5\nvalue = 1\n{fields}\n"
    );
    let content = builtin();
    in_builtin(|| {
        let spec: object::ObjectSpec =
            toml::from_str(&text).map_err(|e| ContentError::new("", e.to_string()))?;
        let parts = |entries: &[_]| part::resolve(entries, &content.materials, &content.parts);
        spec.resolve("", &content, parts, &content.slots, &content.weapon_skills)
    })
    .map(|(def, _)| def)
}

/// What a test's own load leaves out (`ContentFiles::builtin`) is another language and nothing
/// else; and every load numbers the content alike.
#[test]
fn a_tests_own_load_is_the_shared_content_in_english() {
    let (own, mut shipped) = (ContentFiles::builtin(), ContentFiles::shipped());
    shipped.remove("lang/fi");
    assert!(own.files == shipped.files, "the same files");
    let own = Content::load(&own).expect("content");
    let shared = builtin();
    let codes = |c: &Content| {
        c.languages()
            .map(|l| l.code().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(&own), ["en"]);
    assert_eq!(codes(&shared), ["en", "fi"]);
    for campaign in ["showcase", "ascmearc"] {
        let prints = [&own, &*shared].map(|c| c.fingerprint_for(campaign));
        assert_eq!(prints[0], prints[1], "{campaign}");
    }
}

/// A save names these by index: another of them, or the same in another order, is another
/// content.
#[test]
fn the_fingerprint_tracks_ids() {
    let print = |files: &ContentFiles| {
        let content = Content::load(files).expect("loads");
        content.fingerprint_for("showcase")
    };
    let shipped = builtin().fingerprint_for("showcase");
    let files = ContentFiles::builtin();
    let hub = files
        .get("campaigns/showcase/levels/hub.toml")
        .expect("hub");
    let slots = files.table_text("slots");
    let wing = "[[slot]]\nid = \"wing\"\nname = \"wing\"\naction = \"wear\"\nmark = \"worn\"\n";
    let zap = "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"zap\"\nname = \"Zap\"\n\
               description = \"x\"\ndifficulty = 8\nschool = \"evocation\"\nkind = \"damage\"\n\
               shape = \"bolt\"\nresolution = \"auto\"\ndamage_type = \"electricity\"\nrange = 5\n\
               damage = \"1d4\"\n";
    for (path, text) in [
        ("campaigns/showcase/levels/hub_copy.toml", hub.to_string()),
        ("data/slots.toml", format!("{slots}\n{wing}")),
        ("data/spells/zzz_zap.toml", zap.to_string()),
    ] {
        let mut files = files.clone();
        files.insert(path, &text);
        assert_ne!(print(&files), shipped, "{path}");
    }
    for (from, to) in [
        (
            "data/factions/050-goblins.toml",
            "data/factions/015-goblins.toml",
        ),
        ("data/faiths/030-spark.toml", "data/faiths/005-spark.toml"),
    ] {
        let mut files = files.clone();
        let text = files.get(from).expect(from).to_string();
        files.remove(from);
        files.insert(to, &text);
        assert_ne!(print(&files), shipped, "{to}");
    }
}

#[test]
fn a_bottom_is_a_level_of_its_campaign_with_a_way_back_up() {
    refused(&[
        (
            "campaigns/ascmearc/levels/gimmwic.toml",
            "to = \"deopgang:11\"",
            "to = \"deopgang:10\"",
            "`bottom = \"gimmwic\"`",
        ),
        (
            "campaigns/ascmearc/data/dungeons/deopgang.toml",
            "bottom = \"gimmwic\"",
            "bottom = \"hub\"",
            "`bottom = \"hub\"`",
        ),
    ]);
}

/// A creature entry of nothing but the required fields.
fn creature_entry(id: &str, glyph: char) -> String {
    format!(
        "[[creature]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"{glyph}\"\nfg = \"#ffffff\"\n\
         weight = 1000\n"
    )
}

/// A table split over its single file and a directory: the single file's entries come
/// first, then the directory's files in path order (subdirectories included), and a file of
/// comments only adds nothing. `edit_table` rewrites every one of them, and `remove` drops a
/// directory whole.
#[test]
fn a_table_directory_loads_in_path_order_after_the_single_file() {
    let mut files = ContentFiles::builtin();
    files.insert("data/creatures.toml", &creature_entry("ct_first", 'f'));
    files.insert("data/creatures/zz/README.toml", "# Notes only.\n");
    files.insert(
        "data/creatures/zz/b/kobold.toml",
        &creature_entry("ct_kobold", 'k'),
    );
    files.insert("data/creatures/zz/a.toml", &creature_entry("ct_bat", 'b'));
    let two = creature_entry("ct_deer", 'd') + &creature_entry("ct_beetle", 'a');
    files.insert("data/creatures/zz/c.toml", &two);
    files.edit_table("creatures", |t| t.replace("weight = 1000", "weight = 2000"));
    let content = Content::load(&files).expect("valid");
    let at = |id: &str| content.creature_id(id).expect(id);
    let ids = ["ct_bat", "ct_kobold", "ct_deer", "ct_beetle"].map(at);
    let bat = ids[0].0;
    assert_eq!(ids.map(|id| id.0), [bat, bat + 1, bat + 2, bat + 3]);
    assert_eq!(at("ct_first").0, 0);
    for id in ids {
        assert_eq!(content.creature(id).weight, 2000);
    }
    files.remove("data/creatures");
    let left: Vec<&str> = files.table("creatures").map(|(p, _)| p).collect();
    assert!(
        !left.iter().any(|p| p.starts_with("data/creatures/")),
        "{left:?}"
    );
}

/// An id in two files of a table is an error naming both files; a file that does not parse
/// is an error naming it.
#[test]
fn a_duplicate_id_across_table_files_names_both_files() {
    let files = ContentFiles::builtin();
    let rat = (files.table("creatures")).find(|(_, text)| text.contains("id = \"rat\"\n"));
    let both = format!(
        "duplicate creature id `rat` (also in {})",
        rat.expect("a rat").0
    );
    refused_files(&[
        (
            "data/creatures/zz_rat.toml",
            creature_entry("rat", 'r'),
            &*both,
        ),
        (
            "data/objects/zz.toml",
            "[[object]\n".into(),
            "TOML parse error",
        ),
    ]);
}

/// `from_dir` reads subdirectories like `ascmearc-assets` embeds them (one walk, `walk.rs`):
/// the same paths, outside `campaigns/`, `data/`, and `vaults/` nothing, the test world only
/// with `showcase` (the embedded copy is checked against the disk in `ascmearc-assets`).
#[test]
fn from_dir_reads_nested_directories_like_the_build() {
    let root = std::env::temp_dir().join(format!("ascmearc-content-{}", std::process::id()));
    let deep = root.join("data/creatures/deep");
    std::fs::create_dir_all(&deep).expect("temp dir");
    std::fs::create_dir_all(root.join("levels")).expect("temp dir");
    std::fs::write(root.join("data/legend.toml"), "x = 1\n").expect("write");
    std::fs::write(root.join("data/creatures/rat.toml"), "a = 1\n").expect("write");
    std::fs::write(deep.join("bat.toml"), "b = 2\n").expect("write");
    std::fs::write(deep.join("notes.txt"), "not content\n").expect("write");
    std::fs::write(root.join("levels/hub.toml"), "c = 3\n").expect("write");
    let showcase = root.join("campaigns/showcase");
    std::fs::create_dir_all(&showcase).expect("temp dir");
    std::fs::write(showcase.join("campaign.toml"), "d = 4\n").expect("write");
    let with_showcase = ContentFiles::from_dir(&root, true).expect("readable");
    let files = ContentFiles::from_dir(&root, false).expect("readable");
    std::fs::remove_dir_all(&root).expect("cleanup");
    let paths: Vec<&str> = files.files.keys().map(String::as_str).collect();
    assert_eq!(
        paths,
        [
            "data/creatures/deep/bat.toml",
            "data/creatures/rat.toml",
            "data/legend.toml",
        ]
    );
    let table: Vec<(&str, &str)> = files.table("creatures").collect();
    assert_eq!(
        table,
        [
            ("data/creatures/deep/bat.toml", "b = 2\n"),
            ("data/creatures/rat.toml", "a = 1\n"),
        ]
    );
    assert!(
        with_showcase
            .files
            .contains_key("campaigns/showcase/campaign.toml")
    );
    assert_eq!(with_showcase.files.len(), files.files.len() + 1);
}

#[test]
fn short_rows_are_padded_with_void() {
    let level = mapped(
        "####\n#@.\n####\n",
        "\"@\" = { terrain = \"floor\", spawn = \"player\" }",
    )
    .expect("a level");
    assert_eq!((level.terrain.width(), level.terrain.height()), (4, 3));
    let void = builtin().terrain_id("void").expect("void");
    assert_eq!(level.terrain[Pos::new(3, 1)], void);
    assert_eq!(level.player_start, Some(Pos::new(1, 1)));
}

#[test]
fn unknown_legend_character_is_reported_with_position() {
    refused_by(
        |map| mapped(map, ""),
        &[("#.\u{a7}#\n", "`\u{a7}` at (2, 0)")],
    );
}

#[test]
fn patrol_routes_must_loop_and_stay_walkable() {
    let patrol = |route: &str| {
        let rat =
            format!("\"r\" = {{ terrain = \"floor\", creature = \"rat\", route = \"{route}\" }}");
        mapped("#####\n#..r#\n#...#\n#####\n", &rat)
    };
    refused_by(
        patrol,
        &[("S W S", "leaves walkable terrain"), ("S W", "loop back")],
    );
    let level = patrol("S W N E").expect("a loop");
    assert_eq!(level.creatures[0].route.len(), 4);
}

#[test]
fn a_bad_glow_is_reported_with_the_terrain() {
    let wall = "[[terrain]]\nid = \"ct_wall\"\nform = \"wall\"\nname = \"wall\"\nglyph = \"#\"\n\
                fg = \"#a0a0a0\"\nwalkable = false\ntransparent = false\nglow = nan\n";
    refused_files(&[("data/terrain/zz_ct.toml", wall, "`glow` and `haze`")]);
}

#[test]
fn builtin_skills_and_who_trains_them() {
    let content = builtin();
    for (id, skill) in content.skill_ids() {
        assert_eq!(content.skill_id(&skill.id), Some(id));
        assert!(!skill.name.is_empty() && !skill.description.is_empty());
    }
    assert!(content.classes().iter().all(|c| !c.skills.is_empty()));
    // Creatures may list skills; the player's come from the character.
    let player = content.creature_id("player").expect("player");
    assert!(content.creature(player).skills.is_empty());
}

/// A creature's Stealth from its data is read as anyone's (the stealth design's §4.6), and one
/// without it hides by nothing.
#[test]
fn a_creatures_stealth_gives_its_hide_as_the_skill_reads_it() {
    let content = builtin();
    let stealth = content.skill_id("stealth").expect("stealth");
    let hide = |c: &CreatureDef| c.skill_effect(&content, crate::skills::Effect::Hide);
    let (sneaks, open): (Vec<_>, Vec<_>) = (content.creature_defs().iter())
        .partition(|c| c.skills.value(stealth).is_some_and(|v| v >= 50));
    assert!(!sneaks.is_empty() && sneaks.iter().all(|c| hide(c) > 0));
    let untrained = open.iter().filter(|c| c.skills.value(stealth).is_none());
    assert!(untrained.into_iter().all(|c| hide(c) == 0));
}

#[test]
fn creature_skills_must_exist_and_the_player_lists_none() {
    refused(&[
        (
            "creatures",
            "skills = { listen = 30 }",
            "skills = { tracking = 30 }",
            "unknown skill `tracking`",
        ),
        (
            "creatures",
            "ears = 1\nweight = 70000",
            "ears = 1\nweight = 70000\nskills = { stealth = 5 }",
            "the player's skills come from their race and class",
        ),
    ]);
}

/// The generic creature list strays come from: every hostile type the campaign knows, whether a
/// population names it or not, but a unique, one kept from it, another campaign's, and the
/// player.
#[test]
fn the_generic_list_is_every_hostile_type_without_uniques_or_people() {
    let shared = "data/creatures/zz_ct.toml";
    let rows = [
        ("ct_stray", "faction = \"undead\"", shared, true),
        (
            "ct_unique",
            "faction = \"undead\"\nunique = true",
            shared,
            false,
        ),
        (
            "ct_kept",
            "faction = \"undead\"\nstray = false",
            shared,
            false,
        ),
        ("ct_neutral", "faction = \"wildlife\"", shared, false),
        (
            "ct_elsewhere",
            "faction = \"undead\"",
            "campaigns/showcase/data/creatures/zz_ct.toml",
            false,
        ),
    ];
    let mut files = ContentFiles::builtin();
    for (id, fields, path, _) in rows {
        let before = files.get(path).unwrap_or_default().to_string();
        files.insert(
            path,
            &format!("{before}{}{fields}\n", creature_entry(id, 'c')),
        );
    }
    let content = Content::load(&files).expect("loads");
    let generic = |branch: &str| {
        let spawning = (content.dungeon(branch)).and_then(|d| d.spawning.as_ref());
        spawning.expect(branch).generic.clone()
    };
    let strays = generic("cealdhlaw");
    assert_eq!(
        strays,
        generic("fennmynster"),
        "one list for every open branch"
    );
    assert!(strays.is_sorted(), "as the draws need");
    for (id, _, _, stray) in rows.into_iter().chain([("player", "", "", false)]) {
        let id = content.creature_id(id).expect(id);
        assert_eq!(strays.contains(&id), stray, "{}", content.creature(id).id);
    }
    let made = |c: &CreatureId| content.creature(*c).animated.is_some();
    let lived_in = (content.dungeons())
        .filter_map(|d| d.spawning.as_ref())
        .flat_map(|s| &s.population);
    let lived_in: BTreeSet<_> = lived_in.collect();
    assert!(
        strays
            .iter()
            .filter(|c| made(c))
            .all(|c| lived_in.contains(c))
    );
}

/// A branch with `stray_pool = "populations"` (the guild's four lairs) keeps the old list:
/// only what the campaign's populations name, uniques left out.
#[test]
fn a_lair_draws_its_strays_from_the_populations_only() {
    let content = builtin();
    let spawning =
        |branch: &str| (content.dungeon(branch).and_then(|d| d.spawning.as_ref())).expect(branch);
    let mut lives = BTreeSet::new();
    for d in content.dungeons.iter() {
        // A tower's household stays in its tower.
        if d.campaign.as_deref() == Some("ascmearc")
            && d.tower.is_none()
            && let Some(s) = &d.spawning
        {
            lives.extend((s.population.iter()).filter(|&&c| !content.creature(c).unique));
        }
    }
    let lives: Vec<CreatureId> = lives.into_iter().collect();
    for lair in ["wyrtholm", "wulfeshol", "banfeld", "brocenburg"] {
        let s = spawning(lair);
        assert_eq!(s.pool, danger::StrayPool::Populations, "{lair}");
        assert_eq!(s.generic, lives, "{lair}");
    }
    let lich = content.creature_id("lich").expect("lich");
    assert!(!spawning("wyrtholm").generic.contains(&lich));
    assert!(spawning("cealdhlaw").generic.contains(&lich));
    assert_eq!(spawning("cealdhlaw").pool, danger::StrayPool::All);
}

#[test]
fn builtin_races_classes_and_signs_are_named_and_described() {
    let content = builtin();
    // Every race offers names, and every scenario names its character.
    for race in content.races().offered() {
        let names = content.names().offered(&race.id);
        assert!(names.len() >= 10, "{}: {names:?}", race.id);
    }
    // (But the buffs and hexes hall, which has no character: its player is given every buff
    // and hex spell instead of a class.)
    for scenario in content.scenarios() {
        let named = scenario.character_name.is_some();
        assert_eq!(named, scenario.id != "glow", "{}", scenario.id);
    }
    for race in &content.races().list {
        assert!(content.vision(&race.vision).is_some(), "{}", race.id);
        assert!(!race.name.is_empty());
    }
    for class in content.classes() {
        assert!(!class.description.is_empty() && !class.name.is_empty());
    }
    let h = content.horoscope();
    let animals = (h.animals.iter()).map(|p| (&p.id, &p.name, &p.description, &p.stats));
    let elements = (h.elements.iter()).map(|p| (&p.id, &p.name, &p.description, &p.stats));
    for (id, name, description, stats) in animals.chain(elements) {
        assert!(!description.is_empty() && !name.is_empty(), "{id}");
        // The horoscope stays flat and small.
        for (_, by) in stats.iter() {
            assert!(by.is_fixed() && by.min().abs() <= 2, "{id} {by}");
        }
    }
}

#[test]
fn a_scenario_is_refused_for_what_its_character_names() {
    let path = "scenarios/bad.toml";
    let scenario = |fields: &str| format!("name = \"B\"\nstart_level = \"hub\"\n{fields}\n");
    let rows = [
        (
            "character = { race = \"troll\", class = \"warrior\" }",
            "character: unknown race `troll`",
        ),
        ("wield = [\"ct_torch\"]", "wield: "),
        ("stats = { willpower = 99 }", "willpower 99"),
        ("spells = [\"ct_spell\"]", "unknown spell `ct_spell`"),
    ];
    refused_files(&rows.map(|(fields, message)| (path, scenario(fields), message)));
    refused(&[(
        "races",
        "vision = \"darkvision\"",
        "vision = \"tremorsense\"",
        "unknown vision profile `tremorsense`",
    )]);
}

/// Nobody starts above the cap of skills, and no corpse teaches past it.
#[test]
fn a_skill_above_the_cap_is_refused() {
    let most = builtin().skill_rolls().most;
    let past = u16::from(most) + 1;
    let (lich, matron) = (
        "data/creatures/lich.toml",
        "data/creatures/drow_matron.toml",
    );
    let trained = |id: &str| format!("skills = {{ {id} = {past}, ");
    let weapon = format!("weapon_skills = {{ long_blades = {past}, ");
    let class = (builtin().classes().iter())
        .find(|c| c.id == "wizard")
        .map(|c| c.file.clone())
        .expect("the wizard");
    let above =
        |id: &str| format!("`{id}` starts at {past}, above the most a skill reaches, {most}");
    let dice = format!("dice = {past}");
    refused(&[
        (
            "data/classes/03-priest.toml",
            "dice = \"2d4\"",
            &dice,
            &above("listen"),
        ),
        (
            "data/classes/13-commoner.toml",
            "dice = \"2d4+4\"",
            &dice,
            &above("alchemy"),
        ),
        (
            "data/classes/02-bard.toml",
            "school_dice = \"2d4+4\"",
            &format!("school_{dice}"),
            &above("school_dice"),
        ),
        ("races", "dice = \"1d4+2\"", &dice, &above("bluff")),
        (
            "races",
            "class_skill = \"2d4+4\"",
            &format!("class_skill = {past}"),
            &above("class_skill"),
        ),
        (
            "data/background/03-childhood.toml",
            "spot = \"2d4\"",
            &format!("spot = {past}"),
            &above("spot"),
        ),
        (
            lich,
            "skills = { concentration = 100, ",
            &trained("concentration"),
            &above("concentration"),
        ),
        (
            &class,
            "skills = { concentration = \"2d6+10\", ",
            &trained("concentration"),
            &above("concentration"),
        ),
        (
            "races",
            "skills = { listen = \"1d6+4\", ",
            &trained("listen"),
            &above("listen"),
        ),
        (
            "races",
            "weapon_skills = { long_blades = 10, ",
            &weapon,
            &above("long_blades"),
        ),
        (
            matron,
            "up_to = 100",
            &format!("up_to = {past}"),
            "`up_to` is above the most a skill",
        ),
        (
            "skills",
            "\nmost = 100",
            "\nmost = 0",
            "`most` must be at least 1",
        ),
    ]);
}

#[test]
fn levels_place_lights_and_set_ambient_light() {
    let level = read_level(
        "level",
        "name = \"Test\"\nambient = [1, 2, 3, 4]\nmap = '''\n#.T#\n'''\n[legend]\n\
         \"T\" = { terrain = \"floor\", light = \"torch\" }\n",
    )
    .expect("a level");
    assert_eq!(level.ambient, crate::light::Light::new(1, 2, 3, 4));
    let light = level.lights.get(&Pos::new(2, 0)).copied();
    assert!(light.is_some());
    assert_eq!(light, builtin().light_id("torch"));
}

/// The light slots are the lights file's `slots`: from 1 to 96, and a file's own number wins
/// over the one a file without it takes.
#[test]
fn the_light_slots_are_the_files_within_what_the_renderer_holds() {
    let with = |slots: &str| {
        let mut files = ContentFiles::builtin();
        files.replace_in_table("lights", "slots = 64\n", slots);
        let mut content = Content::default();
        table::scope(|| content.load_lights(&files)).map(|()| content.light_slots())
    };
    assert_eq!(with("slots = 1\n").expect("the least"), 1);
    assert_eq!(with("slots = 96\n").expect("the most"), 96);
    assert!(with("").expect("the default") > 1);
    refused_by(
        with,
        &[("slots = 0\n", "`slots`"), ("slots = 97\n", "`slots`")],
    );
}

#[test]
fn light_references_are_validated() {
    let unknown = "\"T\" = { terrain = \"floor\", light = \"ct_sun\" }";
    refused_by(
        |legend| mapped("#.T#\n", legend),
        &[(unknown, "unknown light `ct_sun`")],
    );
    let lights = ContentFiles::builtin().table_text("lights");
    let fire = "[[light]]\nid = \"ct_fire\"\ncolor = [1, 1, 1, 0]\nradius = 3\n\
                stability.dips = { depth = 0.1, every = 1, length = 2 }\n";
    refused_files(&[(
        "data/lights.toml",
        format!("{lights}\n{fire}"),
        "light `ct_fire`: stability: dips",
    )]);
}

#[test]
fn stairs_and_scenarios_may_lead_into_dungeon_branches() {
    let content = builtin();
    assert!(
        content.has_level("showcase", "depths:8") && !content.has_level("showcase", "depths:9")
    );
    let (branch, depth) = content.branch_level("depths:3").unwrap();
    assert_eq!((branch.id.as_str(), depth), ("depths", 3));
    const HUB: &str = "campaigns/showcase/levels/hub.toml";
    let from = "to = \"vast\"";
    assert!(
        scene("")
            .edit(HUB, from, "to = \"depths:2\"")
            .load()
            .is_ok()
    );
    refused(&[
        (HUB, from, "to = \"depths:9\"", "unknown level `depths:9`"),
        (HUB, from, "to = \"depths:0\"", "unknown level `depths:0`"),
        (HUB, from, "to = \"caves:1\"", "unknown level `caves:1`"),
    ]);
    let deep = "name = \"D\"\nstart_level = \"depths:9\"\n";
    refused_files(&[("scenarios/deep.toml", deep, "unknown start level")]);
}

#[test]
fn vaults_are_validated() {
    refused_by(
        |map| vault("dungeon", map),
        &[
            ("####\n#..#\n####\n", "needs at least one entrance"),
            ("##+##\n#.<.#\n#####\n", "cannot have stairs"),
            ("##+##\n#...#\n#.#.#\n##.##\n", "must be solid"),
            ("+###\n#..#\n####\n", "not on a corner"),
        ],
    );
    let doors = vault("dungeon", "##+##\n+...+\n#####\n").expect("a vault");
    assert_eq!(doors.entrances.len(), 3);
    let bad = "name = \"Bad\"\nmap = '''\n####\n#..#\n####\n'''\n";
    refused_files(&[("vaults/bad.toml", bad, "needs at least one entrance")]);
}

#[test]
fn outdoor_vaults_are_open() {
    // Open ground (spaces) and walkable cells on the edge are ways in; no doors needed.
    let ruin = vault("outdoor", " ### \n #.  \n ### \n").expect("an open ruin");
    assert!(ruin.is_outdoor());
    assert!(ruin.entrances.len() > 5);
    let closed = "###\n###\n###\n";
    refused_by(
        |map| vault("outdoor", map),
        &[(closed, "needs an open cell on its edge")],
    );
}

#[test]
fn legend_arrows_are_running_water_with_a_flow() {
    let content = builtin();
    let level = mapped("#####\n#→⇓↙#\n#####\n", "").expect("a level");
    let id = |terrain: &str| content.terrain_id(terrain).expect(terrain);
    assert!(content.terrain(id("running_water")).flows());
    assert!(!content.terrain(id("water")).flows());
    assert_eq!(level.terrain[Pos::new(1, 1)], id("running_water"));
    let flows: Vec<_> = level.flow.iter().map(|(p, f)| (*p, *f)).collect();
    assert_eq!(
        flows,
        [
            (Pos::new(1, 1), Flow::new(Dir::E, 100)),
            (Pos::new(2, 1), Flow::new(Dir::S, 200)),
            (Pos::new(3, 1), Flow::new(Dir::SW, 100)),
        ]
    );
    // A level's own legend may give any speed in range.
    let slow = "\"s\" = { terrain = \"running_water\", flow = \"N\", flow_speed = 40 }";
    let level = mapped("###\n#s#\n###\n", slow).expect("a level");
    assert_eq!(level.flow[&Pos::new(1, 1)], Flow::new(Dir::N, 40));
}

#[test]
fn flow_is_required_on_running_water_and_only_there() {
    refused_by(
        |legend| mapped("###\n#s#\n###\n", legend),
        &[
            ("\"s\" = \"running_water\"\n", "needs a flow direction"),
            (
                "\"s\" = { terrain = \"floor\", flow = \"S\" }\n",
                "is not running water",
            ),
            (
                "\"s\" = { terrain = \"floor\", flow_speed = 50 }\n",
                "`flow_speed` but no `flow`",
            ),
            (
                "\"s\" = { terrain = \"running_water\", flow = \"Down\" }\n",
                "unknown variant `Down`",
            ),
        ],
    );
}

#[test]
fn bad_objects_are_reported() {
    refused_by(
        read_object,
        &[
            ("materials = [\"ct_ore\"]", "unknown material `ct_ore`"),
            (
                "materials = [\"iron\"]\nkind = \"ring\"",
                "`kind = \"ring\"` is of class `rings`, not `tools`",
            ),
            (
                "materials = []",
                "`materials` lists its parts, at least one",
            ),
            (
                "materials = [\"iron\", { part = \"ct_part\", of = \"iron\", share = 5 }]",
                "unknown part `ct_part`",
            ),
        ],
    );
}

/// [`read_object`] of an iron `ct_key`.
fn iron(fields: &str) -> Result<ObjectDef, ContentError> {
    read_object(&format!("materials = [\"iron\"]\n{fields}"))
}

#[test]
fn bad_equipment_is_reported() {
    refused_by(
        iron,
        &[
            ("slot = \"wing\"", "`slot = \"wing\"` is no slot"),
            ("slot = \"head\"\ntwo_handed = true", "`two_handed` needs"),
            ("two_handed = true", "`two_handed` needs"),
            // Ranged combat: ammunition flies as far as its launcher shoots, only missile
            // weapons reload, and only what flies breaks or is lit.
            ("ammo = \"bolt\"\nrange = 5", "no `range`"),
            ("reloads = true", "only missile weapons"),
            ("breaks = 20", "`breaks` and `lit` are for things that fly"),
            (
                "light = \"torch\"",
                "`light` goes with `burns` (a thing burning where it lies) or with a `slot` (a carried light)",
            ),
            (
                "burns = 30",
                "`light` goes with `burns` (a thing burning where it lies) or with a `slot` (a carried light)",
            ),
            ("light = \"ct_sun\"\nburns = 30", "unknown light `ct_sun`"),
            // Combat: weapons have damage, and only things worn or wielded fight or protect.
            ("damage = \"1d4\"", "a weapon (`damage`) must go in a slot"),
            (
                "slot = \"main_hand\"\nthreat = 20",
                "`threat` is for weapons",
            ),
            ("slot = \"main_hand\"\ncrit = 3", "`crit` is for weapons"),
            (
                "slot = \"main_hand\"\nstrength = 12",
                "`strength` is for weapons",
            ),
            (
                "slot = \"main_hand\"\ndamage = \"2d\"",
                "number of sides is missing",
            ),
            ("armour = 2", "are for things worn or wielded"),
            ("max_dex = 3", "are for things worn or wielded"),
            // Protection is for armour worn; penetration for weapons and ammunition.
            ("protection = 1", "`protection` is for armour worn"),
            (
                "slot = \"head\"\npenetration = 1",
                "`penetration` is for weapons",
            ),
        ],
    );
    refused(&[(
        "objects",
        "lit = \"",
        "lit = \"dagger\" # \"",
        "must name an object that burns",
    )]);
}

/// The data author is trusted with the numbers.
#[test]
fn odd_equipment_is_taken() {
    for fields in [
        "slot = \"head\"\nprotection = 2",
        "slot = \"main_hand\"\ndamage = \"1d8\"\npenetration = 2",
        "ammo = \"bolt\"\npenetration = 2",
        "slot = \"main_hand\"\nprotection = 1",
        "slot = \"head\"\narmour = 21\nshield = -1",
        "slot = \"main_hand\"\ndamage = \"1d4\"\nthreat = 1\ncrit = 6\nto_hit = 21",
        "damage = \"1d3\"\nrange = 41",
        "slot = \"head\"\nlaunches = \"bolt\"",
        "ammo = \"bolt\"\nbreaks = 101",
        "slot = \"main_hand\"\ntwo_handed = true",
    ] {
        assert!(iron(fields).is_ok(), "{fields}: {:?}", iron(fields).err());
    }
}

#[test]
fn a_launcher_pairs_with_the_ammunition_of_its_kind() {
    let content = builtin();
    let id = |name: &str| content.object_id(name).expect(name);
    assert!(content.fires(id("short_bow"), id("arrow")));
    assert!(!content.fires(id("short_bow"), id("bolt")));
    assert!(!content.fires(id("arrow"), id("short_bow")));
}

#[test]
fn creature_types_have_stats_that_default_to_average() {
    use crate::stats::{Stat, Stats};
    let mut files = ContentFiles::builtin();
    let strong = creature_entry("ct_strong", 's') + "stats = { strength = 18 }\n";
    let both = creature_entry("ct_plain", 'p') + &strong;
    files.insert("data/creatures/zz_ct.toml", &both);
    let content = Content::load(&files).expect("loads");
    let stats = |id: &str| &content.creature(content.creature_id(id).expect(id)).stats;
    assert_eq!(*stats("ct_plain"), Stats::default());
    assert_eq!(
        *stats("player"),
        Stats::default(),
        "the scenario gives the player's"
    );
    let strong = stats("ct_strong");
    assert_eq!(strong.score(Stat::Strength), 18);
    assert_eq!(strong.potential(Stat::Strength), 18, "as the score");
}

#[test]
fn a_thing_that_weighs_nothing_is_refused() {
    let object = "[[object]]\nid = \"ct_key\"\nname = \"key\"\nglyph = \"(\"\nfg = \"#ffffff\"\n\
                  class = \"tools\"\nmaterials = [\"iron\"]\nvalue = 1\nweight = 0\n";
    let creature = creature_entry("ct_rat", 'r').replace("weight = 1000", "weight = 0");
    let why = "`weight` must be 1 gram or more";
    refused_files(&[
        ("data/objects/zz_ct.toml", object, why),
        ("data/creatures/zz_ct.toml", &creature, why),
    ]);
}

#[test]
fn bad_creature_stats_are_reported() {
    let rat = |(fields, message): (&str, &'static str)| {
        let text = format!("{}{fields}\n", creature_entry("ct_rat", 'r'));
        ("data/creatures/zz_ct.toml", text, message)
    };
    refused_files(
        &[
            (
                "stats = { strength = 41 }",
                "creature `ct_rat`: stats: strength 41",
            ),
            (
                "stats = { presence = 0 }",
                "presence 0 is out of range (1 to 40)",
            ),
            ("potential = { toughness = 50 }", "potential: toughness 50"),
            (
                "stats = { dexterity = 16 }\npotential = { dexterity = 12 }",
                "dexterity 12 is below its score 16",
            ),
            ("stats = { luck = 3 }", "unknown stat `luck`"),
            ("size = \"ct_size\"", "unknown size `ct_size`"),
            (
                "race = \"half_elf\"",
                "race `half_elf` is a lineage, no people",
            ),
            (
                "rarity = \"ct_rarity\"",
                "unknown creature rarity `ct_rarity`",
            ),
        ]
        .map(rat),
    );
    let player = "id = \"player\"\n";
    for fields in [
        "stats = { strength = 12 }",
        "potential = { strength = 12 }",
        "base_hp = 3",
        "mana = 3",
    ] {
        let to = format!("{player}{fields}\n");
        refused(&[("creatures", player, &*to, "come from the scenario")]);
    }
}

#[test]
fn levels_place_objects_by_legend_and_by_pile() {
    let legend = "\"d\" = { terrain = \"floor\", objects = [\"dagger\", \"arrow*12\", \"dagger*2\"] }\n\
                  [[pile]]\nat = [3, 1]\nobjects = [\"gold_coin*5\", \"gold_coin*2\"]\n\
                  [[pile]]\nat = [2, 1]\nobjects = [\"gem:ruby\"]";
    let level = mapped("#####\n#.d.#\n#####\n", legend).expect("a level");
    let content = builtin();
    let stack =
        |name: &str, count| crate::object::Stack::new(content.object_id(name).expect(name), count);
    let ruby = object::parse_stacks(&["gem:ruby".into()], &content).expect("a ruby");
    assert_eq!(
        level.objects[&Pos::new(2, 1)],
        [
            ruby[0].clone(),
            stack("dagger", 1),
            stack("arrow", 12),
            stack("dagger", 1),
            stack("dagger", 1)
        ],
        "the pile goes on top; daggers do not stack"
    );
    assert_eq!(level.objects[&Pos::new(3, 1)], [stack("gold_coin", 7)]);
}

#[test]
fn a_spawn_may_be_placed_with_statuses() {
    let kobold = |status: &str| {
        let entry = "terrain = \"floor\", creature = \"kobold\"";
        mapped(
            "###\n#k#\n###\n",
            &format!("\"k\" = {{ {entry}, status = [{status}] }}"),
        )
    };
    let level = kobold("\"blessed\", \"weakened*2\"").expect("a level");
    let id = |name: &str| builtin().status_id(name).expect(name);
    assert_eq!(
        level.creatures[0].status,
        [(id("blessed"), 1), (id("weakened"), 2)]
    );
    let max = builtin().status(id("blessed")).max;
    let over = format!("\"blessed*{}\"", max + 1);
    let most = format!("more than its {max} degrees");
    refused_by(
        kobold,
        &[
            ("\"blest\"", "unknown status `blest`"),
            (&over, &most),
            ("\"blessed*0\"", "count must be"),
        ],
    );
}

#[test]
fn misplaced_objects_are_reported() {
    refused_by(
        |legend| mapped("###\n#x#\n###\n", legend),
        &[
            (
                "\"x\" = { terrain = \"floor\", objects = [\"anvil\"] }",
                "unknown object `anvil`",
            ),
            (
                "\"x\" = { terrain = \"floor\", objects = [\"arrow*0\"] }",
                "count must be",
            ),
            (
                "\"x\" = { terrain = \"floor\", objects = [\"arrow*x\"] }",
                "count must be",
            ),
            (
                "\"x\" = { terrain = \"floor\", carry = [\"dagger\"] }",
                "carry, wield, wear, or status but no creature",
            ),
            (
                "\"x\" = { terrain = \"floor\", status = [\"blessed\"] }",
                "or status but no creature",
            ),
            (
                "\"x\" = \"floor\"\n[[pile]]\nat = [9, 9]\nobjects = [\"dagger\"]",
                "outside",
            ),
        ],
    );
}

/// `advance:` names a spell by its id beside the skills and weapon skills: a spell may
/// not take a skill's id.
#[test]
fn a_spell_with_a_skills_id_is_refused() {
    refused(&[(
        "spells",
        "id = \"frost\"",
        "id = \"stealth\"",
        "has a skill's id",
    )]);
}
