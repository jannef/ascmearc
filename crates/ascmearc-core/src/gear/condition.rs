//! The condition creature gear spawns in: a rolled piece of
//! arms or armour is often damaged and rarely improved, by the creature's tribe
//! (`data/gear_condition.toml`, [`crate::content::GearConditions`]). The states are the smith's
//! ([`Worked`]): damaged, a point worse with its harm's word ("rusted"), or Fine, Marvellous,
//! Masterwork. The creature fights with it as it is, and it drops as it is.
//!
//! - **Which pieces**: every single piece [`crate::gear::roll`] made that an anvil or a knife
//!   could work (a weapon, a missile weapon, armour, or a shield with something to better; not a
//!   stack of several, ammunition, or a ring), and that is not protected
//!   ([`crate::magic::worked::protected`]: a unique, of Proof, or what any quest may ask for). A
//!   fixed kit (a level file's placed gear, a vault's) is never rolled, so it stays as made.
//! - **The draw**: one draw below [`PER_MILLE`] per piece, in pack order, against the odds of the
//!   creature's tribe (the first `[[tribe]]` whose tag it has, else `[default]`) with the
//!   `[[item_level]]` row of the level's item level added ([`crate::content::Odds::with_row`]); for an improved
//!   piece then one draw per improvement for its [`Aspect`](crate::magic::Aspect) among those its base item has, as the
//!   anvil draws them. The improvements are capped at `rules/temper.toml`'s `most`, and each counts
//!   as one attempt made on it.
//! - **The kind**: by its main part's material, among the kinds its material group lists
//!   (`[kinds]`): the one the material withstands least (a tie: the first listed), never one it
//!   always withstands (100). None left, or a group not listed: plainly "damaged". So iron and
//!   steel rust, bronze and silver corrode, and wood and leather are just damaged. A piece of a
//!   `proof` material (adamantium; `item_damage.rs`) drawn damaged stays as made instead.
//! - **The stream**: its own, `condition/<key>` with the gear stream's key (a generated level's
//!   id, drawn in spawn order, or a placed creature's actor id): the gear's draws and everything
//!   else on the level are the same with or without it.
//!
//! **Loot's make** reads the same `[[item_level]]` rows: [`crate::magic::make`].

use crate::content::{Content, CreatureId, ItemHarm, ObjectId, PER_MILLE};
use crate::kit::Pack;
use crate::magic::Worked;
use crate::magic::make::{improvable, improve};
use crate::magic::worked::protected;
use crate::object::Stack;
use crate::rng::Rng;
use std::collections::BTreeSet;

/// The stream the condition of the gear rolled from `gear/<key>` is drawn from.
pub(crate) fn stream(seed: u64, key: &str) -> Rng {
    Rng::stream(seed, &format!("condition/{key}"))
}

/// Draws the condition of every piece in `pack`, just rolled for a creature of type `creature`
/// on a level of item level `level` in a run of `campaign`, whose quests (and the shared ones)
/// protect (module docs; empty: every campaign's).
pub(crate) fn apply(
    content: &Content,
    rng: &mut Rng,
    (creature, level, campaign): (CreatureId, u8, &str),
    pack: &mut Pack,
) {
    let rules = content.gear_condition();
    let tribe = rules.odds(|t| content.kind_is(creature, t));
    let odds = tribe.with_row(&rules.at_item_level(level));
    if odds == Default::default() {
        return;
    }
    let quest = content.view(campaign).quest_objects();
    for stack in &mut pack.items {
        if !conditioned(content, &quest, stack) {
            continue;
        }
        let Some(improved) = odds.of(rng.below(PER_MILLE)) else {
            // Adamantium is never found damaged: it stays as made (`item_damage.rs`).
            if crate::magic::worked::proof(content, stack) {
                continue;
            }
            let mut worked = Worked::default();
            worked.damage(kind(content, stack));
            stack.set_worked(worked);
            continue;
        };
        improve(content, rng, improved, stack);
    }
}

/// Whether `stack` takes a condition: one that may be improved ([`improvable`]) and is not
/// protected.
pub(super) fn conditioned(content: &Content, quest: &BTreeSet<ObjectId>, stack: &Stack) -> bool {
    improvable(content, stack) && !protected(content, quest, stack)
}

/// What damaged `stack` is called by its main part's material (module docs).
pub(crate) fn kind(content: &Content, stack: &Stack) -> ItemHarm {
    let Some(material) = stack
        .parts(content)
        .first()
        .map(|p| content.material(p.material))
    else {
        return ItemHarm::Work;
    };
    let resists = material.resists();
    let kinds = content.gear_condition().kinds(material.group.as_deref());
    (kinds.iter().copied())
        .filter(|&k| resists.of(k) < 100)
        .min_by_key(|&k| resists.of(k))
        .unwrap_or(ItemHarm::Work)
}

// Tests: `gear/condition_tests.rs`.
