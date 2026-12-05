//! The rite's priced rows (`world/classes/rite.rs`; the design `docs/design/defile.md` §5.3–§5.6,
//! §6, R2): an old altar always taken, its strain and one wrath roll in the tier the strain
//! gives; the attempt on the other side's altar, won and lost, its strain and one roll on each; a
//! retry climbing the tiers; no gamble outcome drawn; the question asked first; the town turned
//! by an attempt and by nothing free, its people, shops, a creature made later, allies left
//! alone, and the end of an outrage with a length; a save; the numbers followed from the file.

use super::rite::RiteQuestion;
use crate::ability::Ability;
use crate::alignment::{Alignment, Score};
use crate::content::{Altar, ClassActive, ContentFiles, FactionId, OutcomeDef, OutcomeTier};
use crate::piety::Piety;
use crate::test_support::{run, said, said_text};
use crate::world::faith::pray::Strain;
use crate::world::people::shop::ShopStatus;
use crate::world::*;

/// A chapel with one altar at (5, 2), the player beside it at (4, 3).
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@.....#
#.........#
###########
";

const ALTAR: Pos = Pos::new(5, 2);

/// The built-in content with `data/prayer.toml` edited by `edit` and `extra` files added.
fn content(edit: &[(&str, &str)], extra: &[(&str, String)]) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    for (from, to) in edit {
        files.replace_in_table("prayer", from, to);
    }
    for (path, text) in extra {
        files.insert(path, text);
    }
    Arc::new(Content::load(&files).expect("fixture content is valid"))
}

/// A priest of `faith` (piety 0, Neutral, both rites, mana to spare, hard to kill) beside the
/// chapel's altar written `altar`, the prayer's file edited by `edit`.
fn priest(altar: &str, faith: &str, edit: &[(&str, &str)]) -> World {
    let level = format!(
        "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
         [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\"A\" = {altar}\n"
    );
    let scenario = "name = \"T\"\nstart_level = \"test_chapel\"\n\
                    character = { race = \"human\", gender = \"female\", class = \"priest\" }\n"
        .to_string();
    let content = content(
        edit,
        &[
            ("levels/test_chapel.toml", level),
            ("scenarios/test_chapel.toml", scenario),
        ],
    );
    let mut w = World::new(content, "test_chapel", None).expect("world");
    devote(&mut w, faith);
    w
}

/// Makes the player a priest of `faith` at piety 0 holding both rites, a point to its side, with mana and
/// hit points to spare.
fn devote(w: &mut World, faith: &str) {
    let faith = id(w, faith);
    w.state.progress.piety.insert(faith, Piety::new(0));
    // Leaning one point to the faith's side: the rite is held by the sign of the alignment.
    let lean = match w.content.faith(faith).side {
        Some(crate::alignment::Alignment::Evil) => -1,
        _ => 1,
    };
    let me = w.player_mut();
    me.faith = Some(faith);
    me.alignment = Some(Score::new(lean));
    me.talents.take("consecrate", None);
    me.talents.take("defile", None);
    me.mana_base = 200;
    me.mana = 200;
    me.hp_base = 5000;
    let max = w.state.player().max_hp(&w.content.clone());
    w.player_mut().hp = max;
}

fn id(w: &World, faith: &str) -> crate::content::FaithId {
    w.content.faiths().id(faith).expect("a faith")
}

fn altar(w: &World) -> Option<Altar> {
    w.state.current().altar_at(ALTAR).copied()
}

/// How far the score has moved from the priest's start, a point to their faith's side.
fn score(w: &World) -> i32 {
    let me = w.state.player();
    let lean = match me.faith.and_then(|f| w.content.faith(f).side) {
        Some(crate::alignment::Alignment::Evil) => -1,
        _ => 1,
    };
    me.alignment.map_or(0, i32::from) - lean
}

fn found(w: &mut World, strain: u16) {
    let at = w.state.time;
    w.state.progress.prayer = Some(Strain {
        value: strain,
        at,
        pace: None,
    });
}

/// The rows of the wrath table in `tier`.
fn rows(w: &World, tier: OutcomeTier) -> Vec<OutcomeDef> {
    let table = w.content().divine_wrath().expect("the wrath table");
    (table.outcomes.iter())
        .filter(|o| o.tier == tier)
        .cloned()
        .collect()
}

/// The tier of the wrath the log shows befell: the one tier one of whose rows' lines was said,
/// and no row only another tier has.
fn befell_tier(w: &World, since: usize) -> Option<OutcomeTier> {
    let lines: Vec<String> = said(w).into_iter().skip(since).collect();
    let says = |o: &OutcomeDef| {
        (o.messages.iter().chain(&o.otherwise)).any(|m| lines.iter().any(|l| l == m))
    };
    let tiers: Vec<OutcomeTier> = (OutcomeTier::ALL.into_iter())
        .filter(|&t| {
            rows(w, t).iter().any(|row| {
                let only_here = OutcomeTier::ALL
                    .into_iter()
                    .filter(|&o| o != t)
                    .all(|o| !rows(w, o).iter().any(|r| r.messages == row.messages));
                only_here && says(row)
            })
        })
        .collect();
    match tiers[..] {
        [one] => Some(one),
        _ => None,
    }
}

/// Uses the rite `rite` and returns the lines said by it.
fn work(w: &mut World, rite: &str) -> Vec<String> {
    let since = said(w).len();
    run(w, &format!("use:{rite}"));
    said(w).into_iter().skip(since).collect()
}

const ALWAYS: &[(&str, &str)] = &[("turn = 50", "turn = 100")];
const NEVER: &[(&str, &str)] = &[("turn = 50", "turn = 0")];

#[test]
fn an_old_altar_is_always_taken_and_answers_with_one_roll_in_the_strains_tier() {
    for (strain, tier) in [
        (0, OutcomeTier::Minor),
        (300, OutcomeTier::Minor),
        (301, OutcomeTier::Moderate),
        (500, OutcomeTier::Moderate),
        (501, OutcomeTier::Great),
    ] {
        let mut w = priest("{ terrain = \"altar\", side = \"unaligned\" }", "dark", &[]);
        found(&mut w, strain);
        let since = said(&w).len();
        let lines = work(&mut w, "defile");
        assert!(
            lines.iter().any(|l| l == "The altar is the Dark's now."),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l == "Something old in the stone answers you.")
        );
        assert_eq!(altar(&w).map(|a| a.side), Some(Alignment::Evil), "taken");
        assert_eq!(w.state.progress.wrath, 1, "{strain}: one roll");
        assert_eq!(w.strain_now(), strain + 100, "the old altar's strain");
        assert_eq!(befell_tier(&w, since), Some(tier), "{strain}: {lines:?}");
        assert!(score(&w) < 0, "a wicked deed");
    }
}

#[test]
fn the_other_sides_altar_is_an_attempt_won_or_lost_with_a_roll_on_each() {
    // Won: the altar is the priest's church's, its home mark gone, a deed.
    for (record, faith, rite, side) in [
        (
            "{ terrain = \"altar\", faith = \"mynster\", home = true }",
            "dark",
            "defile",
            Alignment::Evil,
        ),
        (
            "{ terrain = \"altar\", faith = \"howl\" }",
            "mynster",
            "consecrate",
            Alignment::Good,
        ),
    ] {
        let mut w = priest(record, faith, ALWAYS);
        let lines = work(&mut w, rite);
        let f = id(&w, faith);
        assert_eq!(
            altar(&w),
            Some(Altar {
                side,
                faith: Some(f),
                home: false
            }),
            "{record}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l == "The altar's light gutters, and its god turns on you as it goes."),
            "{lines:?}"
        );
        assert_ne!(score(&w), 0, "a deed");
        assert_eq!((w.state.progress.wrath, w.strain_now()), (1, 200));
        // Lost: nothing changes, no deed; the mana and the minute are gone, the roll is made.
        let mut w = priest(record, faith, NEVER);
        let (before, mana, start) = (altar(&w), w.state.player().mana, w.state.time);
        let lines = work(&mut w, rite);
        assert_eq!(altar(&w), before, "{record}");
        assert!(
            lines
                .iter()
                .any(|l| l == "The altar's light flares, and holds. Its god has seen you."),
            "{lines:?}"
        );
        assert_eq!(score(&w), 0, "no deed");
        // (A bane of the roll may take more.)
        assert!(w.state.player().mana <= mana - 15);
        assert!(w.state.time.since(start) >= crate::time::Duration::minutes(1));
        assert_eq!((w.state.progress.wrath, w.strain_now()), (1, 200));
    }
}

#[test]
fn a_lost_attempt_retried_climbs_the_tiers() {
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"mynster\" }",
        "dark",
        NEVER,
    );
    let mut tiers = Vec::new();
    for _ in 0..4 {
        let since = said(&w).len();
        run(&mut w, "use:defile");
        tiers.push((w.strain_now(), befell_tier(&w, since)));
    }
    assert_eq!(w.state.progress.wrath, 4);
    use OutcomeTier::*;
    assert_eq!(
        tiers.iter().map(|(_, t)| *t).collect::<Vec<_>>(),
        [Some(Minor), Some(Minor), Some(Moderate), Some(Great)],
        "{tiers:?}"
    );
    assert_eq!(
        tiers.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
        [200, 400, 600, 800]
    );
}

#[test]
fn no_gamble_outcome_is_ever_drawn() {
    let mut w = priest("{ terrain = \"altar\", side = \"unaligned\" }", "dark", &[]);
    let terrain = w.content.altars().terrain.expect("the altar");
    let (_, gamble) = w.content.offer_at(terrain).expect("the gamble");
    let wrath = w.content.divine_wrath().expect("the wrath table").clone();
    let only_gamble: Vec<String> = (gamble.outcomes.iter())
        .flat_map(|o| o.messages.iter().chain(&o.otherwise))
        .filter(|m| {
            !(wrath.outcomes.iter())
                .any(|o| o.messages.contains(m) || o.otherwise.as_ref() == Some(m))
        })
        .cloned()
        .collect();
    let lines = work(&mut w, "defile");
    assert!(!lines.iter().any(|l| only_gamble.contains(l)), "{lines:?}");
    // The altar stands, the Dark's: nothing of the gamble burst or spent it.
    assert_eq!(w.state.current().terrain_at(ALTAR), Some(terrain));
}

#[test]
fn the_priced_rows_ask_first_and_the_free_ones_do_not() {
    let defile = Ability::Class(ClassActive::Defile);
    let ask = |record: &str, strain: u16| {
        let mut w = priest(record, "dark", &[]);
        found(&mut w, strain);
        w.perception().rite_question(defile)
    };
    let old = "{ terrain = \"altar\", side = \"unaligned\" }";
    let other = "{ terrain = \"altar\", faith = \"mynster\" }";
    let q = |other, stirred| {
        Some(RiteQuestion {
            ground: false,
            other,
            stirred,
            town: false,
        })
    };
    assert_eq!(ask(old, 0), q(false, false));
    assert_eq!(ask(old, 300), q(false, false));
    assert_eq!(ask(old, 301), q(false, true));
    assert_eq!(ask(other, 200), q(true, false));
    assert_eq!(ask(other, 201), q(true, true));
    // The free rows, and a rite the god does not answer, ask nothing.
    assert_eq!(ask("{ terrain = \"spent_altar\" }", 0), None);
    assert_eq!(ask("{ terrain = \"altar\", faith = \"howl\" }", 0), None);
    let mut w = priest(other, "dark", &[]);
    let f = id(&w, "dark");
    w.state.progress.piety.insert(f, Piety::new(-1));
    assert_eq!(w.perception().rite_question(defile), None);
    // Consecrate asks the same on the other side's altar.
    let w = priest("{ terrain = \"altar\", faith = \"dark\" }", "mynster", &[]);
    let consecrate = Ability::Class(ClassActive::Consecrate);
    assert_eq!(w.perception().rite_question(consecrate), q(true, false));
}

#[test]
fn the_rites_numbers_are_the_files() {
    let w = priest(
        "{ terrain = \"altar\", side = \"unaligned\" }",
        "dark",
        &[("old = 100", "old = 250")],
    );
    let mut w = w;
    run(&mut w, "use:defile");
    assert_eq!(w.strain_now(), 250);
    let mut w = priest(
        "{ terrain = \"altar\", faith = \"mynster\" }",
        "dark",
        &[("other = 200", "other = 30"), ("turn = 50", "turn = 100")],
    );
    run(&mut w, "use:defile");
    assert_eq!(w.strain_now(), 30);
    assert_eq!(altar(&w).map(|a| a.side), Some(Alignment::Evil));
    let rules = w.content.prayer().expect("rules").rite;
    assert_eq!((rules.old, rules.other, rules.turn), (100, 30, 100));
}

// The town (§6): Cēaptūn, its Mynster altar at (26, 27), the priest below it.

const TOWN_ALTAR: Pos = Pos::new(26, 27);

fn town(edit: &[(&str, &str)], faith: &str) -> World {
    let mut w = World::new(content(edit, &[]), "ceaptun", None).expect("Cēaptūn");
    devote(&mut w, faith);
    let me = w.state.player;
    w.state.actors.get_mut(&me).expect("player").pos = Pos::new(26, 28);
    w.perceive(&mut Vec::new());
    w
}

/// Cēaptūn's folk's faction (its town's `faction`).
fn townsfolk(w: &World) -> FactionId {
    w.content.factions().id("ceaptun").expect("ceaptun")
}

/// The creatures of Cēaptūn that are not the player.
fn folk(w: &World) -> Vec<&Actor> {
    (w.state.actors.on_level("ceaptun"))
        .filter(|a| a.id != w.state.player)
        .collect()
}

/// Whether actor `id` is hostile to the player.
fn hostile(w: &World, id: ActorId) -> bool {
    w.stance(id, w.state.player) == crate::content::Stance::Hostile
}

#[test]
fn an_attempt_in_a_town_turns_it_won_or_lost() {
    for edit in [ALWAYS, NEVER] {
        let mut w = town(edit, "dark");
        assert!(
            w.perception()
                .rite_question(Ability::Class(ClassActive::Defile))
                .is_some_and(|q| q.other && q.town)
        );
        let rat = w.content.creature_id("rat").expect("rat");
        let ally = w.make_ally(
            rat,
            Pos::new(25, 28),
            AllySource::Summoned { spell: None },
            None,
        );
        let faction = townsfolk(&w);
        let theirs: Vec<ActorId> = (folk(&w).into_iter())
            .filter(|a| a.faction(&w.content) == Some(faction))
            .map(|a| a.id)
            .collect();
        assert!(theirs.len() > 10, "the town's folk are its faction");
        assert!(theirs.iter().all(|&id| !hostile(&w, id)));
        let lines = work(&mut w, "defile");
        assert!(
            lines.iter().any(|l| l == "Cēaptūn will not forgive this."),
            "{lines:?}"
        );
        assert!(w.state.progress.turned_factions.contains(&faction));
        for &id in &theirs {
            assert!(hostile(&w, id), "{id:?}");
        }
        assert!(!hostile(&w, ally), "the player's own stays theirs");
        let shops = &w.state.current().shops;
        assert!(!shops.is_empty());
        assert!(
            shops.iter().all(|s| s.status != ShopStatus::Open),
            "no shop trades"
        );
        // A creature of the town made there later is against the player too.
        let spawn = crate::content::CreatureSpawn {
            creature: w.content.creature_id("villager").expect("villager"),
            faction: Some(faction),
            alignment: None,
            npc: None,
            pos: Pos::new(30, 30),
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        };
        let content = w.content.clone();
        let made =
            crate::world::levels::travel::make_creature(&mut w.state, &content, "ceaptun", &spawn);
        assert!(hostile(&w, made));
    }
}

#[test]
fn a_town_never_forgives() {
    let mut w = town(NEVER, "dark");
    run(&mut w, "use:defile");
    let faction = townsfolk(&w);
    let theirs: Vec<ActorId> = (folk(&w).into_iter())
        .filter(|a| a.faction(&w.content) == Some(faction))
        .map(|a| a.id)
        .collect();
    // A year later, nothing has changed.
    w.state.time += crate::time::Duration::hours(24 * 365);
    run(&mut w, "wait");
    assert!(w.state.progress.turned_factions.contains(&faction));
    for id in theirs {
        if w.state.actors.get(&id).is_some() {
            assert!(hostile(&w, id), "{id:?}");
        }
    }
    assert!(
        w.state
            .current()
            .shops
            .iter()
            .all(|s| s.status != ShopStatus::Open)
    );
    // Outraged again, nothing more happens and nothing is said.
    let since = said(&w).len();
    w.outrage_town_here();
    assert_eq!(said(&w).len(), since);
}

#[test]
fn nothing_free_turns_a_town() {
    // A flip within the side: a priestess of the Spark takes the Mynster's own home altar.
    let mut w = town(&[], "spark");
    let lines = work(&mut w, "consecrate");
    assert!(said_text(&w, "The altar is the Spark's now."), "{lines:?}");
    assert!(
        w.state
            .current()
            .altar_at(TOWN_ALTAR)
            .is_some_and(|a| a.home)
    );
    assert!(w.state.progress.turned_factions.is_empty());
    assert_eq!(w.state.progress.wrath, 0);
    // A spent altar and an old one.
    for record in ["spent_altar", "old"] {
        let mut w = town(&[], "dark");
        let content = w.content.clone();
        if record == "spent_altar" {
            let spent = content.altars().spent.expect("spent");
            w.set_terrain(TOWN_ALTAR, spent);
        } else {
            let old = Altar {
                side: Alignment::Neutral,
                faith: None,
                home: false,
            };
            w.state.current_mut().altars.insert(TOWN_ALTAR, old);
        }
        run(&mut w, "use:defile");
        assert_eq!(
            w.state.current().altar_at(TOWN_ALTAR).map(|a| a.side),
            Some(Alignment::Evil),
            "{record}"
        );
        assert!(w.state.progress.turned_factions.is_empty(), "{record}");
    }
}

#[test]
fn an_outraged_town_is_saved() {
    let mut w = town(NEVER, "dark");
    run(&mut w, "use:defile");
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, w.content.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
    assert!(
        (loaded.state.progress.turned_factions).contains(&townsfolk(&w)),
        "the town stays turned"
    );
}
