//! Sheep: the hostile spell that gives its target a sheep's body
//! for a while (`spells/sheep.toml`, the status `sheeped`, `world/health/form.rs`).

use crate::content::{CreatureId, Stance};
use crate::test_support::{run, sheep, world};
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

#[test]
fn sheep_turns_the_player_into_a_sheep_for_a_while() {
    let mut w = world("showcase");
    let hag = summoned(&mut w, "green_hag");
    let content = w.content().clone();
    let spell = content.spell_id("sheep").expect("the sheep spell");
    let (here, at) = (w.state.actors[&hag].pos, w.player_pos());
    let cast = Cast::by_creature(
        &w.state.actors[&hag],
        &content,
        (spell, content.spell(spell)),
    );
    w.spell_goes_off(&cast, (here, at), &mut Vec::new());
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

/// Who speaks is who they are, whatever body they have: one turned sheep speaks as its
/// people do.
#[test]
fn a_sheeped_speaker_keeps_the_voice_of_its_people() {
    let mut w = world("showcase");
    let speaker = summoned(&mut w, "kobold");
    let line = || crate::lang::Arg::said("quest.x.joins".to_string());
    let before = w.voiced(speaker, line());
    sheep(&mut w, speaker);
    assert_eq!(w.voiced(speaker, line()), before);
}

/// A Beast-friend is at peace with a sheep, whatever it was, until they strike it: then with no
/// sheep, nor with what it was once it is that again.
#[test]
fn striking_a_sheeped_creature_ends_a_beast_friends_peace_with_it() {
    for (kind, calm) in [("kobold", false), ("rat", true)] {
        let mut w = world("showcase");
        w.player_takes("beast_friend", None);
        let (player, struck) = (w.state.player, summoned(&mut w, kind));
        w.state.actors.get_mut(&struck).expect("it").hp = 10_000;
        assert_eq!(w.stance(struck, player) == Stance::Neutral, calm, "{kind}");
        sheep(&mut w, struck);
        assert_eq!(w.stance(struck, player), Stance::Neutral, "a sheep");
        w.attack(player, struck, &mut Vec::new());
        assert_eq!(w.stance(struck, player), Stance::Hostile, "{kind}, struck");
        let content = w.content().clone();
        let sheeped = content.status_id("sheeped").expect("the status");
        let it = w.state.actors.get_mut(&struck).expect("it");
        it.edit(&content).effects.remove(sheeped);
        w.reshape(struck, None);
        assert_eq!(w.state.actors[&struck].creature, creature(&w, kind));
        assert_eq!(w.stance(struck, player), Stance::Hostile, "{kind} again");
    }
}

/// The peace a Beast-friend breaks is the type's, whether or not the blow left the one struck
/// alive.
#[test]
fn a_blow_that_kills_a_sheeped_creature_ends_the_peace_with_its_kinds() {
    let mut w = world("showcase");
    w.player_takes("beast_friend", None);
    let (player, struck, other) = (
        w.state.player,
        summoned(&mut w, "rat"),
        summoned(&mut w, "rat"),
    );
    sheep(&mut w, struck);
    w.state.actors.get_mut(&struck).expect("it").hp = 1;
    while w.state.actors.contains_key(&struck) {
        w.attack(player, struck, &mut Vec::new());
        assert_eq!(w.stance(other, player), Stance::Hostile);
    }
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
