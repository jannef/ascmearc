//! Screen snapshot cases (`super`): scrolls, wands, and rods.

use super::*;

cases! {
    // Scrolls.
    scroll_read_list: Case {
        name: "scroll-read-list",
        scenario: "traps",
        actions: "move:E pickup",
        screen: Some("read"),
        ..BASE
    },
    scroll_identify_list: Case {
        name: "scroll-identify-list",
        scenario: "traps",
        actions: "move:E pickup",
        keys: Some("r d"),
        ..BASE
    },
    // What a scroll of kindling may be read on, and the pick of what it made.
    scroll_rework_list: Case {
        name: "scroll-rework-list",
        actions: "drop:a wish:long_sword wish:scroll_of_kindling identify",
        keys: Some("r a"),
        ..BASE
    },
    scroll_rework_results: Case {
        name: "scroll-rework-results",
        actions: "drop:a wish:long_sword wish:scroll_of_kindling identify",
        keys: Some("r a a"),
        ..BASE
    },
    // The Decipher ability's list: the scrolls carried of a type not yet made
    // out; a wizard is trained in Decipher script.
    scroll_decipher_list: Case {
        name: "scroll-decipher-list",
        scenario: "traps",
        character: Some("human,wizard"),
        actions: "move:E pickup",
        screen: Some("decipher"),
        ..BASE
    },
    scroll_too_close: Case {
        name: "scroll-too-close",
        scenario: "traps",
        // The fireballs identified first: an unknown scroll is read without a warning.
        actions: "drop:a move:E pickup read:e:b",
        keys: Some("r a k Enter"),
        ..BASE
    },
    flask_too_close: Case {
        name: "flask-too-close",
        actions: "drop:a wish:flask_of_fire identify",
        keys: Some("T a Up Enter"),
        ..BASE
    },
    wand_too_close: Case {
        name: "wand-too-close",
        actions: "drop:a wish:wand_of_fireball identify equip:missile_weapon:a",
        keys: Some("t Up Enter"),
        ..BASE
    },
    // Wands: the trap hall's two, unknown, then identified;
    // aiming one from the missile weapon slot.
    wand_description_unidentified: Case {
        name: "wand-description-unidentified",
        scenario: "traps",
        actions: "drop:a move:E move:E pickup",
        screen: Some("describe"),
        ..BASE
    },
    wand_description: Case {
        name: "wand-description",
        scenario: "traps",
        actions: "drop:a move:E move:E pickup identify",
        screen: Some("describe"),
        ..BASE
    },
    wand_aim: Case {
        name: "wand-aim",
        scenario: "traps",
        actions: "drop:a move:E move:E pickup identify equip:missile_weapon:a",
        keys: Some("t"),
        ..BASE
    },
    // Rods: the trap hall's two, identified; aiming one from the
    // missile weapon slot shows its reach.
    rod_description: Case {
        name: "rod-description",
        scenario: "traps",
        actions: "drop:a move:E move:E move:E pickup identify",
        screen: Some("describe"),
        ..BASE
    },
    rod_aim: Case {
        name: "rod-aim",
        scenario: "traps",
        actions: "drop:a move:E move:E move:E pickup identify equip:missile_weapon:a",
        keys: Some("t"),
        ..BASE
    },
}
