//! Screen snapshot cases (`super`): shops, traps, death, and leaving by an ending.

use super::*;

/// The courtyard's gold and scroll of light picked up where they lie (put on each, no
/// walk); Grimbold's shop is entered from its door, `54,14`, its wares at `56,13` and `58,13`.
macro_rules! shop {
    () => {
        "goto:42,10 pickup goto:44,8 pickup:b"
    };
}

cases! {
    // Shops, traps, death.
    // The barter (and look mode at a glass case): walking into a glass case opens it with what is there marked, too dear; nothing marked; the scroll,
    // outside no trade, for a dagger; more given away than Grimbold's purse holds; in Finnish,
    // part of a stack, the keeper in a mood to deal; nobody to trade with.
    barter_short: Case {
        name: "barter-short",
        scenario: "courtyard",
        actions: concat!(shop!(), " goto:61,13"),
        keys: Some("Right"),
        ..BASE
    },
    look_case: Case {
        name: "look-glass-case",
        scenario: "courtyard",
        actions: concat!(shop!(), " goto:61,13"),
        keys: Some("l Right"),
        ..BASE
    },
    barter_even: Case {
        name: "barter-even",
        scenario: "courtyard",
        actions: concat!(shop!(), " wish:gold_ring wish:arrow:12 goto:56,13"),
        screen: Some("barter"),
        keys: Some("b Right d - - - - - - -"),
        ..BASE
    },
    barter_generous: Case {
        name: "barter-generous",
        scenario: "courtyard",
        actions: concat!(shop!(), " wish:plate_armour wish:chain_mail goto:56,13"),
        screen: Some("barter"),
        keys: Some("a b"),
        size: (80, 25),
        ..BASE
    },
    barter_finnish: Case {
        name: "barter-finnish",
        scenario: "courtyard",
        actions: concat!(shop!(), " wish:gold_ring wish:arrow:12 goto:56,13"),
        screen: Some("barter"),
        keys: Some("a - - - Right"),
        size: (80, 25),
        lang: Some("fi"),
        ..BASE
    },
    barter_nobody: Case {
        name: "barter-nobody",
        run: true,
        screen: Some("barter"),
        ..BASE
    },
    // The one trap known beside the player, the trap hall's arrow trap (put beside it):
    // `a d` (Disarm a trap, after the thief's birth sign's stare, Bede, and Bluff's Throw
    // your voice) disarms it at once, with no prompt.
    trap_disarm_at_once: Case {
        name: "trap-disarm-at-once",
        actions: "travel:trap_hall goto:16,3",
        keys: Some("a d"),
        ..BASE
    },
    // Two beside the thief to rob: `a f` (Steal) asks which way in the message line.
    steal_prompt: Case {
        name: "steal-prompt",
        actions: "ally:dire_warg:2",
        keys: Some("a f"),
        ..BASE
    },
    death_screen: Case {
        name: "death-screen",
        scenario: "arena",
        // Pip's birth sign has gifts, at seed 3. Unseen in the dark corner (no lantern
        // lit), he bleeds to death (no fight waited out).
        seed: Some(3),
        actions: "afflict:bleeding*5 wait*40",
        ..BASE
    },
    // The death remembered in the graveyard.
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
        // Seed 142 gives Pip a lucky day, the Iron Scourge; he bleeds to death.
        seed: Some(142),
        actions: "afflict:bleeding*5 wait*40",
        ..BASE
    },
    // Leaving by an ending: `<` on the quarry's cart road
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
    // A step out through Beorggeat's far end on the walk, onto the way out, asks the
    // same dialog `<` asks there.
    pass_exit_dialog: Case {
        name: "pass-exit-dialog",
        scenario: "ascmearc",
        actions: "descend goto:1441,3437",
        keys: Some("Left"),
        ..BASE
    },
    // The same, asked in the words of why the character came: a priest sent by her
    // elders (seed 1), a thief in debt (seed 1).
    pass_exit_dialog_charged: Case {
        name: "pass-exit-dialog-charged",
        scenario: "ascmearc",
        seed: Some(1),
        character: Some("human,priest"),
        actions: "descend goto:1441,3437",
        keys: Some("Left"),
        ..BASE
    },
    pass_exit_dialog_debt: Case {
        name: "pass-exit-dialog-debt",
        scenario: "ascmearc",
        seed: Some(1),
        character: Some("human,thief"),
        actions: "descend goto:1441,3437",
        keys: Some("Left"),
        ..BASE
    },
    // The end screen of a victory, with its epilogue and its coda.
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
    // At the smallest console the rows under the heading scroll.
    ending_screen_short: Case {
        name: "ending-screen-short",
        scenario: "quarry",
        actions: "move:W pickup move:W*4 depart",
        graveyard: Some(""),
        size: (80, 25),
        ..BASE
    },
}
