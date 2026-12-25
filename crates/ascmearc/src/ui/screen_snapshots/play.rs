//! Screen snapshot cases (`super`): the map view: look mode, the questions a step asks, hunger's
//! stops, overworld encounters, the message line after long work, and a creature unnoticed in
//! view.

use super::*;

/// Look mode with a wizard's Knowledge: the skeleton below it says what it resists on the
/// hint's row, in words; the rotting drake above it says nothing more.
#[test]
fn looking_with_knowledge() {
    let mut files = ascmearc_assets::files();
    files.insert(
        "levels/look_lore.toml",
        "name = \"Lore\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
         #####\n#s.d#\n#@..#\n#####\n'''\n[legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"s\" = { terrain = \"floor\", creature = \"skeleton\" }\n\
         \"d\" = { terrain = \"floor\", creature = \"rotting_drake\" }\n",
    );
    files.insert(
        "scenarios/look_lore.toml",
        "name = \"L\"\nstart_level = \"look_lore\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    for (name, keys) in [
        ("look-knowledge-tells", "l Up"),
        ("look-knowledge-silent", "l Up Right Right"),
    ] {
        let case = Case {
            name,
            scenario: "look_lore",
            character: Some("human,wizard"),
            run: true,
            keys: Some(keys),
            ..BASE
        };
        check_with(&case, content.clone());
    }
}

/// A creature in plain sight that the player has not noticed draws nothing: no glyph, no
/// mark, no message, and look mode on its cell finds only the floor. The goblin two cells off in the bright hall is noticed at once; the kobold at
/// the far end, a master lurker here (Dexterity 25, Stealth 200), can never be noticed from there.
#[test]
fn an_unnoticed_creature_in_view_draws_nothing() {
    let mut files = ascmearc_assets::files();
    let kobold = include_str!("../../../../../assets/data/creatures/kobold.toml")
        .replacen("light = \"torch\"\n", "", 1)
        .replacen("dexterity = 13", "dexterity = 25", 1)
        .replacen(
            "weapon_skills = { spears = 10 }",
            "skills = { stealth = 200 }\nweapon_skills = { spears = 10 }",
            1,
        );
    files.insert("data/creatures/kobold.toml", &kobold);
    files.insert(
        "levels/unnoticed.toml",
        "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
         #############\n#@.g.......k#\n#...........#\n#############\n'''\n[legend]\n\
         \".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"g\" = { terrain = \"floor\", creature = \"goblin\" }\n\
         \"k\" = { terrain = \"floor\", creature = \"kobold\" }\n",
    );
    files.insert(
        "scenarios/unnoticed.toml",
        "name = \"U\"\nstart_level = \"unnoticed\"\nseed = 7\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    // Look mode on each one's cell: the goblin is there; on the kobold's, only the floor.
    for (name, keys) in [
        ("unnoticed-look-goblin", "l Right Right"),
        (
            "unnoticed-look-kobold",
            "l Right Right Right Right Right Right Right Right Right Right",
        ),
    ] {
        let case = Case {
            name,
            scenario: "unnoticed",
            run: true,
            keys: Some(keys),
            ..BASE
        };
        check_with(&case, content.clone());
    }
}

/// Look mode over a seal gate the planner set on Grundlēas's fifth floor (the
/// `seal_puzzle` scenario at seed 10, whose `<` sees a gate two cells north) names the gate
/// and its sign.
#[test]
fn looking_at_a_seal_gate() {
    let case = Case {
        name: "look-seal-gate",
        scenario: "seal_puzzle",
        seed: Some(10),
        run: true,
        keys: Some("l Up Up"),
        ..BASE
    };
    check(&case);
}

/// Look mode on the courtyard a month into the snow (the `winter` scenario's Frostmere
/// dawn, then a month and six hours on: midday, as the moons' orbits leave that dawn
/// dark) names how deep the snow lies on the grass.
#[test]
fn looking_at_snow() {
    let case = Case {
        name: "look-snow",
        scenario: "winter",
        run: true,
        actions: "skip:726h",
        keys: Some("l Up"),
        ..BASE
    };
    check(&case);
}

/// A dungeon's first floor's `<` is the way out, and says so on the message line as the player
/// steps back onto it, and look mode on it names where it leads.
#[test]
fn the_way_out_of_a_dungeon() {
    for (name, keys) in [("way-out-step", None), ("way-out-look", Some("l"))] {
        let case = Case {
            name,
            run: true,
            actions: "travel:depths:1 move:E move:W",
            keys,
            ..BASE
        };
        check(&case);
    }
}

/// Look mode on a floor above the ground names what is far below an air cell: the ground
/// seen through the west window ("Open air. Far below: grass."), the deer grazing there as it
/// stood, and the dagger in the grass; over the window itself, the window.
#[test]
fn looking_far_below() {
    for (name, keys) in [
        (
            "look-below-ground",
            "l Left Left Left Left Left Left Left Left",
        ),
        (
            "look-below-deer",
            "l Left Left Left Left Left Left Left Left Left Left Left Left Left Left Down",
        ),
        (
            "look-below-dagger",
            "l Left Left Left Left Left Left Left Left Left Left Left Left Left",
        ),
        ("look-below-window", "l Left Left Left Left Left Left Left"),
    ] {
        let case = Case {
            name,
            scenario: "tower",
            actions: "ascend",
            keys: Some(keys),
            ..BASE
        };
        check(&case);
    }
}

/// The map on the seamless surface (`walk`) beside a corner where four chunks meet: the
/// Hall's square west, made `void` (`ui/chunked_tests.rs`'s content: a terrain the walk makes no
/// square of), unmade (solid and unknown), and three made land squares,
/// (47, 23) the player's, (46, 24) south-west and (47, 24) south (`chunked_tests.rs`). The made
/// ones draw as one map with no seam; the Hall's draws nothing, as unknown cells do, never stale
/// or garbage cells.
#[test]
fn a_four_chunk_corner_beside_an_unmade_square() {
    let case = Case {
        name: "walk-chunk-corner",
        scenario: "walk",
        actions: "goto:5640,2879 wait",
        ..BASE
    };
    let app = check_map(&case, [960, 540], crate::ui::chunked_tests::CONTENT.clone());
    let grid = app.client.map_grid();
    let hall = ascmearc_simulation::chunk::Chunk::of(Pos::new(5639, 2879));
    let cols = grid.console.cols() as i32;
    let mut shown = 0;
    for (i, cell) in grid.console.cells().iter().enumerate() {
        let p = Pos::new(
            grid.level_origin.x + i as i32 % cols,
            grid.level_origin.y + i as i32 / cols,
        );
        if ascmearc_simulation::chunk::Chunk::of(p) == hall {
            assert!(cell.is_none(), "{p:?} of the unmade square drew {cell:?}");
            shown += 1;
        }
    }
    assert!(shown > 0, "the unmade square is in the map");
}

/// The go menu offers its keys on the message line, a place picked says what is there, the edge
/// of what the player knows too, and look mode names the key that walks.
#[test]
fn the_go_menu_as_text() {
    let content = go_content();
    for (name, keys, lang) in [
        ("go-menu", ".", None),
        ("go-menu-finnish", ".", Some("fi")),
        ("go-place", ". Tab", None),
        ("go-place-finnish", ". Tab", Some("fi")),
        ("go-edge", ". Tab Tab", None),
        ("go-look", ". l", None),
    ] {
        let case = Case {
            name,
            scenario: "go",
            run: true,
            keys: Some(keys),
            lang,
            ..BASE
        };
        check_with(&case, content.clone());
    }
}

/// Scenario `go`: a lit room with a dagger two steps off, stairs beyond it, and a passage out of
/// it that bends out of sight.
fn go_content() -> Arc<Content> {
    let mut files = ascmearc_assets::files();
    files.insert(
        "levels/go.toml",
        "name = \"Go\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
         ###########\n#.........#\n#@.d...>..#\n#.........#\n####.######\n#.........#\n\
         ###########\n'''\n[legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"d\" = { terrain = \"floor\", objects = [\"dagger\"] }\n\
         \">\" = { terrain = \"stairs_down\", to = \"go\" }\n",
    );
    files.insert("scenarios/go.toml", "name = \"G\"\nstart_level = \"go\"\n");
    Arc::new(Content::load(&files).expect("content"))
}

/// Look mode's Tab goes to the creatures in sight, the nearest first, then to the places the go
/// menu picks from, and round again; Shift+Tab goes back.
#[test]
fn look_modes_tab_goes_to_creatures_then_places() {
    let case = Case {
        scenario: "hall",
        run: true,
        ..BASE
    };
    let content = hall_content();
    let at = |keys: &str| {
        let mut app = start(&case, content.clone());
        press_keys(&mut app, keys);
        match *app.client.mode() {
            InputMode::Look(at) => at,
            other => panic!("{keys}: {other:?}"),
        }
    };
    let [near, next, dagger] = [Pos::new(52, 1), Pos::new(77, 19), Pos::new(38, 10)];
    assert_eq!(at("l Tab"), near);
    assert_eq!(at("l Tab Tab"), next);
    assert_eq!(at("l Tab Tab Tab Tab Tab"), dagger);
    assert_eq!(at("l Tab Tab Shift+Tab"), near);
    let places = start(&case, content.clone());
    let places = places.game().world.perception().places();
    let last = places.last().expect("a place").at;
    assert_eq!(at("l Shift+Tab"), last);
    assert_eq!(at("l Shift+Tab Tab"), near, "round again");
}

/// The panel beside the cursor, in the smallest window: a creature, a thing, a cell remembered
/// and one unknown, and at each edge of the screen, where it stays whole, off the cursor, and off the line
/// from the player.
#[test]
fn the_look_panel_as_text() {
    let small = Case {
        run: true,
        size: (80, 24),
        ..BASE
    };
    let hall = hall_content();
    for (name, keys, lang) in [
        ("look-top-edge", "l Tab", None),
        ("look-top-edge-finnish", "l Tab", Some("fi")),
        ("look-bottom-edge", "l Tab Tab", None),
        ("look-right-edge", "l Tab Tab Tab", None),
        ("look-left-edge", "l Tab Tab Tab Tab", None),
        ("look-thing", "l Tab Tab Tab Tab Tab", None),
    ] {
        let case = Case {
            name,
            scenario: "hall",
            keys: Some(keys),
            lang,
            ..small
        };
        check_with(&case, hall.clone());
    }
    // From the passage the dagger in the room is out of sight; from the room, the passage unknown.
    let (away, back) = ("goto:8,5 wait", "l Left Left Left Left Left Up Up Up");
    let go = go_content();
    for (name, actions, keys, lang) in [
        ("look-remembered", away, back, None),
        ("look-remembered-finnish", away, back, Some("fi")),
        ("look-unknown", "", "l Down Down Down", None),
    ] {
        let case = Case {
            name,
            scenario: "go",
            actions,
            keys: Some(keys),
            lang,
            ..small
        };
        check_with(&case, go.clone());
    }
}

/// Scenario `hall`: a lit hall as large as the map of an 80 by 24 window, a goblin at each edge
/// of it, and a dagger beside the player in the middle.
pub(super) fn hall_content() -> Arc<Content> {
    let mut map = vec![vec!['.'; 80]; 21];
    map[0].fill('#');
    map[20].fill('#');
    for row in &mut map {
        (row[0], row[79]) = ('#', '#');
    }
    map[10][40] = '@';
    map[10][38] = 'd';
    for (x, y) in [(52, 1), (1, 10), (78, 5), (77, 19)] {
        map[y][x] = 'g';
    }
    let map: Vec<String> = map.into_iter().map(String::from_iter).collect();
    let level = format!(
        "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n{}\n'''\n[legend]\n\
         \".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
         \"g\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
         \"d\" = {{ terrain = \"floor\", objects = [\"dagger\"] }}\n",
        map.join("\n")
    );
    let mut files = ascmearc_assets::files();
    files.insert("levels/hall.toml", &level);
    files.insert(
        "scenarios/hall.toml",
        "name = \"H\"\nstart_level = \"hall\"\n",
    );
    Arc::new(Content::load(&files).expect("content"))
}

/// The go menu's own keys: Tab and Shift+Tab pick a place, Enter walks there as the core action
/// does, `l` goes on to look mode with the cursor on it, whose Enter walks there too; a
/// movement key and Esc still answer with a place picked.
#[test]
fn the_go_menu_walks_to_the_place_picked() {
    let content = go_content();
    let case = Case {
        scenario: "go",
        run: true,
        ..BASE
    };
    let app = |keys: &str| {
        let mut app = start(&case, content.clone());
        press_keys(&mut app, keys);
        while app.game().world.run_pending() {
            app.client.run_mut().expect("a run").go_on();
        }
        app
    };
    let at = |keys: &str| {
        let app = app(keys);
        assert_eq!(*app.client.mode(), InputMode::Normal, "{keys}");
        app.game().world.player_pos()
    };
    let places = app("").game().world.perception().places();
    assert!(places.len() > 2);
    let (first, last) = (places[0], places[places.len() - 1]);
    for (keys, picked) in [
        (". Tab", first),
        (". Tab Tab Shift+Tab", first),
        (". Shift+Tab", last),
    ] {
        assert_eq!(
            *app(keys).client.mode(),
            InputMode::Go(Some(picked)),
            "{keys}"
        );
    }
    assert_eq!(*app(". Tab l").client.mode(), InputMode::Look(first.at));
    assert_eq!(at(". Tab Enter"), first.at);
    assert_eq!(at(". Tab l Enter"), first.at);
    assert_eq!(at(". Tab Down"), at("Alt+Down"));
    assert_eq!(at(". Tab Esc"), at(""));
}

/// The map stays still while look mode's cursor is on the screen, scrolls to it when it goes off,
/// or starts off it on a place the go menu picked, stays there while it moves back over what is
/// shown, and returns to the player when look mode ends.
#[test]
fn the_map_scrolls_to_a_cursor_off_the_screen() {
    let mut files = ascmearc_assets::files();
    let row = format!("#@{}>#", ".".repeat(196));
    let wall = "#".repeat(row.len());
    files.insert(
        "levels/long.toml",
        &format!(
            "name = \"Long\"\nambient = [255, 255, 255, 0]\nmap = '''\n{wall}\n{row}\n{wall}\n'''\n\
             [legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
             \"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \">\" = {{ terrain = \"stairs_down\", to = \"long\" }}\n"
        ),
    );
    files.insert(
        "scenarios/long.toml",
        "name = \"L\"\nstart_level = \"long\"\n",
    );
    let case = Case {
        scenario: "long",
        actions: "goto:197,1 wait goto:1,1 wait",
        ..BASE
    };
    let mut app = start(&case, Arc::new(Content::load(&files).expect("content")));
    let resized = crate::frontend::InputEvent::Resized {
        size: [960, 540],
        scale: 1.0,
    };
    app.client.frame(&[resized], 0.0);
    let cols = app.console().cols() as i32;
    let mut left = |keys: &str| {
        press_keys(&mut app, keys);
        // The scroll begins, and is over.
        app.client.frame(&[], 1.0);
        app.client.frame(&[], 1.0);
        app.client.map_grid().level_origin.x
    };
    // The cursor starts on the player's cell, 1.
    assert_eq!(left(&format!("l{}", " Right".repeat(cols as usize - 2))), 0);
    let scrolled = left("Right");
    assert!((1..=cols).contains(&scrolled), "{scrolled}");
    assert_eq!(left("Left Left Left"), scrolled);
    assert_eq!(left("Esc"), 0);
    // The stairs remembered at the far end, the last of the places.
    assert_eq!(left(". Shift+Tab"), 200 - cols);
    assert_eq!(left("Esc"), 0);
}

/// `.` and a direction run as Alt with it does; so does the numpad's decimal key,
/// whatever it types. Esc at the prompt takes no time.
#[test]
fn the_run_prefix_runs_as_alt_does() {
    let content = crate::test_support::CONTENT.clone();
    let case = Case { run: true, ..BASE };
    let after = |keys: &str| {
        let mut app = start(&case, content.clone());
        press_keys(&mut app, keys);
        assert_eq!(*app.client.mode(), InputMode::Normal);
        let game = app.game();
        (game.world.player_pos(), game.world.time())
    };
    let still = after("");
    let alt = after("Alt+Down");
    assert_ne!(alt.0, still.0, "the run goes somewhere");
    assert_eq!(after(". Down"), alt);
    assert_eq!(after("NumDecimal Down"), alt);
    assert_eq!(after(". Esc"), still);
}

/// `.` then a stairs key runs to the nearest known stairs that way, as the core action
/// does; the decimal key does the same.
#[test]
fn the_run_prefix_then_a_stairs_key_runs_to_the_stairs() {
    use ascmearc_simulation::content::StairsDir;
    let content = crate::test_support::CONTENT.clone();
    let case = Case { run: true, ..BASE };
    let state = |app: &App| {
        let game = app.game();
        let log: Vec<String> = game
            .world
            .messages()
            .iter()
            .map(|m| m.text.clone())
            .collect();
        (game.world.player_pos(), game.world.time(), log)
    };
    for (keys, way) in [(". >", StairsDir::Down), ("NumDecimal <", StairsDir::Up)] {
        let mut app = start(&case, content.clone());
        press_keys(&mut app, keys);
        assert_eq!(*app.client.mode(), InputMode::Normal);
        let mut core = start(&case, content.clone());
        let game = core.client.run_mut().expect("a run");
        game.world
            .apply(&ascmearc_simulation::Action::RunToStairs(way));
        assert_eq!(state(&app), state(&core), "{keys}");
    }
}

/// A run on the overworld beside the Hall that starts with `nutrition`, or if
/// that is below 0 (no run starts so hungry), has just begun to starve.
fn on_the_road(nutrition: i32) -> (Case, Arc<Content>) {
    let mut files = ascmearc_assets::files();
    let hunger = include_str!("../../../../../assets/data/hunger.toml")
        .replace("start = 3600", &format!("start = {}", nutrition.max(0)));
    files.insert("data/hunger.toml", &hunger);
    let content = Arc::new(Content::load(&files).expect("content"));
    let case = Case {
        scenario: "world",
        run: true,
        actions: if nutrition < 0 { "wait*21" } else { "" },
        ..BASE
    };
    (case, content)
}

/// The app of [`on_the_road`].
pub(super) fn road_app(nutrition: i32) -> App {
    let (case, content) = on_the_road(nutrition);
    start(&case, content)
}

/// The road east beside the Hall, a step short of each worse state (the `--more--` stop,
/// with the status bar's word), and the question a journey asks while Fainting and Starving.
#[test]
fn hunger_stops_as_text() {
    let cases = [
        ("hunger-more-hungry", 1441, "Right"),
        ("hunger-more-weak", 721, "Right"),
        ("hunger-more-fainting", 241, "Right"),
        ("hunger-more-starving", 1, "Right y"),
        ("hunger-dialog-fainting", 100, "Right"),
        ("hunger-dialog-starving", -1, "Right"),
    ];
    for (name, nutrition, keys) in cases {
        let (road, content) = on_the_road(nutrition);
        let case = Case {
            name,
            keys: Some(keys),
            status_bar: true,
            ..road
        };
        check_with(&case, content);
    }
}

/// Beside what offers an action, north of the player: its scenario and
/// the walk there.
const OFFERS: [(&str, &str, &str); 1] = [("offer-dialog-spring", "spring", "move:N*5")];

/// A celestial deer beside the player, about to be kicked.
const DEER: Case = Case {
    name: "wrong-dialog-kick",
    scenario: "courtyard",
    actions: "summon:deer+celestial@7,9",
    keys: Some("k Right"),
    ..BASE
};

/// The question before a deed hurts someone peaceful.
#[test]
fn a_kick_at_a_peaceful_creature_asks_as_text() {
    check_with(&DEER, crate::test_support::CONTENT.clone());
}

/// No does nothing, in no time; Yes does the deed; an enemy is kicked at once.
#[test]
fn a_deed_that_would_wrong_no_one_or_was_asked_about_goes_through() {
    let kobold = "summon:kobold@7,9";
    let rows = [
        (DEER.actions, "k Right", 0, true),
        (DEER.actions, "k Right n", 0, false),
        (DEER.actions, "k Right Enter", 0, false),
        (DEER.actions, "k Right y", 1, false),
        (kobold, "k Right", 1, false),
    ];
    for (actions, keys, applied, asks) in rows {
        let content = crate::test_support::CONTENT.clone();
        let case = Case {
            actions,
            keys: None,
            ..DEER
        };
        let mut app = start(&case, content);
        let before = app.game().applied;
        press_keys(&mut app, keys);
        assert_eq!(app.game().applied - before, applied, "{actions} {keys}");
        assert_eq!(!app.client.screens().is_empty(), asks, "{actions} {keys}");
    }
}

/// The question a step into each asks.
#[test]
fn walking_into_what_offers_an_action_as_text() {
    let content = crate::test_support::CONTENT.clone();
    for (name, scenario, actions) in OFFERS {
        let case = Case {
            name,
            scenario,
            actions,
            keys: Some("Up"),
            ..BASE
        };
        check_with(&case, content.clone());
    }
}

/// A step into an anvil asks nothing. The forge's craftsperson, trained in Metalcraft, is
/// shown its screen; a thief, untrained, is told what it takes.
#[test]
fn walking_into_an_anvil_as_text() {
    let content = crate::test_support::CONTENT.clone();
    for (name, character) in [
        ("anvil-opens-metalcraft", None),
        ("anvil-untrained", Some("human,thief")),
    ] {
        let case = Case {
            name,
            scenario: "forge",
            character,
            actions: "move:E",
            keys: Some("Up"),
            ..BASE
        };
        check_with(&case, content.clone());
    }
}

/// A fixture's martial stance, `zephyr`, with a style fought with `weapons` (a TOML list) if any,
/// and the talent that teaches it (no shipped content has one yet).
fn with_zephyr(weapons: Option<&str>) -> Arc<Content> {
    let mut files = ascmearc_assets::files();
    files.edit_table("stances", |text| {
        format!("{text}\n[[stance]]\nid = \"zephyr\"\nname = \"Zephyr stance\"\nto_hit = 3\n")
    });
    if let Some(weapons) = weapons {
        files.edit_table("weapon_skills", |text| {
            format!(
                "{text}\n[[skill]]\nid = \"zephyr_style\"\nname = \"Zephyr style\"\n\
                 phrase = \"at the zephyr style\"\nrole = \"style\"\nstance = \"zephyr\"\n\
                 weapons = {weapons}\ncurve = \"melee\"\n"
            )
        });
    }
    files.insert(
        "data/talents/zephyr_stance.toml",
        "[[talent]]\nid = \"zephyr_stance\"\nname = \"Zephyr stance\"\ntree = \"finesse\"\n\
         description = \"You know the zephyr stance.\"\n\
         effects = [{ kind = \"stance\", stance = \"zephyr\" }]\nsystems = [\"stances\"]\n",
    );
    Arc::new(Content::load(&files).expect("content"))
}

/// A martial stance (a fixture's, taught by a creation pick) by its name in the status
/// bar, with the line said as it is taken.
#[test]
fn the_status_bar_in_a_martial_stance() {
    let case = Case {
        name: "status-bar-martial-stance",
        character: Some("human,warrior"),
        talents: Some("zephyr_stance,keen_ears,lean"),
        actions: "stance:zephyr",
        status_bar: true,
        ..BASE
    };
    check_with(&case, with_zephyr(None));
}

/// The stance menu (`=`): the chosen four, the one held marked, and the martial stance
/// known greyed with why (a sword in hand, the stance bare-handed).
#[test]
fn the_stance_menu_greys_a_stance_with_its_reason() {
    let case = Case {
        name: "stance-menu",
        character: Some("human,warrior"),
        talents: Some("zephyr_stance,keen_ears,lean"),
        run: true,
        screen: Some("stances"),
        ..BASE
    };
    check_with(&case, with_zephyr(Some("[\"unarmed\"]")));
}

/// A step into deep water asks, always, in the one dialog. Stay back is selected first.
#[test]
fn diving_into_deep_water_as_text() {
    let content = crate::test_support::CONTENT.clone();
    let case = Case {
        name: "deep-water-dialog",
        scenario: "quarry",
        character: Some("lizardfolk,warrior"),
        actions: "goto:35,9",
        keys: Some("Right"),
        ..BASE
    };
    check_with(&case, content);
}

/// Where the player stands and how many actions were applied.
fn walked(app: &App) -> (Pos, u64) {
    let game = app.game();
    (game.world.player_pos(), game.applied)
}

/// A held key's repeat of `key`.
fn repeat(app: &mut App, key: &str) {
    let press = KeyInput {
        repeat: true,
        ..press(key)
    };
    app.client.key(press);
    app.update();
    app.update();
}

#[test]
fn a_worsening_state_stops_held_keys_at_more() {
    let mut app = road_app(1441);
    let start_at = walked(&app);
    press_keys(&mut app, "Right");
    let stopped = walked(&app);
    assert_ne!(stopped, start_at, "the step is taken");
    assert_eq!(*app.client.mode(), InputMode::More(0));
    // The message fits the line; it waits all the same, and neither a repeat nor another step
    // goes past it.
    assert!(text(app.console()).contains("hungry. --more--"));
    repeat(&mut app, "Right");
    press_keys(&mut app, "Right");
    assert_eq!(walked(&app), stopped);
    assert_eq!(*app.client.mode(), InputMode::More(0));
    // A repeat of the key that reads it does not read it, either.
    repeat(&mut app, "Enter");
    assert_eq!(*app.client.mode(), InputMode::More(0));
    press_keys(&mut app, "Enter");
    assert_eq!(*app.client.mode(), InputMode::Normal);
    assert!(!text(app.console()).contains("--more--"));
    // Read, the walk goes on, and the next step is no stop: it stays Hungry.
    repeat(&mut app, "Right");
    assert_ne!(walked(&app), stopped);
    assert_eq!(*app.client.mode(), InputMode::Normal);
}

#[test]
fn steps_queued_behind_a_worsening_state_are_dropped() {
    let mut app = road_app(1441);
    let (_, applied) = walked(&app);
    press_keys(&mut app, "Right Right Right");
    assert_eq!(walked(&app).1, applied + 1);
    // Steps that change nothing all go through.
    let mut app = road_app(3000);
    let (_, applied) = walked(&app);
    press_keys(&mut app, "Right Right");
    assert_eq!(walked(&app).1, applied + 2);
    assert_eq!(*app.client.mode(), InputMode::Normal);
}

#[test]
fn staying_takes_no_time_and_going_on_is_the_step() {
    for nutrition in [100, -1] {
        for stay in ["Esc", "n", "Enter"] {
            let mut app = road_app(nutrition);
            let before = walked(&app);
            let time = app.game().world.time();
            press_keys(&mut app, "Right");
            assert!(!app.client.screens().is_empty(), "it asks");
            press_keys(&mut app, stay);
            assert!(app.client.screens().is_empty());
            assert_eq!(walked(&app), before, "{stay}");
            assert_eq!(app.game().world.time(), time, "{stay}");
        }
        let mut app = road_app(nutrition);
        let before = walked(&app);
        press_keys(&mut app, "Right");
        press_keys(&mut app, "y");
        assert_ne!(walked(&app).0, before.0);
    }
    // Weak walks on, unasked.
    let mut app = road_app(500);
    let before = walked(&app);
    press_keys(&mut app, "Right");
    assert!(app.client.screens().is_empty());
    assert_ne!(walked(&app).0, before.0);
}

#[test]
fn a_held_key_never_opens_the_question_nor_walks_past_it() {
    let mut app = road_app(100);
    let before = walked(&app);
    repeat(&mut app, "Right");
    assert!(app.client.screens().is_empty());
    assert_eq!(walked(&app), before);
}

#[test]
fn the_status_bar_draws_each_hunger_word_in_its_colour() {
    let cases = [
        (1000, "Hungry", HUNGRY),
        (500, "Weak", WEAK),
        (100, "Fainting", FAINTING),
        (-1, "Starving", STARVING),
    ];
    for (nutrition, word, colour) in cases {
        let app = road_app(nutrition);
        let console = app.console();
        let y = console.rows() as i32 - 1;
        let line: String = (0..console.cols() as i32)
            .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
            .collect();
        let at = line.find(word).expect("the word is shown");
        let x = line[..at].chars().count() as i32;
        let cell = |x| console.get(x, y).expect("a cell");
        assert_eq!(cell(x).fg, colour, "{word}");
        assert_eq!(cell(x + word.len() as i32 - 1).fg, colour, "{word}");
        assert_eq!(cell(1).fg, TEXT, "the rest of the line is as it was");
    }
}

/// The built-in content with an encounter table in the showcase campaign (which ships none):
/// kobolds (hostile; and talkers, the same flagged `talk_past`), deer (wildlife), and the hermit
/// (peaceful), met by the dev `meet`.
fn encounter_content() -> Arc<Content> {
    const TABLE: &str = r#"
[[table]]
id = "wilds"
[[table.entry]]
id = "kobolds"
name = "a band of kobolds"
weight = 1
group = [{ creature = "kobold", count = "3" }]
[[table.entry]]
id = "talkers"
name = "a band of talkers"
weight = 1
group = [{ creature = "kobold", count = "2" }]
talk_past = true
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
    let mut files = ascmearc_assets::files();
    files.insert("campaigns/showcase/data/encounters/test.toml", TABLE);
    Arc::new(Content::load(&files).expect("content"))
}

/// The encounter dialog over the overworld beside the Hall, as each outcome asks it.
/// Esc and an info page's number do nothing over it: it must be answered (the owner).
#[test]
fn encounters_as_text() {
    let content = encounter_content();
    let cases = [
        ("encounter-drop", "meet:kobolds:drop", "Esc 1"),
        ("encounter-met", "meet:kobolds:met", ""),
        ("encounter-peaceful", "meet:hermit", ""),
        ("encounter-wildlife", "meet:deer", ""),
    ];
    for (name, actions, keys) in cases {
        let case = Case {
            name,
            scenario: "world",
            actions,
            keys: Some(keys),
            ..BASE
        };
        check_with(&case, content.clone());
    }
    // A bard (trained in Bluff) met face to face by a party flagged `talk_past`.
    let case = Case {
        name: "encounter-talk-past",
        scenario: "world",
        character: Some("human,bard"),
        actions: "meet:talkers:met",
        keys: Some(""),
        ..BASE
    };
    check_with(&case, content.clone());
}

/// A row of the dialog answers the encounter: the dialog closes and the world has no question
/// left; the area opens for a fight.
#[test]
fn an_encounter_row_answers_it() {
    let case = Case {
        scenario: "world",
        actions: "meet:kobolds:met",
        ..BASE
    };
    let mut app = start(&case, encounter_content());
    assert!(app.client.screens().asks_required());
    press_keys(&mut app, "Down Enter");
    assert!(!app.client.screens().asks_required());
    let game = app.game();
    assert!(game.world.perception().encounter().is_none());
    // Osric's companion steps out of the retinue after the answer's own line.
    assert!(
        (game.world.messages().iter()).any(|m| m.text == "You stand your ground."),
        "{:?}",
        game.world
            .messages()
            .iter()
            .map(|m| m.text.as_str())
            .collect::<Vec<_>>()
    );
}

/// A witch brews a potion of healing in a crowd of muttering townsfolk. Their chatter,
/// noted while the work went on, is in the log and passes the message line by: no `--more--`,
/// the brew's own lines shown with the latest chatter above them.
#[test]
fn a_long_craft_amid_chatter_asks_for_no_more() {
    let mut files = ascmearc_assets::files();
    files.insert(
        "levels/chatter.toml",
        "name = \"Chatter\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
         #########\n#v.v.v.v#\n#.......#\n#v..@..v#\n#.......#\n#v.v.v.v#\n#########\n'''\n\
         [legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\", objects = [\"moonwort*2\"] }\n\
         \"v\" = { terrain = \"floor\", creature = \"villager\" }\n",
    );
    files.insert(
        "scenarios/chatter.toml",
        "name = \"C\"\nstart_level = \"chatter\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let case = Case {
        name: "long-craft-amid-chatter",
        scenario: "chatter",
        character: Some("human,witch"),
        actions: "pickup craft:potion_of_healing",
        ..BASE
    };
    let app = start(&case, content.clone());
    assert_eq!(*app.client.mode(), InputMode::Normal);
    let game = app.game();
    let texts = game.unread();
    let chatter = game.unread().iter().filter(|m| m.passing).count();
    assert!(chatter >= 3, "chatter during the work: {texts:?}");
    check_with(&case, content);
}

#[test]
fn the_status_bar_of_a_blind_prophet() {
    for (name, lang) in [
        ("status-bar-blind", None),
        ("status-bar-blind-finnish", Some("fi")),
    ] {
        check(&Case {
            name,
            lang,
            actions: "gift:blind_prophet",
            status_bar: true,
            ..BASE
        });
    }
}
