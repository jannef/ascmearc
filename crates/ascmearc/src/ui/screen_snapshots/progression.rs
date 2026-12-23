//! Screen snapshot cases (`super`): level-ups, skill rolls, talents, the background story,
//! and birth signs.

use super::*;

cases! {
    // Progression: a warrior gaining levels 2 and 3 at once (the level-up screen opens by
    // itself), their talent pick, and the Talents page.
    level_up_rolls: Case {
        name: "level-up-rolls",
        character: Some("human,warrior"),
        actions: "xp:461",
        size: (100, 40),
        ..BASE
    },
    // A wizard's level 2: the spells listed under their schools, each with its value, meter, and
    // dice; Blink's school, not trained, a line without a letter.
    level_up_rolls_spells: Case {
        name: "level-up-rolls-spells",
        seed: Some(1),
        character: Some("human,wizard"),
        actions: "read:l xp:461",
        size: (100, 50),
        ..BASE
    },
    // A witch's second page at the smallest console, in Finnish.
    level_up_rolls_page: Case {
        name: "level-up-rolls-page",
        character: Some("human,witch"),
        actions: "xp:20000 levelup:auto xp:8000",
        keys: Some(">"),
        size: (80, 25),
        lang: Some("fi"),
        ..BASE
    },
    level_up_talent: Case {
        name: "level-up-talent",
        character: Some("human,warrior"),
        actions: "xp:461 advance:athletics*6",
        size: (100, 40),
        ..BASE
    },
    // A dwarf's level 10 (docs/dev/character.md): its skill rolls spent, the free Sworn foe comes
    // before the level's other picks, Sworn foe alone listed.
    level_up_free: Case {
        name: "level-up-free",
        character: Some("dwarf,warrior"),
        actions: "xp:20000 levelup:auto xp:8000 advance:athletics*2",
        size: (100, 40),
        ..BASE
    },
    // A dwarf who took Slayer's Oath at creation: the character screen's `Oath kills` row,
    // there from the oath on.
    character_screen_oath: Case {
        name: "character-screen-oath",
        character: Some("dwarf,warrior"),
        talents: Some("sworn_foe:kobold,slayers_oath:kobold,hardy"),
        run: true,
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    level_up_choice: Case {
        name: "level-up-choice",
        character: Some("human,warrior"),
        actions: "xp:461 advance:athletics*6",
        // Skill focus's letter on the talent list.
        keys: Some("s"),
        size: (100, 40),
        ..BASE
    },
    talents_screen: Case {
        name: "talents-screen",
        character: Some("dwarf,warrior"),
        run: true,
        screen: Some("talents"),
        size: (100, 40),
        ..BASE
    },
    // Two profane gifts: the Profane group last among the player's own, a boon and a
    // bane (a flaw).
    talents_screen_profane: Case {
        name: "talents-screen-profane",
        character: Some("dwarf,warrior"),
        actions: "gift:oak_hearted gift:hungering",
        screen: Some("talents"),
        size: (100, 40),
        ..BASE
    },
    // A half-elf: a human holding the Half-elf template, "(template)".
    talents_screen_half_elf: Case {
        name: "talents-screen-half-elf",
        character: Some("half_elf,bard"),
        run: true,
        screen: Some("talents"),
        size: (100, 40),
        ..BASE
    },
    // A level-3 wizard's pick, School focus for evocation: the Spellcraft tree, Arcane
    // training among the class abilities.
    talents_screen_spellcraft: Case {
        name: "talents-screen-spellcraft",
        character: Some("human,wizard"),
        actions: "xp:587 talent:school_focus:evocation advance:spellcraft*10",
        screen: Some("talents"),
        size: (100, 40),
        ..BASE
    },
    // The Ascmearc's pedlar met on the road east of Cēaptūn: the one dialog, which
    // must be answered.
    encounter_pedlar: Case {
        name: "encounter-pedlar",
        scenario: "ascmearc",
        actions: "move:E*7 meet:road_pedlar",
        ..BASE
    },
    // A story talent: the flux gave this warrior Hardy, "(story)".
    talents_screen_story: Case {
        name: "talents-screen-story",
        scenario: "ascmearc",
        seed: Some(107),
        character: Some("human,warrior"),
        run: true,
        screen: Some("talents"),
        size: (100, 40),
        ..BASE
    },
    // The background story: opened by the app as the run New run's summary started
    // begins (the showcase's character, its seed), then page 8 of a kit run, and page 8 of a
    // scenario's own character, who has none.
    story_screen: Case {
        name: "story-screen",
        screen: Some("summary"),
        keys: Some("Enter"),
        size: (100, 36),
        ..BASE
    },
    story_page: Case {
        name: "story-page",
        character: Some("dwarf,warrior"),
        run: true,
        screen: Some("character"),
        keys: Some("8"),
        size: (112, 36),
        ..BASE
    },
    story_page_none: Case {
        name: "story-page-none",
        run: true,
        screen: Some("character"),
        keys: Some("8"),
        ..BASE
    },
    // A Unicorn (seed 12) after Horn's grace: the Birth sign group, the grace greyed out while
    // Graceless.
    abilities_menu_sign: Case {
        name: "abilities-menu-sign",
        seed: Some(12),
        character: Some("human,warrior"),
        actions: "afflict:bleeding*2 afflict:poisoned*3 use:horns_grace",
        screen: Some("abilities"),
        ..BASE
    },
    // A Fire-born warrior (a Fire Kraken) after a Blaze: the Birth sign group, burnt out.
    abilities_menu_blaze: Case {
        name: "abilities-menu-blaze",
        seed: Some(15),
        character: Some("human,warrior"),
        actions: "use:blaze",
        screen: Some("abilities"),
        ..BASE
    },
    // A Wyvern warrior (seed 2) who picked Fire breath and breathed it: the Birth sign
    // group, drained.
    abilities_menu_fire_breath: Case {
        name: "abilities-menu-fire-breath",
        seed: Some(2),
        character: Some("human,warrior"),
        actions: "xp:200000 talent:fire_breath advance:athletics*66 talent:hardy talent:healthy \
                  talent:unbowed talent:brawn talent:mighty_kick talent:breaker \
                  use:fire_breath:11,15",
        screen: Some("abilities"),
        ..BASE
    },
    // A Barghest warrior (seed 21) in the arena who picked Hound's bay and howled: the
    // kobolds who heard it flee.
    abilities_menu_hounds_bay: Case {
        name: "abilities-menu-hounds-bay",
        scenario: "arena",
        seed: Some(21),
        character: Some("human,warrior"),
        actions: "xp:200000 talent:hounds_bay levelup:auto use:hounds_bay",
        screen: Some("abilities"),
        ..BASE
    },
    // A wizard with Blood magic, after giving blood for mana: the Talents group.
    abilities_menu_blood_magic: Case {
        name: "abilities-menu-blood-magic",
        seed: Some(4),
        character: Some("elf,wizard"),
        actions: "xp:133334 talent:blood_magic levelup:auto drain:20 use:blood_magic",
        screen: Some("abilities"),
        ..BASE
    },
}

/// The skill-roll step at the smallest console: a thief's search marks set a bigger die,
/// and each skill shows the dice a roll on it adds. Every turn of searching gives Search, Spot,
/// and Detect traps ten marks here, so ten turns give each a hundred.
#[test]
fn level_up_rolls_marks() {
    let ten_marks = |text: &str| {
        let on = "on = \"search\", chance = ";
        let (before, after) = text.split_once(on).expect("marks on a search");
        let rest = after.trim_start_matches(|c: char| c.is_ascii_digit());
        format!("{before}{on}1000{rest}")
    };
    let search = ten_marks(include_str!(
        "../../../../../assets/data/skills/search.toml"
    ));
    let spot = ten_marks(include_str!("../../../../../assets/data/skills/spot.toml"));
    let traps = ten_marks(include_str!(
        "../../../../../assets/data/skills/detect_traps.toml"
    ));
    let mut files = ascmearc_assets::files();
    files.insert("data/skills/search.toml", &search);
    files.insert("data/skills/spot.toml", &spot);
    files.insert("data/skills/detect_traps.toml", &traps);
    let content = Arc::new(Content::load(&files).expect("content"));
    let case = Case {
        name: "level-up-rolls-marks",
        character: Some("human,thief"),
        actions: "search:10 xp:461",
        keys: Some("Down Down Down"),
        size: (80, 25),
        ..BASE
    };
    check_with(&case, content);
}
