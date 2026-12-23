//! The powers that answer a blow landing on their wearer (`struck.rs`): Hǣrsceorp's Pain,
//! the Kettle Hat's Ring, and Scarhide's Scars.

use crate::action::AttackKind;
use crate::combat::{Blow, Category, Strike};
use crate::content::{Power, PowerDef, PowerDoes, ResourceId};
use crate::magic::scars::Scar;
use crate::noise::SoundKind;
use crate::object::Stack;
use crate::rng::Rng;
use crate::stats::Stat;
use crate::test_support::{
    CONTENT, Rolled, actor_at, blow_label, english_of, held, outfit, rig_blow, rig_each, scene,
};
use crate::world::*;

/// A biter with hit points to spare and keen ears.
const ADDER: &str = r##"
[[creature]]
id = "adder"
level = 1
xp = 1
name = "adder"
glyph = "s"
fg = "#808080"
faction = "vermin"
vision = "normal"
sight = 6
ears = -4
weight = 2000
base_hp = 100
stats = { strength = 10 }
[creature.attack]
damage = "2d4"
name = "bite"
verb = "bites"
"##;

/// A lit hall: the player between two adders, and a third far down the hall, listening.
fn world() -> World {
    let hall =
        scene("########################\n#b@a................c..#\n########################");
    let hall = (hall
        .legend('a', "creature = \"adder\"")
        .legend('b', "creature = \"adder\""))
    .legend('c', "creature = \"adder\"");
    (hall.file("data/creatures/adder.toml", ADDER))
        .start("hp = 300")
        .world()
}

fn unique(id: &str) -> Stack {
    CONTENT.unique(id).expect(id).stack.clone()
}

/// The player wears `stack`, and carries nothing else.
fn wear(w: &mut World, stack: Stack) {
    let player = w.state.player;
    outfit(w, player, [stack]);
}

/// The adders, west of the player first, then east, then the far one.
fn adders(w: &World) -> [ActorId; 3] {
    [1, 3, 20].map(|x| actor_at(w, x, 1))
}

/// The east adder bites the player: the blow, as `resolve` leaves it.
fn bite(w: &mut World) -> Blow {
    let (foe, player) = (adders(w)[1], w.state.player);
    let profile = w.state.actors[&foe].melee(w.content());
    (w.attack_with(foe, player, AttackKind::Melee, profile, &mut Vec::new())).expect("a blow")
}

fn critical(blow: &Blow) -> bool {
    matches!(blow.strike, Strike::Hit { critical: true })
}

fn staggered(w: &World, id: ActorId) -> bool {
    let status = w.content().status_id("staggered").expect("staggered");
    (w.state.actors[&id].effects.iter()).any(|e| e.status == status)
}

fn told(w: &World, text: &str) -> bool {
    (w.action.news.iter()).any(|m| english_of(w.content(), m).contains(text))
}

fn stamina(w: &World) -> Option<u16> {
    held(w, "stamina")
}

/// The player holds their stamina at `value`; its maximum.
fn hold_stamina(w: &mut World, value: u16) -> u16 {
    let stamina = w.content().resource_id("stamina").expect("stamina");
    let player = w.state.player;
    let max = w.resource_max(player, stamina);
    let me = w.state.actors.get_mut(&player).expect("the player");
    me.rare_mut().resources.set(stamina, value);
    max
}

/// Hǣrsceorp's Pain, by its data: the pool it pays into, and what a hit and a critical pay.
fn pain() -> (ResourceId, u16, u16) {
    match CONTENT.unique("haersceorp").expect("Hǣrsceorp").powers[..] {
        [
            PowerDef {
                effect:
                    PowerDoes::Resource {
                        resource,
                        amount,
                        critical: Some(critical),
                    },
                ..
            },
        ] => (resource, amount, critical),
        ref other => panic!("Hǣrsceorp pays into a pool: {other:?}"),
    }
}

#[test]
fn haersceorp_is_no_body_armour_and_turns_nothing() {
    let mut w = world();
    let player = w.state.player;
    let coat = Stack::one(CONTENT.object_id("padded_coat").expect("padded coat"));
    // Scarhide is armour, as the jerkin it is.
    for (stack, armour) in [
        (coat, true),
        (unique("haersceorp"), false),
        (unique("scarhide"), true),
    ] {
        let id = CONTENT.object(stack.object).id.clone();
        wear(&mut w, stack);
        assert_eq!(w.state.player().wears_body_armour(&CONTENT), armour, "{id}");
        let turns = w.defence_of(player).bonus(Category::Armour) > 0;
        assert_eq!(turns, armour, "{id}");
        assert!(armour || w.protection_of(player).base == 0, "{id}");
    }
}

/// Rigs the east adder's next bite at the player to `rolled`.
fn rig_bite(w: &mut World, rolled: Rolled) {
    let (foe, player) = (adders(w)[1], w.state.player);
    rig_blow(w, (foe, player), rolled);
}

#[test]
fn pain_gathers_stamina_for_a_blow_that_lands() {
    let mut w = world();
    wear(&mut w, unique("haersceorp"));
    hold_stamina(&mut w, 0);
    rig_bite(&mut w, Rolled::Hit);
    let blow = bite(&mut w);
    assert_eq!(blow.strike, Strike::Hit { critical: false });
    assert!(blow.damage > 0, "a hit that does harm");
    let (pool, gain, _) = pain();
    assert_eq!(pool, CONTENT.resource_id("stamina").expect("stamina"));
    assert_eq!(stamina(&w), Some(gain));
}

#[test]
fn pain_pays_its_critical_price_for_a_critical() {
    let mut w = world();
    wear(&mut w, unique("haersceorp"));
    let max = hold_stamina(&mut w, 0);
    rig_bite(&mut w, Rolled::Critical);
    let blow = bite(&mut w);
    assert!(critical(&blow));
    assert_eq!(stamina(&w), Some(pain().2.min(max)));
}

#[test]
fn pain_stops_at_the_pool_s_most() {
    let mut w = world();
    wear(&mut w, unique("haersceorp"));
    let max = hold_stamina(&mut w, 0);
    hold_stamina(&mut w, max);
    rig_bite(&mut w, Rolled::Hit);
    bite(&mut w);
    assert_eq!(stamina(&w), Some(max));
}

#[test]
fn pain_pays_nothing_for_a_miss() {
    let mut w = world();
    wear(&mut w, unique("haersceorp"));
    hold_stamina(&mut w, 0);
    rig_bite(&mut w, Rolled::Miss);
    let blow = bite(&mut w);
    assert!(!blow.strike.is_hit());
    assert_eq!(stamina(&w), Some(0));
}

/// The player in the Kettle Hat, the east adder's next bite rigged to hit, and the Toughness
/// check of the adder west of the player and of the one east (`drain/resist/<key>`) rigged to
/// be made or not, as `made` says of each.
fn ringing(made: [bool; 2]) -> World {
    let mut w = world();
    wear(&mut w, unique("kettle_hat"));
    let [west, east, _] = adders(&w);
    let player = w.state.player;
    let Some(Power::Ring { difficulty, .. }) = CONTENT.unique("kettle_hat").expect("hat").power
    else {
        panic!("the Kettle Hat rings");
    };
    // The check the rule makes (`World::resists_on`), on a copy of the world.
    let probe = std::cell::RefCell::new(w.clone());
    let check = |id: ActorId, made: bool| {
        let probe = &probe;
        move |rng: &mut Rng| {
            (probe.borrow_mut()).resists_on(rng, id, Some(player), Stat::Toughness, difficulty, 0)
                == made
        }
    };
    let (west_made, east_made) = (check(west, made[0]), check(east, made[1]));
    let hit = |rng: &mut Rng| Rolled::Hit.rolls(rng);
    let labels = [
        blow_label(&w, east, player),
        format!("drain/resist/{}", w.state.actors.key(west)),
        format!("drain/resist/{}", w.state.actors.key(east)),
    ];
    rig_each(
        &mut w,
        &[
            (&labels[0], &hit),
            (&labels[1], &west_made),
            (&labels[2], &east_made),
        ],
    );
    w
}

fn heard_clang(w: &World, id: ActorId) -> bool {
    (w.state.actors[&id].heard.iter()).any(|h| h.kind == SoundKind::Clang)
}

#[test]
fn the_kettle_hat_rings_when_struck_and_is_heard_down_the_hall() {
    let mut w = ringing([true, true]);
    let [west, _, far] = adders(&w);
    let blow = bite(&mut w);
    assert!(blow.strike.is_hit());
    assert!(told(&w, "Your helm rings"));
    // Heard down the hall, 17 cells off.
    assert!(heard_clang(&w, far) && heard_clang(&w, west));
}

#[test]
fn the_kettle_hats_ring_staggers_those_beside_it_that_fail_toughness() {
    let mut w = ringing([false, false]);
    let [west, east, _] = adders(&w);
    bite(&mut w);
    assert!(staggered(&w, west) && staggered(&w, east));
}

#[test]
fn the_kettle_hats_ring_spares_those_beside_it_that_make_toughness() {
    let mut w = ringing([true, false]);
    let [west, east, _] = adders(&w);
    bite(&mut w);
    assert!(!staggered(&w, west), "made the check");
    assert!(staggered(&w, east), "failed it");
}

#[test]
fn the_kettle_hats_ring_never_staggers_its_wearer_or_one_not_beside_it() {
    let mut w = ringing([false, false]);
    let [_, _, far] = adders(&w);
    bite(&mut w);
    assert!(!staggered(&w, w.state.player), "never its wearer");
    assert!(!staggered(&w, far), "only those beside it");
}

#[test]
fn without_the_kettle_hat_nothing_rings() {
    let mut w = world();
    let [west, _, far] = adders(&w);
    rig_bite(&mut w, Rolled::Hit);
    assert!(bite(&mut w).strike.is_hit());
    assert!(!heard_clang(&w, far) && !heard_clang(&w, west));
    assert!(!staggered(&w, west));
}

/// The player in Scarhide, the east adder's next bite rigged to `rolled` and the scar it may
/// leave to `scar`.
fn scarring(rolled: Rolled, scar: Scar) -> World {
    let mut w = world();
    wear(&mut w, unique("scarhide"));
    let (foe, player) = (adders(&w)[1], w.state.player);
    let blow = blow_label(&w, foe, player);
    let rolls = |rng: &mut Rng| rolled.rolls(rng);
    let scars = |rng: &mut Rng| Scar::ALL[rng.below(Scar::ALL.len() as u32) as usize] == scar;
    rig_each(&mut w, &[(&blow, &rolls), ("unique/scar/player", &scars)]);
    w
}

/// The player's Armour bonus, maximum hit points, and Toughness.
fn hardiness(w: &World) -> (i32, i32, u8) {
    let me = w.state.player();
    (
        w.defence_of(w.state.player).bonus(Category::Armour),
        me.max_hp(),
        me.effective_stats().score(Stat::Toughness),
    )
}

#[test]
fn a_hit_that_is_no_critical_leaves_scarhide_unscarred() {
    let mut w = scarring(Rolled::Hit, Scar::Armour);
    let blow = bite(&mut w);
    assert!(blow.strike.is_hit() && !critical(&blow));
    assert_eq!(w.state.player().inventory[0].scars(), None);
}

#[test]
fn a_critical_scars_scarhide_and_says_so() {
    let mut w = scarring(Rolled::Critical, Scar::Armour);
    bite(&mut w);
    let scars = w.state.player().inventory[0].scars().copied();
    assert_eq!(scars.map(|s| s.count()), Some(1));
    assert!(told(&w, "scar"));
}

#[test]
fn a_scar_adds_a_point_of_what_it_is_of() {
    // Armour, maximum hit points, Toughness (which is a hit point too).
    for (scar, more) in [
        (Scar::Armour, (1, 0, 0)),
        (Scar::MaxHp, (0, 1, 0)),
        (Scar::Toughness, (0, 1, 1)),
    ] {
        let mut w = scarring(Rolled::Critical, scar);
        let (armour, hp, toughness) = hardiness(&w);
        bite(&mut w);
        let scarred = (armour + more.0, hp + more.1, toughness + more.2);
        assert_eq!(hardiness(&w), scarred, "{scar:?}");
    }
}

#[test]
fn a_scar_stays_on_the_item_through_a_save() {
    let mut w = scarring(Rolled::Critical, Scar::MaxHp);
    bite(&mut w);
    let stack = w.state.player().inventory[0].clone();
    assert!(stack.scars().is_some() && stack.is_valid_for(&CONTENT));
    let saved = crate::save::encode(&w);
    let loaded = crate::save::decode(&saved, w.content().clone()).expect("loads");
    assert_eq!(loaded.state().player().inventory[0], stack);
}

#[test]
fn scars_have_no_end() {
    let mut stack = unique("scarhide");
    for _ in 0..50 {
        stack.add_scar(Scar::Armour);
    }
    let mut w = world();
    let player = w.state.player;
    wear(&mut w, unique("scarhide"));
    let plain = w.defence_of(player).bonus(Category::Armour);
    wear(&mut w, stack);
    assert_eq!(w.defence_of(player).bonus(Category::Armour), plain + 50);
    let text = |s: &Stack| -> Vec<String> {
        (crate::magic::describe::lines(s, &CONTENT).into_iter())
            .map(|l| l.english(&CONTENT))
            .collect()
    };
    let mut scarred = w.state.player().inventory[0].clone();
    // Unidentified, the scars are not told; identified, how many, never what each gave.
    assert!(!text(&scarred).iter().any(|t| t.contains("scars")));
    scarred.identify();
    assert!(text(&scarred).contains(&"It bears 50 scars.".to_string()));
    let mut plain = unique("scarhide");
    plain.identify();
    assert!(!text(&plain).iter().any(|t| t.contains("scar")));
}
