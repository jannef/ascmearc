//! Fighting: attacks between actors, hit points, regeneration, and death.
//!
//! An attack ([`World::resolve`], `blow.rs`) is resolved by the rules in [`crate::combat`] with the
//! attacker's [`Profile`] (its weapon, natural attack, or bare hands in melee; its missile weapon
//! for a shot) against the target's [`Defence`](crate::combat::Defence), drawing from the
//! gameplay random stream. Spells are cast elsewhere (`cast.rs`, a creature's `creature_cast.rs`).
//! Every attack is an [`Event::Attacked`] with what came of it, and a noise.
//!
//! Protection: what the target wears and its hide soak damage off every hit
//! ([`World::protection_of`], less the attack's penetration). A hit soaked to nothing
//! ([`Strike::Soaked`]) glances off ("Your sword glances off the cave beetle's shell.") and does
//! nothing else, no blood and no wound, but it landed: it trains as a hit does.
//!
//! Damage types: every blow is of a kind (a sword slashes or pierces,
//! whichever is better against its target; bare hands and bashes bludgeon), said with the
//! kind's verb ("The kobold stabs you.", "You cleave the giant rat."); Protection soaks only
//! the physical kinds, and the target's resistances ([`World::resistances_of`]) take their
//! share off each kind after it. A hit resisted to nothing ([`Strike::Resisted`]) does no harm
//! ("Your torch does the salamander no harm."): the only hint of a creature's resistances.
//! [`World::target_of`] gathers the three; [`World::resisted`] is for harm that is not a blow.
//!
//! Damage takes hit points; at 0 the target dies ([`Event::Died`]). A creature is removed from
//! the world and drops what it carried on its cell; the player's run ends ([`Death`]): every
//! action after that is refused, and the app shows the death screen and deletes the save.
//!
//! A blow that hits and leaves its target alive may cause status effects (bleeding from a big
//! hit or a critical, poison from a rat's bite; `status.rs`, [`World::after_blow`]). Hit points
//! come back with game time, one per [`combat::regen_seconds`] of it at the normal pace, for
//! every actor on the current level (`status.rs`, as the scheduler moves the clock), at the rate
//! [`World::healing_rate_at`](crate::world::World::healing_rate_at) decides (three times as fast in
//! a sanctuary).
//!
//! Messages never carry numbers: "The kobold hits you.", "…hits you hard!" for
//! a critical, "You block the kobold's spear with your shield.", "The giant rat dies." The
//! player's own attacks are said as they are made, a creature's when the turn is perceived (it is
//! said if the player saw either end of it, or was its target).
//!
//! Weapon skills: every attack draws on a skill ([`Actor::attack_skill`];
//! its profile and price carry what the rank gives), and each hit of the player's earns
//! marks in it, more against a stronger opponent (by level; [`World::practise`]). A
//! rank gained is said after the attack that earned it: "You feel more skilled with daggers." A
//! shield bash ([`Actor::bash`]) is a blow with a held shield, its own damage, and its own skill.
//!
//! Fighting styles: every attack is also fought in a style
//! ([`Actor::style`]) whose rank adds to the weapon skill's, and the player's hits earn marks
//! in it too. A melee attack is a round of blows (`melee.rs`, `hands.rs`): with a weapon in each
//! hand the off hand strikes after the main hand, both at a penalty; with a weapon and a shield
//! a blow that hits may be followed by a free shield bash, by the style's chance. Each blow is
//! resolved on its own: its weapon's skill and affixes, its blood, and the bleeding of a big hit.
//! A kick is made whatever the hands hold: it draws on unarmed fighting and no style.
//!
//! Free blows (`free_blow.rs`): the end of a melee attack may bring a
//! cleave (it killed) or the target's riposte (its Parry made a blow miss), and a step away from
//! beside an opportunist its blow; [`World::free_blow`] decides each.
//!
//! The feint (`world/skills/feint.rs`, [`World::feint_rider`]): once the blows of a melee attack
//! action are done, an attacker trained in Bluff feints at its target, free, once per action.

use super::blow::Made;
use super::melee::MeleeBlow;
use crate::action::{AttackKind, Event};
use crate::combat::{self, Blow, Category, Profile, Strike, Target};
use crate::content::{
    Build, Content, CreatureDef, CreatureId, DamageTypeId, ObjectDef, ObjectId, SpellData,
    StatusId, Trait, TrapId, WeaponSkillId,
};
use crate::damage::{self, Damage, Protection, Resistances};
use crate::dice::Dice;
use crate::lang::{Arg, Modifier, Msg, Phrase, Word};
use crate::msg;
use crate::object::{self, Stack};
use crate::rng::draw;
use crate::skills::Use;
use crate::talent::TalentMods;
use crate::time::GameTime;
use crate::world::creatures::split::Split;
use crate::world::turn::phrase::something;
use crate::world::{Actor, ActorId, AttackSkills, World, WorldState};
use serde::{Deserialize, Serialize};

/// How the player's run ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Death {
    /// The turn it happened in.
    pub turn: u64,
    pub time: GameTime,
    /// Where: the level's name as the game says it (`PerceptionView::level_name`).
    pub place: Arg,
    /// What killed them, if they saw it: a creature type. `None`: something unseen, a status,
    /// or no creature at all (see `cause`).
    pub by: Option<CreatureId>,
    /// The status effect that killed them, if one did (they bled to death).
    pub of: Option<StatusId>,
    /// What killed them when it was neither a creature's attack nor a status effect: starving,
    /// or choking on a meal, or a trap.
    pub cause: Option<Cause>,
}

/// A death that was neither a creature's doing nor a status effect's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// They starved to death.
    Starvation,
    /// They choked to death on this, overeating.
    Choked(ObjectId),
    /// They drowned in deep water (`world/levels/swim.rs`).
    Drowned,
    /// A trap of this kind killed them.
    Trap(TrapId),
    /// The spell of a scroll of this kind they read caught them.
    Scroll(ObjectId),
    /// The splash of a flask of this kind they threw caught them.
    Flask(ObjectId),
    /// Fire on the ground burned them (`world/levels/fire.rs`): a burning web, grass, a tree.
    Fire,
    /// A spell of their own caught them.
    Spell(crate::content::SpellId),
    /// A spell of their own they miscast tore through them.
    Miscast(crate::content::SpellId),
    /// An old altar they prayed at struck them down.
    Altar,
    /// A teleport set them down on another, or another on them (`world/magic/teleport.rs`).
    Teleport,
    /// The thirteenth profane gift they received took them (`world/character/profane_taken.rs`).
    Profane,
    /// Healing magic wounded them (Inside out, `world/health/magic_heal.rs`).
    Healing,
    /// They paid an oath in blood, and it took the last of it (the Oath's power,
    /// `world/classes/oath_paid.rs`).
    Oath,
}

impl Cause {
    /// How the death screen says it, a `health.epitaph_*` line: "Starved to death", "Choked to
    /// death on a ration", "Killed by a fireball trap", "Killed by their own scroll of fireball".
    pub fn epitaph(self, content: &Content) -> Msg {
        let object = |o: ObjectId| Phrase::id(format!("object:{}", content.object(o).id));
        let spell = |id: crate::content::SpellId| content.spell_of(id);
        match self {
            Cause::Starvation => msg::health::EPITAPH_STARVATION.into(),
            Cause::Fire => msg::health::EPITAPH_FIRE.into(),
            Cause::Choked(o) => Msg::new(msg::health::EPITAPH_CHOKED).role("what", object(o)),
            Cause::Drowned => msg::health::EPITAPH_DROWNED.into(),
            Cause::Trap(t) => {
                Msg::new(msg::health::EPITAPH_TRAP).role("trap", content.trap_phrase(t))
            }
            Cause::Scroll(o) | Cause::Flask(o) => {
                Msg::new(msg::health::EPITAPH_OWN).role("what", object(o))
            }
            Cause::Spell(id) => {
                let noun =
                    spell(id).map_or(Phrase::id("word:spell"), |s| content.spell_noun_phrase(s));
                Msg::new(msg::health::EPITAPH_OWN_SPELL).role("noun", noun)
            }
            Cause::Miscast(id) => {
                let name = match spell(id) {
                    Some(s) => Phrase::id(format!("spell:{}", s.id)),
                    None => Phrase::id("word:spell"),
                };
                Msg::new(msg::health::EPITAPH_MISCAST).role("spell", name)
            }
            Cause::Altar => msg::health::EPITAPH_ALTAR.into(),
            Cause::Healing => msg::health::EPITAPH_HEALING.into(),
            Cause::Teleport => msg::health::EPITAPH_TELEPORT.into(),
            Cause::Profane => msg::health::EPITAPH_PROFANE.into(),
            Cause::Oath => msg::health::EPITAPH_OATH.into(),
        }
    }

    /// What the player is told as it happens: "You starve to death...". A trap's victim dies
    /// like any other ("You die...").
    pub fn message(self, world: &World) -> Msg {
        match self {
            Cause::Starvation => msg::health::STARVE.into(),
            Cause::Choked(o) => {
                let what = Phrase::id(format!("object:{}", world.content().object(o).id));
                Msg::new(msg::health::CHOKE).role("what", what)
            }
            Cause::Drowned => msg::health::DROWN.into(),
            Cause::Profane => msg::health::PROFANE_TAKES_YOU.into(),
            Cause::Trap(_)
            | Cause::Scroll(_)
            | Cause::Flask(_)
            | Cause::Spell(_)
            | Cause::Miscast(_)
            | Cause::Altar
            | Cause::Healing
            | Cause::Teleport
            | Cause::Oath
            | Cause::Fire => msg::health::DIE.into(),
        }
    }
}

/// What hurt an actor, and so what a death by it is put down to ([`World::hurt`], the one way
/// hit points go down).
/// A new source of damage is a variant here, never a direct `hp -=`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Harm {
    /// Another actor's blow, shot, or kick: it killed, and a kill by the player earns them its
    /// experience.
    Actor(ActorId),
    /// A trap: no one killed, and no one earns anything.
    Trap(TrapId),
    /// The barbs of this actor's Barbed hide: not a blow, and a death of them earns no one
    /// anything.
    Barbs(ActorId),
    /// A status effect's ticks or a disease: a death is
    /// of status `of`, caused by `by` if anyone (a wound they dealt bled it to death), at the
    /// moment `when` of the time passing.
    Status {
        of: Option<StatusId>,
        by: Option<ActorId>,
        when: GameTime,
    },
    /// Starving at the moment `when`.
    Starving(GameTime),
    /// A place (an old altar's fire, its bolt from above): no one
    /// killed, and no one earns anything.
    Place,
    /// Deep water (`world/levels/swim.rs`): no one killed, and no one earns anything.
    Drowning,
    /// Fire on the ground (`world/levels/fire.rs`): no one killed, and no one earns anything.
    Fire,
    /// Healing magic turned on the one it heals (Inside out): no one killed, and no one earns
    /// anything.
    Healing,
    /// What never kills: it leaves the last hit point (the plunge into freezing water; a disease
    /// that does not kill; a protected miscast).
    Spared,
    /// Blood magic's price, paid by the actor itself: not a wound, so no pain or shield soaks it
    /// (a shield would turn Lay on hands' overheal into mana without end). Refused before it
    /// could take the last hit point, so its death arm is only the plain one.
    Price,
}

/// What an attack is made with, in words: what it is called (a phrase: the weapon's object, a
/// natural attack's "bite", "fist", "arrow", "small shield", "kick"), what it does to its target
/// ("hits", "bites", "shoots", "bashes", "kicks"), and what the player does with it ("hit",
/// "bash", "kick").
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::world) struct Words {
    noun: Phrase,
    /// What it does, and the same in the player's person: text, or a damage type's line of data
    /// (`damage_type:<id>.verb`, `.you`; `content/data_word.rs`).
    verb: Arg,
    you: Arg,
    /// The noun is a plural ("flames", "shards"): what it does is said in the plural verb
    /// ("The flames burn the goblin.", "Your shards glance off its hide.").
    plural: bool,
}

impl Words {
    /// What hits (an arrow, a fireball) and what it does, a verb set in code ("hits", "burns");
    /// what the player does with it follows ("hit", "burn").
    pub(in crate::world) fn new(noun: Phrase, verb: Verb, content: &Content) -> Self {
        Self::said(noun, verb.args(), content)
    }

    /// What hits and what a blow of damage kind `kind` does ("burns", "burn"), by the kind's
    /// lines of data.
    pub(in crate::world) fn of_kind(noun: Phrase, kind: DamageTypeId, content: &Content) -> Self {
        Self {
            plural: plural(&noun, content),
            noun,
            verb: content.damage_verb(Some(kind), false),
            you: content.damage_verb(Some(kind), true),
        }
    }

    /// What hits and what it does, by lines of data (`content/data_word.rs`): `verb` and the
    /// same in the player's person, `you`.
    pub(in crate::world) fn said(noun: Phrase, (verb, you): (Arg, Arg), content: &Content) -> Self {
        Self {
            plural: plural(&noun, content),
            noun,
            verb,
            you,
        }
    }

    /// A spell's blows: its look's noun and verb (`spell_noun:<id>`, `spell:<id>.cast.verb`).
    pub(in crate::world) fn of_spell(def: &SpellData, content: &Content) -> Self {
        let verbs = (
            content.spell_verb(def, false),
            content.spell_verb(def, true),
        );
        Self::said(content.spell_noun_phrase(def), verbs, content)
    }

    /// What hits and what a blow of damage kind `kind` does, else ("burns", "burn").
    pub(in crate::world) fn of_kind_or_burns(
        noun: Phrase,
        kind: Option<DamageTypeId>,
        content: &Content,
    ) -> Self {
        match kind {
            Some(kind) => Self::of_kind(noun, kind, content),
            None => Self::new(noun, Verb::Burns, content),
        }
    }

    /// Creature type `def`'s natural attack `n` (from 0, in the order struck): its name and
    /// its verb's lines of data.
    /// Attacks alike in name and verb (two claws) say the first's line, so their blows fold.
    pub(in crate::world) fn natural(def: &CreatureDef, n: usize, content: &Content) -> Self {
        let Some(attack) = def.natural_attacks().nth(n) else {
            return Self::named("fist", Verb::Hits, content);
        };
        let n = (def.natural_attacks())
            .position(|a| a.name == attack.name && a.verb == attack.verb)
            .unwrap_or(n);
        let verbs = (
            content.attack_verb(def, n, false),
            content.attack_verb(def, n, true),
        );
        Self::said(content.attack_name_phrase(def, n), verbs, content)
    }

    /// Words for a noun core names ("fist", "kick", "shot"): a fixed `word:<noun>` ([`word`]).
    pub(in crate::world) fn named(noun: &'static str, verb: Verb, content: &Content) -> Self {
        Self::new(word(noun), verb, content)
    }

    #[cfg(test)]
    pub(super) fn test(noun: &str, verb: &str) -> Self {
        Self {
            // lang: test
            noun: Phrase::id(format!("word:{noun}")),
            // lang: test
            verb: Arg::text(verb),
            // lang: test
            you: Arg::text(crate::content::data_word::second_person(verb)),
            plural: crate::text::is_plural(noun),
        }
    }

    /// What it is called.
    pub(in crate::world) fn noun(&self) -> &Phrase {
        &self.noun
    }

    /// A kick: "You kick the giant rat.", "The giant rat dodges your kick."
    pub(super) fn kick(content: &Content) -> Self {
        Self::named("kick", Verb::Kicks, content)
    }

    /// What a weapon's blow does: the weapon's own `verb` ("cleaves"),
    /// else the verb of `damage`, the kind it did ("slashes", "slash"), else "hits".
    fn blow(weapon: &ObjectDef, damage: Option<DamageTypeId>, content: &Content) -> Self {
        let noun = object_phrase(weapon);
        let verbs = (content.weapon_verb(weapon, false)).zip(content.weapon_verb(weapon, true));
        match (verbs, damage) {
            (Some(verbs), _) => Self::said(noun, verbs, content),
            (None, Some(kind)) => Self::of_kind(noun, kind, content),
            (None, None) => Self::new(noun, Verb::Hits, content),
        }
    }

    /// What `actor` attacks with, by `kind`; a shot or a throw is made `with` its missile, a
    /// bash with a shield, an off-hand blow with the off hand's weapon; `damage` is the kind of
    /// damage the blow did, which a weapon's blow is said with.
    pub(in crate::world) fn of(
        actor: &Actor,
        kind: AttackKind,
        with: Option<ObjectId>,
        damage: Option<DamageTypeId>,
        content: &Content,
    ) -> Self {
        let object =
            |o: ObjectId, verb: Verb| Self::new(object_phrase(content.object(o)), verb, content);
        let named = |noun: &'static str, verb: Verb| Self::named(noun, verb, content);
        match kind {
            AttackKind::Melee if let Some(with) = with => match content.object(with) {
                shield if shield.bash.is_some() => object(with, Verb::Bashes),
                weapon => Self::blow(weapon, damage, content),
            },
            AttackKind::Melee => match actor.weapon(content) {
                Some((weapon, _)) => Self::blow(content.object(weapon), damage, content),
                None => Self::natural(content.creature(actor.creature), 0, content),
            },
            AttackKind::Ranged => match with.or_else(|| actor.ammunition(content)) {
                Some(ammo) => object(ammo, Verb::Shoots),
                None => named("shot", Verb::Shoots),
            },
            AttackKind::Thrown => match with {
                Some(thrown) => object(thrown, Verb::Hits),
                None => named("throw", Verb::Hits),
            },
            AttackKind::Spell => named("spell", Verb::CastsASpellAt),
        }
    }
}

/// An object type as a phrase: `object:<id>`.
fn object_phrase(def: &ObjectDef) -> Phrase {
    Phrase::id(format!("object:{}", def.id))
}

/// Whether `actor` leaves nothing where it dies, no corpse and no pile (`World::creature_dies`):
/// a summoned ally, or one risen from a corpse, berserk too (`corpse_spell.rs`). Such a thief
/// never steals (`snatch.rs`), or what it took would go with it.
pub(in crate::world) fn leaves_nothing(actor: &Actor) -> bool {
    actor.rare().risen.is_some()
        || (actor.rare().ally.as_ref())
            .is_some_and(|a| matches!(a.source, crate::world::AllySource::Summoned { .. }))
}

/// A creature type as the player sees one, as a phrase: `creature:<id>` ("the kobold").
pub(in crate::world) fn creature(def: &CreatureDef) -> Phrase {
    Phrase::id(format!("creature:{}", def.id))
}

/// A word core names (`word:hexed`), as a phrase: a fixed lexicon id, which a translation's
/// lexicon gives its own word (`docs/dev/localization.md` "Language-neutral text").
pub(in crate::world) fn word(text: &'static str) -> Phrase {
    // lang: label a fixed id, `word:` and a word core names
    Phrase::id(format!("word:{text}"))
}

/// A blow's verb set in code, with the same in the player's person: `combat.verb_*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Verb {
    Bashes,
    Burns,
    CastsASpellAt,
    Hits,
    Kicks,
    Shoots,
}

impl Verb {
    /// The verb and the same in the player's person ("hits", "hit").
    pub(in crate::world) fn args(self) -> (Arg, Arg) {
        let (verb, you) = match self {
            Verb::Bashes => (msg::combat::VERB_BASHES, msg::combat::VERB_BASH),
            Verb::Burns => (msg::combat::VERB_BURNS, msg::combat::VERB_BURN),
            Verb::CastsASpellAt => (
                msg::combat::VERB_CASTS_A_SPELL_AT,
                msg::combat::VERB_CAST_A_SPELL_AT,
            ),
            Verb::Hits => (msg::combat::VERB_HITS, msg::combat::VERB_HIT),
            Verb::Kicks => (msg::combat::VERB_KICKS, msg::combat::VERB_KICK),
            Verb::Shoots => (msg::combat::VERB_SHOOTS, msg::combat::VERB_SHOOT),
        };
        (Arg::from(verb), Arg::from(you))
    }
}

/// Whether `noun` is a plural noun ("flames"), as English's lexicon says; a literal name is one
/// thing.
fn plural(noun: &Phrase, content: &Content) -> bool {
    match &noun.head {
        Word::Id(id) => content.lexicon().word(id).is_some_and(|w| w.many),
        _ => false,
    }
}

/// One end of an attack as the player perceives it, by its phrase ([`World::phrase_of`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::world) enum End {
    /// The player ([`World::you`]).
    You(Phrase),
    /// A creature the player sees, by its type: "the kobold".
    Seen(Phrase),
    /// One of the player's own allies they see: "your wolf" (`docs/dev/creatures.md`).
    Yours(Phrase),
    /// The player's companion, seen, by its name: "Snel" (`companion.rs`).
    Named(Phrase),
    /// Something the player does not see.
    Unseen,
    /// A trap's missile, blades, or blast, by what hits ("arrow", "fireball"): it attacks by
    /// itself.
    Trap(Phrase),
}

impl End {
    /// Who it is, as a line names them: "something" for what the player does not see.
    pub(in crate::world) fn phrase(&self) -> Phrase {
        match self {
            End::You(p) | End::Seen(p) | End::Yours(p) | End::Named(p) | End::Trap(p) => p.clone(),
            End::Unseen => something(),
        }
    }

    pub(in crate::world) fn is_unseen(&self) -> bool {
        matches!(self, End::Unseen)
    }

    /// A creature the player sees, with how the blow found it ("sleeping", "staggered";
    /// `surprise.rs`) before its name.
    pub(in crate::world) fn caught(self, word: Option<Word>) -> Self {
        match (self, word) {
            (End::Seen(p), Some(w)) => End::Seen(p.with(Modifier::Adjective(w))),
            (end, _) => end,
        }
    }
}

/// What a target's armour is called in the messages of the blows it turns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::world) struct Guard {
    /// Its natural armour, for a blow that missed because of it: "shell".
    pub(super) hide: Option<Phrase>,
    /// What took all of a blow its Protection soaked: the piece it wears with the most
    /// Protection, else its natural armour ([`Actor::soaked_by_phrase`]).
    pub(super) soak: Option<Phrase>,
}

impl Guard {
    /// The guard of `target` (alive, or fallen this action), if it is known, in `state` (the
    /// player's race may give them a hide).
    pub(in crate::world) fn of(
        target: Option<&Actor>,
        content: &Content,
        state: &WorldState,
    ) -> Self {
        let Some(target) = target else {
            return Self::default();
        };
        let race = state.race_of(content, target);
        Self {
            hide: target.hide_phrase(content, race),
            soak: target.soaked_by_phrase(content, race),
        }
    }
}

/// The message for an attack: by `attacker` on `target`, made with `words`, and what came of it
/// (`None`: an intent only, a spell or a shot with no missile weapon). `guard` names the
/// target's armour, for a blow it turned or soaked. Why an attack missed, and what a blow
/// soaked to nothing glanced off, is said only when the player saw both ends; `None` if they
/// saw neither and were not the target.
pub(in crate::world) fn attack_message(
    attacker: &End,
    target: &End,
    words: &Words,
    kind: AttackKind,
    strike: Option<Strike>,
    guard: &Guard,
) -> Option<Msg> {
    if attacker.is_unseen() && target.is_unseen() {
        return None;
    }
    let (a, t) = (attacker.phrase(), target.phrase());
    let ends = |id| {
        Msg::new(id)
            .role("actor", a.clone())
            .role("target", t.clone())
    };
    let Some(strike) = strike else {
        return Some(ends(match kind {
            AttackKind::Melee => msg::combat::ATTACKS,
            AttackKind::Ranged => msg::combat::SHOOTS_AT,
            AttackKind::Thrown => msg::combat::THROWS_AT,
            AttackKind::Spell => msg::combat::CASTS_AT,
        }));
    };
    // Whose it is: the attacker's, but a trap's own missile or blast is just "the" one.
    let weapon = match attacker {
        End::Trap(_) => words.noun.clone(),
        _ => words.noun.clone().owned_by(a.clone()),
    };
    let struck = |id| {
        Msg::new(id)
            .role("weapon", weapon.clone())
            .role("target", t.clone())
    };
    let off = |armour: Option<&Phrase>, or: Phrase| {
        let armour = armour.cloned().unwrap_or(or);
        struck(msg::combat::GLANCES_OFF).role("armour", armour)
    };
    let both_seen = !attacker.is_unseen() && !target.is_unseen();
    // A plural subject takes the plural verb: a trap's, which is its noun.
    let hit = match (attacker, kind) {
        (End::You(_), AttackKind::Ranged) => Arg::from(msg::combat::VERB_SHOOT),
        (End::You(_), _) => words.you.clone(),
        (End::Trap(_), _) if words.plural => words.you.clone(),
        _ => words.verb.clone(),
    };
    let msg = match strike {
        Strike::Hit { critical } => ends(if critical {
            msg::combat::HIT_HARD
        } else {
            msg::combat::HIT
        })
        .role("verb", hit.clone()),
        Strike::Soaked if both_seen => off(guard.soak.as_ref(), word("armour")),
        Strike::Resisted if both_seen => struck(msg::combat::DOES_NO_HARM),
        Strike::Soaked | Strike::Resisted => ends(msg::combat::HIT_NO_HARM).role("verb", hit),
        Strike::Missed { by } => match by.filter(|_| both_seen) {
            None => ends(msg::combat::MISSES),
            Some(Category::Dexterity | Category::Dodge) => struck(msg::combat::DODGES),
            Some(Category::Armour) => off(None, word("armour")),
            Some(Category::Shield) => struck(msg::combat::BLOCKS),
            Some(Category::Parry) => struck(msg::combat::PARRIES),
            Some(Category::Natural) => off(guard.hide.as_ref(), word("hide")),
            Some(Category::Deflection) => struck(msg::combat::TURNED_ASIDE),
            Some(Category::Wall) => struck(msg::combat::STRIKES_WALL),
        },
    };
    Some(msg)
}

/// The message for a death the player saw: "The giant rat dies." (a creature's by the verb of its
/// type, `dies`: "The animated chair splinters."), or the player's own.
pub(in crate::world) fn death_message(who: &End, dies: impl Into<Arg>) -> Msg {
    match who {
        End::You(_) => msg::combat::YOU_DIE.into(),
        End::Unseen | End::Trap(_) => msg::combat::SOMETHING_DIES.into(),
        seen => Msg::new(msg::combat::DIES)
            .role("who", seen.phrase())
            .role("verb", dies),
    }
}

/// What the player reads when a spell's shove drives `who` back (`spell_type.rs`).
pub(in crate::world) fn driven_message(who: &End) -> Msg {
    let who = match who {
        End::Trap(_) => something(),
        end => end.phrase(),
    };
    Msg::new(msg::combat::DRIVEN_BACK).role("who", who)
}

impl World {
    /// How the player's run ended, once it has: no action is taken after that.
    pub fn death(&self) -> Option<&Death> {
        self.state.death.as_ref()
    }

    /// An actor alive, or one that died during the current action (for the words of what it
    /// did before it died).
    pub(in crate::world) fn actor_or_fallen(&self, id: ActorId) -> Option<&Actor> {
        (self.state.actors.get(&id)).or_else(|| self.action.fallen.iter().find(|a| a.id == id))
    }

    /// Actor `id` (alive, or fallen this action) as the fight's lines name it, `seen` or not
    /// ([`World::phrase_of`]).
    pub(in crate::world) fn end_of(&self, id: ActorId, seen: bool) -> End {
        let player = self.state.player;
        match self.actor_or_fallen(id) {
            _ if id == player => End::You(self.you()),
            Some(a) if seen && a.master() == Some(player) => match a.kept() {
                Some(_) => End::Named(self.phrase_of(id)),
                None => End::Yours(self.phrase_of(id)),
            },
            Some(_) if seen => End::Seen(self.phrase_of(id)),
            _ => End::Unseen,
        }
    }

    /// The Defence of actor `id`, its burden capping its Dexterity, and the
    /// wall around an incorporeal creature inside one adding its Wall bonus
    /// (`incorporeal.rs`), and averted eyes halving the player's Dodge (`avert.rs`).
    pub(crate) fn defence_of(&self, id: ActorId) -> combat::Defence {
        let actor = &self.state.actors[&id];
        let defence = actor.defence(
            &self.content,
            self.state.load(&self.content, actor).penalty(),
            self.state.race_of(&self.content, actor),
        );
        // Supple in Wood's season (`flavour.rs`).
        let defence = defence.plus(Category::Dodge, self.in_season(id, "supple"));
        self.averted_defence(id, self.wall_defence(id, defence))
    }

    /// The Protection of actor `id`: what it wears and its hide soak off
    /// every physical hit, by kind; none for one that is gone.
    pub(crate) fn protection_of(&self, id: ActorId) -> Protection {
        (self.state.actors.get(&id)).map_or_else(
            || Protection::plain(0),
            |a| {
                let race = self.state.race_of(&self.content, a);
                // Stone hide in Earth's season (`flavour.rs`).
                let more = self.ally_protection(id) + self.in_season(id, "stone_hide");
                a.protection_plus(&self.content, race, more)
            },
        )
    }

    /// What actor `id` resists: its creature type's, the player's
    /// race's, what it wears and wields, and its talents' (Elemental ward); nothing for one that
    /// is gone.
    pub(crate) fn resistances_of(&self, id: ActorId) -> Resistances {
        (self.state.actors.get(&id)).map_or_else(Resistances::default, |a| {
            a.resistances(&self.content, self.state.race_of(&self.content, a))
        })
    }

    /// The side of actor `id` a blow strikes: its Defence, Protection, and resistances, and how
    /// much less the critical and sneak multipliers are against it for having no vitals
    /// (`Content::vitals_less`).
    pub(crate) fn target_of(&self, id: ActorId) -> Target {
        Target {
            defence: self.defence_of(id),
            protection: self.protection_of(id),
            resistances: self.resistances_of(id),
            vitals_less: (self.content).vitals_less(self.has_trait(id, Trait::NoVitals)),
        }
    }

    /// The side of actor `id` an attack strikes, a `missile` (a shot, a throw, a trap's) or
    /// not: Dodge missiles adds its Dodge against missiles, and Parry
    /// counts against blows only, but for one with Measure (a weapon ability).
    pub(crate) fn target_against(&self, id: ActorId, missile: bool) -> Target {
        self.target_shot(id, missile, false)
    }

    /// [`World::target_against`], for a shot from beside it if `close`: within a blade's reach,
    /// its Parry counts too.
    pub(super) fn target_shot(&self, id: ActorId, missile: bool, close: bool) -> Target {
        let mut target = self.target_of(id);
        let deflects = (self.state.actors.get(&id))
            .map_or(0, |a| a.talent_mods(&self.content).defence.missile_dodge);
        if missile && deflects != 0 {
            target.defence = target.defence.plus(Category::Dodge, deflects);
        }
        // A blade parries blows and a shot from beside it, not missiles, but for one that has
        // learned the distance (Measure, a weapon ability: `weapon_ability.rs`).
        let parry = target.defence.bonus(Category::Parry);
        let measured = (self.state.actors.get(&id))
            .is_some_and(|a| parry > 0 && self.ability_switches(a).parry_missiles);
        if missile && parry > 0 && !measured && !close {
            target.defence = target.defence.plus(Category::Parry, -parry);
        }
        target
    }

    /// What actor `id` takes of `damage` that is no blow (a blast, a bolt, a fall, the plunge
    /// into freezing water): the amount less what it resists of the kind
    /// ([`damage::resist`]); untyped harm in full.
    pub(crate) fn resisted(&self, id: ActorId, damage: Damage) -> i32 {
        let percent = self.resistances_of(id).get(damage.kind);
        damage::resist(damage.amount, percent)
    }

    /// A missile `with` loosed by `attacker` reaches actor `target`, attacking it with `profile`
    /// (a shot or a throw, `kind`): the event and the damage, which may kill; no noise (the
    /// missile made it as it was loosed).
    pub(super) fn missile_hits(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        (kind, with): (AttackKind, ObjectId),
        profile: Profile,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let skills = self.skills_of(attacker, kind, Some(with));
        let made = Made {
            kind,
            with: Some(with),
            hand: None,
            natural: None,
            skills,
        };
        let blow = self.resolve(attacker, target, made, profile, false, events);
        // A unique launcher's Mark: what its arrow hit is marked (`mark.rs`).
        self.mark_struck((attacker, target), kind, blow, events);
        blow
    }

    /// The weapon skill and fighting style actor `id`'s attack of `kind` made `with` a missile,
    /// a shield, or the off hand's weapon (or not) draws on ([`Actor::attack_skills`]).
    pub(in crate::world) fn skills_of(
        &self,
        id: ActorId,
        kind: AttackKind,
        with: Option<ObjectId>,
    ) -> AttackSkills {
        (self.state.actors.get(&id))
            .map(|a| a.attack_skills(&self.content, kind, with))
            .unwrap_or_default()
    }

    /// The level of actor `id` as weapon marks weigh it: a
    /// creature's type's, the player's own.
    pub(in crate::world) fn level_of(&self, id: ActorId) -> u32 {
        if id == self.state.player {
            return u32::from(self.player_level());
        }
        let creature = self.actor_or_fallen(id).map(|a| a.creature);
        creature.map_or(1, |c| u32::from(self.content.creature(c).level))
    }

    /// The player used weapon skill `skill` against an opponent of `level`: a `success` (a hit,
    /// a blow blocked) or not. It earns its marks ([`crate::content::MarkRules`],
    /// [`World::mark_weapon`]), counted at the skill's `worth`. Nothing is said.
    pub(in crate::world) fn practise(&mut self, skill: WeaponSkillId, success: bool, level: u32) {
        self.practise_at(skill, success, level, 100);
    }

    /// [`World::practise`] for `percent` of the marks (a target dummy's, `dummy.rs`).
    pub(in crate::world) fn practise_at(
        &mut self,
        skill: WeaponSkillId,
        success: bool,
        level: u32,
        percent: u32,
    ) {
        let content = self.content.clone();
        let table = content.weapon_skills();
        let Some(rules) = table.marks() else {
            return;
        };
        let me = self.player_mut();
        let value = me.weapon_skills.value(skill);
        let marks = rules.earned(success, level, value);
        let marks = (marks * percent + 50) / 100;
        // The stance: aggressive and frenzy ×1.25.
        let marks = content.stance_def(me.fought_as(&content)).marks(marks);
        let marks = self.worth_marks(skill, marks);
        if marks > 0 {
            self.mark_weapon(skill, marks);
        }
    }

    /// The news of the player's weapon skill `risen` (a step gained), and of the weapon abilities
    /// the values teach that the player did not know `before`: "You feel more skilled with long
    /// blades. You have learned the deep cut."
    pub(in crate::world) fn ranks_news(
        &mut self,
        risen: WeaponSkillId,
        before: &[(WeaponSkillId, crate::content::WeaponAbilityId)],
    ) {
        let content = self.content.clone();
        let how = content.weapon_skill_how(risen);
        let risen_line = Msg::new(msg::combat::SKILL_RISEN).role("how", how);
        let mut lines: Vec<Arg> = vec![risen_line.clone().into()];
        lines.extend(self.learned(before).into_iter().map(Arg::from));
        // Said as one line (`docs/dev/localization.md` "Nested messages").
        let said = match lines.len() {
            1 => risen_line,
            _ => Msg::new(msg::world::LINES).role("lines", Arg::List(lines)),
        };
        self.action.news.push(said);
    }

    /// Actor `id` loses `damage` hit points to `harm`, the one way hit points go down (blows,
    /// traps, status effects, diseases, starving, the plunge through the ice, blood magic); at 0 it dies of
    /// it, unless the harm spares the last hit point. Returns whether it died.
    pub(in crate::world) fn hurt(
        &mut self,
        id: ActorId,
        damage: i32,
        harm: Harm,
        events: &mut Vec<Event>,
    ) -> bool {
        // A target dummy, or a deathless creature, takes every blow and loses nothing.
        if self.deathless(id) {
            return false;
        }
        // Any harm finds a disguised mimic out (`mimic.rs`).
        if self.disguised(id) {
            self.reveal_mimic(id, crate::world::creatures::mimic::Reveal::Struck, events);
        }
        // Talents (Immune to pain): a hit does less after the soak, never
        // below 1; what is not a hit (a status, starving) is not eased.
        let damage = match harm {
            Harm::Actor(_) | Harm::Trap(_) | Harm::Place if damage > 1 => {
                let pain = (self.state.actors.get(&id))
                    .map_or(0, |a| a.talent_mods(&self.content).defence.pain);
                (damage - pain).max(1)
            }
            _ => damage,
        };
        let damage = self.harm_scaled(id, damage, harm);
        // A shield takes what it can first (`health/shield.rs`); a blow it takes whole costs no
        // hit points, but wakes a sleeper.
        let left = match harm {
            Harm::Price => damage,
            _ => self.shield_takes(id, damage),
        };
        if left < damage && left <= 0 {
            self.wake(id);
            return false;
        }
        let damage = left;
        if matches!(harm, Harm::Actor(_)) && self.holds_on(id, damage, events) {
            return false;
        }
        // What a unique weapon keeps of it (`tally.rs`).
        if let Harm::Actor(by) = harm {
            self.tally_harm(id, by, damage);
        }
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return false;
        };
        if harm == Harm::Spared {
            actor.hp = (actor.hp - damage).max(actor.hp.min(1));
            self.wake(id);
            return false;
        }
        actor.hp -= damage;
        if actor.hp > 0 {
            // Near death, the rage of a Wakes power it wears wakes (`wakes.rs`).
            self.rage_wakes(id, events);
            // A big hit by another may set a rage loose (`classes/rage.rs`).
            if let Harm::Actor(by) = harm {
                self.rage_provoked(id, damage, by, events);
            }
            // A blow, or any harm, wakes a sleeper (`den.rs`).
            self.wake(id);
            return false;
        }
        if self.undo_death(id, harm, events) {
            return false;
        }
        match harm {
            Harm::Spared => {}
            Harm::Actor(by) => self.dies(id, Some(by), None, self.state.time, events),
            Harm::Status { of, by, when } => self.dies(id, by, of, when, events),
            Harm::Starving(when) if id == self.state.player => {
                self.die_of(Cause::Starvation, when);
            }
            Harm::Starving(when) => self.dies(id, None, None, when, events),
            Harm::Barbs(_) | Harm::Price => self.dies(id, None, None, self.state.time, events),
            Harm::Drowning if id == self.state.player => {
                self.die_of(Cause::Drowned, self.state.time);
            }
            Harm::Drowning => self.dies(id, None, None, self.state.time, events),
            // No creature and no status: the place is what killed them, and earns no one anything.
            Harm::Place | Harm::Fire | Harm::Healing | Harm::Trap(_) => {
                self.dies(id, None, None, self.state.time, events);
                if id == self.state.player {
                    self.died_undealt(match harm {
                        Harm::Trap(trap) => Cause::Trap(trap),
                        Harm::Fire => Cause::Fire,
                        Harm::Healing => Cause::Healing,
                        _ => Cause::Altar,
                    });
                }
            }
        }
        true
    }

    /// `damage` of `harm` to actor `id` as its own talents and its dealer's scale it (Glass saint),
    /// but blood magic's price.
    fn harm_scaled(&self, id: ActorId, damage: i32, harm: Harm) -> i32 {
        let dealer = match harm {
            Harm::Price => return damage,
            Harm::Actor(by) | Harm::Barbs(by) => Some(by),
            Harm::Status { by, .. } => by,
            _ => None,
        };
        let mods = |id| Some(self.state.actors.get(&id)?.talent_mods(&self.content));
        let dealt = (dealer.and_then(mods)).map_or(0, |m| m.offence.harm_dealt_percent);
        let taken = mods(id).map_or(0, |m| m.defence.harm_taken_percent);
        [dealt, taken]
            .into_iter()
            .filter(|&p| p != 0)
            .fold(damage, |damage, percent| {
                let scaled = TalentMods::scaled(u64::try_from(damage).unwrap_or(0), percent);
                i32::try_from(scaled).unwrap_or(i32::MAX)
            })
    }

    /// Undoes the death `harm` brings actor `id`, before any of it, by the first that can, spending
    /// it: a Restore power near it (`restore.rs`), else the player's once in a life, Rise from the
    /// ashes and the reprieves, but never from starving, else Death's debtor. Whether it lives.
    pub(in crate::world) fn undo_death(
        &mut self,
        id: ActorId,
        harm: Harm,
        events: &mut Vec<Event>,
    ) -> bool {
        self.try_restore(id, events)
            || (id == self.state.player
                && ((!matches!(harm, Harm::Starving(_))
                    && (self.rise_from_ashes(events) || self.reprieve(events)))
                    || self.rise_indebted(events)))
    }

    /// The player, if dead by no one else's hand (a trap, a fire, what they themselves cast, read,
    /// or broke), died of `cause`. A death another dealt meanwhile (the burst of a creature it
    /// killed) stays that one's.
    pub(in crate::world) fn died_undealt(&mut self, cause: Cause) {
        if let Some(death) = &mut self.state.death
            && death.by.is_none()
        {
            death.cause = Some(cause);
        }
    }

    /// Actor `id` dies at moment `when`: killed by actor `by` (if anyone), of status `of` (if
    /// one did it). A creature leaves the world; the player's run ends. A creature killed by the
    /// player earns them its experience, and so does one that dies of a
    /// status effect the player caused (`by`: a wound they dealt bleeds it to death).
    pub(in crate::world) fn dies(
        &mut self,
        id: ActorId,
        by: Option<ActorId>,
        of: Option<StatusId>,
        when: GameTime,
        events: &mut Vec<Event>,
    ) {
        if self.deathless(id) {
            return;
        }
        // What it is, under any form: a sheeped kobold's kill is a kobold's (`health/form.rs`);
        // its death throes are its body's.
        let Some((at, creature, body, level)) =
            (self.state.actors.get(&id)).map(|a| (a.pos, a.true_type(), a.creature, a.level))
        else {
            return;
        };
        let died = Event::Died { actor: id, at, of };
        self.grudges_end(id);
        if id == self.state.player {
            self.action.death = Some(died);
            // A blow's dealer, if the player saw it (settled as the turn is perceived); a status
            // names itself instead, and no one is their own killer.
            let by = (by.filter(|&b| of.is_none() && b != id))
                .and_then(|b| self.actor_or_fallen(b))
                .map(|a| a.creature);
            self.state.death = Some(Death {
                turn: self.state.turn,
                time: when,
                place: self.here_called(),
                by,
                of,
                cause: None,
            });
        } else {
            events.push(died);
            // The break lines are said with the death, before what the kill earned.
            let earned = self.action.news.len();
            // An ally's kill is its master's (`ally.rs`).
            let player = self.state.player;
            let master = by.and_then(|b| self.master_of(b)).filter(|&m| m == player);
            // What a pursuer kills the player answers for in nothing, and earns, but for an ally
            // of theirs: they could call another into its way for ever (`pursuer.rs`).
            let pursued = by.is_some_and(|b| self.has_trait(b, Trait::Pursuer));
            let prey = pursued && self.master_of(id) != Some(player);
            // A death the player sees, by any other hand, is theirs in full by a Credit power
            // (`credit.rs`).
            let glory = by != Some(player) && !pursued && self.glory(at, &level);
            let credited = by == Some(player) || master.is_some() || glory || prey;
            // A kill builds the killer's resources.
            if let Some(by) = master.or(by) {
                self.gain_resource(by, Build::Kill);
            }
            if credited {
                let percent = match master {
                    Some(_) if !glory => self.ally_share(),
                    _ => 100,
                };
                // A half, or what crawled out of a corpse, pays less and counts for no quest.
                let (percent, counts) = self.offspring_share(id, percent);
                self.earn_kill_at(creature, percent);
                // One that followed the player counts where it came from (`stair_followers.rs`).
                let home = self.actor_or_fallen(id).and_then(|a| a.rare().home);
                // Else in the place of the cell it died on (`LevelState::record_at`).
                let level = home.map_or_else(|| self.place_at(at).to_owned(), String::from);
                if counts {
                    self.tally_kill(creature, &level);
                    if by == Some(player) {
                        self.wed_kill();
                    }
                    // An oath is kept by the player's own hand (`oath.rs`).
                    if !pursued && (master.is_none() || glory) {
                        self.oath_kill(creature);
                    }
                }
                if !pursued {
                    self.judge_kill(id);
                }
                if master.is_some() && self.trains(Use::Handle) {
                    self.train(Use::Handle);
                }
            }
            // Malison: a death under the player's hex pays them mana (`malison.rs`).
            self.hex_tithe(id);
            // What crawls out of its corpse (`split.rs`).
            let crawled = self.dies_into(id);
            // Turned to stone, it leaves a statue (`statue.rs`); an everlasting creature always
            // leaves its corpse.
            let stoned = of.is_some_and(|s| self.content.status(s).statue)
                && !self.content.kind_has(creature, Trait::Everlasting);
            // A business partner takes the stake with them (`invest.rs`).
            self.partner_dies(id);
            // A patron's open commission is off (`patron.rs`).
            self.patron_dies(id);
            // Under the player's gold touch it is coins, whatever else it would have been.
            let gold = (by.filter(|&b| b == player))
                .and_then(|b| self.state.actors.get(&b))
                .and_then(|b| b.talent_mods(&self.content).fortune.gold_touch);
            let lines = self.creature_dies(id, stoned && gold.is_none(), gold);
            self.action
                .news
                .splice(earned..earned, lines.into_iter().chain(crawled));
            // Death throes go off where it died (`creature_burst.rs`), after what crawled out.
            self.death_throes(id, (at, &level), body, events);
        }
    }

    /// Creature `id` dies: it leaves the world, and what it carried (worn and wielded things
    /// too) falls on its cell, on top of what lies there, in the order it carried them, and its
    /// corpse on top of that; `stoned`, it is a statue instead (`statue.rs`);
    /// struck dead by Soulglass, crystals take the corpse's and its stock's place (`crystal.rs`);
    /// with `gold`, coins take the place of it all ([`World::turns_to_gold`]).
    /// Returns the lines for an animated thing's components that
    /// broke as they fell, if the player saw it ([`World::break_lines`]).
    fn creature_dies(&mut self, id: ActorId, stoned: bool, gold: Option<Dice>) -> Vec<Msg> {
        let Some(mut actor) = self.state.actors.remove(&id) else {
            return Vec::new();
        };
        self.party_dies(id);
        // Dead in a form, what was melded into it falls too (`world/health/form.rs`).
        actor.unmeld_at_death(&self.content);
        // A named monster's death meets every quest after it, whoever caused it (design §8.4),
        // in whatever form it died.
        let def = self.content.creature(actor.true_type());
        if def.unique {
            let slain = def.id.clone();
            self.state.quests.slay(&slain);
            // A layer boss's death opens its lair's way down (`layer_boss.rs`).
            self.open_lair(&actor.level, &slain);
        }
        // A Pit's warden's death seals its own Pit, never the slain list (`pit.rs`).
        self.seal_pit(&actor.level, actor.true_type());
        if leaves_nothing(&actor) {
            self.action.fallen.push(actor);
            return Vec::new();
        }
        // An animated thing's body falls whole or not at all.
        let (mut dropped, broken) = self.remains(&actor);
        let mut lines: Vec<Msg> = self.break_lines(&actor.level, actor.pos, &broken);
        if gold.is_none() {
            let loot = self.loot_of(&actor);
            let content = self.content.clone();
            self.state.note_dropped(&content, &loot);
            dropped.extend(loot);
        }
        // A keeper's goods are no shop's now, wherever they fall (`goods.rs`).
        dropped.iter_mut().for_each(|s| s.set_for_sale(false));
        // Struck dead by Soulglass, its body is crystals (`crystal.rs`).
        let glass = (!stoned && gold.is_none())
            .then(|| self.crystals_left(&actor))
            .flatten();
        // Its body's crafting stock, unless it is stone or glass now (`material_drops.rs`).
        let glassed = glass.is_some();
        if let Some((crystals, line)) = glass {
            dropped.extend(crystals);
            lines.extend(line);
        } else if !stoned {
            dropped.extend(self.drops_of(&actor));
        }
        if let Some(dice) = gold {
            lines = self.turns_to_gold(&actor, dice, &mut dropped);
        }
        // An incorporeal creature dies inside a wall: what it carried falls out of it.
        actor.pos = self.drop_cell(&actor.level, actor.pos);
        // Stoned, it is a statue holding what it carried, and leaves no corpse (`statue.rs`).
        if stoned {
            self.lay_statue(&actor, &mut dropped);
        }
        if !dropped.is_empty()
            && let Some(level) = self.state.levels.get_mut(actor.level.as_str())
        {
            let mut pile = level.objects_at(actor.pos).to_vec();
            object::add_to_pile(&mut pile, &dropped, &self.content);
            level.set_pile(actor.pos, pile);
        }
        if !stoned && !glassed && gold.is_none() {
            self.leave_corpse(&actor);
            // In a cursed room the dead rise (`curse.rs`).
            lines.extend(self.curse_corpse(&actor));
        }
        // Its torch falls burning (`torch.rs`), unless that is gold too.
        if gold.is_none() {
            self.drop_torch(&actor);
        }
        // A dead shopkeeper's goods are free to take.
        self.keeper_died(id, &actor.level);
        // A dead escort fails its quest (`escort.rs`).
        lines.extend(self.escort_dies(&actor));
        // A lure quest's creature killed unbound forms anew (`lure.rs`).
        lines.extend(self.lured_dies(&actor));
        self.action.fallen.push(actor);
        lines
    }

    /// What `actor`, just killed by the player's gold touch, leaves in place of `dropped`: of it
    /// only what a quest wants ([`World::untakeable`]), and `dice` coins for each of its level, cut
    /// as a kill's experience is for a half or what crawled out of a corpse ([`Split::share`]).
    /// The line that says so, if the player saw it.
    fn turns_to_gold(&mut self, actor: &Actor, dice: Dice, dropped: &mut Vec<Stack>) -> Vec<Msg> {
        dropped.retain(|s| self.untakeable(s));
        let level = i32::from(self.content.creature(actor.true_type()).level).max(1);
        let mut rng = draw!(self, "gold_touch/{}", actor.id.0);
        let coins: i32 = (0..level).map(|_| dice.roll(&mut rng)).sum();
        let (share, _) = Split::share(actor.rare().split_from, 100);
        let coins = u32::try_from(coins * i32::from(share) / 100)
            .unwrap_or(0)
            .max(1);
        dropped.push(Stack::new(crate::wealth::currency(&self.content), coins));
        let seen =
            actor.level == self.state.current_level && self.perception.sees_actors_at(actor.pos);
        (seen.then(|| Msg::new(msg::combat::TURNS_TO_GOLD).role("who", self.called_phrase(actor))))
            .into_iter()
            .collect()
    }

    /// The player strikes `target`, which they `seen` or not, one `blow`, with its noise if
    /// `noisy` (the first blow of an attack), said at once in the words of the kind of damage it
    /// did; its events reach presentation only if they saw the target. Returns the blow.
    pub(super) fn player_strikes(
        &mut self,
        target: ActorId,
        seen: bool,
        blow: MeleeBlow,
        noisy: bool,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let player = self.state.player;
        let mut made = Vec::new();
        let MeleeBlow {
            made: struck,
            profile,
            kick,
        } = blow;
        let blow = self.resolve(player, target, struck, profile, noisy, &mut made);
        let content = self.content.clone();
        let words = if kick {
            Words::kick(&content)
        } else if let Some(n) = struck.natural {
            let body = content.creature(self.state.player().creature);
            Words::natural(body, usize::from(n), &content)
        } else {
            let damage = blow.and_then(|b| b.kind);
            Words::of(
                self.state.player(),
                AttackKind::Melee,
                struck.with,
                damage,
                &content,
            )
        };
        let target_actor = self.actor_or_fallen(target);
        let guard = Guard::of(target_actor, &content, &self.state);
        let end = self.end_of(target, seen);
        let (strike, caught) = (made.iter())
            .find_map(|e| match e {
                Event::Attacked { strike, caught, .. } => Some((*strike, *caught)),
                _ => None,
            })
            .unwrap_or_default();
        // Its own target's death (a thrust-through may kill another, `thrust.rs`).
        let died =
            (made.iter()).any(|e| matches!(e, Event::Died { actor, .. } if *actor == target));
        // How the blow found the one it struck at, in its words (`surprise.rs`).
        let struck_at = end
            .clone()
            .caught(super::surprise::caught_word(&content, caught));
        let you = End::You(self.you());
        let mut said = Vec::new();
        said.extend(attack_message(
            &you,
            &struck_at,
            &words,
            AttackKind::Melee,
            strike,
            &guard,
        ));
        if died && seen {
            let dies = (target_actor.map(|a| content.creature(a.creature).dies_arg()))
                .unwrap_or_else(|| Arg::from(msg::combat::VERB_DIES));
            said.push(death_message(&end, dies));
            self.action.told.push(target);
        }
        for text in said {
            self.say(text);
        }
        self.say_news();
        if seen {
            events.extend(made);
        }
        blow
    }
}
