//! Screen snapshot cases (`super`): the abilities menu, and the lists and prompts its rows
//! open.

use super::*;

cases! {
    // What weapon skill and style ranks teach (the combat progression design §4): greyed
    // under the Weapon skills group as firing by themselves, each after its skill's name.
    abilities_menu_weapon_skills: Case {
        name: "abilities-menu-weapon-skills",
        actions: "weapon:long_blades:50 weapon:sword_and_board:40 weapon:shield_bash:50",
        screen: Some("abilities"),
        ..BASE
    },
    // A warrior's actives (#564): Vital strike, Shield rush, and Shield wall usable with their
    // stamina; Lunge greyed, a long sword being no spear.
    abilities_menu_weapon_actives: Case {
        name: "abilities-menu-weapon-actives",
        character: Some("human,male,warrior"),
        kit: true,
        actions: "weapon:long_blades:90 weapon:sword_and_board:90 weapon:spears:90",
        screen: Some("abilities"),
        ..BASE
    },
    // Two shield walls later: the pool spent, the rows greyed short of breath.
    abilities_menu_weapon_actives_short: Case {
        name: "abilities-menu-weapon-actives-short",
        character: Some("human,male,warrior"),
        kit: true,
        actions: "weapon:long_blades:90 weapon:sword_and_board:90 weapon:spears:90 \
                  use:shield_wall use:shield_wall",
        screen: Some("abilities"),
        ..BASE
    },
    // A raging warrior with spear and shield (#2997): Shield wall, which strikes no foe, greyed
    // out as raging; Lunge and Shield rush, which strike, only for want of a foe.
    abilities_menu_raging: Case {
        name: "abilities-menu-raging",
        character: Some("human,male,warrior"),
        kit: true,
        actions: "weapon:spears:90 weapon:sword_and_board:90 wish:spear equip:main_hand:j \
                  resource:rage",
        screen: Some("abilities"),
        ..BASE
    },
    // A druid in Bear shape (#3034): Resume your shape under Racial; the spells greyed, a bear
    // being unable to cast.
    abilities_menu_bear_shaped: Case {
        name: "abilities-menu-bear-shaped",
        character: Some("human,male,druid"),
        kit: true,
        actions: "use:bear_shape",
        screen: Some("abilities"),
        ..BASE
    },
    // A warrior at level 1 (#1466): Charge among the class abilities, its stamina by the pace,
    // asking for a cell.
    abilities_menu_charge: Case {
        name: "abilities-menu-charge",
        character: Some("human,male,warrior"),
        kit: true,
        actions: "wait",
        screen: Some("abilities"),
        ..BASE
    },
    // The same warrior in the quarry wearing Onrǣs (#2123): Charge costs no stamina.
    abilities_menu_charge_free: Case {
        name: "abilities-menu-charge-free",
        scenario: "quarry",
        character: Some("human,male,warrior"),
        kit: true,
        actions: "move:S move:S move:S move:S move:E move:E move:E pickup equip:feet:j",
        screen: Some("abilities"),
        ..BASE
    },
    // A berserker at level 25 (#844) who picked War cry (a Might talent that needs Rage, #2999):
    // War cry under Talents, Rage under Class, War cry greyed while no rage is held.
    abilities_menu_war_cry: Case {
        name: "abilities-menu-war-cry",
        character: Some("human,male,berserker"),
        kit: true,
        actions: "xp:235345 talent:war_cry advance:athletics*72 talent:petrifying_gaze \
                  talent:undertow talent:clotting talent:deep_lungs talent:fever_proof \
                  talent:hardy talent:healthy",
        screen: Some("abilities"),
        ..BASE
    },
    // A warrior made Fury-hearted (#3000): Rage, which only the gift gives, under Profane.
    abilities_menu_fury_hearted: Case {
        name: "abilities-menu-fury-hearted",
        character: Some("human,male,warrior"),
        kit: true,
        actions: "gift:fury_hearted",
        screen: Some("abilities"),
        ..BASE
    },
    // A wizard at level 4: Knock among the class abilities, asking for a
    // direction, paid in mana.
    abilities_menu_knock: Case {
        name: "abilities-menu-knock",
        character: Some("human,male,wizard"),
        kit: true,
        actions: "xp:2000 levelup:auto",
        screen: Some("abilities"),
        ..BASE
    },
    // A ranger at level 40 (#921): Sic 'em with the allies' orders (#2793, the menu's second
    // page), asking for a cell.
    abilities_menu_sic: Case {
        name: "abilities-menu-sic",
        character: Some("human,male,ranger"),
        kit: true,
        actions: "xp:60000000 advance:appraise*177 talent:petrifying_gaze talent:undertow \
                  talent:hardy talent:healthy talent:unbowed talent:brawn talent:mighty_kick \
                  talent:light_step talent:opportunist talent:early_mastery talent:far_shot \
                  talent:treasure_hunter talent:sworn_foe:beast talent:sworn_foe:construct \
                  talent:sworn_foe:dragon talent:sworn_foe:drow talent:sworn_foe:duergar \
                  talent:sworn_foe:elemental talent:sworn_foe:fey talent:sworn_foe:fiend \
                  talent:sworn_foe:giant",
        screen: Some("abilities"),
        keys: Some(">"),
        ..BASE
    },
    // A merchant past level 12 (#816): Merchant's eye among the class abilities, asking for
    // something carried.
    abilities_menu_merchants_eye: Case {
        name: "abilities-menu-merchants-eye",
        character: Some("human,male,merchant"),
        kit: true,
        actions: "xp:40000 advance:appraise*33 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy",
        screen: Some("abilities"),
        ..BASE
    },
    // Scribe asks for a spell (#906, #3109): the spells known by school, each with its
    // price and its time in words; no blank scroll carried, which the line above says.
    scribe_list: Case {
        name: "scribe-list",
        character: Some("human,female,wizard"),
        actions: "xp:105209 advance:abjuration*68 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy talent:mighty_kick talent:opportunist",
        screen: Some("scribe"),
        ..BASE
    },
    // Knowing no spell (a warrior), nothing to write.
    scribe_list_none: Case {
        name: "scribe-list-none",
        character: Some("human,male,warrior"),
        run: true,
        screen: Some("scribe"),
        ..BASE
    },
    // The craftsperson's Trapwright asks for a rig (#1423): each with what it takes and its
    // time; a knife and a billet carried but no arrows or digging tool, so the tripwire and
    // the pitfall greyed with what is lacking.
    rig_list: Case {
        name: "rig-list",
        character: Some("human,female,craftsperson"),
        actions: "xp:3000000 advance:appraise*177 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:hardy talent:healthy talent:unbowed talent:mighty_kick \
                  talent:dodge talent:light_step talent:early_mastery talent:far_shot \
                  talent:treasure_hunter talent:sworn_foe:beast talent:sworn_foe:construct talent:sworn_foe:dragon \
                  talent:sworn_foe:drow talent:sworn_foe:duergar talent:sworn_foe:elemental \
                  talent:sworn_foe:fey talent:sworn_foe:fiend talent:sworn_foe:giant \
                  talent:sworn_foe:goblin",
        screen: Some("rig"),
        ..BASE
    },
    // An ascetic past level 12 (#848): Stunning strike among the class abilities, asking for
    // a direction, paid in stamina.
    abilities_menu_stunning_strike: Case {
        name: "abilities-menu-stunning-strike",
        character: Some("human,male,ascetic"),
        kit: true,
        actions: "xp:53334 advance:athletics*36 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:mighty_kick",
        screen: Some("abilities"),
        ..BASE
    },
    // An ascetic past level 25 (#850): Stillness, Still mind's active, greyed with nothing to
    // end.
    abilities_menu_stillness: Case {
        name: "abilities-menu-stillness",
        character: Some("human,male,ascetic"),
        kit: true,
        actions: "xp:2000000 advance:athletics*177 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:mighty_kick talent:stone_stance talent:dodge \
                  talent:inner_calm talent:light_step talent:opportunist talent:wind_stance \
                  talent:early_mastery talent:far_shot talent:serpent_stance \
                  talent:treasure_hunter talent:sworn_foe:beast talent:sworn_foe:construct talent:sworn_foe:dragon \
                  talent:sworn_foe:drow talent:sworn_foe:duergar talent:sworn_foe:elemental \
                  talent:sworn_foe:fey talent:sworn_foe:fiend",
        screen: Some("abilities"),
        ..BASE
    },
    // An ascetic past level 18 (#1733): Roundhouse, in Patient defence's place, chosen, its
    // description below.
    abilities_menu_roundhouse: Case {
        name: "abilities-menu-roundhouse",
        character: Some("human,male,ascetic"),
        kit: true,
        actions: "xp:200000 advance:athletics*66 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:mighty_kick talent:stone_stance talent:dodge \
                  talent:inner_calm",
        screen: Some("abilities"),
        keys: Some("Down"),
        ..BASE
    },
    // A priest at level 1 (#886), faithless as everyone starts (#2810): Pray in the Faith group
    // (#2179), greyed with why ("you have no god yet"), chosen, its description below (#2204).
    abilities_priest_1: Case {
        name: "abilities-priest-1",
        character: Some("human,male,priest"),
        kit: true,
        run: true,
        screen: Some("abilities"),
        keys: Some("Down"),
        ..BASE
    },
    // A priest at level 60 (#886): the prayer still the Bede, for the level gives it nothing
    // (#2204: the standing does), chosen, in the Faith group after the class's rite and
    // Sanctuary (#2179). Their birth star starts them at -75, so the rite is Defile though they
    // are of the Mynster: the sign of the alignment, not the faith, holds it (#2924).
    abilities_priest_60: Case {
        name: "abilities-priest-60",
        character: Some("human,male,priest"),
        kit: true,
        // Of the Mynster, as if taken up at its altar (#2810: everyone starts faithless).
        actions: "profess:mynster xp:20000000 advance:abjuration*177 talent:petrifying_gaze \
                  talent:undertow talent:deep_lungs talent:healthy talent:mighty_kick \
                  talent:opportunist talent:early_mastery talent:far_shot talent:sworn_foe:beast \
                  talent:sworn_foe:construct talent:sworn_foe:dragon talent:sworn_foe:drow \
                  talent:sworn_foe:duergar talent:sworn_foe:elemental talent:sworn_foe:fey \
                  talent:sworn_foe:fiend talent:sworn_foe:giant talent:sworn_foe:goblin \
                  talent:sworn_foe:hag talent:sworn_foe:hobgoblin talent:sworn_foe:kobold",
        screen: Some("abilities"),
        keys: Some("Down Down Down"),
        ..BASE
    },
    // A drow priestess of the Weaver, a wicked faith, at level 60 (#2197): Defile in
    // Consecrate's place, chosen, its description below; a priest holds the rite of the side
    // their alignment leans to only.
    abilities_priest_dark_60: Case {
        name: "abilities-priest-dark-60",
        character: Some("drow,female,priest"),
        kit: true,
        actions: "profess:weaver xp:20000000 advance:abjuration*118 talent:deep_lungs \
                  talent:healthy talent:brawn talent:mighty_kick talent:dodge talent:light_step \
                  talent:opportunist talent:early_mastery talent:far_shot talent:sworn_foe:beast \
                  talent:sworn_foe:construct talent:sworn_foe:dragon talent:sworn_foe:drow \
                  talent:sworn_foe:duergar talent:sworn_foe:elemental talent:sworn_foe:fey \
                  talent:sworn_foe:fiend talent:sworn_foe:giant talent:sworn_foe:goblin \
                  talent:sworn_foe:hag",
        screen: Some("abilities"),
        ..BASE
    },
    // Beside an altar: the Faith group's prayer named Pray, for it prays at the altar (#2179).
    abilities_menu_here: Case {
        name: "abilities-menu-here",
        scenario: "shrine",
        actions: "move:N open:N move:N*3",
        screen: Some("abilities"),
        ..BASE
    },
    // Beside the shrine's unhallowed altar, Aldgyth of the Mynster: Pray chosen, its
    // description heresy's warning alone (a prayer there mends nothing), a description and
    // never a prompt (#2204).
    abilities_menu_heresy: Case {
        name: "abilities-menu-heresy",
        scenario: "shrine",
        actions: "profess:mynster move:E*9 move:N open:N move:N*3",
        screen: Some("abilities"),
        keys: Some("Down"),
        ..BASE
    },
    // An Exalted priest of the Mynster, the god tired by three quick prayers, beside the
    // shrine's hallowed altar: the Litany chosen, its band's description with the tired and
    // the near clauses, the box grown to hold them all (#2219: nothing is cut).
    abilities_menu_pray_exalted_tired: Case {
        name: "abilities-menu-pray-exalted-tired",
        scenario: "shrine",
        character: Some("human,male,priest"),
        kit: true,
        actions: "profess:mynster piety:1000 afflict:poisoned pray afflict:poisoned pray afflict:poisoned pray \
                  piety:2000 move:W*9 move:N open:N move:N*3",
        screen: Some("abilities"),
        keys: Some("Down"),
        ..BASE
    },
    // Beside a healing spring: Drink in the Here group, last.
    abilities_menu_spring: Case {
        name: "abilities-menu-spring",
        scenario: "spring",
        actions: "move:N*5",
        screen: Some("abilities"),
        ..BASE
    },
    // Beside the darkness chamber's glowing fungus after a gather:
    // Gather in the Here group, greyed out for Tamsin, untrained in Herbalism (#1400); the
    // message line says why she was refused.
    abilities_menu_gather: Case {
        name: "abilities-menu-gather",
        actions: "goto:31,8 gather:W",
        screen: Some("abilities"),
        ..BASE
    },
    // Two allies beside the player: the Allies group's three orders, Set on
    // asking for a place.
    abilities_menu_allies: Case {
        name: "abilities-menu-allies",
        actions: "ally:dire_warg:2",
        screen: Some("abilities"),
        ..BASE
    },
    // A ranger beside their hound (at the start) with a bone amulet, the darkness chamber's
    // (#2931: wished for, not fetched): Give in the Allies group, asking for something carried,
    // then its list, what fits a neck only.
    abilities_menu_give: Case {
        name: "abilities-menu-give",
        character: Some("human,male,ranger"),
        actions: "wish:bone_amulet",
        screen: Some("abilities"),
        ..BASE
    },
    give_list: Case {
        name: "give-list",
        character: Some("human,male,ranger"),
        actions: "wish:bone_amulet",
        screen: Some("give"),
        ..BASE
    },
    // An ally in the retinue on the overworld, none on the level: the orders greyed.
    abilities_menu_allies_none: Case {
        name: "abilities-menu-allies-none",
        scenario: "world",
        actions: "ally:dire_warg",
        screen: Some("abilities"),
        ..BASE
    },
    // A druid at the top level (#839) who has called a wolf: the calls among the spells,
    // "1 called", and the Allies group's orders. The herbs the calls
    // use up (#2825): the kit's 3 glowcaps and 6 wished.
    abilities_menu_druid_calls: Case {
        name: "abilities-menu-druid-calls",
        character: Some("human,female,druid"),
        actions: "xp:666667 levelup:auto wish:glowcap:6 use:call_of_the_wild",
        screen: Some("abilities"),
        // On Call of the wild: what it uses up, and the casts the pack holds it for.
        keys: Some("Down Down Down Down Down Down Down"),
        ..BASE
    },
    // The same druid with no herbs, its kit's glowcaps (`g`) dropped (the spell components design
    // §9, §12): the spells that use up herbs tagged M and greyed out, "too few herbs".
    abilities_menu_no_herbs: Case {
        name: "abilities-menu-no-herbs",
        character: Some("human,female,druid"),
        actions: "xp:666667 advance:alchemy*111 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy talent:poison_lore talent:unbowed \
                  talent:mighty_kick talent:light_step talent:opportunist talent:early_mastery \
                  talent:far_shot talent:sworn_foe:beast talent:sworn_foe:construct drop:g",
        screen: Some("abilities"),
        ..BASE
    },
    // A ranger below the hall's door: Listen and Wedge listed beside a closed door (left out
    // elsewhere, the owner, #1327).
    abilities_menu_door: Case {
        name: "abilities-menu-door",
        character: Some("human,female,ranger"),
        actions: "move:N*3",
        screen: Some("abilities"),
        ..BASE
    },
    // Set on chosen from the menu: the aiming mode, its prompt in the message line.
    set_on_aim: Case {
        name: "set-on-aim",
        actions: "ally:dire_warg:2",
        keys: Some("a k"),
        ..BASE
    },
    // Come to heel chosen from the menu: the order's words, no time.
    come_to_heel: Case {
        name: "come-to-heel",
        actions: "ally:dire_warg:2",
        keys: Some("a i"),
        ..BASE
    },
    // A paladin of some level: the Class group, Lay on hands refused and greyed out short of
    // zeal (it costs six; the pool was granted at five), Smite ready (three).
    abilities_menu_class: Case {
        name: "abilities-menu-class",
        character: Some("human,male,paladin"),
        // Seed 12: a Unicorn-born paladin (#272: Good, and a Birth sign gift in the menu).
        seed: Some(12),
        // Of the Mynster, as if taken up at its altar (#2810: everyone starts faithless), and
        // blessed by it: Smite and Lay on hands are its gifts (#3115).
        actions: "profess:mynster piety:750 xp:66667 advance:abjuration*42 talent:horn_of_plenty \
                  talent:undertow talent:deep_lungs talent:healthy talent:brawn use:lay_on_hands",
        screen: Some("abilities"),
        ..BASE
    },
    // A thief of level 12 (#684): no class group (Lurk is passive, #2662); Disarm, Pick lock,
    // and Steal from the class's skills.
    abilities_menu_thief: Case {
        name: "abilities-menu-thief",
        character: Some("human,female,thief"),
        kit: true,
        actions: "xp:66667 advance:appraise*42 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy talent:mighty_kick",
        screen: Some("abilities"),
        ..BASE
    },
    // A priest blessed and drained to their last mana: the spells in their Spells group with
    // the roll each makes now and its cost (the spell scaling design decision 11), those that
    // cost more than is left greyed out with what is left ("3 mana: you have 2").
    abilities_menu_spells: Case {
        name: "abilities-menu-spells",
        character: Some("human,female,priest"),
        actions: "xp:66667 levelup:auto use:blessing drain:76",
        screen: Some("abilities"),
        ..BASE
    },
    // A gnome wizard at Intelligence 19 (Keen) of level 32 (the spell scaling design §11): the
    // rolls up their ladders, Ray of frost selected, its reach in the description line.
    abilities_menu_spells_grown: Case {
        name: "abilities-menu-spells-grown",
        character: Some("gnome,male,wizard"),
        actions: "xp:508878 advance:abjuration*93 talent:dragon_hoard talent:deep_lungs \
                  talent:hardy talent:unbowed talent:mighty_kick talent:opportunist \
                  talent:early_mastery talent:far_shot talent:sworn_foe:beast \
                  talent:sworn_foe:construct afflict:keen",
        screen: Some("abilities"),
        keys: Some("Down"),
        ..BASE
    },
    // A silenced witch (the spell components design §4, §12): each spell's components dim after
    // its name ("VS", "S"), the spoken ones greyed out while silenced, Evil eye, a look, still
    // cast; the row of a spoken one chosen says why.
    abilities_menu_silenced: Case {
        name: "abilities-menu-silenced",
        character: Some("human,female,witch"),
        actions: "xp:66667 advance:alchemy*42 talent:petrifying_gaze talent:undertow \
                  talent:deep_lungs talent:healthy talent:poison_lore afflict:silenced",
        screen: Some("abilities"),
        ..BASE
    },
    // A priest past level 3 who took up the buckler from the pack (the spell components design
    // §8, §12): mace and buckler leave no free hand, so Mend and Cure wounds, with gestures, are
    // greyed out ("your hands are full"), and Blessing, words alone, still goes.
    abilities_menu_hands_full: Case {
        name: "abilities-menu-hands-full",
        character: Some("human,female,priest"),
        actions: "xp:2000 advance:abjuration*9 talent:deep_lungs equip:off_hand:b",
        screen: Some("abilities"),
        ..BASE
    },
    // A bard past level 40 with too little mana (#244): Throw your voice, Bluff's use (#3132),
    // aimed at a place; the
    // songs are under Skills in Music's place (#2792), on the second page
    // (`abilities-menu-bard-songs`).
    abilities_menu_bard: Case {
        name: "abilities-menu-bard",
        character: Some("human,female,bard"),
        actions: "xp:1300000 advance:appraise*150 talent:petrifying_gaze talent:undertow \
                  talent:healthy talent:mighty_kick talent:light_step talent:opportunist \
                  talent:early_mastery talent:far_shot talent:sworn_foe:beast \
                  talent:sworn_foe:construct talent:sworn_foe:dragon talent:sworn_foe:duergar \
                  talent:sworn_foe:elemental talent:sworn_foe:fey talent:sworn_foe:fiend \
                  talent:sworn_foe:giant talent:sworn_foe:goblin talent:sworn_foe:hag drain:206",
        screen: Some("abilities"),
        ..BASE
    },
    // The same bard with her Music raised past 50, on the second page (#2792): the songs under
    // Skills in Music's place, Inspire greyed out for inspiration (a song costs one thing, #870),
    // the Lullaby for mana (#873).
    abilities_menu_bard_songs: Case {
        name: "abilities-menu-bard-songs",
        character: Some("human,female,bard"),
        actions: "xp:1300000 advance:music*60 advance:appraise*90 talent:petrifying_gaze \
                  talent:undertow talent:healthy talent:mighty_kick talent:light_step \
                  talent:opportunist talent:early_mastery talent:far_shot talent:sworn_foe:beast \
                  talent:sworn_foe:construct talent:sworn_foe:dragon talent:sworn_foe:duergar \
                  talent:sworn_foe:elemental talent:sworn_foe:fey talent:sworn_foe:fiend \
                  talent:sworn_foe:giant talent:sworn_foe:goblin talent:sworn_foe:hag drain:206",
        screen: Some("abilities"),
        keys: Some(">"),
        ..BASE
    },
    // A witch past level 6 who picked Cackle (#904, #3103): Cackle under Talents, nothing to aim,
    // listed usable (the rules refuse it with no hex of hers in sight), beside her hexes in Spells.
    abilities_menu_witch: Case {
        name: "abilities-menu-witch",
        character: Some("human,female,witch"),
        actions: "xp:13334 talent:cackle advance:alchemy*21 talent:undertow",
        screen: Some("abilities"),
        ..BASE
    },
    // A priest bleeding and poisoned (#549): Heal in the Skills group, used on yourself.
    abilities_menu_heal: Case {
        name: "abilities-menu-heal",
        character: Some("human,female,priest"),
        actions: "afflict:bleeding*2 afflict:poisoned*2",
        screen: Some("abilities"),
        ..BASE
    },
    // The same priest choosing Heal: with two things to treat, the dialog asks which.
    heal_dialog: Case {
        name: "heal-dialog",
        character: Some("human,female,priest"),
        actions: "afflict:bleeding*2 afflict:poisoned*2",
        keys: Some("a e"),
        ..BASE
    },
}

/// A witch who tames a hound beside her familiar (a witch's Handle animal is one draw in four:
/// here the content gives it): Give's list, then the way it asks with both beside her, and the
/// fastening once the way is told (the owner, #907 Q4).
#[test]
fn giving_with_two_kept_beasts_beside() {
    let mut files = ascmearc_assets::files();
    let witch = include_str!("../../../../../assets/data/classes/10-witch.toml");
    let trained = witch
        .replacen("handle_animal = { chance = 25, dice = \"2d4\" }, ", "", 1)
        .replacen(
            "skills = { heal",
            "skills = { handle_animal = \"+100\", heal",
            1,
        );
    assert_ne!(trained, witch, "the witch's skills");
    files.insert("data/classes/10-witch.toml", &trained);
    files.insert(
        "levels/nook.toml",
        "name = \"Nook\"\nambient = [255, 255, 255, 0]\nmap = '''\n#####\n##b##\n#.@.#\n#...#\n#####\n'''\n\
         [legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"b\" = { terrain = \"floor\", creature = \"hound\" }\n",
    );
    files.insert(
        "scenarios/nook.toml",
        "name = \"Nook\"\nstart_level = \"nook\"\n\
         character = { race = \"human\", gender = \"female\", class = \"witch\" }\n\
         carry = [\"jade_amulet*3\", \"dried_meat*3\"]\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let cases = [
        ("give-list-two-kept", None),
        ("give-way", Some("a")),
        ("give-way-told", Some("a Up")),
        ("give-way-cancelled", Some("a Esc")),
    ];
    for (name, keys) in cases {
        let case = Case {
            name,
            scenario: "nook",
            actions: "use:call_familiar tame:N",
            screen: Some("give"),
            keys,
            ..BASE
        };
        check_with(&case, content.clone());
    }
}
