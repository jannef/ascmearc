//! Smiting (docs/design/paladin-smites.md §5, the faith design §4): the blow of holy wrath, paid
//! in stamina and part of the mana held.
//!
//! A smite is a melee blow with what the player wields at the hostile in a direction, priced as
//! the attack. It spends its `mana_percent` % of the mana held ([`World::smite_mana`]; none while
//! a status blocks spending mana or when that buys no die), and its dice grow with that mana (`Smite::dice`: a die per
//! `per_mana` spent, and its `unholy` dice more against a creature type `Content::unholy` names);
//! with no die at all it is the plain blow. The smiter's modifier in the talent's `aim` stat
//! (Presence) is added to hit. `use_class` has already refused it with nobody hostile there and
//! spent its stamina. Nothing here draws at random but the blow itself.
//!
//! Holy wrath ([`World::holy_wrathed`]) is a passive on every blow in `resolve`: one draw on a
//! hit by its holder on an unholy target.

use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile};
use crate::content::{ActionKind, Content, TalentEffect};
use crate::damage::Damage;
use crate::geom::Dir;
use crate::msg;
use crate::rng::draw;
use crate::talent::FaithEffect;
use crate::world::{Actor, ActorId, Spent, World};

impl World {
    /// A smite at the hostile in `dir`: the blow with the smite's dice and aim. Refused (no
    /// time) without the Smite talent or with nobody hostile there.
    pub(super) fn smite(&mut self, dir: Dir, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let Some((target, seen)) = self.hostile_toward(dir) else {
            return Spent::Nothing;
        };
        let Some(profile) = self.smite_profile(target) else {
            return Spent::Nothing;
        };
        // The mana the profile's dice were counted from: `smite_mana` holds it to what may be
        // spent, so this pays.
        let spent = self.smite_mana();
        self.pay_mana(player, spent);
        let me = self.state.player();
        let melee = me.attack_skills(&content, AttackKind::Melee, None);
        let with = me.weapon_item(&content);
        let price = self.attack_price(player, ActionKind::Melee, with, melee);
        self.say(msg::classes::SMITE);
        let blow = self.player_blow_with(target, seen, profile, events);
        self.after_attack(
            player,
            target,
            crate::world::combat::free_blow::parried(blow),
            events,
        );
        self.exert(crate::content::Activity::Fight);
        Spent::Turn(price)
    }

    /// `blow` by `attacker` on `target` with Holy wrath's die added when it hit an unholy
    /// target, while Holy wrath is on and its holder leans good (its talent's `side`, [`Actor::leans`]): of the
    /// blow's kind, resisted but never soaked, as an `extra_damage`'s.
    pub(in crate::world) fn holy_wrathed(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        blow: Blow,
    ) -> Blow {
        if !blow.strike.is_hit() {
            return blow;
        }
        let (Some(by), Some(them)) = (
            self.state.actors.get(&attacker),
            self.state.actors.get(&target),
        ) else {
            return blow;
        };
        if by.rare().talents.is_empty() || !holds_good_passive(&self.content, by, is_holy_wrath) {
            return blow;
        }
        let mods = by.talent_mods(&self.content);
        // Only while it is on (`holy_wrath.rs`).
        let Some(dice) = (mods.faith.holy_wrath)
            .filter(|w| by.effects.has(w.status))
            .map(|w| w.dice)
        else {
            return blow;
        };
        if !self.content.unholy(them.creature) {
            return blow;
        }
        let amount = dice
            .roll(&mut draw!(self, "smite/wrath/{}", them.key))
            .max(0);
        let amount = self.resisted(
            target,
            Damage {
                amount,
                kind: blow.kind,
            },
        );
        Blow {
            damage: blow.damage + amount,
            ..blow
        }
    }

    /// The mana a smite by the player spends now: its `mana_percent` % of the mana held, rounded
    /// down, or none when that buys no die (`Smite::mana_of`), while a status blocks spending
    /// mana (Raging; [`World::pay_mana`]), or without the Smite talent. A smite with none still lands, with no dice for mana.
    pub(in crate::world) fn smite_mana(&self) -> i32 {
        let content = &self.content;
        let me = self.state.player();
        let Some(smite) = me.talent_mods(content).faith.smite else {
            return 0;
        };
        if (me.effects.blocking(content, ActionKind::Cast)).is_some() {
            return 0;
        }
        smite.mana_of(me.mana)
    }

    /// The player's smite at `target` now: their melee profile with the smite's dice for the
    /// mana it would spend ([`World::smite_mana`]; its unholy dice too against an unholy foe)
    /// as its extra damage, and their `aim` modifier added to hit; `None` without the Smite
    /// talent.
    pub(in crate::world) fn smite_profile(&self, target: ActorId) -> Option<Profile> {
        let content = &self.content;
        let me = self.state.player();
        let smite = me.talent_mods(content).faith.smite?;
        let mut profile = me.melee(content);
        if let Some(stat) = smite.aim {
            profile.to_hit += me.effective_stats().modifier(stat);
        }
        let unholy = (self.state.actors.get(&target)).is_some_and(|a| content.unholy(a.creature));
        let Some(dice) = smite.dice(self.smite_mana(), unholy) else {
            return Some(profile);
        };
        // A magic weapon's extra die is folded into the bonus at its average.
        if let Some(more) = profile.extra {
            profile.bonus += (more.min() + more.max()) / 2;
        }
        profile.extra = Some(dice);
        Some(profile)
    }
}

pub(super) fn is_holy_wrath(effect: &TalentEffect) -> bool {
    matches!(effect, TalentEffect::Faith(FaithEffect::HolyWrath { .. }))
}

/// Whether `actor` holds a talent with an effect `is` and leans to its side (Holy wrath:
/// `side = "good"`, [`crate::content::TalentDef::held_for`]): a sided passive does
/// nothing while its holder leans elsewhere.
pub(super) fn holds_good_passive(
    content: &Content,
    actor: &Actor,
    is: fn(&TalentEffect) -> bool,
) -> bool {
    let book = content.talents();
    (actor.rare().talents.iter())
        .filter_map(|taken| book.id(&taken.id).map(|id| book.get(id)))
        .any(|def| def.effects.iter().any(is) && def.held_for(actor))
}
