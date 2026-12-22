//! Screen snapshot cases (`super`): the main menu, the saved characters, the graveyard, Credits, New run,
//! settings, and Controls.

use super::*;

/// One of the fallen, one who left the showcase by its cart road (a loss), and one who left
/// with Stonebiter (a victory, which the Graveyard does not list).
const GRAVEYARD_DEPARTED: &str = r#"
[[fallen]]
name = "Brakka"
race = "dwarf"
class = "warrior"
level = 7
xp = 2900
cause = "stone"
place = "Fyrdelf 3, The Ascmearc"
age = 31
when = 1793318400
[[departed]]
name = "Bram"
race = "human"
class = "warrior"
level = 3
xp = 3100
place = "The Quarry, The Showcase"
age = 30
when = 1793404800
ending = "the_cart_road"
[[departed]]
name = "Hild"
race = "human"
class = "priest"
level = 9
xp = 9000
place = "The Quarry, The Showcase"
age = 22
when = 1794000000
ending = "stonebiters_road"
"#;

/// A few of the fallen as the file keeps them, the oldest first: two with a score, which sort
/// first; two without, written before the score was (they show "—" and go by experience), one
/// of them before experience was kept too (it reads 0 and sorts last); and causes of each kind.
const GRAVEYARD_XP: &str = r#"
[[fallen]]
name = "Wynn"
race = "human"
class = "thief"
level = 4
cause = "starved"
place = "Cealdhlāw 2, The Ascmearc"
age = 19
when = 1790000000
[[fallen]]
name = "Brakka"
race = "dwarf"
class = "warrior"
level = 7
xp = 2900
cause = "stone"
place = "Fyrdelf 3, The Ascmearc"
age = 31
when = 1793318400
score = 970
[[fallen]]
name = "Tamsin"
race = "elf"
class = "bard"
level = 31
xp = 412000
cause = "kobold"
killer = "kobold"
place = "Cēaptūn, The Ascmearc"
age = 140
when = 1793404800
[[fallen]]
name = "Hild"
race = "human"
class = "priest"
level = 5
xp = 1450
cause = "bleeding"
place = "Holtwīc, The Ascmearc"
age = 22
when = 1794000000
score = 120
"#;

cases! {
    // Menus and settings.
    main_menu: Case {
        name: "main-menu",
        screen: Some("main"),
        ..BASE
    },
    main_menu_saved: Case {
        name: "main-menu-saved",
        screen: Some("main"),
        save_dir: Some("tests/golden/saved-characters"),
        ..BASE
    },
    characters_screen: Case {
        name: "characters-screen",
        screen: Some("characters"),
        save_dir: Some("tests/golden/saved-characters"),
        ..BASE
    },
    // The count of the dead under the list (the graveyard).
    characters_screen_graveyard: Case {
        name: "characters-screen-graveyard",
        screen: Some("characters"),
        save_dir: Some("tests/golden/saved-characters"),
        graveyard: Some(GRAVEYARD),
        ..BASE
    },
    // The main menu offers the Graveyard once anyone has died, and it lists the fallen, the
    // highest score first, those without one after.
    main_menu_graveyard: Case {
        name: "main-menu-graveyard",
        screen: Some("main"),
        graveyard: Some(GRAVEYARD_XP),
        ..BASE
    },
    graveyard_screen: Case {
        name: "graveyard-screen",
        screen: Some("graveyard"),
        graveyard: Some(GRAVEYARD_XP),
        ..BASE
    },
    // Who left by an ending with a loss is listed among the fallen, with the ending's record;
    // a victory is not listed.
    graveyard_screen_departed: Case {
        name: "graveyard-screen-departed",
        screen: Some("graveyard"),
        graveyard: Some(GRAVEYARD_DEPARTED),
        ..BASE
    },
    // 31 rows leave the list 26: nine two-row entries and the eight gaps between them exactly
    // fill the first page, with no gap after its last.
    graveyard_screen_paged: Case {
        name: "graveyard-screen-paged",
        screen: Some("graveyard"),
        graveyard: Some(GRAVEYARD),
        size: (100, 31),
        ..BASE
    },
    graveyard_screen_empty: Case {
        name: "graveyard-screen-empty",
        screen: Some("graveyard"),
        ..BASE
    },
    // The license and the notices: the top, then three pages on.
    credits_screen: Case {
        name: "credits-screen",
        screen: Some("credits"),
        ..BASE
    },
    credits_screen_paged: Case {
        name: "credits-screen-paged",
        screen: Some("credits"),
        keys: Some("> > >"),
        ..BASE
    },
    // The mods in the repository's `mods/` folder, all off.
    mods_screen: Case {
        name: "mods-screen",
        screen: Some("mods"),
        config_dir: Some("."),
        ..BASE
    },
    // The example mod turned on, not yet applied.
    mods_screen_on: Case {
        name: "mods-screen-on",
        screen: Some("mods"),
        config_dir: Some("."),
        keys: Some("Enter"),
        ..BASE
    },
    // Turned on and applied: the content is loaded with it.
    mods_screen_applied: Case {
        name: "mods-screen-applied",
        screen: Some("mods"),
        config_dir: Some("."),
        keys: Some("Enter Down Enter"),
        ..BASE
    },
    // Every scenario under its campaign's name (a developer build), the start first.
    new_run_screen: Case {
        name: "new-run-screen",
        screen: Some("new-run"),
        size: (100, 34),
        ..BASE
    },
    pause_menu: Case {
        name: "pause-menu",
        actions: "wait",
        screen: Some("pause"),
        ..BASE
    },
    // Under the open sky the pause menu's line on the world tells the weather too.
    pause_menu_outdoors: Case {
        name: "pause-menu-outdoors",
        scenario: "courtyard",
        actions: "weather:rain wait",
        screen: Some("pause"),
        ..BASE
    },
    // The sky's lines during an event: 110 hours on, Wrecca lies wholly in the world's
    // shadow.
    pause_menu_eclipse: Case {
        name: "pause-menu-eclipse",
        actions: "skip:110h",
        screen: Some("pause"),
        ..BASE
    },
    // The same in Finnish.
    pause_menu_eclipse_fi: Case {
        name: "pause-menu-eclipse-fi",
        actions: "skip:110h",
        screen: Some("pause"),
        lang: Some("fi"),
        ..BASE
    },
    help_screen: Case {
        name: "help-screen",
        actions: "wait",
        screen: Some("help"),
        size: (120, 44),
        ..BASE
    },
    // The list of pages: the first, Controls, selected, its help below.
    settings_screen: Case {
        name: "settings-screen",
        actions: "wait",
        screen: Some("settings"),
        ..BASE
    },
    // The list in Finnish, on Reset: its help fits.
    settings_screen_fi: Case {
        name: "settings-screen-fi",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("Up Up"),
        lang: Some("fi"),
        ..BASE
    },
    // Back from a page (Effects, by its number) to the list, on that page's row.
    settings_screen_back: Case {
        name: "settings-screen-back",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("3 Esc"),
        ..BASE
    },
    // The Graphics page, by its number: font size, graphics quality, multisampling, palette.
    settings_screen_graphics: Case {
        name: "settings-screen-graphics",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("2"),
        ..BASE
    },
    // The graphics quality row, turned from Max down to Medium: its help line below.
    settings_screen_graphics_quality: Case {
        name: "settings-screen-graphics-quality",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("2 Down Left"),
        ..BASE
    },
    // The multisampling row, turned from 4× down to 2× (every count offered: no host
    // has named its adapter): its help line below.
    settings_screen_multisampling: Case {
        name: "settings-screen-multisampling",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("2 Down Down Left"),
        ..BASE
    },
    // The Effects page, opened with Enter on its row.
    settings_screen_effects: Case {
        name: "settings-screen-effects",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("Down Down Enter"),
        ..BASE
    },
    // Reduce motion sickness, after Weather, turned on: its help below.
    settings_screen_motion_sickness: Case {
        name: "settings-screen-motion-sickness",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("3 Down Down Down Down Down Down Down Down Down Down Down Enter"),
        ..BASE
    },
    // Reduced effects turned on: the rows under it are locked, so the next Down lands on
    // Reduce motion sickness, and they show their preset values without arrows (greyed, which
    // the text leaves out; `settings_screen.rs` tests the color). Off, it is
    // `settings-screen-effects`.
    settings_screen_reduced_effects: Case {
        name: "settings-screen-reduced-effects",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("3 Enter Down"),
        ..BASE
    },
    // The graphics quality turned down to Low, then the Effects page: the rows whose passes
    // Low does not draw are locked and say so (greyed, as the preset's).
    settings_screen_effects_low: Case {
        name: "settings-screen-effects-low",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("2 Down Left Left Esc 3"),
        ..BASE
    },
    // The Sound page (docs/design/audio.md §7): the Interface volume turned down a step, its
    // help below.
    settings_screen_sound: Case {
        name: "settings-screen-sound",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("4 Down Down Left"),
        ..BASE
    },
    // Sound turned off: the rows under it are locked, so the next Down lands on Back,
    // and they keep their values without arrows (greyed, which the text leaves out;
    // `settings_screen.rs` tests the color). On, it is `settings-screen-sound-fi`.
    settings_screen_sound_off: Case {
        name: "settings-screen-sound-off",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("4 Enter Down"),
        ..BASE
    },
    // The Music row (docs/design/music.md §12.4), under Alerts, turned down a step: its help
    // below.
    settings_screen_music: Case {
        name: "settings-screen-music",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("4 Down Down Down Down Down Left"),
        ..BASE
    },
    // The Sound page in Finnish: the Speakers row on 5.1, a name the same in every language.
    settings_screen_sound_fi: Case {
        name: "settings-screen-sound-fi",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("4 Down Down Down Down Down Down Down Down Left Left"),
        lang: Some("fi"),
        ..BASE
    },
    // The Music quality row: stepped from Auto to Medium, its help below.
    settings_screen_music_quality: Case {
        name: "settings-screen-music-quality",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("4 Down Down Down Down Down Down Right Right"),
        ..BASE
    },
    // The Language and units page: the language, the clock, the temperature unit.
    settings_screen_language: Case {
        name: "settings-screen-language",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("5"),
        ..BASE
    },
    // 24 rows (960x540 at the default font size): the longest page, Effects, still fits, Up
    // wrapping to its last row, Back (the rows scroll when they do not).
    settings_screen_short: Case {
        name: "settings-screen-short",
        actions: "wait",
        screen: Some("settings"),
        keys: Some("3 Up"),
        size: (80, 24),
        ..BASE
    },
    controls_screen: Case {
        name: "controls-screen",
        actions: "wait",
        screen: Some("controls"),
        size: (120, 44),
        ..BASE
    },
    // Up wraps to the last row: the abilities' own keys at the very bottom.
    controls_screen_bottom: Case {
        name: "controls-screen-bottom",
        actions: "wait",
        screen: Some("controls"),
        keys: Some("Up"),
        size: (120, 44),
        ..BASE
    },
    // A play key rebound with Ctrl held: Move north's first key becomes Ctrl+k, and the
    // message says so (the Run and Search for a while defaults hold Alt).
    controls_screen_ctrl_key: Case {
        name: "controls-screen-ctrl-key",
        actions: "wait",
        screen: Some("controls"),
        keys: Some("Enter Enter Ctrl+k"),
        size: (120, 44),
        ..BASE
    },
    // A command's keys open under it: Wait/search's `s` added to Move north moves, and
    // the message says from where; "Add a key" waits below the new key.
    controls_screen_keys: Case {
        name: "controls-screen-keys",
        actions: "wait",
        screen: Some("controls"),
        keys: Some("Enter Up Enter s"),
        size: (120, 44),
        ..BASE
    },
}
