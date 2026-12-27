//! How anyone rises a level, and sinks one: the player by their experience, a kept beast beside
//! its master, a shopkeeper with the player, a band's member to meet them.
//!
//! What a level gives comes from the actor's people (`data/races.toml`, or a creature type's own
//! table) and, for the player, their class: hit points, mana, what the talents held grow by, and
//! skill rolls. The player chooses what the rolls and the talent picks go to
//! (`world/character/talent.rs`). Who chooses nothing spends the rolls in a fixed order
//! ([`Actor::practise`]) and takes no talents, but for a creature's calling (`data/callings/`): its
//! own order, and its talents each at their level, as a class gives a player theirs.
//!
//! What a level gives is **added to the actor as it comes**, for everyone, never worked out again
//! from the level: it is made with the Toughness and the people of that moment, and the player's
//! change later. So a type's `base_hp` is of the type's own level, and only the levels that came
//! after it add.

use super::skill_roll::{RollCount, affinity, skill_roll};
use crate::content::{Content, Practised, Role, SkillRef, Trait, WeaponSkillId};
use crate::mana;
use crate::skills::Trained;
use crate::stats::Stat;
use crate::world::Actor;
use crate::world::classes::class;

impl Actor {
    /// What a level adds to its hit points: half those of its people plus its Toughness modifier,
    /// at least 1. Toughness as what it wears raises it, but not as a status effect lowers it: the
    /// penalty passes, these hit points stay.
    pub(in crate::world) fn level_hp(&self, content: &Content) -> i32 {
        let toughness = self.raised_stats().modifier(Stat::Toughness);
        (self.own_people(content).hp / 2 + toughness).max(1)
    }

    /// What a level adds to its mana: half that of its people plus the best of its mental stats'
    /// modifiers, at least 0; none to a kind without a mind. The stats as for [`Actor::level_hp`].
    pub(in crate::world) fn level_mana(&self, content: &Content) -> i32 {
        if content.kind_has(self.true_type(), Trait::Mindless) {
            return 0;
        }
        let mind = mana::level_modifier(&self.raised_stats());
        (self.own_people(content).mana / 2 + mind).max(0)
    }

    /// The hit points and mana the talents it holds grow by as `level` comes.
    fn talents_points(&self, content: &Content, level: u8) -> (i32, i32) {
        let mods = self.talent_mods(content);
        let (hp, mana) = (&mods.vigour, &mods.magic);
        (
            hp.hp_at(level) - hp.hp_at(level - 1),
            mana.mana_at(level) - mana.mana_at(level - 1),
        )
    }

    /// Its talents grow as `level` comes: into its base hit points and mana.
    pub(super) fn grow_talents(&mut self, content: &Content, level: u8) {
        let (hp, mana) = self.talents_points(content, level);
        self.grow_hp_base(content, hp);
        self.grow_mana_base(content, mana);
    }

    /// Its level becomes `level`, if that is higher, each level that comes giving its hit points
    /// (up to `hp_level`, `data/experience.toml`) and mana (up to `mana_level`): the one way anyone
    /// rises. Whether it rose. What else the levels bring is chosen ([`World::level_up`]) or
    /// follows ([`Actor::grow_to`]).
    ///
    /// [`World::level_up`]: crate::world::World::level_up
    pub(super) fn rise_to(&mut self, content: &Content, level: u8) -> bool {
        let from = self.own_level;
        if level <= from {
            return false;
        }
        self.edit(content).own_level = level;
        let rules = content.experience();
        let up_to = |most: u8| i32::from(level.min(most).saturating_sub(from));
        let hp = self.level_hp(content) * up_to(rules.hp_level());
        self.grow_hp_base(content, hp);
        let mana = self.level_mana(content) * up_to(rules.mana_level());
        self.grow_mana_base(content, mana);
        true
    }

    /// [`Actor::rise_to`] for whoever chooses nothing. Whether it rose.
    pub fn grow_to(&mut self, content: &Content, level: u8) -> bool {
        let from = self.own_level;
        if !self.rise_to(content, level) {
            return false;
        }
        let calling = content.calling_of(content.creature(self.true_type()));
        let race = calling.map_or(String::new(), |_| self.lineage(content).to_string());
        for level in from + 1..=level {
            self.grow_talents(content, level);
            class::grant(content, (calling, &race), self, level);
            if level > self.rare().peak {
                self.practise(content);
            }
        }
        true
    }

    /// It loses its level, if it has one below: what [`Actor::rise_to`] and its talents' growth
    /// gave for it is taken back, never its last hit point. What it learnt it keeps
    /// ([`Rare::peak`](crate::world::Rare::peak)). Whether it sank.
    pub(in crate::world) fn lose_level(&mut self, content: &Content) -> bool {
        let level = self.own_level;
        if level <= 1 {
            return false;
        }
        let rules = content.experience();
        let (mut hp, mut mana) = self.talents_points(content, level);
        if level <= rules.hp_level() {
            hp += self.level_hp(content);
        }
        if level <= rules.mana_level() {
            mana += self.level_mana(content);
        }
        let peak = self.rare().peak.max(level);
        self.rare_mut().peak = peak;
        let mut edit = self.edit(content);
        edit.own_level = level - 1;
        edit.hp_base = (edit.hp_base - hp).max(1);
        edit.mana_base = (edit.mana_base - mana).max(0);
        drop(edit);
        self.hp = self.hp.min(self.max_hp()).max(1);
        self.mana = self.mana.min(self.max_mana()).max(0);
        true
    }

    /// A level's skill rolls go where nobody chooses ([`Actor::next_skill`]); the mindless dead
    /// learn nothing. It earns no marks, so each roll is of the marks a creature is taken to have
    /// (`[rolls.creature]`, `data/skills.toml`) and adds its die's average: nothing is drawn.
    fn practise(&mut self, content: &Content) {
        if self.is(Trait::Mindless) && self.is(Trait::Undead) {
            return;
        }
        let rules = &content.skill_rolls().creature;
        for _ in 0..RollCount::of(content, self).total() {
            let Some((skill, value)) = self.next_skill(content, rules.most) else {
                return;
            };
            let learns = affinity(content, (self, None), self.talent_mods(content), skill);
            let marks = rules.marks;
            let dice = skill_roll(content, learns, Trained { value, marks }).dice;
            let by = (dice.min() + dice.max()) / 2;
            let by = by.min(i32::from(rules.most - value));
            match skill {
                SkillRef::Weapon(id) => {
                    let value = u16::from(value) + u16::try_from(by).unwrap_or(0);
                    self.weapon_skills.raise(id, value);
                }
                SkillRef::Skill(id) => self.edit(content).skills.add(id, by),
                SkillRef::Spell(id) => {
                    let value = value + u8::try_from(by).unwrap_or(0);
                    self.set_spell(id, Trained::at(value));
                }
            }
        }
    }

    /// The skill its next roll goes to, and its value: the first below `most` of its calling's
    /// order (`practises`, `data/callings/`), without one its attack's ([`Actor::practised_attack`]);
    /// then the best below `most` of its spells, then of its weapon skills, then of the others; the
    /// first of equals.
    fn next_skill(&self, content: &Content, most: u8) -> Option<(SkillRef, u8)> {
        let calling = content.calling_of(content.creature(self.true_type()));
        let order = calling.map_or(&[Practised::Attack][..], |c| &c.practises);
        let first = order.iter().filter_map(|p| match p {
            Practised::Attack => self.practised_attack(content).map(SkillRef::Weapon),
            Practised::Skill(skill) => Some(*skill),
        });
        let value = |skill| match skill {
            SkillRef::Weapon(id) => self.weapon_skills.get(id).value,
            SkillRef::Skill(id) => self.skills.get(id).map_or(0, |t| t.value),
            SkillRef::Spell(id) => self.spell_value(content, id).map_or(0, |t| t.value),
        };
        let spells = (self.spells_known(content))
            .map(SkillRef::Spell)
            .map(|s| (s, value(s)));
        let weapons = (self.weapon_skills.trained()).map(|(id, t)| (SkillRef::Weapon(id), t.value));
        let skills = (self.skills.iter()).map(|(id, t)| (SkillRef::Skill(id), t.value));
        let best = |a: (SkillRef, u8), b: (SkillRef, u8)| if b.1 > a.1 { b } else { a };
        (first.map(|s| (s, value(s))).find(|s| s.1 < most))
            .or_else(|| spells.filter(|s| s.1 < most).reduce(best))
            .or_else(|| weapons.filter(|s| s.1 < most).reduce(best))
            .or_else(|| skills.filter(|s| s.1 < most).reduce(best))
    }

    /// The weapon skill of what it attacks with, whatever its gear's draw left in its hand: its
    /// kind's own weapon's, else the one it strikes or shoots by that it knows best, else its
    /// blow's.
    fn practised_attack(&self, content: &Content) -> Option<WeaponSkillId> {
        let own = (content.creature(self.true_type()).gear.racial_weapon)
            .and_then(|weapon| content.object(weapon).skill);
        let strikes = |id| {
            let role = content.weapon_skills().skill(id).role;
            matches!(role, Role::Melee | Role::Launcher | Role::Unarmed)
        };
        let known = (self.weapon_skills.trained()).filter(|&(id, _)| strikes(id));
        own.or_else(|| {
            known
                .reduce(|a, b| if b.1.value > a.1.value { b } else { a })
                .map(|k| k.0)
        })
        .or_else(|| self.melee_skill(content))
    }
}

#[cfg(test)]
#[path = "rise_tests.rs"]
mod tests;
