//! Screen snapshot cases (`super`): shops, traps, death, and leaving by an ending.

use super::*;

/// At the courtyard's shop door.
macro_rules! shop {
    () => {
        "move:E*36 move:S pickup move:NE move:NE pickup:b move:SE move:E*5 move:S*5 move:E*5"
    };
}

cases! {
    // Shops, traps, death.
    shop_unpaid: Case {
        name: "shop-unpaid",
        scenario: "courtyard",
        actions: concat!(shop!(), " move:E move:NE pickup move:E move:E pickup"),
        screen: Some("inventory"),
        ..BASE
    },
    // Selling is a drop in a shop: marked in the drop mode, Enter asks.
    shop_sell: Case {
        name: "shop-sell",
        scenario: "courtyard",
        actions: concat!(shop!(), " move:E move:NE pickup move:SW move:W"),
        screen: Some("inventory"),
        keys: Some("D b Enter"),
        ..BASE
    },
    shop_leaving: Case {
        name: "shop-leaving",
        scenario: "courtyard",
        actions: concat!(shop!(), " move:E move:NE pickup move:W move:SW"),
        keys: Some("Left"),
        ..BASE
    },
    // Owing for a root eaten, with 1 gold: warned once at the door, the next step asks the
    // theft question (#2669).
    shop_leaving_warned: Case {
        name: "shop-leaving-warned",
        scenario: "courtyard",
        actions: "move:E*44 move:SE move:SE move:S move:S move:S open:E move:E move:E move:E*7 \
                  move:SE eat:floor:a move:NW move:W*7 sell:a pay move:W*2",
        keys: Some("Left"),
        ..BASE
    },
    // The one trap known beside the player: `a d` (Disarm a trap, after the thief's birth
    // sign's stare, Exploit, and Bede, #266) disarms it at once, with no prompt (#1327).
    trap_disarm_at_once: Case {
        name: "trap-disarm-at-once",
        actions: "move:N*3 open:N move:N*2 move:E*67 open:S move:S*7 move:SW descend",
        keys: Some("a d"),
        ..BASE
    },
    // Two beside the thief to rob: `a f` (Steal) asks which way in the message line (#1327).
    steal_prompt: Case {
        name: "steal-prompt",
        actions: "ally:dire_warg:2",
        keys: Some("a f"),
        ..BASE
    },
    death_screen: Case {
        name: "death-screen",
        scenario: "arena",
        // Pip's birth sign has gifts (#265): seed 3 is one where the fight still ends in his death.
        seed: Some(3),
        actions: "use_tool wait*60",
        ..BASE
    },
    // The death remembered in the graveyard (#1137).
    death_screen_graveyard: Case {
        name: "death-screen-graveyard",
        scenario: "arena",
        seed: Some(3),
        actions: "use_tool wait*60",
        graveyard: Some(GRAVEYARD),
        ..BASE
    },
    death_screen_lucky: Case {
        name: "death-screen-lucky",
        scenario: "arena",
        // Seed 142 gives Pip a lucky day, the Iron Scourge (#269), and the fight his death.
        seed: Some(142),
        actions: "use_tool wait*20",
        ..BASE
    },
    // Leaving by an ending (docs/design/first-victory.md §5.3): `<` on the quarry's cart road
    // asks the one dialog, titled by the place, in the row's words; without Stonebiter it is
    // the loss.
    depart_dialog_loss: Case {
        name: "depart-dialog-loss",
        scenario: "quarry",
        actions: "move:W move:W*4",
        keys: Some("<"),
        ..BASE
    },
    depart_dialog: Case {
        name: "depart-dialog",
        scenario: "quarry",
        actions: "move:W pickup move:W*4",
        keys: Some("<"),
        ..BASE
    },
    // The end screen of a victory, with its epilogue (§7) and its coda (§5.5).
    ending_screen: Case {
        name: "ending-screen",
        scenario: "quarry",
        actions: "move:W pickup move:W*4 depart",
        graveyard: Some(""),
        ..BASE
    },
    // A loss, remembered in the graveyard's list.
    ending_screen_loss: Case {
        name: "ending-screen-loss",
        scenario: "quarry",
        actions: "move:W move:W*4 depart",
        graveyard: Some(""),
        ..BASE
    },
    // At the smallest console the rows under the heading scroll (#2744).
    ending_screen_short: Case {
        name: "ending-screen-short",
        scenario: "quarry",
        actions: "move:W pickup move:W*4 depart",
        graveyard: Some(""),
        size: (80, 25),
        ..BASE
    },
}
