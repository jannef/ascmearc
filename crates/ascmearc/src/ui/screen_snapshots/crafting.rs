//! Screen snapshot cases (`super`): professions and their recipes, the crafting wizard, cutting,
//! and setting.

use super::*;

/// The hub's secret closet's gems picked up where they lie (put there, past the secret
/// door, with no search) (a medium fine sapphire, an uncut tiny
/// garnet).
const GEM_CLOSET: &str = "goto:17,18 pickup";
/// One trained in Jewelcraft by their people.
const JEWELLER: &str = "gnome,warrior";
/// [`GEM_CLOSET`] with a sword in the pack and Jewelcraft enough: ready to Set.
const SET_READY: &str = "goto:17,18 pickup wish:long_sword:1 xp:300 advance:jewelcraft*2";

cases! {
    // A ranger in the Thornwood after a forage: Survival listed as its
    // use, Forage, usable; the message line says what came of it.
    abilities_menu_forage: Case {
        name: "abilities-menu-forage",
        scenario: "forest",
        actions: "forage",
        screen: Some("abilities"),
        ..BASE
    },
    // A ranger in the showcase's hall, no wilderness: Forage greyed out, "not usable here".
    abilities_menu_forage_not_here: Case {
        name: "abilities-menu-forage-not-here",
        character: Some("human,ranger"),
        run: true,
        screen: Some("abilities"),
        ..BASE
    },
    // A ranger after a batch in the forest area's glade, where wood is free: Woodcraft… in
    // the skill's place; the message line says what was made.
    abilities_menu_fletch: Case {
        name: "abilities-menu-fletch",
        scenario: "forest",
        character: Some("human,ranger"),
        run: true,
        actions: "craft:arrows",
        screen: Some("abilities"),
        ..BASE
    },
    // Flaming arrows by a ranger who knows them, from the arrows and the oil carried: the wizard's
    // one step, the arrows.
    craft_pick_arrows: Case {
        name: "craft-pick-arrows",
        character: Some("human,ranger"),
        run: true,
        actions: "wish:flask_of_oil:2",
        screen: Some("craft-pick"),
        ..BASE
    },
    // A gnome (Jewelcraft from their race) with the hub's secret closet's gems, a
    // medium fine sapphire and an uncut tiny garnet: Jewelcraft's screen (the first
    // profession whose recipes they see) lists Cut and Set; the Cut list both gems.
    profession_jewelcraft: Case {
        name: "profession-jewelcraft",
        seed: Some(8),
        character: Some(JEWELLER),
        actions: GEM_CLOSET,
        screen: Some("profession"),
        ..BASE
    },
    cut_list: Case {
        name: "cut-list",
        seed: Some(8),
        character: Some(JEWELLER),
        actions: GEM_CLOSET,
        screen: Some("cut"),
        ..BASE
    },
    // The garnet cut crude (still tiny: a cut that makes a gem finer keeps its size) and
    // the sapphire re-cut no finer, a size smaller: the list holds the tiny crude garnet, the
    // small fine sapphire, and the message line says what came of
    // it.
    cut_list_after: Case {
        name: "cut-list-after",
        seed: Some(8),
        character: Some(JEWELLER),
        actions: "goto:17,18 pickup craft:cut:m craft:cut:l",
        screen: Some("cut"),
        ..BASE
    },
    // Set by the same gnome: the wizard's item step lists the sword carried (its pommel unset),
    set_pick_item: Case {
        name: "set-pick-item",
        seed: Some(8),
        character: Some(JEWELLER),
        actions: SET_READY,
        screen: Some("profession"),
        keys: Some("b"),
        ..BASE
    },
    // its gem step the sapphire alone (never the uncut garnet),
    set_pick_gem: Case {
        name: "set-pick-gem",
        seed: Some(8),
        character: Some(JEWELLER),
        actions: SET_READY,
        screen: Some("profession"),
        keys: Some("b a"),
        ..BASE
    },
    // and the dialog names the sword as it would be.
    set_pick_dialog: Case {
        name: "set-pick-dialog",
        seed: Some(8),
        character: Some(JEWELLER),
        actions: SET_READY,
        screen: Some("profession"),
        keys: Some("b a a"),
        ..BASE
    },
    // A ranger's knife, but their bow put away, so none is ready: the arrows cannot be made
    // (`c`: Woodcraft…, after the stare and Mark).
    profession_woodcraft_no_launcher: Case {
        name: "profession-woodcraft-no-launcher",
        character: Some("human,ranger"),
        actions: "remove:missile_weapon",
        run: true,
        screen: Some("abilities"),
        keys: Some("c"),
        ..BASE
    },
    // A witch's Alchemy (`--screen profession`, the first profession she has recipes of)
    // with the herbs two gathers at the hub's fungus give (wished for, as a gather's draw
    // would not give them for certain): the brews, those from a higher Alchemy greyed "beyond
    // your skill", those short of herbs "not enough".
    profession_alchemy_herbs: Case {
        name: "profession-alchemy-herbs",
        character: Some("human,witch"),
        actions: "wish:moonwort:2 wish:glowcap:2",
        screen: Some("profession"),
        ..BASE
    },
    // A brew chooses nothing: its row asks at once in the one dialog, the potion named truly.
    brew_dialog: Case {
        name: "brew-dialog",
        character: Some("human,witch"),
        actions: "wish:moonwort:2 wish:glowcap:2",
        screen: Some("profession"),
        keys: Some("> b"),
        ..BASE
    },
}
