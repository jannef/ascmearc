//! Screen snapshot cases (`super`): the character's info pages.

use super::*;

cases! {
    // The character's pages.
    character_screen: Case {
        name: "character-screen",
        // Everyone starts faithless (#2810): the sheet's faith rows come with one held.
        actions: "profess:mynster move:SW*2 pickup",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // The sheet in Finnish (#2576): the faith's description wraps under its name.
    character_screen_fi: Case {
        name: "character-screen-fi",
        lang: Some("fi"),
        actions: "profess:mynster",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // A witch and her familiar: the With row and the status bar's segment (#929).
    character_screen_familiar: Case {
        name: "character-screen-familiar",
        status_bar: true,
        character: Some("human,witch"),
        actions: "use:call_familiar",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // Every condition on the character in the Status row (#1695), wrapped, where the status
    // bar beneath gives some up for room.
    character_screen_conditions: Case {
        name: "character-screen-conditions",
        status_bar: true,
        actions: "afflict:bleeding afflict:poisoned afflict:fortified afflict:owl_eyed \
                  stance:aggressive wait",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // A paladin's Lay on hands at full health (the Mynster's gift once Favoured, #3115): the
    // overheal's shield beside the hit points in the status bar and on its own row of the sheet
    // (#3121).
    character_screen_shield: Case {
        name: "character-screen-shield",
        status_bar: true,
        character: Some("human,paladin"),
        actions: "profess:mynster piety:750 use:lay_on_hands",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // The tallest sheet a character reaches, on the default console (#3742): a paladin's faith,
    // standing, and shield, conditions on three lines, and immune, resistant, and vulnerable
    // (Demonsoul, Earthed, Poison-proof); every row shows.
    character_screen_resistances: Case {
        name: "character-screen-resistances",
        character: Some("human,paladin"),
        actions: "wish:unique:demonsoul equip:off_hand:l profess:mynster piety:750 \
                  use:lay_on_hands afflict:earthed afflict:poison_proof afflict:bleeding \
                  afflict:poisoned afflict:weakened afflict:stiffening",
        screen: Some("character"),
        ..BASE
    },
    character_screen_lucky: Case {
        name: "character-screen-lucky",
        // Seed 440 gives Tamsin a lucky day (#269): the Deep One, the title after the name.
        seed: Some(440),
        run: true,
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // A Tin of the Weyfarers' Gilde (#425): the rank under the alignment.
    character_guild: Case {
        name: "character-guild",
        scenario: "ceaptun",
        actions: "goto:81,26 ask:S:quest-guild_quarry",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // The attacks beside the stats (the showcase's own character has bare hands): a sword and
    // shield, a bow with a sword, and two weapons with a bow.
    character_attacks_sword_and_shield: Case {
        name: "character-attacks-sword-and-shield",
        character: Some("human,warrior"),
        run: true,
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    character_attacks_bow: Case {
        name: "character-attacks-bow",
        character: Some("human,ranger"),
        run: true,
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // The attacks in Finnish (#2621): each weapon's name in the language shown.
    character_attacks_fi: Case {
        name: "character-attacks-fi",
        lang: Some("fi"),
        character: Some("human,ranger"),
        run: true,
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    character_attacks_two_weapons: Case {
        name: "character-attacks-two-weapons",
        character: Some("human,ranger"),
        actions: "move:SW*2 pickup equip:off_hand:k",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    status_effects: Case {
        name: "status-effects",
        actions: "afflict:poisoned*4 afflict:bleeding wait",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // The whole status bar in a wide window, as a player sees it (#1666): the character's
    // status, the time, the date, the moon, the weather, the temperature; no turn, position,
    // light, vision, or seed (the developer segments).
    status_bar_hud: Case {
        name: "status-bar-hud",
        scenario: "courtyard",
        status_bar: true,
        actions: "afflict:bleeding wait",
        size: (200, 30),
        ..BASE
    },
    // A potion's boost (#567): Fortified by name in the Status row and the status bar, the
    // Strength score raised, no numbers.
    potion_boost: Case {
        name: "potion-boost",
        status_bar: true,
        actions: "afflict:fortified afflict:owl_eyed wait",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    // The shakes caught and rested on until it has progressed once, which names it: the days
    // passing are the subject (no dev action moves a disease on; hunger cuts the rests short).
    diseased: Case {
        name: "diseased",
        actions: "infect:the_shakes rest:24h*4",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    resources: Case {
        // Alternative resources (#225): a row each under the stance, and in the status bar.
        name: "resources",
        status_bar: true,
        actions: "resource:rage resource:inspiration wait",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    frenzy: Case {
        // A berserker's rage brings the frenzy (#680): the stance in the status bar and the
        // Stance row, the change refused while the rage holds it.
        name: "frenzy",
        status_bar: true,
        character: Some("human,berserker"),
        actions: "stance:coward use:rage stance:neutral",
        screen: Some("character"),
        size: (120, 44),
        ..BASE
    },
    alignment_band_character: Case {
        // A band crossed (the `fall` line) and the Alignment row: seed 9's Basilisk-born warrior
        // (#272) starts Neutral, so the kick takes him down to Callous. A warrior (#910, #914).
        name: "alignment-band-character",
        scenario: "courtyard",
        character: Some("human,warrior"),
        seed: Some(9),
        actions: "goto:54,14 kick:N",
        screen: Some("character"),
        size: (100, 40),
        ..BASE
    },
    skills_screen: Case {
        name: "skills-screen",
        run: true,
        screen: Some("skills"),
        ..BASE
    },
    // Knowledge chosen (#667): its description says in words what it does against creatures.
    skills_screen_knowledge: Case {
        name: "skills-screen-knowledge",
        character: Some("human,wizard"),
        run: true,
        screen: Some("skills"),
        // Past Concentration, Decipher script, Evocation (its one school, #3113), and Heal.
        keys: Some("Down Down Down Down"),
        ..BASE
    },
    // A wizard's (#668): Concentration, its first skill, its description saying what it gives in
    // words; an elf's, so Enchantment (Blessing's school) beside Evocation (#3113).
    skills_screen_wizard: Case {
        name: "skills-screen-wizard",
        run: true,
        character: Some("elf,wizard"),
        screen: Some("skills"),
        ..BASE
    },
    // `W` opens the Skills screen at its Weapons section (#2841). Bows and Marksman held at 1
    // (#2931: set, not shot up to), marked by a shot (#2840); bare hands, before the bow is drawn,
    // are no style. Marksman, in use, is marked.
    skills_screen_weapons: Case {
        name: "skills-screen-weapons",
        scenario: "arena",
        actions: "move:E pickup equip:missile_weapon:b weapon:bows:1 weapon:marksman:1 fire:30,16",
        screen: Some("weapon-skills"),
        ..BASE
    },
    // Two Shields (#611), listed once held (as every skill, #2840): here at the value the dev
    // action sets, among the fighting styles.
    skills_screen_two_shields: Case {
        name: "skills-screen-two-shields",
        actions: "weapon:two_shields:10",
        screen: Some("skills"),
        ..BASE
    },
    // A paladin in the forge's chain mail, which hinders casting: Battle caster, among the
    // fighting styles (#2841), marked as the style cast in now.
    skills_screen_armoured: Case {
        name: "skills-screen-armoured",
        scenario: "forge",
        character: Some("human,paladin"),
        actions: "move:SW move:S pickup equip:body:m",
        screen: Some("skills"),
        size: (112, 40),
        ..BASE
    },
    // The Magic page (the spell scaling design §11): the showcase wizard's mana and the spells
    // with their rolls (the caster styles are the Skills screen's, #2841).
    magic_screen: Case {
        name: "magic-screen",
        character: Some("human,wizard"),
        run: true,
        screen: Some("magic"),
        size: (112, 40),
        ..BASE
    },
    // A witch of level 18: more spells (a wizard learns none from its levels), Charnel burst
    // raised by level-up rolls: its value and meter (#3359).
    magic_screen_trained: Case {
        name: "magic-screen-trained",
        character: Some("human,witch"),
        actions: "xp:105209 advance:alchemy*45 advance:charnel_burst*6 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy talent:poison_lore talent:mighty_kick \
                  levelup:auto",
        screen: Some("magic"),
        size: (112, 40),
        ..BASE
    },
    // A warrior: no spells.
    magic_screen_none: Case {
        name: "magic-screen-none",
        character: Some("human,warrior"),
        run: true,
        screen: Some("magic"),
        size: (112, 40),
        ..BASE
    },
    // An 80 by 14 console: the short tab line, and the page of a priest of level 32, its gaps
    // given way to fit.
    magic_screen_short: Case {
        name: "magic-screen-short",
        character: Some("human,priest"),
        actions: "xp:508878 advance:abjuration*99 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy talent:mighty_kick talent:opportunist \
                  talent:early_mastery talent:far_shot talent:sworn_foe:beast \
                  talent:sworn_foe:construct talent:sworn_foe:dragon talent:sworn_foe:drow \
                  levelup:auto",
        screen: Some("magic"),
        size: (80, 14),
        ..BASE
    },
    // A witch of level 18 at 80 columns: a spell's detail too long for its row (in Finnish,
    // #3144) goes on under it.
    magic_screen_witch_narrow: Case {
        name: "magic-screen-witch-narrow",
        character: Some("human,witch"),
        actions: "xp:105209 levelup:auto",
        screen: Some("magic"),
        size: (80, 30),
        ..BASE
    },
    abilities_menu: Case {
        name: "abilities-menu",
        actions: "goto:23,14 open:W goto:21,13 pickup:a equip:off_hand:b",
        screen: Some("abilities"),
        ..BASE
    },
}
