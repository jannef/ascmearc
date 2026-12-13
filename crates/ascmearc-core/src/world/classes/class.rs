//! Class abilities in the world (`data/classes/`'s level tables). A
//! class gives the talents its table names as the player reaches their levels: at creation
//! (level 1's), as each level comes ([`World::level_up`] calls [`World::grant_class`] with its
//! news), and again when a run is restored, so a table that grew reaches saved characters (never
//! taking anything away). A given talent is held like a picked one, so every rule reads it through
//! `Actor::talent_mods`; what it hands out once (hit points by level, a stat gift, weapon ranks,
//! skills taken up) is handed out as it is given ([`hand_out`]). A talent already held (a pickable the
//! table names, which the player picked before their class gave it) is not given again: the
//! level brings a talent pick in its place instead ([`held_already`], #790).
//!
//! The one ability here that runs with time is Connoisseur's: a magic item carried long enough
//! is identified ([`World::appraise_carried`]).

use crate::character::Character;
use crate::content::{ClassDef, Content, ResourceId, TalentDef, TalentEffect, TalentId, data_line};
use crate::lang::Msg;
use crate::msg;
use crate::skills::SkillId;
use crate::talent::GrowthEffect;
use crate::talent::TalentMods;
use crate::world::{Actor, World};

/// Hands out what holding `def` gives once, as it is taken or given at character
/// `level`: its hit points by level, into `actor`'s base hit points and hit points, its mana by
/// level likewise (Deep well), and its stat gifts, into its scores and potentials (a gift of
/// Toughness raises its hit points with its maximum).
pub(in crate::world) fn hand_out(content: &Content, actor: &mut Actor, def: &TalentDef, level: u8) {
    let mods = TalentMods::of(content, def.effects.iter().cloned());
    let before = actor.max_hp();
    for (stat, by) in mods.vigour.stats.iter().filter(|&(_, by)| by != 0) {
        actor.edit(content).stats.gift(stat, by);
    }
    let hp = mods.vigour.hp_at(level) + actor.max_hp() - before;
    actor.edit(content).hp_base += mods.vigour.hp_at(level);
    actor.hp += hp;
    actor.grow_mana_base(content, mods.magic.mana_at(level));
    hold(content, actor, &mods.resource.grants, level);
    for effect in &def.effects {
        if let TalentEffect::Growth(GrowthEffect::WeaponValues { to, skills, .. }) = effect {
            raise_values(content, actor, *to, skills);
        }
    }
}

/// `actor` holds each of `resources` it does not hold yet, at its `start` (capped at its maximum
/// at character `level`); one it holds keeps its value. What a talent grants is held from the
/// moment the talent is: as it is taken or given ([`hand_out`]), and again when a run is restored
/// ([`World::grant_class`]); a song's pool likewise (`world/skills/song.rs`). Says nothing: the
/// talent's news does.
pub(in crate::world) fn hold(
    content: &Content,
    actor: &mut Actor,
    resources: &[ResourceId],
    level: u8,
) {
    for &resource in resources {
        if actor.rare().resources.get(resource).is_none() {
            let start = actor.resource_start(content, resource, level);
            actor.rare_mut().resources.set(resource, start);
        }
    }
}

/// A `weapon_values` hand-out (Jack of all trades): every weapon skill, style, and
/// armour skill `skills` names (none: every weapon skill and style but the hidden styles,
/// whatever the content holds; no armour skill) held below value `to` rises to it, in file order.
fn raise_values(content: &Content, actor: &mut Actor, to: u16, skills: &[String]) {
    let table = content.weapon_skills();
    let rows: Vec<_> = match skills.is_empty() {
        true => (table.ids())
            .filter(|(_, s)| !s.hidden && !s.is_armour())
            .map(|(id, _)| id)
            .collect(),
        false => skills.iter().filter_map(|s| table.id(s)).collect(),
    };
    for id in rows {
        actor.weapon_skills.raise_to(id, to);
    }
}

/// The race `character`'s class table reads for `actor` (its raced rows, #3113): their lineage,
/// so a half-elf (a human holding the half-elf template) reads `half_elf`, else their race.
pub(crate) fn table_race<'a>(
    content: &'a Content,
    character: &'a Character,
    actor: &Actor,
) -> &'a str {
    (content.races()).lineage_of(&character.spec.race, |t| actor.rare().talents.has(t))
}

/// The school skill `character`'s class trains for `actor` by its raced row
/// ([`crate::content::ClassDef::school`], #3113; the race read by [`table_race`]).
pub(crate) fn class_school(
    content: &Content,
    character: &Character,
    actor: &Actor,
) -> Option<SkillId> {
    let class = character.spec.class(content).ok()?;
    let (school, _) = class.school(content, table_race(content, character, actor))?;
    Some(school)
}

/// Gives `actor` (of `character` of race `race` as its class table reads it, [`table_race`];
/// none without a character) the talents their class gives up to level `level` that it does not
/// hold yet, each with what it hands out; returns each talent given, in table order. A raced row
/// is never given to one who holds another raced row of its level ([`other_raced`]).
pub(in crate::world) fn grant(
    content: &Content,
    (character, race): (Option<&Character>, &str),
    actor: &mut Actor,
    level: u8,
) -> Vec<TalentId> {
    let Some(class) = character.and_then(|c| c.spec.class(content).ok()) else {
        return Vec::new();
    };
    let book = content.talents();
    let mut given = Vec::new();
    for id in class.abilities_to(book, level, race) {
        let def = book.get(id);
        if !actor.rare().talents.holds(&def.id, None) && !other_raced(class, actor, &def.id) {
            actor.take_talent(content, &def.id, None);
            hand_out(content, actor, def, level);
            given.push(id);
        }
    }
    given
}

/// Whether `talent` is a raced row of `class` and `actor` holds another raced row of its level:
/// one raced row a level, so a race changed by polymorph brings no other race's row on a
/// level-up or a restore (#3113).
fn other_raced(class: &ClassDef, actor: &Actor, talent: &str) -> bool {
    let level = |t: &str| {
        (class.abilities.iter())
            .find(|(_, id)| id == t)
            .map(|(l, _)| *l)
    };
    class.races_of(talent).is_some()
        && (class.raced.iter())
            .any(|(t, _)| t != talent && level(t) == level(talent) && actor.rare().talents.has(t))
}

/// The talents the class gives at exactly level `level` that `actor`
/// already holds: a pickable the table names (Fast healer, Beast-friend, Evasion, Riposte) that
/// the player took as a pick before the class gave it. Each brings a talent pick in its place
/// (#790), so a pick made early is never lost to the table.
pub(in crate::world) fn held_already(
    content: &Content,
    character: Option<&Character>,
    actor: &Actor,
    level: u8,
) -> Vec<TalentId> {
    let Some(c) = character else {
        return Vec::new();
    };
    let Ok(class) = c.spec.class(content) else {
        return Vec::new();
    };
    let race = table_race(content, c, actor);
    let book = content.talents();
    if !book.has_class_tree() {
        return Vec::new();
    }
    (class.abilities.iter())
        .filter(|(l, id)| *l == level && class.gives(id, race))
        .filter_map(|(_, id)| book.id(id))
        .filter(|&id| actor.rare().talents.holds(&book.get(id).id, None))
        .collect()
}

impl World {
    /// Gives the player what their class gives up to `level` that they lack ([`grant`]); with
    /// `news`, each is news of the level ("You gain Pack mule.").
    pub(in crate::world) fn grant_class(&mut self, level: u8, news: bool) {
        let content = self.content.clone();
        let character = self.state.character.clone();
        let race = (character.as_ref())
            .map(|c| table_race(&content, c, self.state.player()).to_string())
            .unwrap_or_default();
        let given = grant(
            &content,
            (character.as_ref(), &race),
            self.player_mut(),
            level,
        );
        // A town helper the ability brings, in a town made already (a patron, `stipend.rs`).
        super::stipend::place_given(&mut self.state, &content, &given);
        // A run restored keeps what its talents grant.
        let grants = self
            .state
            .player()
            .talent_mods(&content)
            .into_owned()
            .resource
            .grants;
        hold(&content, self.player_mut(), &grants, level);
        for &id in &given {
            // Jack of all trades: the skills it takes up, from the levels stream.
            self.take_up_skills(content.talents().get(id).effects.iter().cloned());
        }
        if news {
            // A power of the other side is held but not had (`TalentDef::held_for`): no news.
            for id in given {
                let def = content.talents().get(id);
                if !def.held_for(self.state.player()) {
                    continue;
                }
                let gain =
                    Msg::new(msg::classes::GAIN_TALENT).role("talent", content.talent_phrase(id));
                self.news.push(gain);
                let handed = data_line::handed_news(def).map(|(key, _)| data_line::said(key));
                self.news.extend(handed);
            }
        }
    }

    /// The trees a bonus talent pick brought by level `level` may come from: level 1's, the
    /// creation bonus picks, the class's `creation_bonus`, in display order; `None` for any
    /// other level (no level past creation brings one, #2807).
    pub(crate) fn bonus_trees_at(&self, level: u8) -> Option<Vec<crate::content::TreeId>> {
        let character = self.state.character.as_ref()?;
        (level == 1)
            .then(|| self.content.class(&character.spec.class))
            .flatten()
            .and_then(|class| class.creation_trees(self.content.talents()))
    }

    /// `seconds` of carrying pass for the player (Connoisseur, or the Fyrwit's Sense power,
    /// `perception/sensed.rs`): with either, each unidentified magic item they carry counts them,
    /// and one carried long enough (the sooner of the two) is identified ("This is ...!").
    /// Nothing without one.
    pub(in crate::world) fn appraise_carried(&mut self, seconds: u64) {
        let me = self.state.player();
        let hours = (me.talent_mods(&self.content).fortune.identify_carried)
            .map(|hours| u64::from(hours) * crate::time::HOUR);
        let turns = crate::perception::sensed::identify_turns(me, &self.content)
            .map(|turns| turns * crate::world::magic::zone::TURN_SECONDS);
        let Some(needed) = [hours, turns].into_iter().flatten().min() else {
            return;
        };
        let mut known = Vec::new();
        let content = self.content.clone();
        (self.player_mut().edit(&content).inventory).change_each(&content, |i, stack| {
            if stack.carry_for(&content, seconds, needed) {
                known.push(i);
            }
        });
        for i in known {
            self.identify(i);
        }
    }
}
