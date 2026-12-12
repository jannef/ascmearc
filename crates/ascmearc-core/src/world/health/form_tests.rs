//! Forms (`world/health/form.rs`, docs/design/polymorph.md §1): a status with a `form` gives
//! its bearer that creature type's body while it lasts, over the player's own self.

use crate::action::Action;
use crate::character::CharacterSpec;
use crate::content::{ContentFiles, CreatureId, Sign, Species, Stance, StatusId};
use crate::stats::Stat;
use crate::test_support::said_text;
use crate::world::combat::fight::Harm;
use crate::world::magic::caster_tests::kobold_at;
use crate::world::*;
use std::sync::LazyLock;

/// Two forms of the tests' own: a bear's body and a kobold's.
pub(super) static FORMS: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/status/990-bear_form.toml",
        "[[status]]\nid = \"bear_form\"\nname = \"Bear-shaped\"\nmax = 1\neases = 60\n\
         form = \"bear\"\n",
    );
    files.insert(
        "data/status/991-kobold_form.toml",
        "[[status]]\nid = \"kobold_form\"\nname = \"Kobold-shaped\"\nmax = 1\neases = 60\n\
         form = \"kobold\"\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn showcase() -> World {
    World::new(FORMS.clone(), "showcase", Some(1)).expect("world")
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect("a status")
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
    w.player_mut().effects.remove(s);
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
    w.state_mut()
        .character
        .as_mut()
        .expect("a character")
        .spec
        .race = "elf".into();
    let content = w.content().clone();
    let elf = content.race("elf").expect("elves").stats[Stat::Dexterity];
    let own = (elf.min() + elf.max() + 1).div_euclid(2);
    let bear = (content.species(Species::Type(creature(&w, "bear"))))
        .expect("a bear's table")
        .stats[Stat::Dexterity]
        .min();
    let raised = i32::from(
        w.state
            .player()
            .raised_stats(&content)
            .score(Stat::Dexterity),
    );
    shape(&mut w, "bear_form");
    let shaped = w
        .state
        .player()
        .effective_stats(&content)
        .score(Stat::Dexterity);
    assert_eq!(i32::from(shaped), raised - own + bear);
}

#[test]
fn level_up_in_form_adds_own_toughness() {
    let mut w = showcase();
    let content = w.content().clone();
    let own = w.level_hp(&content);
    shape(&mut w, "bear_form");
    assert_eq!(w.level_hp(&content), own);
}

#[test]
fn form_keeps_hp_fraction() {
    let mut w = showcase();
    let content = w.content().clone();
    let before = w.state.player().max_hp(&content);
    w.player_mut().hp = before / 3;
    let hp = w.state.player().hp;
    shape(&mut w, "bear_form");
    let after = w.state.player().max_hp(&content);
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
    let spec: CharacterSpec = "human,male,warrior".parse().expect("a character");
    let w = World::with_character(FORMS.clone(), "showcase", Some(7), Some(&spec)).expect("world");
    let mut state = w.state().clone();
    let character = state.character.as_mut().expect("a character");
    character.sign = Some(Sign {
        animal: "phoenix".into(),
        element: "fire".into(),
    });
    character.born.day = 10;
    let mut w = World::from_state(FORMS.clone(), state).expect("restores");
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
fn beast_body_refuses_reading() {
    let mut w = showcase();
    shape(&mut w, "bear_form");
    w.apply(&Action::Read {
        item: 999,
        target: None,
    });
    assert!(
        said_text(&w, "You cannot read as a bear."),
        "{:?}",
        w.messages()
    );
}
