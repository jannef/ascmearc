//! What the scroll of tempering and harm have done to one item (`world/magic/rework.rs`,
//! `world/combat/item_damage.rs`), or how well it was made as found: the state a [`Stack`] keeps,
//! and its pure rules.
//!
//! An item is improved up to three times, each time in an [`Aspect`] its base item has, and the
//! same one may come twice: **Fine**, **Marvellous**, **Masterwork**. Acid, rust, and heat leave it
//! **damaged**, which takes all its improvements and makes it a point worse until it is mended:
//! its Protection if it gives some, else its Defence, else its damage ([`super::Mods::local`]).
//! The state keeps the kind for its word ("rusted", "corroded", "scorched"; plainly "damaged" for
//! none). Affixes are another matter ([`super::Magic`]): they are never touched here.
//!
//! The numbers are read in two places: to hit, plus damage, Defence, and Protection through
//! [`super::Mods::local`], the dice through [`Stack::attack`](crate::object::Stack::attack).

use super::Mods;
use crate::content::{Content, Effect, ItemHarm, ItemKind, ObjectDef, ObjectId};
use crate::object::Stack;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The make a hand-made item is given in data (`quality = "masterwork"` on a unique, a level's
/// `[[item]]`, the heirloom).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Fine,
    Marvellous,
    Masterwork,
}

impl Quality {
    /// The quality of `improvements` improvements: none for none, Masterwork for three or more.
    pub const fn of(improvements: u8) -> Option<Quality> {
        match improvements {
            0 => None,
            1 => Some(Quality::Fine),
            2 => Some(Quality::Marvellous),
            _ => Some(Quality::Masterwork),
        }
    }

    /// How many improvements it is.
    pub const fn improvements(self) -> usize {
        match self {
            Quality::Fine => 1,
            Quality::Marvellous => 2,
            Quality::Masterwork => 3,
        }
    }

    /// An item of base item `def` made at this quality: its improvements in its aspects in turn
    /// (the first first, and round again), with no draw. `None` for an item
    /// with no aspect to better (a ring).
    pub fn worked(self, def: &ObjectDef) -> Option<Worked> {
        let among = aspects(def);
        if among.is_empty() {
            return None;
        }
        let mut worked = Worked::default();
        for i in 0..self.improvements() {
            worked.improve(among[i % among.len()]);
        }
        Some(worked)
    }
}

/// What its dice grow by, in sides, per [`Aspect::Die`].
pub const SIDES_PER_DIE: u32 = 2;

/// The words for an item's improvements, from one up: what it is called, and what its worth is
/// multiplied by.
pub const GRADES: [(&str, u64); 3] = [("Fine", 2), ("Marvellous", 3), ("Masterwork", 5)];

/// What a damaged item is called; its worth is halved, rounded up.
pub const DAMAGED: &str = "damaged";

/// One thing an improvement makes better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aspect {
    /// [`SIDES_PER_DIE`] more on its damage dice (`1d8` → `1d10`).
    Die,
    /// +1 to hit.
    ToHit,
    /// +1 damage.
    Damage,
    /// +1 to the Defence it gives: as armour, as a shield, or as a parry, whichever it is.
    Defence,
    /// +1 Protection.
    Protection,
    /// The make alone, no number: what a pipe (a [`ItemKind::Pipe`]) is made better in, having
    /// nothing else to better. It counts for its name and its worth.
    Make,
}

impl Aspect {
    /// Every aspect, in the order they are drawn among.
    pub const ALL: [Aspect; 6] = [
        Aspect::Die,
        Aspect::ToHit,
        Aspect::Damage,
        Aspect::Defence,
        Aspect::Protection,
        Aspect::Make,
    ];

    /// Its id, as saves and the dev dump write it.
    pub const fn id(self) -> &'static str {
        match self {
            Aspect::Die => "die",
            Aspect::ToHit => "to_hit",
            Aspect::Damage => "damage",
            Aspect::Defence => "defence",
            Aspect::Protection => "protection",
            Aspect::Make => "make",
        }
    }

    /// Whether the base item `def` has it: anything with an attack has the first three and
    /// ammunition the to-hit and damage (no dice of its own: [`ammunition`]), anything
    /// that gives Defence (armour, a shield, a parrying weapon) or Protection the next two, and a
    /// pipe the make.
    pub fn of(self, def: &ObjectDef) -> bool {
        match self {
            Aspect::Die => def.attack.is_some(),
            Aspect::ToHit | Aspect::Damage => def.attack.is_some() || ammunition(def),
            Aspect::Defence => def.armour != 0 || def.shield != 0 || def.parry != 0,
            Aspect::Protection => def.protection != 0,
            Aspect::Make => def.kind == Some(ItemKind::Pipe),
        }
    }
}

/// The aspects an improvement of base item `def` is drawn among.
pub fn aspects(def: &ObjectDef) -> Vec<Aspect> {
    (Aspect::ALL.into_iter()).filter(|a| a.of(def)).collect()
}

/// Whether `stack` is of a kind that is made better one by one: a weapon, a missile weapon, armour,
/// or a shield (not ammunition, rings, or amulets).
pub fn arms(content: &Content, stack: &Stack) -> bool {
    content.object(stack.object).kind.is_some_and(|k| {
        matches!(k, ItemKind::Weapon | ItemKind::Launcher | ItemKind::Shield) || k.is_armour()
    })
}

/// Whether an improvement would better `stack`, or mend it: arms or armour with an aspect to
/// better, no unique, and not at its last improvement.
pub(crate) fn improvable(content: &Content, stack: &Stack) -> bool {
    !stack.is_unique()
        && arms(content, stack)
        && !aspects(content.object(stack.object)).is_empty()
        && !finished(content, stack)
}

/// Whether `stack` has all the improvements it can take.
pub(crate) fn finished(content: &Content, stack: &Stack) -> bool {
    (stack.worked()).is_some_and(|w| w.finished(content.gear_condition().most))
}

/// Whether base item `def` is ammunition that takes a make (`kind = "ammo"`: arrows, bolts,
/// sling stones; not the flaming ones, which have no kind). A stack of it is Fine,
/// Marvellous, or Masterwork as found or as fletched, never by a scroll ([`arms`]
/// leaves it out), and always the same way at one quality ([`Quality::worked`]: Fine +1 to hit,
/// Marvellous +1 to hit and +1 damage, Masterwork +2 to hit and +1 damage), so stacks of one
/// quality join (`object.rs`'s `join`). What it adds rides on the shot it is loosed in
/// (`Actor::ranged`), beside the launcher's own.
pub fn ammunition(def: &ObjectDef) -> bool {
    def.kind == Some(ItemKind::Ammo)
}

/// The make of a stack of ammunition of base item `def` with `improvements` improvements (at
/// most `most`): [`Quality::worked`], no draw; `None` for none, or for what is no ammunition.
pub fn ammunition_make(def: &ObjectDef, improvements: u8, most: u8) -> Option<Worked> {
    if !ammunition(def) {
        return None;
    }
    Quality::of(improvements.min(most))?.worked(def)
}

/// How well an item is made, or how it is damaged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Worked {
    /// Its improvements, oldest first; none while damaged.
    pub(crate) improved: Vec<Aspect>,
    /// Whether it is damaged.
    pub(crate) damaged: bool,
    /// What damaged it, for its word; none: nothing named (or not damaged).
    pub(crate) by: Option<ItemHarm>,
}

impl Worked {
    /// How many of its improvements are `aspect`.
    pub fn count(&self, aspect: Aspect) -> i32 {
        let n = self.improved.iter().filter(|&&a| a == aspect).count();
        i32::try_from(n).unwrap_or(i32::MAX)
    }

    /// How many improvements it has now (none while damaged): Fine is one, Masterwork three.
    pub fn improvements(&self) -> usize {
        self.improved.len()
    }

    /// How many sides its improvements add to its dice.
    pub fn sides(&self) -> u32 {
        self.count(Aspect::Die).unsigned_abs() * SIDES_PER_DIE
    }

    /// What it is called, ahead of the rest of its name: none for an item that is neither
    /// improved nor damaged (it may have been mended).
    pub fn word(&self) -> Option<&'static str> {
        if self.damaged {
            return Some(self.by.map_or(DAMAGED, ItemHarm::word));
        }
        let grade = self.improved.len().checked_sub(1)?;
        GRADES.get(grade).map(|&(word, _)| word)
    }

    /// `worth` by its grade: multiplied by it, or halved (rounded up) while damaged.
    pub fn value(&self, worth: u64) -> u64 {
        if self.damaged {
            worth.div_ceil(2)
        } else {
            let grade = self.improved.len().checked_sub(1);
            let times = grade.and_then(|g| GRADES.get(g)).map_or(1, |&(_, by)| by);
            worth.saturating_mul(times)
        }
    }

    /// Whether its improvements number `most` or more: it can be made no finer.
    pub fn finished(&self, most: u8) -> bool {
        self.improved.len() >= usize::from(most)
    }

    /// One improvement more, in `aspect`.
    pub(crate) fn improve(&mut self, aspect: Aspect) {
        self.improved.push(aspect);
    }

    /// It is damaged by `harm`: all its improvements are gone.
    pub(crate) fn damage(&mut self, harm: ItemHarm) {
        self.improved.clear();
        self.damaged = true;
        self.by = (harm != ItemHarm::Wear).then_some(harm);
    }

    /// The damage is gone: a plain base item.
    pub(crate) fn repair(&mut self) {
        self.damaged = false;
        self.by = None;
    }

    /// Whether this could be the state of an item of base item `def`.
    pub(crate) fn is_valid(&self, def: &ObjectDef) -> bool {
        self.improved.len() <= GRADES.len()
            && !(self.damaged && !self.improved.is_empty())
            && (self.damaged || self.by.is_none())
            && self.improved.iter().all(|a| a.of(def))
    }
}

/// Whether `stack`'s main part is of a `proof` material, never damaged by anything
/// (`world/combat/item_damage.rs`): adamantium.
pub(crate) fn proof(content: &Content, stack: &Stack) -> bool {
    (stack.parts(content).first()).is_some_and(|p| content.material(p.material).proof)
}

/// Whether `stack` is protected from item damage (`world/combat/item_damage.rs`), `quest` the
/// quests' objects (`World::quest_objects`, gathered once for many stacks): a unique, of Proof,
/// or a quest's.
pub(crate) fn protected(content: &Content, quest: &BTreeSet<ObjectId>, stack: &Stack) -> bool {
    stack.is_unique()
        || Mods::local(stack, content).get(Effect::Proof) > 0
        || quest.contains(&stack.object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;
    use crate::test_support::builtin as content;

    fn def<'c>(content: &'c Content, id: &str) -> &'c ObjectDef {
        content.object(content.object_id(id).expect(id))
    }

    #[test]
    fn the_aspects_are_those_the_base_item_has() {
        let c = content();
        let attack = [Aspect::Die, Aspect::ToHit, Aspect::Damage];
        assert_eq!(aspects(def(&c, "dagger")), attack);
        assert_eq!(aspects(def(&c, "short_bow")), attack);
        let armour = aspects(def(&c, "chain_mail"));
        assert_eq!(armour, [Aspect::Defence, Aspect::Protection]);
    }

    #[test]
    fn each_step_changes_only_what_it_says() {
        let mut w = Worked::default();
        assert_eq!(w.word(), None);
        w.improve(Aspect::Die);
        assert_eq!((w.word(), w.sides()), (Some("Fine"), 2));
        w.improve(Aspect::Die);
        assert_eq!((w.word(), w.sides()), (Some("Marvellous"), 4));
        w.improve(Aspect::ToHit);
        assert_eq!((w.word(), w.count(Aspect::ToHit)), (Some("Masterwork"), 1));
        assert!(w.finished(3) && !Worked::default().finished(3));
        w.damage(ItemHarm::Wear);
        assert_eq!((w.word(), w.sides()), (Some("damaged"), 0));
        w.repair();
        assert_eq!(w.word(), None);
        w.damage(ItemHarm::Rust);
        assert_eq!(w.word(), Some("rusted"));
        w.repair();
        assert_eq!((w.word(), w.by), (None, None));
    }

    #[test]
    fn the_grade_multiplies_the_worth_and_damage_halves_it() {
        let of = |n: usize| Worked {
            improved: vec![Aspect::ToHit; n],
            ..Worked::default()
        };
        let worth: Vec<u64> = (0..=3).map(|n| of(n).value(81)).collect();
        assert_eq!(worth, [81, 162, 243, 405]);
        let mut damaged = of(0);
        damaged.damage(ItemHarm::Rust);
        assert_eq!((damaged.value(81), damaged.value(80)), (41, 40));
    }

    #[test]
    fn a_state_that_cannot_be_is_refused() {
        let c = content();
        let (sword, shirt) = (def(&c, "long_sword"), def(&c, "chain_mail"));
        let of = |improved: Vec<Aspect>, damaged| Worked {
            improved,
            damaged,
            by: None,
        };
        assert!(of(vec![Aspect::Die], false).is_valid(sword));
        assert!(!of(vec![Aspect::Die], false).is_valid(shirt));
        assert!(!of(vec![Aspect::Die], true).is_valid(sword));
        assert!(!of(vec![Aspect::Die; 4], false).is_valid(sword));
    }
}
