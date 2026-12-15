//! Screen snapshot cases (`super`): shops, traps, death, and leaving by an ending.

use super::*;

/// The courtyard's gold and scroll of light picked up where they lie (#2931: put on each, no
/// walk); Grimbold's shop is entered from its door, `54,14`, its wares at `56,13` and `58,13`.
macro_rules! shop {
    () => {
        "goto:42,10 pickup goto:44,8 pickup:b"
    };
}

cases! {
    // Shops, traps, death.
    shop_unpaid: Case {
        name: "shop-unpaid",
        scenario: "courtyard",
        actions: concat!(shop!(), " goto:56,13 pickup goto:58,13 pickup"),
        screen: Some("inventory"),
        ..BASE
    },
    // Selling is a drop in a shop: marked in the drop mode, Enter asks.
    shop_sell: Case {
        name: "shop-sell",
        scenario: "courtyard",
        actions: concat!(shop!(), " goto:56,13 pickup goto:54,14"),
        screen: Some("inventory"),
        keys: Some("D b Enter"),
        ..BASE
    },
    shop_leaving: Case {
        name: "shop-leaving",
        scenario: "courtyard",
        actions: concat!(shop!(), " goto:56,13 pickup goto:54,14 open:W"),
        keys: Some("Left"),
        ..BASE
    },
    // Owing for a root eaten, with 1 gold: warned once at the door, the next step asks the
    // theft question (#2669).
    shop_leaving_warned: Case {
        name: "shop-leaving-warned",
        scenario: "courtyard",
        actions: "goto:62,15 eat:floor:a goto:54,14 sell:a pay open:W move:W*2",
        keys: Some("Left"),
        ..BASE
    },
    // The one trap known beside the player, the trap hall's arrow trap (put beside it, #2931):
    // `a d` (Disarm a trap, after the thief's birth sign's stare, Bede (#266), and Bluff's Throw
    // your voice) disarms it at once, with no prompt (#1327).
    trap_disarm_at_once: Case {
        name: "trap-disarm-at-once",
        actions: "travel:trap_hall goto:16,3",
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
        // Pip's birth sign has gifts (#265), at seed 3. Unseen in the dark corner (no lantern
        // lit), he bleeds to death (#2931: no fight waited out).
        seed: Some(3),
        actions: "afflict:bleeding*5 wait*40",
        ..BASE
    },
    // The death remembered in the graveyard (#1137).
    death_screen_graveyard: Case {
        name: "death-screen-graveyard",
        scenario: "arena",
        seed: Some(3),
        actions: "afflict:bleeding*5 wait*40",
        graveyard: Some(GRAVEYARD),
        ..BASE
    },
    death_screen_lucky: Case {
        name: "death-screen-lucky",
        scenario: "arena",
        // Seed 142 gives Pip a lucky day, the Iron Scourge (#269); he bleeds to death.
        seed: Some(142),
        actions: "afflict:bleeding*5 wait*40",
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
    // A step out through Beorggeat's far end on the walk, onto the way out (#3488), asks the
    // same dialog `<` asks there.
    pass_exit_dialog: Case {
        name: "pass-exit-dialog",
        scenario: "ascmearc",
        actions: "descend goto:1441,3437",
        keys: Some("Left"),
        ..BASE
    },
    // The same, asked in the words of why the character came (#3500): a priest sent by her
    // elders (seed 1), a thief in debt (seed 1).
    pass_exit_dialog_charged: Case {
        name: "pass-exit-dialog-charged",
        scenario: "ascmearc",
        seed: Some(1),
        character: Some("human,female,priest"),
        actions: "descend goto:1441,3437",
        keys: Some("Left"),
        ..BASE
    },
    pass_exit_dialog_debt: Case {
        name: "pass-exit-dialog-debt",
        scenario: "ascmearc",
        seed: Some(1),
        character: Some("human,male,thief"),
        actions: "descend goto:1441,3437",
        keys: Some("Left"),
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
