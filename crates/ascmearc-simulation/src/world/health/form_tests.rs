//! Forms (`world/health/form.rs`): a status with a `form` gives
//! its bearer that creature type's body while it lasts, over the player's own self.

use crate::action::Action;
use crate::character::CharacterSpec;
use crate::content::{CreatureId, Sign, Stance};
use crate::lang::{Lexicon, Phrase, Word};
use crate::stats::Stat;
use crate::test_support::{kobold_at, lay_terrain, scene, status, times_said};
use crate::world::combat::fight::Harm;
use crate::world::*;
use std::sync::LazyLock;

/// Two forms of the tests' own: a bear's body and a kobold's.
pub(super) static FORMS: LazyLock<Arc<Content>> = LazyLock::new(|| {
    scene("")
        .file(
            "data/status/990-bear_form.toml",
            "[[status]]\nid = \"bear_form\"\nname = \"Bear-shaped\"\nmax = 1\neases = 60\n\
         form = \"bear\"\n",
        )
        .file(
            "data/status/991-kobold_form.toml",
            "[[status]]\nid = \"kobold_form\"\nname = \"Kobold-shaped\"\nmax = 1\neases = 60\n\
         form = \"kobold\"\n",
        )
        .content()
});

fn showcase() -> World {
    World::new(FORMS.clone(), "showcase", Some(1)).expect("world")
}

/// The player takes on form `id`.
pub(super) fn shape(w: &mut World, id: &str) {
    let (player, s) = (w.state.player, status(w, id));
    w.afflict(player, s, 1, None, &mut Vec::new());
}

/// Form `id` leaves the player, as when it wears off.
pub(super) fn unshape(w: &mut World, id: &str) {
    let (player, s) = (w.state.player, status(w, id));
    let effect = *w.state.player().effects.get(s).expect("shaped");
    w.edit_player().effects.remove(s);
    w.ended(player, &[effect], &mut Vec::new());
}

fn creature(w: &World, id: &str) -> CreatureId {
    w.content().creature_id(id).expect("a creature")
}

#[test]
fn hostile_kobold_still_attacks_bear_shaped_player() {
    let mut w = showcase();
    let kobold = kobold_at(&mut w, (1, 0), 10);
    shape(&mut w, "bear_form");
    assert_eq!(w.stance(kobold, w.state.player), Stance::Hostile);
}

#[test]
fn a_creature_in_anothers_body_keeps_its_own_level() {
    let mut w = showcase();
    let kobold = kobold_at(&mut w, (1, 0), 10);
    let own = w.level_of(kobold);
    let bear = w.content().creature(creature(&w, "bear")).level;
    assert_ne!(bear, own, "the premise");
    let form = status(&w, "bear_form");
    w.afflict(kobold, form, 1, None, &mut Vec::new());
    assert_eq!(w.state.actors[&kobold].creature, creature(&w, "bear"));
    assert_eq!(w.level_of(kobold), own);
}

#[test]
fn shaped_player_keeps_alignment_side() {
    let mut w = showcase();
    // A character without a score stands where their own type does.
    w.player_mut().rare_mut().alignment = None;
    let own = w.state.player().nature(w.content());
    shape(&mut w, "kobold_form");
    assert_eq!(w.state.player().nature(w.content()), own);
}

#[test]
fn form_adds_its_table_to_base_scores() {
    let mut w = showcase();
    // An elf, whose Dexterity is a dice adjustment: it counts at its average, rounded half up.
    let content = w.content().clone();
    w.edit_player().people = content.race_people("elf").expect("elves");
    let elf = w.state.player().own_people(&content).stats[Stat::Dexterity];
    let own = (elf.min() + elf.max() + 1).div_euclid(2);
    let bear = content
        .people(content.people_of(creature(&w, "bear")))
        .stats[Stat::Dexterity]
        .min();
    let raised = i32::from(w.state.player().raised_stats().score(Stat::Dexterity));
    shape(&mut w, "bear_form");
    let shaped = w.state.player().effective_stats().score(Stat::Dexterity);
    assert_eq!(i32::from(shaped), raised - own + bear);
}

#[test]
fn level_up_in_form_adds_own_toughness() {
    let mut w = showcase();
    let content = w.content().clone();
    let own = w.state.player().level_hp(&content);
    shape(&mut w, "bear_form");
    assert_eq!(w.state.player().level_hp(&content), own);
}

/// A race's natural armour and a creature type's have a word each, whichever body the player has.
#[test]
fn every_body_names_its_hide() {
    let content = crate::test_support::builtin();
    let mut w = crate::test_support::world("showcase");
    let types = (content.creature_defs().iter())
        .map(|def| content.creature_id(&def.id).expect("a type"))
        .map(|t| (t, content.people_of(t)));
    let player = w.state.player().creature;
    let races =
        (content.races().list.iter()).map(|r| (player, content.race_people(&r.id).unwrap()));
    let mut named = 0;
    for (body, people) in types.chain(races) {
        let mut edit = w.edit_player();
        (edit.creature, edit.people) = (body, people);
        drop(edit);
        let hide = w.state.player().hide_phrase(&content);
        let Some(Phrase {
            head: Word::Id(id), ..
        }) = hide
        else {
            continue;
        };
        assert!(content.word(&id).is_some(), "{id}");
        named += 1;
    }
    assert!(named > 0);
}

#[test]
fn form_keeps_hp_fraction() {
    let mut w = showcase();
    let before = w.state.player().max_hp();
    w.player_mut().hp = before / 3;
    let hp = w.state.player().hp;
    shape(&mut w, "bear_form");
    let after = w.state.player().max_hp();
    assert_ne!(after, before, "the bear's Toughness moves the maximum");
    // The same share of the new maximum, rounded to the nearest (a half up).
    assert_eq!(
        w.state.player().hp,
        (2 * hp * after + before).div_euclid(2 * before)
    );
}

#[test]
fn later_form_wins_until_it_ends() {
    let mut w = showcase();
    // The later form comes first in status order, so only the order begun can make it win.
    shape(&mut w, "kobold_form");
    shape(&mut w, "bear_form");
    assert_eq!(w.state.player().creature, creature(&w, "bear"));
    unshape(&mut w, "bear_form");
    assert_eq!(w.state.player().creature, creature(&w, "kobold"));
}

#[test]
fn reborn_whole_takes_back_own_body() {
    // A Firebird (fire, phoenix, day 10) rises from the ashes whole: every status burned away.
    let spec: CharacterSpec = "human,warrior".parse().expect("a character");
    let mut w =
        World::with_character(FORMS.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    w.state.character.as_mut().expect("a character").born.day = 10;
    crate::test_support::born_under(
        &mut w,
        Some(Sign {
            animal: "phoenix".into(),
            element: "fire".into(),
        }),
    );
    let own = w.state.player().creature;
    shape(&mut w, "bear_form");
    let kobold = kobold_at(&mut w, (1, 0), 10);
    let (player, big) = (w.state.player, w.state.player().hp + 5);
    assert!(
        !w.hurt(player, big, Harm::Actor(kobold), &mut Vec::new()),
        "rose"
    );
    assert_eq!(w.state.player().creature, own);
}

#[test]
fn beast_body_refuses_what_takes_hands_or_words() {
    let read = Action::Read {
        item: 999,
        target: None,
    };
    for (action, line) in [
        (read, "You cannot read as a bear."),
        (Action::Open(Dir::E), "You cannot open chests as a bear."),
        (Action::Move(Dir::E), "You cannot open chests as a bear."),
    ] {
        let mut w = showcase();
        let beside = w.player_pos().step(Dir::E);
        lay_terrain(&mut w, beside, "chest");
        shape(&mut w, "bear_form");
        w.apply(&action);
        assert!(times_said(&w, line) > 0, "{line}: {:?}", w.messages());
    }
}
