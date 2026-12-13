//! Old altars and their gamble (`world/fixtures/pray.rs`, `world/fixtures/outcome.rs`): Pray
//! prays at an old altar beside the player, the Here group never lists it, a broken prayer gives
//! nothing, no lean and no deed, the hooks, the shares of the draw, exhaustion, the explosion,
//! and a spent altar kept as terrain alone.

use crate::ability::Ability;
use crate::alignment::Score;
use crate::content::{Amount, ContentFiles, OutcomeDef, OutcomeKind, OutcomeTable};
use crate::test_support::{builtin, said_text as said};
use crate::world::*;

/// A room with an altar at (5, 2), the player beside it at (4, 3), and at `k` a kobold
/// (also beside it), when asked for.
const ROOM: &str = "\
###########
#.........#
#....A....#
#...@k....#
#.........#
#.........#
###########
";

/// The altar.
const ALTAR: Pos = Pos::new(5, 2);

/// The built-in content with [`ROOM`], an altar room of side `side`; the kobold only with
/// `kobold`. The player is a human warrior of the Mynster: an old (`neutral`) altar is the
/// gamble for them.
fn world(side: &str, kobold: bool) -> World {
    world_with(side, kobold, None)
}

/// [`world`], with the outcome table `table` in place of the built-in one when given.
fn world_with(side: &str, kobold: bool, table: Option<&str>) -> World {
    let mut files = ContentFiles::builtin();
    let k = if kobold {
        "{ terrain = \"floor\", creature = \"kobold\" }"
    } else {
        "\"floor\""
    };
    files.insert(
        "levels/test_altar.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{ROOM}'''\n\
             [[room]]\neffect = \"altar\"\narea = [0, 0, 10, 6]\nside = \"{side}\"\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"A\" = \"altar\"\n\"k\" = {k}\n"
        ),
    );
    files.insert(
        "scenarios/test_altar.toml",
        "name = \"T\"\nstart_level = \"test_altar\"\n\
         character = { race = \"human\", gender = \"female\", class = \"warrior\" }\n",
    );
    if let Some(table) = table {
        files.insert("data/outcomes/dead_altar.toml", table);
    }
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content.clone(), "test_altar", None).expect("world");
    // Sturdy enough for any outcome but the explosion's tests.
    let me = w.player_mut();
    me.edit(&content).hp_base = 1000;
    me.hp = 1000;
    // Everyone starts faithless (#2810); a prayer away from the altar is the Mynster's.
    crate::test_support::profess(&mut w, "mynster");
    w
}

fn table(w: &World) -> OutcomeTable {
    w.content
        .outcomes()
        .get("dead_altar")
        .expect("table")
        .clone()
}

fn outcome(w: &World, id: &str) -> OutcomeDef {
    let table = table(w);
    table
        .outcomes
        .iter()
        .find(|o| o.id == id)
        .expect(id)
        .clone()
}

fn befall(w: &mut World, id: &str) {
    let outcome = outcome(w, id);
    w.befall(&outcome, ALTAR, &mut Vec::new());
}

fn terrain(w: &World, p: Pos) -> String {
    let t = w.state.current().terrain_at(p).expect("cell");
    w.content.terrain(t).id.clone()
}

/// What the place offers beside the player: never Pray, which is the Faith group's.
fn here(w: &World) -> Vec<Ability> {
    Ability::here(w.state.current(), &w.content, w.player_pos())
}

#[test]
fn pray_prays_at_an_old_altar_beside_and_the_here_group_never_lists_it() {
    let mut w = world("neutral", false);
    assert!(here(&w).is_empty(), "Pray is the Faith group's");
    assert!(Ability::every(&w.content).contains(&Ability::Pray));
    assert_eq!(w.prayer_altar().map(|(p, _)| p), Some(ALTAR));
    w.apply(&Action::Move(Dir::S));
    assert_eq!(w.prayer_altar(), None, "two cells away");
    // Away from the altar Pray is the prayer: unhurt, nothing to pray for.
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    let before = w.state.time;
    w.apply(&Action::Pray);
    assert!(said(&w, "You have nothing to pray for."));
    assert_eq!(w.state.time, before, "refused, no time");
    w.apply(&Action::Move(Dir::N));
    let spent = w.content.terrain_id("spent_altar").expect("spent");
    w.set_terrain(ALTAR, spent);
    w.apply(&Action::Wait);
    let level = w.state.current();
    assert_eq!(
        level.offer_at(&w.content, ALTAR),
        None,
        "a spent altar offers nothing"
    );
    let before = w.state.time;
    w.apply(&Action::Pray);
    assert!(said(&w, "Whatever listened here has stopped."));
    assert_eq!(w.state.time, before, "refused, no time");
}

#[test]
fn a_prayer_takes_a_minute_and_a_broken_one_gives_nothing() {
    let mut w = world("neutral", false);
    let start = w.state.time;
    w.apply(&Action::Pray);
    assert_eq!(w.state.time.since(start).as_seconds(), 60);
    assert!(said(&w, "You kneel before the altar and pray."));
    // Broken by the kobold beside the player, who attacks (a line said stops it, as a rest).
    let mut w = world("neutral", true);
    let start = w.state.time;
    w.apply(&Action::Pray);
    assert!(said(&w, "Your prayer is broken."));
    assert!(w.state.time.since(start).as_seconds() < 60);
    assert_eq!(terrain(&w, ALTAR), "altar", "never spent");
}

/// Where the kinds' bands lie in the kind draw's `below(total)` (`Rng::weighted` over
/// boon, nothing, bane): each kind's first and last index, `None` for a kind of no weight.
fn bands(kinds: [u32; 3]) -> [Option<(u32, u32)>; 3] {
    let mut at = 0;
    kinds.map(|w| {
        let band = (w > 0).then(|| (at, at + w - 1));
        at += w;
        band
    })
}

/// Half boons and half banes, one of each.
const EVEN: &str = "seconds = 60\nkinds = { boon = 10, bane = 10 }\nexhaust = 0\n\
    [[outcome]]\nkind = \"boon\"\ntier = \"minor\"\nid = \"warmth\"\nweight = 1\n\
    message = \"Warmth fills you.\"\n\
    [[outcome]]\nkind = \"bane\"\ntier = \"minor\"\nid = \"chill\"\nweight = 1\n\
    message = \"A chill runs through you.\"\n";

/// A good player (pious too with `pious`) prays at [`EVEN`]'s altar, the kind drawn as the
/// prayer ends rigged to the first index of the banes' band: whether a bane befell them.
fn good_player_on_the_banes_share(pious: bool) -> bool {
    let mut w = world_with("neutral", false, Some(EVEN));
    w.player_mut().rare_mut().alignment = Some(Score::new(500));
    if pious {
        w.player_takes("pious", None);
    }
    let table = table(&w);
    let (first_bane, _) = bands(table.kinds)[OutcomeKind::Bane as usize].expect("banes");
    let total: u32 = table.kinds.iter().sum();
    let end = w.state.time.seconds() + u64::from(table.seconds);
    crate::test_support::rig_all_at(&mut w, end, ["outcome/kind/player"], |[mut r]| {
        r.below(total) == first_bane
    });
    w.apply(&Action::Pray);
    said(&w, "A chill runs through you.")
}

#[test]
fn the_gamble_has_no_lean_toward_a_good_player() {
    // The lean that once tilted it toward a matching side is gone.
    assert!(good_player_on_the_banes_share(false));
}

#[test]
fn pious_tilts_the_gamble_no_more() {
    assert!(good_player_on_the_banes_share(true));
}

/// The kind [`World::draw_outcome`] draws from the dead altar's table, the kind draw's
/// `below(total)` rigged to `at`.
fn kind_drawn(fresh: &World, at: u32) -> OutcomeKind {
    let mut w = fresh.clone();
    let table = table(&w);
    let total: u32 = table.kinds.iter().sum();
    crate::test_support::rig(&mut w, "outcome/kind/player", |r| r.below(total) == at);
    w.draw_outcome(&table, table.kinds).expect("drawn").kind
}

/// The bane [`World::draw_in`] draws from the dead altar's table, the in-kind draw's
/// `below(of)` rigged to `at`.
fn bane_drawn(fresh: &World, of: u32, at: u32) -> String {
    let mut w = fresh.clone();
    let table = table(&w);
    crate::test_support::rig(&mut w, "outcome/in/player", |r| r.below(of) == at);
    w.draw_in(&table, OutcomeKind::Bane)
        .expect("drawn")
        .id
        .clone()
}

#[test]
fn the_kind_is_drawn_by_the_tables_kind_weights() {
    let fresh = world("neutral", false);
    let table = table(&fresh);
    for (kind, band) in OutcomeKind::ALL.into_iter().zip(bands(table.kinds)) {
        let Some((first, last)) = band else { continue };
        assert_eq!(kind_drawn(&fresh, first), kind, "{kind:?} at {first}");
        assert_eq!(kind_drawn(&fresh, last), kind, "{kind:?} at {last}");
    }
}

#[test]
fn an_outcome_is_drawn_by_its_weight_within_its_kind() {
    let fresh = world("neutral", false);
    let table = table(&fresh);
    let banes: Vec<&OutcomeDef> = table.of(OutcomeKind::Bane).collect();
    let total: u32 = banes.iter().map(|o| o.weight).sum();
    let mut at = 0;
    for bane in banes {
        assert_eq!(bane_drawn(&fresh, total, at), bane.id, "{at}");
        at += bane.weight;
        assert_eq!(bane_drawn(&fresh, total, at - 1), bane.id, "{}", at - 1);
    }
}

#[test]
fn nothing_happens_changes_nothing_but_the_message_log() {
    for id in ["silence", "echo", "dust", "flicker", "breath", "omen"] {
        let mut w = world("neutral", true);
        let looks = |w: &World| {
            let level = w.state.current();
            format!(
                "{:?} {:?} {:?}",
                w.state.actors, level.terrain, level.objects
            )
        };
        let before = looks(&w);
        let said_before = w.messages().len();
        befall(&mut w, id);
        assert_eq!(looks(&w), before, "{id}");
        assert_eq!(w.messages().len(), said_before + 1, "{id}: one line");
    }
}

#[test]
fn soothed_heals_its_roll() {
    let mut w = world("neutral", false);
    w.player_mut().hp = 10;
    let Some(Amount::Dice(heal)) = outcome(&w, "soothed").effect.heal else {
        panic!("soothed heals by a roll");
    };
    let roll = heal.roll(&mut crate::test_support::peek(
        &w,
        "outcome/restore_hp/player",
    ));
    befall(&mut w, "soothed");
    assert_eq!(w.state.player().hp, 10 + roll);
}

#[test]
fn a_boon_is_told_by_its_own_line() {
    let mut w = world("neutral", false);
    w.player_mut().hp = 10;
    befall(&mut w, "soothed");
    assert!(said(&w, "A little warmth runs through you."));
}

#[test]
fn mended_heals_fully() {
    let mut w = world("neutral", false);
    w.player_mut().hp = 10;
    befall(&mut w, "mended");
    let max = w.state.player().max_hp();
    assert_eq!(w.state.player().hp, max);
}

#[test]
fn gifts_lie_beside_the_altar_nearest_the_player_but_not_under_them() {
    let mut w = world("neutral", false);
    befall(&mut w, "coins");
    befall(&mut w, "trinket");
    befall(&mut w, "offering");
    let me = w.player_pos();
    let piles: Vec<Pos> = w.state.current().objects.keys().copied().collect();
    assert!(!piles.is_empty());
    for p in &piles {
        assert!(p.chebyshev(ALTAR) == 1 && *p != me, "{p}");
    }
}

#[test]
fn replenished_restores_all_mana() {
    let mut w = world("neutral", false);
    let max = w.state.player().max_mana();
    w.player_mut().mana = 0;
    befall(&mut w, "replenished");
    assert_eq!(w.state.player().mana, max);
}

#[test]
fn sapped_drains_mana() {
    let mut w = world("neutral", false);
    let max = w.state.player().max_mana();
    assert!(max > 0, "a warrior with mana to drain");
    w.player_mut().mana = max;
    befall(&mut w, "sapped");
    assert!(w.state.player().mana < max);
}

#[test]
fn blessed_gives_its_status() {
    let mut w = world("neutral", false);
    befall(&mut w, "blessed");
    let blessed = w.content.status_id("blessed").expect("blessed");
    assert!(w.state.player().effects.has(blessed));
}

#[test]
fn a_status_given_is_told_by_the_outcomes_line_alone() {
    let mut w = world("neutral", false);
    befall(&mut w, "blessed");
    assert!(
        !said(&w, "You feel blessed."),
        "the status's own line is not said"
    );
}

#[test]
fn favour_gives_experience() {
    let mut w = world("neutral", false);
    let xp = w.player_xp();
    befall(&mut w, "favour");
    assert!(w.player_xp() > xp);
}

#[test]
fn hunger_moves_one_state_and_never_past_satiated_or_into_starving() {
    use crate::hunger::Hunger;
    let mut w = world("neutral", false);
    let before = w.player_hunger().expect("hungers");
    assert_eq!(before, Hunger::NotHungry);
    befall(&mut w, "sated");
    assert_eq!(w.player_hunger(), Some(Hunger::Satiated));
    befall(&mut w, "sated");
    assert_eq!(
        w.player_hunger(),
        Some(Hunger::Satiated),
        "never past Satiated"
    );
    for _ in 0..8 {
        befall(&mut w, "hungry");
    }
    assert_eq!(
        w.player_hunger(),
        Some(Hunger::Fainting),
        "never into Starving"
    );
}

#[test]
fn glimpse_identifies_and_muddled_forgets_or_says_their_other_line() {
    let mut w = world("neutral", false);
    befall(&mut w, "glimpse");
    assert!(
        said(&w, "You feel you understand a little."),
        "nothing unidentified"
    );
    befall(&mut w, "muddled");
    assert!(
        said(&w, "You feel a moment's confusion."),
        "nothing identified"
    );
    // A magic ring, unidentified.
    let content = w.content.clone();
    let ring = content.object_id("ring_of_strength").or_else(|| {
        (content.object_defs().iter().position(|o| o.kind.is_some()))
            .map(|i| crate::content::ObjectId(i as u16))
    });
    let ring = ring.expect("a magic base");
    let mut rng = crate::rng::Rng::stream(7, "outcome-test");
    let stack = crate::test_support::made(
        &content,
        &mut rng,
        ring,
        1,
        10,
        crate::magic::loot::LootGrade::Magic,
    );
    w.edit_player().inventory.push(stack, &content);
    let i = w.state.player().inventory.len() - 1;
    befall(&mut w, "glimpse");
    assert!(said(&w, "Something you carry becomes clear to you."));
    assert!(w.state.player().inventory[i].is_identified());
    befall(&mut w, "muddled");
    assert!(said(&w, "Something you carry seems strange to you."));
    assert!(!w.state.player().inventory[i].is_identified());
}

#[test]
fn banes_burn_but_spare_smite_and_may_kill() {
    let mut w = world("neutral", false);
    w.player_mut().hp = 1;
    befall(&mut w, "scorched");
    assert_eq!(w.state.player().hp, 1, "the minor burn never kills");
    assert!(w.state.death.is_none());
    befall(&mut w, "smitten");
    assert!(
        w.state.death.is_some(),
        "4d10 from above kills at 1 hit point"
    );
    let death = w.state.death.as_ref().expect("dead");
    assert_eq!(death.cause, Some(Cause::Altar));
}

#[test]
fn banes_take_coins_the_lantern_and_the_most_precious_thing() {
    let mut w = world("neutral", false);
    let content = w.content.clone();
    let copper = content.object_id("copper_coin").expect("copper");
    let gold = content.object_id("gold_coin").expect("gold");
    w.edit_player()
        .inventory
        .push(crate::object::Stack::new(copper, 30), &content);
    befall(&mut w, "lightened");
    let left: u32 = (w.state.player().inventory.iter())
        .filter(|s| s.object == copper)
        .map(|s| s.count)
        .sum();
    assert_eq!(left, 21, "a third (rounded down) of 30 gone");
    w.edit_player()
        .inventory
        .push(crate::object::Stack::new(gold, 5), &content);
    befall(&mut w, "tithe");
    assert!(
        !w.state.player().inventory.iter().any(|s| s.object == gold),
        "the gold was worth most"
    );
    // A lantern readied in the Tool slot, and lit.
    let lantern = content.object_id("lantern").expect("lantern");
    let tool = content.slot_id("tool").expect("tool slot");
    let me = w.player_mut();
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::one(lantern), &content);
    let at = me.inventory.len() - 1;
    me.edit(&content).inventory.put_on(&[tool], at, &content);
    w.apply(&Action::UseTool);
    assert!(w.state.carried_light(w.content()).is_some(), "lit");
    befall(&mut w, "snuffed");
    assert_eq!(w.state.carried_light(w.content()), None, "snuffed");
}

/// #2672: a tithe never takes a quest's object, however precious: the next most valuable thing
/// goes, or nothing.
#[test]
fn a_tithe_never_takes_a_quests_object() {
    let mut w = world("neutral", false);
    let content = w.content.clone();
    let quest = (w.quest_objects().iter().copied())
        .find(|&o| crate::object::Stack::new(o, 1).value(&content) > 0)
        .expect("a quest object of some worth");
    let gold = content.object_id("gold_coin").expect("gold");
    let me = w.player_mut();
    me.edit(&content).inventory.set_stacks(Vec::new(), &content);
    me.edit(&content)
        .inventory
        .set_equipment(Default::default(), &content);
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(quest, 1000), &content);
    me.edit(&content)
        .inventory
        .push(crate::object::Stack::new(gold, 1), &content);
    let worth = |w: &World, at: usize| w.state.player().inventory[at].value(&content);
    assert!(
        worth(&w, 0) > worth(&w, 1),
        "the quest's object is worth most"
    );
    befall(&mut w, "tithe");
    let carried = |w: &World, o| -> u32 {
        (w.state.player().inventory.iter())
            .filter(|s| s.object == o)
            .map(|s| s.count)
            .sum()
    };
    assert_eq!(carried(&w, quest), 1000, "the quest's object stays");
    assert_eq!(carried(&w, gold), 0, "the next most valuable goes");
    befall(&mut w, "tithe");
    assert_eq!(carried(&w, quest), 1000, "with nothing else, nothing goes");
}

#[test]
fn banes_sicken_wither_hex_and_displace() {
    let mut w = world("neutral", false);
    befall(&mut w, "sickened");
    assert!(w.state.player().rare().diseases.iter().next().is_some());
    befall(&mut w, "withered");
    assert!(w.state.player().rare().damage.is_damaged());
    befall(&mut w, "hexed");
    let hexed = w.content.status_id("ill_wished").expect("ill_wished");
    assert!(w.state.player().effects.has(hexed));
    let from = w.player_pos();
    befall(&mut w, "displaced");
    assert_ne!(w.player_pos(), from);
    // Restored and cleansed mend what was done.
    befall(&mut w, "restored");
    assert!(!w.state.player().rare().damage.is_damaged());
    befall(&mut w, "cleansed");
    assert!(said(&w, "A sickness leaves you."));
}

#[test]
fn summoned_creatures_come_on_a_level_with_a_danger_and_none_without() {
    let mut w = world("neutral", false);
    let count = w.state.actors.len();
    befall(&mut w, "answered");
    assert_eq!(w.state.actors.len(), count, "no danger here: nothing comes");
    // A dungeon with a danger: one comes beside the "altar".
    let content = builtin();
    let mut w = World::new(content, "fennmynster", None).expect("fennmynster");
    let feature = w.player_pos();
    let count = w.state.actors.len();
    let outcome = outcome(&w, "answered");
    w.befall(&outcome, feature, &mut Vec::new());
    assert_eq!(w.state.actors.len(), count + 1);
    let newest = (w.state.actors.values())
        .max_by_key(|a| a.id)
        .expect("newest");
    assert!(newest.pos.chebyshev(feature) <= 3);
}

#[test]
fn the_altar_bursts_hurting_everyone_near_and_leaves_rubble() {
    let mut w = world("neutral", true);
    let kobold = (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature)
        .map(|a| (a.id, a.hp))
        .expect("kobold");
    befall(&mut w, "burst");
    assert!(said(&w, "The altar bursts apart in fire!"));
    assert!(w.state.player().hp < 1000, "the player is in it");
    let hurt = w
        .state
        .actors
        .get(&kobold.0)
        .is_none_or(|k| k.hp < kobold.1);
    assert!(hurt, "so is the kobold");
    assert_eq!(terrain(&w, ALTAR), "rubble");
    assert!(!w.state.current().lights.contains_key(&ALTAR));
    // It can kill.
    let mut w = world("neutral", false);
    w.player_mut().hp = 1;
    befall(&mut w, "burst");
    assert_eq!(
        w.state.death.as_ref().and_then(|d| d.cause),
        Some(Cause::Altar)
    );
}

#[test]
fn the_gamble_moves_no_alignment() {
    // A dead god asks nothing: no deed at an old altar, whatever it gave.
    let score = |w: &World| w.state.player().rare().alignment.map(Score::value);
    for _ in 0..3 {
        let mut w = world("neutral", false);
        w.player_mut().rare_mut().alignment = Some(Score::ZERO);
        w.apply(&Action::Pray);
        assert_eq!(score(&w), Some(0));
    }
}

/// The player prays at the altar, the answer rigged to be from the kind "nothing" (nothing that
/// could blow the altar apart) and the table's `exhaust` draw to `drawn`.
fn pray_drawing(w: &mut World, drawn: u32) {
    let table = table(w);
    let (nothing, _) = bands(table.kinds)[OutcomeKind::Nothing as usize].expect("nothing");
    let total: u32 = table.kinds.iter().sum();
    let end = w.state.time.seconds() + u64::from(table.seconds);
    let exhaust = format!("pray/exhaust/{},{}", ALTAR.x, ALTAR.y);
    crate::test_support::rig_all_at(
        w,
        end,
        ["outcome/kind/player", &exhaust],
        |[mut k, mut e]| k.below(total) == nothing && e.below(100) == drawn,
    );
    w.apply(&Action::Pray);
}

/// The altar's world, prayed at and spent.
fn spent() -> World {
    let mut w = world("neutral", false);
    let exhaust = u32::from(table(&w).exhaust);
    pray_drawing(&mut w, exhaust - 1);
    assert_eq!(terrain(&w, ALTAR), "spent_altar");
    w
}

#[test]
fn a_completed_prayer_spends_the_altar_on_a_draw_under_the_tables_exhaust() {
    spent();
}

#[test]
fn a_completed_prayer_leaves_the_altar_on_a_draw_of_the_tables_exhaust() {
    let mut w = world("neutral", false);
    let exhaust = u32::from(table(&w).exhaust);
    pray_drawing(&mut w, exhaust);
    assert_eq!(terrain(&w, ALTAR), "altar");
}

/// [`spent`], saved and loaded.
fn spent_and_loaded() -> (World, World) {
    let w = spent();
    let loaded = World::from_state(w.content.clone(), w.state().clone()).expect("loaded");
    (w, loaded)
}

#[test]
fn a_spent_altar_is_kept_as_terrain_through_a_save() {
    let (_, loaded) = spent_and_loaded();
    assert_eq!(terrain(&loaded, ALTAR), "spent_altar");
}

#[test]
fn a_spent_altar_offers_nothing_once_loaded() {
    let (_, loaded) = spent_and_loaded();
    let level = loaded.state.current();
    assert_eq!(level.offer_at(&loaded.content, ALTAR), None);
}

#[test]
fn a_spent_altar_loads_to_the_same_game() {
    let (w, loaded) = spent_and_loaded();
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn a_spent_altar_loses_its_glow_when_the_prayer_ends() {
    // Always spent, and nothing else happens (#2213).
    let table = "seconds = 60\nkinds = { nothing = 10 }\nexhaust = 100\nspent = \"spent_altar\"\n\
                 [[outcome]]\nkind = \"nothing\"\ntier = \"minor\"\nid = \"silence\"\nweight = 1\n\
                 message = \"Silence answers you.\"\n";
    let mut w = world_with("neutral", false, Some(table));
    assert!(w.state.current().lights.contains_key(&ALTAR), "it glows");
    let before = w.perception().light(ALTAR).expect("seen").rgb;
    w.apply(&Action::Pray);
    assert!(said(&w, "The altar's glow gutters and dies."));
    assert_eq!(terrain(&w, ALTAR), "spent_altar");
    let seen = w.perception().light(ALTAR).expect("seen").rgb;
    assert_ne!(seen, before, "the old glow is gone");
    w.apply(&Action::Wait);
    let settled = w.perception().light(ALTAR).expect("seen").rgb;
    assert_eq!(seen, settled, "seen at once, not a turn later");
}
