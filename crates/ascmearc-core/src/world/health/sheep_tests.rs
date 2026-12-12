//! Sheep (docs/design/polymorph.md §6): the hostile spell that gives its target a sheep's body
//! for a while (`spells/sheep.toml`, the status `sheeped`, `world/health/form.rs`).

use crate::content::{CreatureId, Stance};
use crate::test_support::{run, world};
use crate::world::combat::fight::Harm;
use crate::world::magic::cast::Cast;
use crate::world::*;

fn creature(w: &World, id: &str) -> CreatureId {
    w.content().creature_id(id).expect("a creature")
}

/// A creature of type `kind` summoned beside the player; its id.
fn summoned(w: &mut World, kind: &str) -> ActorId {
    run(w, &format!("summon:{kind}"));
    let kind = creature(w, kind);
    (w.state.actors.values())
        .filter(|a| a.creature == kind)
        .map(|a| a.id)
        .max()
        .expect("summoned")
}

/// Actor `on` takes the sheep's status, as the spell lays it.
fn sheep(w: &mut World, on: ActorId) {
    let sheeped = w
        .content()
        .status_id("sheeped")
        .expect("the sheep's status");
    w.afflict(on, sheeped, 1, None, &mut Vec::new());
}

#[test]
fn sheep_turns_the_player_into_a_sheep_for_a_while() {
    let mut w = world("showcase");
    let hag = summoned(&mut w, "green_hag");
    let content = w.content().clone();
    let spell = content.spell_id("sheep").expect("the sheep spell");
    let (player, here, at) = (w.state.player, w.state.actors[&hag].pos, w.player_pos());
    let cast = Cast::by_creature(
        &w.state.actors[&hag],
        &content,
        (spell, content.spell(spell)),
    );
    w.creature_spell_does((hag, here), &cast, (player, at), &mut Vec::new());
    let me = w.state.player();
    assert_eq!(me.creature, creature(&w, "sheep"));
    // A form, over the player's own self, which comes back as it eases.
    assert!(me.rare().underneath.is_some(), "a temporary form");
}

#[test]
fn sheeped_kobold_keeps_its_faction() {
    let mut w = world("showcase");
    let kobold = summoned(&mut w, "kobold");
    sheep(&mut w, kobold);
    assert_eq!(w.state.actors[&kobold].creature, creature(&w, "sheep"));
    assert_eq!(w.stance(kobold, w.state.player), Stance::Hostile);
}

#[test]
fn sheeped_caster_casts_nothing() {
    let mut w = world("showcase");
    let hag = summoned(&mut w, "green_hag");
    let (player, at) = (w.state.player, w.player_pos());
    assert!(w.creature_spell(hag, player, at).is_some(), "it casts");
    sheep(&mut w, hag);
    assert_eq!(w.creature_spell(hag, player, at), None);
}

#[test]
fn sheeped_kobold_killed_pays_a_kobolds_experience() {
    let xp = |sheeped: bool| {
        let mut w = world("showcase");
        let kobold = summoned(&mut w, "kobold");
        if sheeped {
            sheep(&mut w, kobold);
        }
        let (player, before) = (w.state.player, w.player_xp());
        w.hurt(kobold, 500, Harm::Actor(player), &mut Vec::new());
        assert!(!w.state.actors.contains_key(&kobold), "dead");
        w.player_xp() - before
    };
    assert_eq!(xp(true), xp(false));
}

#[test]
fn sheeped_unique_killed_is_slain() {
    let mut w = world("showcase");
    let lich = summoned(&mut w, "demilich");
    sheep(&mut w, lich);
    let player = w.state.player;
    w.state.actors.get_mut(&lich).expect("there").hp = 1;
    w.hurt(lich, 50, Harm::Actor(player), &mut Vec::new());
    assert!(w.state.quests.slain().any(|s| s == "demilich"));
}

#[test]
fn sheeped_unique_drops_its_own_loot() {
    let mut w = world("showcase");
    let lich = summoned(&mut w, "demilich");
    let own = w.loot_of(&w.state.actors[&lich]);
    sheep(&mut w, lich);
    assert!(!own.is_empty(), "a demilich always drops");
    assert_eq!(w.loot_of(&w.state.actors[&lich]), own);
}
