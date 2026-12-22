use super::*;
use crate::geom::{Dir, Pos};
use crate::test_support::builtin;

#[test]
fn builtin_content_loads() {
    let content = builtin();
    assert!(content.scenario("showcase").is_some());
    assert!(content.level("hub").is_some());
    assert!(content.terrain_id("wall").is_some());
    assert!(content.glyphs().contains(&'#'));
}

/// What a test's own load leaves out (`ContentFiles::builtin`) is another language, and the music
/// packed ahead is the music the shared content compiled.
#[test]
fn a_tests_own_load_is_the_shared_content_in_english() {
    let own = Content::load(&ContentFiles::builtin()).expect("content");
    let shared = crate::test_support::builtin();
    for campaign in ["ascmearc", "showcase"] {
        assert_eq!(
            own.fingerprint_for(campaign),
            shared.fingerprint_for(campaign)
        );
    }
    assert_eq!(own.music().all(), shared.music().all());
    assert_eq!(own.music().warnings(), shared.music().warnings());
    let codes = |c: &Content| {
        c.languages()
            .map(|l| l.code().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(&own), ["en"]);
    assert_eq!(codes(&shared), ["en", "fi"]);
}

#[test]
fn fingerprint_is_stable_and_tracks_ids() {
    let a = crate::test_support::builtin().fingerprint_for("showcase");
    assert_eq!(
        a,
        Content::load(&ContentFiles::builtin())
            .expect("content")
            .fingerprint_for("showcase")
    );
    let mut files = ContentFiles::builtin();
    let hub = (files.get("campaigns/showcase/levels/hub.toml"))
        .expect("hub")
        .to_string();
    files.insert("campaigns/showcase/levels/hub_copy.toml", &hub);
    let other = Content::load(&files).expect("loads");
    assert_ne!(a, other.fingerprint_for("showcase"));
    // Spells enter it: saves will name them by index.
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/spells/zzz_zap.toml",
        "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"zap\"\nname = \"Zap\"\ndescription = \"x\"\ndifficulty = 8\n\
         school = \"evocation\"\nkind = \"damage\"\nshape = \"bolt\"\nresolution = \"auto\"\n\
         damage_type = \"electricity\"\nrange = 5\ndamage = \"1d4\"\n",
    );
    let with_spell = Content::load(&files).expect("loads");
    let last = SpellId(u16::try_from(with_spell.spells().len() - 1).expect("few"));
    assert_eq!(with_spell.spell_id("zap"), Some(last), "last in path order");
    assert_ne!(a, with_spell.fingerprint_for("showcase"));
    // Factions and faiths too: saves name both by index, so the same ones reordered differ.
    for (from, to) in [
        (
            "data/factions/050-goblins.toml",
            "data/factions/015-goblins.toml",
        ),
        ("data/faiths/030-spark.toml", "data/faiths/005-spark.toml"),
    ] {
        let mut files = ContentFiles::builtin();
        let text = files.get(from).expect(from).to_string();
        files.remove(from);
        files.insert(to, &text);
        let moved = Content::load(&files).expect("loads");
        assert_ne!(a, moved.fingerprint_for("showcase"), "{to}");
    }
}

#[test]
fn a_bottom_is_a_level_of_its_campaign_with_a_way_back_up() {
    const TOWN: &str = "campaigns/ascmearc/levels/gimmwic.toml";
    const BRANCH: &str = "campaigns/ascmearc/data/dungeons/deopgang.toml";
    let edited = |path: &str, from: &str, to: &str| {
        let mut files = ContentFiles::builtin();
        let text = files.get(path).expect("the file").to_string();
        assert!(text.contains(from), "{from}");
        files.insert(path, &text.replace(from, to));
        Content::load(&files).unwrap_err().to_string()
    };
    // The town's `<` must lead back to the deepest floor.
    let err = edited(TOWN, "to = \"deopgang:11\"", "to = \"deopgang:10\"");
    assert!(err.contains("`bottom = \"gimmwic\"`"), "{err}");
    // A level of another campaign is no bottom.
    let err = edited(BRANCH, "bottom = \"gimmwic\"", "bottom = \"hub\"");
    assert!(err.contains("`bottom = \"hub\"`"), "{err}");
}

/// The built-in content with a level `test` of `level_map` (`extra_legend` its own entries) and
/// a scenario `test` on it.
fn minimal_files(level_map: &str, extra_legend: &str) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test.toml",
        &format!(
            "name = \"Test\"\nmap = '''\n{level_map}'''\n[legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n{extra_legend}"
        ),
    );
    files.insert(
        "scenarios/test.toml",
        "name = \"T\"\nstart_level = \"test\"\n",
    );
    files
}

/// A creature entry of nothing but the required fields.
fn creature_entry(id: &str, glyph: char) -> String {
    format!(
        "[[creature]]\nid = \"{id}\"\nname = \"{id}\"\nglyph = \"{glyph}\"\nfg = \"#ffffff\"\n\
         weight = 1000\n"
    )
}

/// A table split over its single file and a directory: the single file's entries come
/// first, then the directory's files in path order (subdirectories included), a file of
/// comments only adds nothing, and `remove` drops a directory whole.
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
    files.insert(
        "data/creatures/zz/c.toml",
        &format!(
            "{}{}",
            creature_entry("ct_deer", 'd'),
            creature_entry("ct_beetle", 'a')
        ),
    );
    let table: Vec<&str> = files.table("creatures").map(|(p, _)| p).collect();
    assert_eq!(table[0], "data/creatures.toml");
    let own: Vec<&str> = (table.iter().copied())
        .filter(|p| p.starts_with("data/creatures/zz/"))
        .collect();
    assert_eq!(
        own,
        [
            "data/creatures/zz/README.toml",
            "data/creatures/zz/a.toml",
            "data/creatures/zz/b/kobold.toml",
            "data/creatures/zz/c.toml",
        ]
    );
    let content = Content::load(&files).expect("valid");
    let at = |id: &str| content.creature_id(id).expect(id).0;
    assert_eq!(at("ct_first"), 0);
    let bat = at("ct_bat");
    assert_eq!(
        [at("ct_kobold"), at("ct_deer"), at("ct_beetle")],
        [bat + 1, bat + 2, bat + 3]
    );
    // Without the single file, the directory alone is the table.
    files.remove("data/creatures.toml");
    let content = Content::load(&files).expect("valid");
    assert_eq!(content.creature_id("ct_first"), None);
    // `edit_table` rewrites every file of the table.
    files.edit_table("creatures", |t| t.replace("weight = 1000", "weight = 2000"));
    let content = Content::load(&files).expect("valid");
    for id in ["ct_bat", "ct_kobold", "ct_deer", "ct_beetle"] {
        let id = content.creature_id(id).expect(id);
        assert_eq!(content.creature(id).weight, 2000);
    }
    // Removing the directory leaves no creature file at all.
    files.remove("data/creatures");
    assert!(!(files.table("creatures")).any(|(p, _)| p.starts_with("data/creatures/")));
    assert!(Content::load(&files).is_err());
}

/// An id in two files of a table is an error naming both files; a file that does not parse
/// is an error naming it.
#[test]
fn a_duplicate_id_across_table_files_names_both_files() {
    let mut files = ContentFiles::builtin();
    let first = |files: &ContentFiles, table: &str, id: &str| {
        let row = format!("id = \"{id}\"\n");
        let found = files.table(table).find(|(_, text)| text.contains(&row));
        found.expect(id).0.to_string()
    };
    let rat = first(&files, "creatures", "rat");
    files.insert("data/creatures/zz_rat.toml", &creature_entry("rat", 'r'));
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "data/creatures/zz_rat.toml");
    assert_eq!(
        err.message,
        format!("duplicate creature id `rat` (also in {rat})")
    );
    files.remove("data/creatures/zz_rat.toml");
    let iron = first(&files, "materials", "iron");
    files.insert(
        "data/materials/zz_iron.toml",
        "[[material]]\nid = \"iron\"\nname = \"iron\"\n",
    );
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "data/materials/zz_iron.toml");
    assert_eq!(
        err.message,
        format!("duplicate material id `iron` (also in {iron})")
    );
    files.remove("data/materials/zz_iron.toml");
    let nail = "[[object]]\nid = \"ct_nail\"\nname = \"nail\"\nglyph = \"(\"\nfg = \"#ffffff\"\nclass = \"tools\"\n\
                materials = [\"iron\"]\nweight = 5\nvalue = 1\n";
    files.insert("data/objects/zz_a.toml", nail);
    files.insert("data/objects/zz_b.toml", nail);
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "data/objects/zz_b.toml");
    assert_eq!(
        err.message,
        "duplicate object id `ct_nail` (also in data/objects/zz_a.toml)"
    );
    files.insert("data/objects/zz_b.toml", "[[object]\n");
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "data/objects/zz_b.toml");
    files.remove("data/objects/zz_b.toml");
    let content = Content::load(&files).expect("valid");
    assert!(content.object_id("ct_nail").is_some());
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
    let content = Content::load(&minimal_files("####\n#@.\n####\n", "")).unwrap();
    let level = content.level("test").unwrap();
    assert_eq!((level.terrain.width(), level.terrain.height()), (4, 3));
    assert_eq!(
        level.terrain[Pos::new(3, 1)],
        content.terrain_id("void").unwrap()
    );
    assert_eq!(level.player_start, Some(Pos::new(1, 1)));
}

#[test]
fn unknown_legend_character_is_reported_with_position() {
    let err = Content::load(&minimal_files("#@\u{a7}#\n", "")).unwrap_err();
    assert_eq!(err.file, "levels/test.toml");
    assert!(
        err.message.contains("`\u{a7}` at (2, 0)"),
        "{}",
        err.message
    );
}

#[test]
fn patrol_routes_must_loop_and_stay_walkable() {
    let map = "#####\n#@.r#\n#...#\n#####\n";
    let good = "\"r\" = { terrain = \"floor\", creature = \"rat\", route = \"S W S\" }";
    let err = Content::load(&minimal_files(map, good)).unwrap_err();
    assert!(
        err.message.contains("leaves walkable terrain"),
        "{}",
        err.message
    );

    let not_loop = "\"r\" = { terrain = \"floor\", creature = \"rat\", route = \"S W\" }";
    let err = Content::load(&minimal_files(map, not_loop)).unwrap_err();
    assert!(err.message.contains("loop back"), "{}", err.message);

    let ok = "\"r\" = { terrain = \"floor\", creature = \"rat\", route = \"S W N E\" }";
    let content = Content::load(&minimal_files(map, ok)).unwrap();
    assert_eq!(content.level("test").unwrap().creatures[0].route.len(), 4);
}

#[test]
fn every_terrains_particle_glyphs_join_the_atlas() {
    let content = crate::test_support::builtin();
    let glyphs = content.glyphs();
    for terrain in content.terrain_defs() {
        for e in &terrain.particles {
            let kind = content.particles().kind(e.kind);
            assert!(
                kind.glyphs.chars().all(|c| glyphs.contains(&c)),
                "{}",
                terrain.id
            );
        }
    }
}

#[test]
fn bad_effects_are_reported_with_the_terrain() {
    const PATH: &str = "data/terrain/zz_ct.toml";
    let wall = "[[terrain]]\nid = \"ct_wall\"\nform = \"wall\"\nname = \"wall\"\nglyph = \"#\"\n\
                fg = \"#a0a0a0\"\nwalkable = false\ntransparent = false\n";
    let refused = |more: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(PATH, &format!("{wall}{more}"));
        Content::load(&files)
    };
    let err = refused("\n[[terrain.particles]]\nkind = \"ct_none\"\n").unwrap_err();
    assert_eq!(err.file, PATH);
    assert!(
        err.message.contains("unknown particle kind `ct_none`"),
        "{}",
        err.message
    );
    let sparks = "\n[[terrain.particles]]\nkind = \"sconce_sparks\"\n";
    let err = refused(&format!("{sparks}on = \"step\"\n")).unwrap_err();
    assert_eq!(
        err.message,
        "terrain `ct_wall`: particles: `sconce_sparks`: `step` needs a burst (`count`), and this \
         kind is continuous (`rate`)"
    );
    let err = refused("glow = nan\n").unwrap_err();
    assert!(err.message.contains("`glow` and `haze`"), "{}", err.message);
    let content = refused(sparks).expect("a placed kind");
    let wall = content.terrain(content.terrain_id("ct_wall").unwrap());
    assert_eq!(
        content.particles().kind(wall.particles[0].kind).id,
        "sconce_sparks"
    );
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

#[test]
fn a_creatures_stealth_gives_its_hide_as_the_skill_reads_it() {
    // The stealth design's §4.6: a creature's Stealth from its data is read as anyone's, its
    // Hide the skill's `hide` benefit at its value; a creature without it hides by nothing.
    use crate::skills::Effect;
    let content = builtin();
    let stealth = content.skill_id("stealth").expect("stealth");
    let hide = (content.skill(stealth).benefits.iter())
        .find(|b| b.effect == Effect::Hide)
        .expect("Stealth gives Hide");
    for c in content.creature_defs() {
        let want = c.skills.value(stealth).map_or(0, |v| hide.at(v));
        assert_eq!(c.skills.effect(&content, Effect::Hide), want, "{}", c.id);
    }
    assert!(
        content
            .creature_defs()
            .iter()
            .any(|c| c.skills.value(stealth).is_some())
    );
}

#[test]
fn creature_skills_must_exist_and_the_player_lists_none() {
    // The built-in creature table as one text, for the checks that an edit applies.
    let creatures: String = (ContentFiles::builtin().table("creatures"))
        .map(|(_, t)| t.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    for (from, to, why) in [
        (
            "skills = { listen = 30 }",
            "skills = { tracking = 30 }",
            "unknown skill `tracking`",
        ),
        (
            "ears = 1\nweight = 70000",
            "ears = 1\nweight = 70000\nskills = { stealth = 5 }",
            "the player's skills come from their race and class",
        ),
    ] {
        assert!(creatures.contains(from), "{from}");
        let mut files = ContentFiles::builtin();
        files.edit_table("creatures", |t| t.replacen(from, to, 1));
        let err = Content::load(&files).unwrap_err();
        assert!(err.message.contains(why), "{why}: {err}");
    }
    // Without a skills file, nothing may name a skill.
    let mut files = ContentFiles::builtin();
    files.remove("data/skills.toml");
    files.remove("data/skills/");
    let err = Content::load(&files).unwrap_err();
    assert!(err.message.contains("unknown skill"), "{err}");
}

#[test]
fn every_drawn_creature_has_a_rarity() {
    // Every type that a population draws names a tier.
    let content = builtin();
    let branches = content.dungeons().filter_map(|d| d.spawning.as_ref());
    let levels = content
        .levels()
        .filter_map(|l| Some(&l.spawning.as_ref()?.1));
    for s in branches.chain(levels) {
        for &c in &s.population {
            let def = content.creature(c);
            assert!(def.rarity < content.creature_rarities().len(), "{}", def.id);
        }
    }
}

/// The generic creature list strays come from: every type the
/// campaign knows that may stray, whether a population names it or not, and what lives in
/// its dungeons; never a unique, a person, a keeper, a hand-placed guardian, or an animated
/// object outside the populations.
#[test]
fn the_generic_list_is_every_hostile_type_without_uniques_or_people() {
    let content = builtin();
    let generic = |branch: &str| -> BTreeSet<&str> {
        let s = content.dungeon(branch).and_then(|d| d.spawning.as_ref());
        (s.expect(branch).generic.iter())
            .map(|&c| content.creature(c).id.as_str())
            .collect()
    };
    let barrow = generic("cealdhlaw");
    // One list for the whole campaign's open branches.
    assert_eq!(barrow, generic("fennmynster"));
    assert_eq!(barrow, generic("fyrdelf"));
    // Every hostile type of no campaign or of the Ascmearc that is no unique and no
    // animated object is in it, populations or none.
    for def in content.creature_defs() {
        let id = def.id.as_str();
        let campaign = def.campaign.as_deref();
        let player = content.creature_id("player").expect("player");
        let c = content.creature_id(id).expect("id");
        let hostile = content.stance(c, player) == Stance::Hostile;
        // The mimics come only through chests (`stray = false`), the gates only through a
        // miscast, and what another type dies into only out of its corpse (the
        // hydra's heads).
        let offspring = (content.creature_defs().iter())
            .any(|d| d.dies_into.as_ref().is_some_and(|i| i.pool.contains(&c)));
        // A Pit's warden only through its hall.
        let gate = (content.kind_is(c, "gate") || content.is_layer_boss(c)) && !def.stray;
        // A wizard's tower's own household only on its floors (docs/dev/world.md
        // "A tower's household").
        let household = !def.stray
            && (content.dungeons()).any(|d| {
                d.tower.is_some()
                    && d.spawning
                        .as_ref()
                        .is_some_and(|s| s.population.contains(&c))
            });
        let placed = def.animated.is_some()
            || def.mimic.is_some()
            || gate
            || household
            || (offspring && !def.stray);
        if hostile && !def.unique && !placed && campaign != Some("showcase") {
            assert!(
                def.stray,
                "{id}: no shipped type is marked `stray = false` yet"
            );
            assert!(barrow.contains(id), "{id} strays");
        }
    }
    for id in [
        "rat",
        "skeleton",
        "giant_leech",
        "cult_priest",
        "ogre",
        "cinder_elemental",
        // In no population: met only as strays.
        "lich",
        "hobgoblin_warlord",
        "thunderhead",
    ] {
        assert!(barrow.contains(id), "{id} strays");
    }
    for id in [
        "player",
        "bog_hag",
        "fire_drake",
        "shopkeeper",
        "duergar_trader",
        "villager",
        "innkeeper",
        "reeve",
        "sister",
        "mine_factor",
        "hermit",
        "bard",
        "gardener",
        // Neutral to the player.
        "deer",
        "dryad",
    ] {
        assert!(!barrow.contains(id), "{id} never strays");
    }
    // Sorted by type, as the draws need.
    let s = content.dungeon("fyrdelf").and_then(|d| d.spawning.as_ref());
    assert!(s.expect("fyrdelf").generic.is_sorted());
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

/// With the exploding out-of-depth draw, uncapped, anything the campaign's generic list
/// holds may come to a level-1 floor: the barrow's draw at danger 1, out of depth and rolled
/// deeper to the deepest type's level, picks that type on its band there. Rigged on the draws
/// (the stray roll, the out-of-depth roll, each deeper roll, the pick), with every draw out of
/// depth and each step deeper at 95 %.
#[test]
fn a_first_floor_draw_gone_far_above_danger_may_bring_the_deepest_type() {
    let content = builtin();
    let barrow = (content
        .dungeon("cealdhlaw")
        .and_then(|d| d.spawning.as_ref()))
    .expect("cealdhlaw");
    let once = BTreeSet::new();
    let own = content.candidates(&barrow.population, &once);
    let generic = content.candidates(&barrow.generic, &once);
    let odds = danger::Odds {
        stray: 0,
        above_danger: 100,
        deeper: 95,
        dread_one_in: 0,
        neutral: 100,
    };
    // The deepest type of the generic list, and where its band lies among the weights there.
    let (at, deepest) = (generic.iter())
        .map(|&(c, levels, _, _)| (levels.1, c))
        .max()
        .expect("a generic list");
    let weigh = |&(_, (from, to), factor, _): &danger::Candidate| {
        danger::weight(at.clamp(from, to), factor, at)
    };
    assert!(
        own.iter().all(|c| weigh(c) == 0),
        "the own folk are too weak there"
    );
    let total: u32 = generic.iter().map(weigh).sum();
    let from: u32 = (generic.iter())
        .take_while(|c| c.0 != deepest)
        .map(weigh)
        .sum();
    let candidate = *(generic.iter())
        .find(|c| c.0 == deepest)
        .expect("its candidate");
    let own_weight = weigh(&candidate);
    let band = from..from + own_weight;
    let mut rng = crate::test_support::rigged_stream("far", |r| {
        // The stray and out-of-depth rolls; one deeper for free, then a deeper roll under 95 for
        // each level further, and one of 95.
        r.below(100);
        r.below(100);
        (2..at).all(|_| r.below(100) < 95) && r.below(100) >= 95 && band.contains(&r.below(total))
    });
    let drawn = danger::draw(&mut rng, &own, &generic, 1, &odds).expect("a draw");
    // A family's draw gives its member of that level.
    assert_eq!(drawn, danger::member(candidate, at));
}

#[test]
fn builtin_races_classes_and_signs_are_named_and_described() {
    let content = builtin();
    // Every race offers names, and every scenario names its character.
    for race in &content.races().list {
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
        assert!(!race.description.is_empty() && !race.name.is_empty());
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
fn scenario_characters_and_race_eyes_must_exist() {
    let bad = "name = \"B\"\nstart_level = \"hub\"\n\
               character = { race = \"orc\", class = \"warrior\" }\n";
    let mut files = ContentFiles::builtin();
    files.insert("scenarios/bad.toml", bad);
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "scenarios/bad.toml");
    assert!(
        err.message.contains("character: unknown race `orc`"),
        "{}",
        err.message
    );
    // A race's eyes are a known vision profile.
    let mut files = ContentFiles::builtin();
    let races = files.get("data/races.toml").unwrap().replacen(
        "vision = \"darkvision\"",
        "vision = \"tremorsense\"",
        1,
    );
    files.insert("data/races.toml", &races);
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "data/races.toml");
    assert!(
        err.message.contains("unknown vision profile `tremorsense`"),
        "{}",
        err.message
    );
}

#[test]
fn levels_place_lights_and_set_ambient_light() {
    let mut files = minimal_files(
        "#@T#\n",
        "\"T\" = { terrain = \"floor\", light = \"torch\" }",
    );
    let text = files
        .get("levels/test.toml")
        .unwrap()
        .replace("name = \"Test\"", "name = \"Test\"\nambient = [1, 2, 3, 4]");
    files.insert("levels/test.toml", &text);
    let content = Content::load(&files).unwrap();
    let level = content.level("test").unwrap();
    assert_eq!(level.ambient, crate::light::Light::new(1, 2, 3, 4));
    assert_eq!(
        level.lights.get(&Pos::new(2, 0)).copied(),
        content.light_id("torch")
    );
}

/// The light slots are the lights file's `slots`: from 1 to 96, and a file's own number wins
/// over the one a file without it takes.
#[test]
fn the_light_slots_are_the_files_within_what_the_renderer_holds() {
    let with = |slots: &str| {
        let mut files = ContentFiles::builtin();
        files.replace_in_table("lights", "slots = 64\n", slots);
        Content::load(&files).map(|content| content.light_slots())
    };
    assert_eq!(with("slots = 7\n").unwrap(), 7);
    assert_eq!(with("slots = 96\n").unwrap(), 96);
    assert_ne!(
        with("").unwrap(),
        7,
        "a file that names none takes the default"
    );
    for bad in ["slots = 0\n", "slots = 97\n"] {
        let err = with(bad).unwrap_err();
        assert!(err.message.contains("`slots`"), "{bad}: {}", err.message);
    }
}

#[test]
fn light_references_are_validated() {
    let unknown = "\"T\" = { terrain = \"floor\", light = \"ct_sun\" }";
    let err = Content::load(&minimal_files("#@T#\n", unknown)).unwrap_err();
    assert!(
        err.message.contains("unknown light `ct_sun`"),
        "{}",
        err.message
    );

    let mut files = ContentFiles::builtin();
    let lights = files.table_text("lights");
    files.insert(
        "data/lights.toml",
        &format!(
            "{lights}\n[[light]]\nid = \"ct_fire\"\ncolor = [1, 1, 1, 0]\nradius = 3\n\
             stability.dips = {{ depth = 0.1, every = 1, length = 2 }}\n"
        ),
    );
    let err = Content::load(&files).unwrap_err();
    assert!(
        err.message.contains("light `ct_fire`: stability: dips"),
        "{}",
        err.message
    );

    let mut files = minimal_files("#@#\n", "");
    files.insert(
        "scenarios/test.toml",
        "name = \"T\"\nstart_level = \"test\"\nvision = \"x-ray\"\n",
    );
    let err = Content::load(&files).unwrap_err();
    assert!(
        err.message.contains("vision profile `x-ray`"),
        "{}",
        err.message
    );

    let mut files = minimal_files("#@#\n", "");
    files.insert(
        "scenarios/test.toml",
        "name = \"T\"\nstart_level = \"test\"\nwield = [\"ct_torch\"]\n",
    );
    let err = Content::load(&files).unwrap_err();
    assert!(err.message.starts_with("wield: "), "{}", err.message);
}

#[test]
fn stairs_and_scenarios_may_lead_into_dungeon_branches() {
    let content = crate::test_support::builtin();
    assert!(
        content.has_level("showcase", "depths:8") && !content.has_level("showcase", "depths:9")
    );
    let (branch, depth) = content.branch_level("depths:3").unwrap();
    assert_eq!((branch.id.as_str(), depth), ("depths", 3));

    let with_target = |to: &str| {
        let mut files = ContentFiles::builtin();
        let hub = files
            .get("campaigns/showcase/levels/hub.toml")
            .unwrap()
            .to_string();
        files.insert(
            "campaigns/showcase/levels/hub.toml",
            &hub.replace("to = \"vast\"", &format!("to = \"{to}\"")),
        );
        Content::load(&files)
    };
    assert!(with_target("depths:2").is_ok());
    for bad in ["depths:9", "depths:0", "caves:1"] {
        let err = with_target(bad).unwrap_err();
        assert!(
            err.message.contains(&format!("unknown level `{bad}`")),
            "{}",
            err.message
        );
    }

    let mut files = ContentFiles::builtin();
    files.insert(
        "scenarios/deep.toml",
        "name = \"D\"\nstart_level = \"depths:9\"\n",
    );
    let err = Content::load(&files).unwrap_err();
    assert!(
        err.message.contains("unknown start level"),
        "{}",
        err.message
    );
}

#[test]
fn vaults_are_validated() {
    let cases = [
        ("####\n#..#\n####\n", "needs at least one entrance"),
        ("##+##\n#.<.#\n#####\n", "cannot have stairs"),
        ("##+##\n#...#\n#.#.#\n##.##\n", "must be solid"),
        ("+###\n#..#\n####\n", "not on a corner"),
    ];
    for (map, expected) in cases {
        let mut files = ContentFiles::builtin();
        files.insert(
            "vaults/bad.toml",
            &format!("name = \"Bad\"\nmap = '''\n{map}'''\n"),
        );
        let err = Content::load(&files).unwrap_err();
        assert_eq!(err.file, "vaults/bad.toml");
        assert!(err.message.contains(expected), "{map}: {}", err.message);
    }
    let content = crate::test_support::builtin();
    let shrine = (content.vaults().iter()).find(|v| v.id() == "shrine");
    assert_eq!(shrine.expect("the shrine").entrances.len(), 3);
}

#[test]
fn outdoor_vaults_are_open() {
    let load = |map: &str, kind: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(
            "vaults/ruin.toml",
            &format!("name = \"Ruin\"\nkind = \"{kind}\"\nmap = '''\n{map}'''\n"),
        );
        Content::load(&files)
    };
    // Open ground (spaces) and walkable cells on the edge are ways in; no doors needed.
    let vault = load(" ### \n #.  \n ### \n", "outdoor").expect("an open ruin");
    let ruin = vault
        .vaults()
        .iter()
        .find(|v| v.id() == "ruin")
        .expect("ruin");
    assert!(ruin.is_outdoor());
    assert!(ruin.entrances.len() > 5);
    // A ruin with no open edge has no way in.
    let err = load("###\n###\n###\n", "outdoor").unwrap_err();
    assert!(
        err.message.contains("needs an open cell on its edge"),
        "{}",
        err.message
    );
    assert!(load("###\n#.#\n###\n", "overworld").is_err());
}

/// The built-in content plus a level `stream` with `map` and `legend`.
fn stream(map: &str, legend: &str) -> Result<Content, ContentError> {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/stream.toml",
        &format!("name = \"Stream\"\nmap = '''\n{map}'''\n[legend]\n{legend}"),
    );
    Content::load(&files)
}

#[test]
fn legend_arrows_are_running_water_with_a_flow() {
    let content = stream("#####\n#→⇓↙#\n#####\n", "").unwrap();
    let level = content.level("stream").unwrap();
    let running = content.terrain_id("running_water").unwrap();
    assert!(content.terrain(running).flows());
    assert!(
        !content
            .terrain(content.terrain_id("water").unwrap())
            .flows()
    );
    assert_eq!(level.terrain[Pos::new(1, 1)], running);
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
    let slow = "\"s\" = { terrain = \"running_water\", flow = \"N\", flow_speed = 40 }\n";
    let content = stream("###\n#s#\n###\n", slow).unwrap();
    let flow = content.level("stream").unwrap().flow[&Pos::new(1, 1)];
    assert_eq!(flow, Flow::new(Dir::N, 40));
}

#[test]
fn flow_is_required_on_running_water_and_only_there() {
    let cases = [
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
            "flow = \"Down\"",
        ),
    ];
    for (legend, expected) in cases {
        let err = stream("###\n#s#\n###\n", legend).unwrap_err();
        assert_eq!(err.file, "levels/stream.toml");
        assert!(err.message.contains(expected), "{legend}: {}", err.message);
    }
}

#[test]
fn water_animations_are_checked() {
    let pool = |more: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(
            "data/terrain/zz_ct.toml",
            &format!("[[terrain]]\nid = \"ct_pool\"\nform = \"ground\"\nname = \"pool\"\nglyph = \".\"\nfg = \"#808080\"\n{more}\n"),
        );
        Content::load(&files).unwrap_err()
    };
    for (anim, expected) in [
        (
            "anim = { kind = \"wave\", glint = -1 }",
            "finite and not negative",
        ),
        (
            "anim = { kind = \"flow\", speed = -1 }",
            "finite and not negative",
        ),
    ] {
        let err = pool(anim);
        assert!(err.message.contains(expected), "{anim}: {}", err.message);
    }
    // Foam needs running water to foam in.
    let err = pool("\n[[terrain.particles]]\nkind = \"foam\"\non = \"obstacle\"");
    assert!(
        err.message.contains("need a `flow` animation"),
        "{}",
        err.message
    );
}

#[test]
fn every_object_has_a_glyph_color_material_and_weight() {
    let content = crate::test_support::builtin();
    let objects = content.object_defs();
    // With a corpse for every creature type but the player, and the magic base items.
    // And a grimoire for every spell scroll.
    assert!((15..=800).contains(&objects.len()), "{}", objects.len());
    let glyphs = content.glyphs();
    for def in objects {
        assert!(def.weight > 0 && glyphs.contains(&def.glyph), "{}", def.id);
        assert!(!content.material(def.material()).name.is_empty());
        assert_eq!(
            content
                .object_id(&def.id)
                .map(|id| content.object(id).id.as_str()),
            Some(def.id.as_str())
        );
    }
    let classes: BTreeSet<char> = objects.iter().map(|o| o.glyph).collect();
    for class in [')', '[', '(', '!', '?', '%', '*', '$', '=', '"'] {
        assert!(classes.contains(&class), "an object drawn `{class}`");
    }
    let materials: BTreeSet<MaterialId> = objects.iter().map(|o| o.material()).collect();
    assert!(materials.len() >= 10, "objects of many materials");
    let rubies = object::parse_stacks(&["gem:ruby*2".into()], &content).expect("rubies");
    assert_eq!(rubies[0].describe(&content), "2 rubies");
    // Every creature has a weight; the hub places objects and its kobold carries some.
    assert!(content.creature_defs().iter().all(|c| c.weight > 0));
    let hub = content.level("hub").unwrap();
    assert!(hub.objects.len() >= 8);
    assert!(hub.creatures.iter().any(|c| !c.carry.is_empty()));
}

#[test]
fn bad_objects_are_reported() {
    const PATH: &str = "data/objects/zz_ct.toml";
    let object = |fields: &str| {
        format!(
            "[[object]]\nid = \"ct_key\"\nname = \"key\"\nglyph = \"(\"\nfg = \"#ffffff\"\nclass = \"tools\"\n{fields}"
        )
    };
    let cases = [
        (
            object("materials = [\"iron\"]\nweight = 5\n"),
            "missing field `value`",
        ),
        (
            object("materials = [\"ct_ore\"]\nweight = 5\nvalue = 1\n"),
            "unknown material `ct_ore`",
        ),
        (
            object("materials = [\"iron\"]\nweight = 5\nvalue = 1\n").replace("tools", "toys"),
            "unknown item class `toys`",
        ),
        (
            object("materials = [\"iron\"]\nweight = 5\nvalue = 1\n")
                .replace("class = \"tools\"\n", ""),
            "missing field `class`",
        ),
        (
            object("materials = [\"iron\"]\nweight = 5\nvalue = 1\nkind = \"ring\"\n"),
            "`kind = \"ring\"` is of class `rings`, not `tools`",
        ),
        (
            object("materials = [\"iron\"]\nvalue = 1\n"),
            "missing field `weight`",
        ),
        (
            object("weight = 5\nvalue = 1\n"),
            "`materials` lists its parts, at least one",
        ),
        (
            object("material = \"iron\"\nweight = 5\nvalue = 1\n"),
            "unknown field `material`",
        ),
        (
            object(
                "materials = [\"iron\", { part = \"ct_part\", of = \"iron\", share = 5 }]\n\
                 weight = 5\nvalue = 1\n",
            ),
            "unknown part `ct_part`",
        ),
        (
            format!(
                "{0}\n{0}",
                object("materials = [\"iron\"]\nweight = 5\nvalue = 1\n")
            ),
            "duplicate object id `ct_key`",
        ),
    ];
    for (objects, expected) in cases {
        let mut files = ContentFiles::builtin();
        files.insert(PATH, &objects);
        let err = Content::load(&files).unwrap_err();
        assert_eq!(err.file, PATH, "{objects}");
        assert!(err.message.contains(expected), "{objects}: {}", err.message);
    }
}

#[test]
fn bad_equipment_is_reported() {
    const PATH: &str = "data/objects/zz_ct.toml";
    let object = |fields: &str| {
        format!(
            "[[object]]\nid = \"ct_key\"\nname = \"key\"\nglyph = \"(\"\nfg = \"#ffffff\"\nclass = \"tools\"\n\
             materials = [\"iron\"]\nweight = 5\nvalue = 1\n{fields}\n"
        )
    };
    // The built-in content with `objects`, and `slots` after its own.
    let load = |slots: &str, objects: &str| {
        let mut files = ContentFiles::builtin();
        files.insert(PATH, objects);
        let all = files.table_text("slots");
        files.insert("data/slots.toml", &format!("{all}{slots}"));
        Content::load(&files)
    };
    for (fields, expected) in [
        ("slot = \"wing\"", "`slot = \"wing\"` is no slot"),
        ("slot = \"head\"\ntwo_handed = true", "`two_handed` needs"),
        ("two_handed = true", "`two_handed` needs"),
        // Ranged combat: ammunition flies as far as its launcher shoots, only missile
        // weapons reload, and only what flies breaks or is lit.
        ("ammo = \"bolt\"\nrange = 5", "no `range`"),
        ("reloads = true", "only missile weapons"),
        ("breaks = 20", "`breaks` and `lit` are for things that fly"),
        (
            "ammo = \"bolt\"\nlit = \"ct_key\"",
            "must name an object that burns",
        ),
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
    ] {
        let err = load("", &object(fields)).unwrap_err();
        assert_eq!(err.file, PATH, "{fields}");
        assert!(err.message.contains(expected), "{fields}: {}", err.message);
    }
    // The data author is trusted with the numbers: none of these is refused.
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
    ] {
        assert!(load("", &object(fields)).is_ok(), "{fields}");
    }
    let staff = object("slot = \"main_hand\"\ntwo_handed = true");
    assert!(load("", &staff).is_ok());
    // A launcher pairs with the ammunition of its kind.
    let pair = format!(
        "{}{}",
        object("slot = \"head\"\nlaunches = \"bolt\"\ndamage = \"1d10+1\"\nrange = 12"),
        object("ammo = \"bolt\"").replace("\"ct_key\"", "\"ct_bolt\"")
    );
    let content = load("", &pair).expect("a crossbow and a bolt");
    let (key, bolt) = (content.object_id("ct_key"), content.object_id("ct_bolt"));
    assert!(content.fires(key.unwrap(), bolt.unwrap()));
    assert!(!content.fires(bolt.unwrap(), key.unwrap()));
    // Slots enter the fingerprint: equipment is saved by slot index.
    let wing = "\n[[slot]]\nid = \"wing\"\nname = \"wing\"\naction = \"wear\"\nmark = \"worn\"\n";
    let without = load("", &object("")).expect("loads");
    let with = load(wing, &object("")).expect("loads");
    assert_ne!(
        without.fingerprint_for("showcase"),
        with.fingerprint_for("showcase")
    );
}

#[test]
fn creature_types_have_stats_that_default_to_average() {
    use crate::stats::{Stat, Stats};
    let content = crate::test_support::builtin();
    let def = |id: &str| content.creature(content.creature_id(id).unwrap());
    assert_eq!(
        def("player").stats,
        Stats::default(),
        "the scenario gives the player's"
    );
    let rat = def("rat").stats;
    assert_eq!(
        rat.potential(Stat::Dexterity),
        rat.score(Stat::Dexterity),
        "the potential defaults to the score"
    );
    let shaman = def("kobold_shaman").stats;
    assert!(shaman.score(Stat::Willpower) > def("kobold").stats.score(Stat::Willpower));
    // A creature type without stats is average in each.
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/creatures/zz_ct.toml",
        &creature_entry("ct_plain", 'p'),
    );
    let content = Content::load(&files).unwrap();
    let plain = content.creature(content.creature_id("ct_plain").unwrap());
    assert_eq!(plain.stats, Stats::default());
}

#[test]
fn bad_creature_stats_are_reported() {
    let cases = [
        (
            "ct_rat",
            "stats = { strength = 41 }",
            "creature `ct_rat`: stats: strength 41",
        ),
        (
            "ct_rat",
            "stats = { presence = 0 }",
            "presence 0 is out of range (1 to 40)",
        ),
        (
            "ct_rat",
            "potential = { toughness = 50 }",
            "potential: toughness 50",
        ),
        (
            "ct_rat",
            "stats = { dexterity = 16 }\npotential = { dexterity = 12 }",
            "dexterity 12 is below its score 16",
        ),
        ("ct_rat", "stats = { luck = 3 }", "unknown stat `luck`"),
        (
            "player",
            "stats = { strength = 12 }",
            "the player's stats, hit points, and mana come from the scenario",
        ),
        (
            "player",
            "potential = { strength = 12 }",
            "come from the scenario",
        ),
        ("player", "base_hp = 3", "come from the scenario"),
        ("player", "mana = 3", "come from the scenario"),
        (
            "ct_rat",
            "attack = { damage = \"1d1\", name = \"bite\", verb = \"bites\" }",
            "2 to 1000 sides",
        ),
        ("ct_rat", "size = \"ct_size\"", "unknown size `ct_size`"),
        (
            "ct_rat",
            "rarity = \"ct_rarity\"",
            "unknown creature rarity `ct_rarity`",
        ),
    ];
    for (creature, fields, expected) in cases {
        let mut files = ContentFiles::builtin();
        if creature == "player" {
            let marker = "id = \"player\"\n";
            files.replace_in_table("creatures", marker, &format!("{marker}{fields}\n"));
        } else {
            let rat = format!("{}{fields}\n", creature_entry(creature, 'r'));
            files.insert("data/creatures/zz_ct.toml", &rat);
        }
        let err = Content::load(&files).unwrap_err();
        assert!(err.file.starts_with("data/creatures/"), "{fields}");
        assert!(err.message.contains(expected), "{fields}: {}", err.message);
    }
    let mut files = minimal_files("#@#\n", "");
    files.insert(
        "scenarios/test.toml",
        "name = \"T\"\nstart_level = \"test\"\nstats = { willpower = 99 }\n",
    );
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "scenarios/test.toml");
    assert!(err.message.contains("willpower 99"), "{}", err.message);
    let mut files = minimal_files("#@#\n", "");
    files.insert(
        "scenarios/test.toml",
        "name = \"T\"\nstart_level = \"test\"\nspells = [\"ct_spell\"]\n",
    );
    let err = Content::load(&files).unwrap_err();
    assert_eq!(err.file, "scenarios/test.toml");
    assert!(
        err.message.contains("unknown spell `ct_spell`"),
        "{}",
        err.message
    );
}

#[test]
fn levels_place_objects_by_legend_and_by_pile() {
    let map = "#####\n#.d.#\n#####\n";
    let legend = "\"d\" = { terrain = \"floor\", objects = [\"dagger\", \"arrow*12\", \"dagger*2\"] }\n\
                  [[pile]]\nat = [3, 1]\nobjects = [\"gold_coin*5\", \"gold_coin*2\"]\n\
                  [[pile]]\nat = [2, 1]\nobjects = [\"gem:ruby\"]\n";
    let content = stream(map, legend).unwrap();
    let level = content.level("stream").unwrap();
    let id = |name: &str| content.object_id(name).unwrap();
    let stack = |name: &str, count| crate::object::Stack::new(id(name), count);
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
    let map = "###\n#k#\n###\n";
    let kobold = "\"k\" = { terrain = \"floor\", creature = \"kobold\"";
    let content = stream(
        map,
        &format!("{kobold}, status = [\"blessed\", \"weakened*2\"] }}\n"),
    )
    .unwrap();
    let spawn = &content.level("stream").unwrap().creatures[0];
    let id = |name: &str| content.status_id(name).unwrap();
    assert_eq!(spawn.status, [(id("blessed"), 1), (id("weakened"), 2)]);
    for (status, why) in [
        ("\"blest\"", "unknown status `blest`"),
        ("\"blessed*4\"", "more than its 3 degrees"),
        ("\"blessed*0\"", "count must be"),
    ] {
        let legend = format!("{kobold}, status = [{status}] }}\n");
        let err = stream(map, &legend).unwrap_err();
        assert!(err.message.contains(why), "{status}: {}", err.message);
    }
}

#[test]
fn misplaced_objects_are_reported() {
    let cases = [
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
    ];
    for (legend, expected) in cases {
        let err = stream("###\n#x#\n###\n", &format!("{legend}\n")).unwrap_err();
        assert_eq!(err.file, "levels/stream.toml");
        assert!(err.message.contains(expected), "{legend}: {}", err.message);
    }
}

/// `advance:` names a spell by its id beside the skills and weapon skills: a spell may
/// not take a skill's id.
#[test]
fn a_spell_with_a_skills_id_is_refused() {
    let mut files = ContentFiles::builtin();
    files.replace_in_table("spells", "id = \"frost\"", "id = \"stealth\"");
    let err = Content::load(&files).expect_err("refused");
    assert!(err.message.contains("has a skill's id"), "{err:?}");
}
