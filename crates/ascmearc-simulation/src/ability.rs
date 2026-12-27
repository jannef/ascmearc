//! Abilities: what a character can do beyond the commands every run
//! has, because of who they are — racial, class, skill, weapon skill and fighting style, and
//! item abilities. Unlike ADOM, they do not get a key each: they all go into one abilities menu,
//! which lists [`PerceptionView::abilities`] grouped by [`Source`], asks for what each needs
//! ([`Ability::aim`]), and applies the [`Action`] it makes ([`Ability::action`]), so replays
//! record an ability as the action it is. An ability that has an action of its own may also be a
//! key command, unbound by default (rebindable in Controls: picking a lock).
//!
//! **This is the one registry**: a system that gives abilities adds them here, as a variant of
//! [`Ability`] with its name, source, aim, cost, and action, a line in [`Ability::every`] that
//! lists it, who has it ([`Ability::had_by`]), and what it is good for ([`Ability::purpose`]).
//! Nothing else gets a key of its own. A limit on how often an ability may be used is a **cooldown
//! status** (Winded, with `eases` and no tick) given as it is used: while it lasts the ability is
//! [`Unavailable::While`] it, and so is one whose kind of action a status `blocks`; nothing counts uses.
//!
//! **Whether it can be used now is one question with three answers** ([`Fit`]), asked of any actor
//! ([`Ability::fit`]). What the place and those about it add is asked by whoever knows them: for the
//! player their perception ([`PerceptionView::fit`]: a door to listen at, a foe beside them), which
//! never tells more than they perceive. The menu lists all but [`Fit::No`], and greys what is
//! blocked with its reason.
//!
//! **`player_only` means that no creature ever considers it**, and says why: in the data beside the
//! tags, or in [`Ability::purpose`]. Searching for the word finds every case.
//!
//! Alignment never makes an ability unavailable: a power held for a side (a talent's `side`:
//! the paladin's holy powers) is not had at all while the user leans elsewhere by the
//! sign of their alignment ([`crate::content::TalentDef::held_for`]), so it is not listed.
//!
//! [`PerceptionView::abilities`]: crate::perception::PerceptionView::abilities
//! [`PerceptionView::fit`]: crate::perception::PerceptionView::fit

use crate::action::{Action, Command};
use crate::content::{
    ActionKind, ActiveAim, ClassActive, Content, Offer, ResourceCost, ResourceId, SignActive,
    SkillDef, SpellId, StatusId, Tag, Tags, TalentActive, TalentEffect, WeaponAbilityId,
    WeaponSkillId, castable,
};
use crate::content::{SongCost, SongId};
use crate::geom::{Dir, Pos};
use crate::item_list::ItemList;
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::skills::{Effect, SkillId};
use crate::talent::{MagicEffect, StealthEffect, VigourEffect};
use crate::world::Actor;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// An ability, as the abilities menu lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    /// Throw your voice: [`Action::ThrowVoice`] at a cell the player
    /// sees. Bluff's use (#2795 §2): had by whoever is trained in a skill with
    /// the `throw_voice` benefit.
    ThrowVoice,
    /// A birth sign's active gift: [`Action::Gift`], had by whoever's
    /// sign grants its talent; unavailable while its cooldown lasts.
    Sign(SignActive),
    /// A class's active: [`Action::Use`], had by whoever's class
    /// gives it at their level; unavailable while its cooldown lasts (Rage: while raging and
    /// exhausted).
    Class(ClassActive),
    /// A caster's spell: [`Action::Cast`], had by
    /// whoever's class gives the ability that names it; unavailable without the mana it costs.
    Spell(SpellId),
    /// A skill used as an action (`kind = "action"` in `data/skills/`) that the actor is
    /// trained in, whose use is not in the game yet: listed, never available. A use, when it comes,
    /// is a variant of its own with its action, and its skill is no longer listed as this.
    Skill(SkillId),
    /// Disarm a trap the actor knows of, next to them:
    /// [`Action::Disarm`], the use of Disable device (the skill with the disarm effect, listed as
    /// this in its place). Had by whoever is trained in it; usable whenever they have it (the
    /// rules refuse, taking no time, where they know of no trap).
    Disarm,
    /// Listen at a closed door next to the actor (`world/skills/listen.rs`):
    /// [`Action::Listen`], the use of Listen (the skill with the hearing effect, listed as this
    /// in its place). Had by whoever is trained in it; listed only while a closed door is beside
    /// them (the owner; [`crate::beside`]).
    Listen,
    /// Pick the lock of a door next to the actor: [`Action::PickLock`], the
    /// use of Open lock (the skill with the pick effect, listed as this in its place). Had by
    /// whoever is trained in it; usable whenever they have it (the rules refuse, taking no time,
    /// where there is no lock).
    PickLock,
    /// Steal from someone next to you: [`Action::Steal`], the Steal
    /// skill's use. Whoever is trained in a skill with the `steal` benefit has it, in that
    /// skill's place among the skills.
    Steal,
    /// Wedge shut the closed door next to the actor (`world/skills/wedge.rs`):
    /// [`Action::Wedge`], Woodcraft's second use (the skill with the `wedge` effect). Had by
    /// whoever is trained in it; listed only while a closed door not wedged already is beside
    /// them (the owner; [`crate::beside`]).
    Wedge,
    /// Sing a song (`world/skills/song.rs`): [`Action::Sing`], a use of Music (the skill
    /// with the `song_degrees` benefit), each song of `data/rules/songs.toml` listed in its place
    /// in file order. Had by whoever is trained in it and holds the song's `least` of it, at any
    /// level and of any class (a talent only enhances a song); unavailable while it cannot be
    /// paid for (its resource or its mana) or a status blocks it (Silenced).
    Song(SongId),
    /// Tame a beast next to you (Tame; `world/allies/tame.rs`): [`Action::Tame`],
    /// Handle animal's use (the skill with the `tame` benefit, listed as this in its place while
    /// `data/companions.toml` and `data/allies.toml` exist). Had by whoever is trained in it, at
    /// any level; unavailable ([`Unavailable::HaveCompanion`]) while the player has a companion
    /// (the perception knows); otherwise the rules refuse, taking no time, without a beast there
    /// that may be tamed now.
    Tame,
    /// Threaten a foe you see (Intimidate): [`Action::Intimidate`] at
    /// its cell, the Intimidate skill's use (the skill with the `intimidate` benefit, listed as
    /// this in its place while `data/rules/intimidate.toml` exists). Had by whoever is trained in
    /// it; usable whenever they have it (the rules refuse, taking no time, without a foe there).
    Intimidate,
    /// Mark a foe you see (Mark, `world/skills/mark.rs`): [`Action::Mark`] at its cell,
    /// Survival's second use (the skill `data/rules/mark.toml` names, while the file exists).
    /// Had by whoever holds that skill at the file's `from`; usable whenever they have it (the
    /// rules refuse, taking no time, without a foe there).
    Mark,
    /// A profession: a skill with a directory
    /// of recipes (`data/recipes/<skill>/`), listed in that skill's place as "Metalcraft…". Had
    /// by whoever is trained in the skill (every recipe is its skill's); never unavailable: it
    /// opens the profession's screen ([`Aim::Recipes`]), which says why each recipe cannot be made
    /// now.
    Profession(SkillId),
    /// Break an item into its materials, anywhere (docs/dev/items.md; `world/crafting/salvage.rs`):
    /// [`Action::Salvage`], every profession's at once, listed after the skills' own uses while
    /// `data/rules/salvage.toml` exists. Everyone has it; it asks which item ([`Aim::Item`]).
    Salvage,
    /// Merchant's eye, a careful look that tells a thing the player carries for what it is, as the
    /// scroll of identify would (`world/classes/merchants_eye.rs`): [`Action::MerchantsEye`],
    /// Appraise's use. Had by whoever holds `rules/tuning.toml`'s `[merchants_eye] from` of it.
    MerchantsEye,
    /// Make do and mend, a damaged thing the player carries mended without an anvil
    /// (`world/crafting/make_do.rs`): [`Action::MakeDo`]. Had by whoever is trained in a
    /// profession; unavailable ([`Unavailable::NothingToMend`], the perception knows) with
    /// nothing damaged to mend.
    MakeDo,
    /// Field forge, an ingot set on a heap of stones beside the player: a makeshift anvil, for
    /// good (`world/crafting/field_forge.rs`): [`Action::FieldForge`], Metalcraft's.
    FieldForge,
    /// Rig a trap on a cell beside the player (`world/crafting/rig.rs`): [`Action::Rig`], the use
    /// of the rigs' skill (Disable device).
    Rig,
    /// Forage for food in the wild: [`Action::Forage`], Survival's use (the
    /// skill with the `forage` benefit, listed as this in its place, while `data/forage.toml`
    /// exists). Had by whoever is trained in it; unavailable ([`Unavailable::NotHere`]) anywhere
    /// but on land of the overworld or a local area of it.
    Forage,
    /// Treat oneself or an ally beside one (Heal): [`Action::Heal`], the Heal
    /// skill's use (the skill with the `heal` effect, listed as this in its place). Had by
    /// whoever is trained in it; unavailable while there is nothing to treat on either
    /// ([`crate::heal::treatable`]). It asks which ailment when there are several
    /// ([`Aim::Ailment`]).
    Heal,
    /// Make out a scroll without reading it (Decipher script;
    /// `world/magic/decipher.rs`): [`Action::Decipher`] on a scroll of a type not yet identified, the
    /// skill's use (the skill with the `decipher` effect, listed as this in its place while
    /// `data/rules/decipher.toml` exists). Had by whoever is trained in it; unavailable
    /// ([`Unavailable::NoUnknownScroll`], the perception knows) while the pack holds none. It
    /// asks which scroll ([`Aim::Item`]).
    Decipher,
    /// Write a scroll of a spell one knows on a blank scroll carried (scribing;
    /// `world/magic/scribe.rs`): [`Action::Scribe`], asked for the spell from the scribe list
    /// ([`Aim::Spell`]). Listed while the game has blank scrolls and the study rules; had by
    /// whoever knows a spell a scroll holds, of any class (no talent); unavailable while a status
    /// blocks casting (Raging), as the writing spends mana.
    Scribe,
    /// Catch one's breath: [`Action::UseTalent`], the active of the
    /// Vigour talent (a talent with the `vigour` effect). Had by whoever holds it;
    /// unavailable while its cooldown (Winded) lasts.
    Vigour,
    /// Invisibility, the duergar's racial active: [`Action::UseTalent`] (`use:fade`), the
    /// active of a talent with the `fade` effect (`world/character/racial.rs`): the player fades
    /// from sight as the duergar monsters do. Had by whoever holds it; unavailable while
    /// Invisible, while its cooldown (Invisibility spent) lasts, and while a status blocks casting.
    /// It takes no time.
    Fade,
    /// Resume your shape: [`Action::Resume`], the form the player took themselves (Bear shape)
    /// ends (`world/health/form.rs`). Had while such a form shapes them, never in one another
    /// gave them (a hex); a `wait`'s time. The Racial group's: it gives back their own body.
    Resume,
    /// Blood magic: [`Action::UseTalent`], the active of the Blood magic
    /// talent (a talent with the `blood_magic` effect): hit points given for mana. Had by
    /// whoever holds it; usable whenever they have it (the rules refuse, taking no time, when
    /// it would cost their last hit point or their mana is full).
    BloodMagic,
    /// A weapon ability (`data/weapon_abilities/`),
    /// listed under the weapon skill or style named first whose rank teaches it ("Long blades:
    /// Deep cut"). Had by whoever's ranks teach it ([`Actor::weapon_abilities`]); a triggered one
    /// fires by itself and is never used ([`Unavailable::FiresByItself`]). An active one
    /// is used as [`Action::Act`] (aimed in a direction) or [`Action::Cast`] (aimed at nothing or
    /// a cell; the rules read a `use:ID` that names no spell as an active), for its stamina and
    /// time; unavailable while what the actor holds is not for it ([`Unavailable::NotSoHeld`])
    /// or its stamina is short ([`Unavailable::Short`]).
    Weapon(WeaponSkillId, WeaponAbilityId),
    /// Pray: [`Action::Pray`], the Faith group's one prayer (`world/faith/pray.rs`). Had by
    /// everyone while the game has faiths or an altar (unavailable without a faith,
    /// [`Unavailable::Faithless`], or with one whose god answers nothing here,
    /// [`Unavailable::Unanswered`]); on or beside an altar it prays at the altar
    /// (`world/faith/altar.rs`: an old one's gamble is open to anyone).
    Pray,
    /// Drink at a healing spring: [`Action::Drink`]. A place offers
    /// it, as Pray: listed only while the player stands next to a spring.
    Drink,
    /// Gather herbs from the glowing fungus (Herbalism; `world/skills/gather.rs`):
    /// [`Action::Gather`] in a direction. The fungus offers it to everyone:
    /// listed only while the player stands next to fungus, while `data/herbs.toml` exists. It
    /// asks for the way only when fungus stands on more than one cell beside the player
    /// ([`crate::beside`], by [`crate::perception::PerceptionView::gather_ways`]).
    Gather,
    /// Come to heel: [`Action::Order`] with [`Command::Heel`], every ally of
    /// the player's on the level follows. The Allies group: listed while
    /// the player has an ally anywhere, unavailable ([`Unavailable::NoAllies`]) with none on the
    /// level. No time, a voice's noise.
    Heel,
    /// Hold here: [`Action::Order`] with [`Command::Hold`], every ally holds
    /// the cell it stands on. Listed and available as [`Ability::Heel`].
    Hold,
    /// Set on: [`Action::Order`] with [`Command::SetOn`] a cell the player
    /// sees, every ally goes there and fights what is near it. Listed and available as
    /// [`Ability::Heel`]; it asks for the cell in the aiming mode.
    SetOn,
    /// Give: [`Action::Give`], a stack the player carries for the neck of a
    /// kept beast of theirs (`world/allies/collar.rs`). Not an order, it takes a `wear`'s time; the Allies
    /// group all the same, listed while the player keeps a beast,
    /// unavailable ([`Unavailable::NotBeside`]) with none beside them.
    Give,
}

/// Where an ability comes from: the abilities menu's groups, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// The character's race: its actives (the duergar's Invisibility).
    Race,
    /// The character's birth sign: its active gifts.
    Sign,
    /// A profane gift (`docs/dev/character.md`): a sign's active a gift gives and no sign
    /// talent of theirs does (Hate-wyrm's heart's Fire breath; [`Ability::source_for`]).
    Profane,
    /// The character's class: its actives, and throwing one's voice
    /// (everyone's until the class tables give it to the bard alone).
    Class,
    /// The character's faith: Pray.
    Faith,
    /// The spells the character casts, paid in mana.
    Spell,
    /// A talent the character took: its active ones.
    Talent,
    /// A trained skill used as an action.
    Skill,
    /// A weapon skill or a fighting style.
    WeaponSkill,
    /// Something worn or carried (none yet: a lantern is used as a tool, `u`).
    Item,
    /// The place the character stands in: what a special room's
    /// feature offers next to it (Drink at a spring; Pray at an altar is the Faith
    /// group's).
    Place,
    /// The character's allies: the orders given to them, and Sic 'em.
    Ally,
}

impl Source {
    /// Every source, in menu order.
    pub const ALL: &[Source] = &[
        Source::Race,
        Source::Sign,
        Source::Profane,
        Source::Class,
        Source::Faith,
        Source::Spell,
        Source::Talent,
        Source::Skill,
        Source::WeaponSkill,
        Source::Item,
        Source::Place,
        Source::Ally,
    ];

    /// Its group's heading in the abilities menu, a message id (`messages/words.toml`): `racial`
    /// (a heading asks `Bare`, "Racial").
    pub const fn name(self) -> crate::lang::MessageId {
        match self {
            Source::Race => crate::msg::words::SOURCE_RACE,
            Source::Sign => crate::msg::words::SOURCE_SIGN,
            Source::Profane => crate::msg::words::SOURCE_PROFANE,
            Source::Class => crate::msg::words::SOURCE_CLASS,
            Source::Faith => crate::msg::words::SOURCE_FAITH,
            Source::Spell => crate::msg::words::SOURCE_SPELL,
            Source::Talent => crate::msg::words::SOURCE_TALENT,
            Source::Skill => crate::msg::words::SOURCE_SKILL,
            Source::WeaponSkill => crate::msg::words::SOURCE_WEAPON_SKILL,
            Source::Item => crate::msg::words::SOURCE_ITEM,
            Source::Place => crate::msg::words::SOURCE_PLACE,
            Source::Ally => crate::msg::words::SOURCE_ALLY,
        }
    }

    /// Its id in dumps.
    pub const fn id(self) -> &'static str {
        match self {
            Source::Race => "race",
            Source::Sign => "sign",
            Source::Profane => "profane",
            Source::Class => "class",
            Source::Faith => "faith",
            Source::Spell => "spell",
            Source::Talent => "talent",
            Source::Skill => "skill",
            Source::WeaponSkill => "weapon_skill",
            Source::Item => "item",
            Source::Place => "place",
            Source::Ally => "ally",
        }
    }
}

/// What an ability asks for before it is used. An item (a list of the pack) joins these with the
/// first ability that needs one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    /// Nothing: choosing it uses it.
    Nothing,
    /// A direction, as opening a door does.
    Direction,
    /// A cell, in the aiming mode, as a shot does ([`Ability::action_at`]).
    Cell,
    /// A cell in sight with a corpse on it, in the aiming mode (`world/magic/corpse_spell.rs`).
    Corpse,
    /// What to treat, of what the player may treat now on themselves and their allies beside
    /// them ([`crate::heal::treatable`]): asked only when there is more than one (the Heal
    /// ability).
    Ailment,
    /// A stack the player carries, from the list it names, of those it may work on
    /// ([`crate::perception::PerceptionView::item_choices`]): the Identify spell on the identify
    /// list, Decipher on the scrolls of a type not yet known ([`Ability::action_on`]).
    Item(ItemList),
    /// A rig, from the list of them with what each takes, then a direction (Rig a trap:
    /// [`crate::perception::PerceptionView::rigs`], `rig:tripwire:E`).
    Rig,
    /// A spell the player knows, from the list of them with each one's price (Scribe:
    /// [`crate::perception::PerceptionView::scribes`], `scribe:fireball`).
    Spell,
    /// A recipe of the profession, from its screen
    /// ([`crate::perception::PerceptionView::recipes`]).
    Recipes,
}

/// Whether one may use an ability at this moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Nothing is in the way.
    Ready,
    /// It fits, but cannot be paid for or is blocked.
    Blocked(Unavailable),
    /// It does not belong here: they do not have it, or there is nothing here to use it on.
    /// Not shown, and never considered.
    No,
}

/// Why an ability cannot be used now: the abilities menu shows it beside the greyed-out row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// Whittle without a knife carried.
    NoKnife,
    /// A skill whose use is not in the game yet.
    NotYet,
    /// Decipher with no scroll of an unidentified type in the pack.
    NoUnknownScroll,
    /// While a status lasts: one that blocks the kind of action the
    /// ability is (a raging berserker cannot read), or the ability's cooldown, which the class
    /// abilities bring (Winded: "you are winded"). Only time lifts it.
    While(StatusId),
    /// One that costs an alternative resource the character does not hold, or holds too little
    /// of: "not enough stamina".
    Short(ResourceId),
    /// One that costs more mana than the actor has: time brings it back.
    NoMana,
    /// A spell with a gesture and no hand free to make it: every signing hand holds something
    /// not made to cast with (the spell components design §8, `world/magic/free_hand.rs`).
    NoFreeHand,
    /// One the place does not allow: foraging anywhere but in the wild.
    NotHere,
    /// One a place offers that asks for a skill the actor is not trained in: Gather without
    /// Herbalism (`world/skills/gather.rs`).
    Untrained(SkillId),
    /// The Heal ability with nothing to treat: no bleeding, poison, or disease that shows.
    NothingToTreat,
    /// Make do and mend with nothing damaged carried that is not worn or wielded
    /// (`world/crafting/make_do.rs`).
    NothingToMend,
    /// A triggered weapon ability: it fires by itself, never chosen.
    FiresByItself,
    /// An active weapon ability while the actor does not hold what it is for: a weapon of its
    /// skill, the grip of its style ("your hands are not so held").
    NotSoHeld,
    /// An order with no ally of the player's on the level to hear it.
    NoAllies,
    /// Give with the player's companion not beside them.
    NotBeside,
    /// Sic 'em with no companion of the player's on the level (`world/allies/sic.rs`).
    NoCompanion,
    /// Stillness with nothing to end: none of the statuses it ends is suffered.
    Still,
    /// Tame with a companion already (a companion is for good, and one at a
    /// time).
    HaveCompanion,
    /// One aimed in a direction with nothing beside the player it may act on, as they know it
    /// ([`crate::beside`]): "no lock beside you".
    NoTarget(crate::beside::Target),
    /// Pray without a faith.
    Faithless,
    /// Pray with a faith whose god answers nothing here: the Frogs Beyond anywhere, the Big Ones
    /// away from an altar.
    Unanswered(crate::content::FaithId),
    /// A spell whose material the pack lacks: no gem worth enough, too few herbs (the spell
    /// components design §9, `world/magic/material.rs`).
    NoMaterial(crate::content::SpellMaterial),
    /// What the body the actor has in a form refuses (a bear casts nothing,
    /// `World::why_not_in_body`): that body's type.
    InBody(crate::content::CreatureId),
    /// Magic, to a hole in the world (`world/magic/hole.rs`).
    NoMagic,
}

impl Unavailable {
    /// The reason, as the menu says it ("you are winded"): a clause, said in a line as its
    /// `reason` (`messages/ability.toml`).
    pub fn reason(self, content: &Content) -> Msg {
        use crate::msg;
        match self {
            Unavailable::NoKnife => msg::ability::NO_KNIFE.into(),
            Unavailable::NotYet => msg::ability::NOT_YET.into(),
            Unavailable::NoUnknownScroll => msg::ability::NO_UNKNOWN_SCROLL.into(),
            Unavailable::NoMana => msg::ability::NO_MANA.into(),
            Unavailable::NoMagic => msg::ability::NO_MAGIC.into(),
            Unavailable::NoFreeHand => msg::ability::NO_FREE_HAND.into(),
            Unavailable::NotHere => msg::ability::NOT_HERE.into(),
            Unavailable::Untrained(skill) => {
                Msg::new(msg::ability::UNTRAINED).role("skill", content.skill_phrase(skill))
            }
            Unavailable::NothingToTreat => msg::ability::NOTHING_TO_TREAT.into(),
            Unavailable::NothingToMend => msg::ability::NOTHING_TO_MEND.into(),
            Unavailable::FiresByItself => msg::ability::FIRES_BY_ITSELF.into(),
            Unavailable::While(status) => {
                Msg::new(msg::ability::WHILE_STATUS).role("status", content.status_phrase(status))
            }
            // A pool with words of its own says them (Rage's "you have not the rage for it").
            Unavailable::Short(resource) => {
                let def = content.resource(resource);
                match &def.lacking {
                    Some(_) => Msg::new(msg::ability::LACKING).role(
                        "words",
                        Arg::said(crate::content::data_line::lacking(&def.id)),
                    ),
                    None => Msg::new(msg::ability::SHORT)
                        .role("name", content.resource_phrase(resource)),
                }
            }
            Unavailable::NotSoHeld => msg::ability::NOT_SO_HELD.into(),
            Unavailable::NoAllies => msg::ability::NO_ALLIES.into(),
            Unavailable::NotBeside => msg::ability::NOT_BESIDE.into(),
            Unavailable::NoCompanion => msg::ability::NO_COMPANION.into(),
            Unavailable::Still => msg::ability::STILL.into(),
            Unavailable::HaveCompanion => msg::ability::HAVE_COMPANION.into(),
            Unavailable::NoTarget(target) => target.reason().into(),
            Unavailable::NoMaterial(crate::content::SpellMaterial::Gem(_)) => {
                msg::ability::NO_GEM.into()
            }
            Unavailable::NoMaterial(crate::content::SpellMaterial::Herbs(_)) => {
                msg::ability::TOO_FEW_HERBS.into()
            }
            Unavailable::Faithless => msg::ability::FAITHLESS.into(),
            Unavailable::InBody(body) => Msg::new(msg::ability::IN_BODY).role(
                "body",
                crate::lang::Phrase::id(format!("creature:{}", content.creature(body).id)),
            ),
            // A faith with words for it says them ("the Frogs do not answer").
            Unavailable::Unanswered(faith) => {
                let def = content.faith(faith);
                match def.words.silent {
                    Some(_) => Msg::new(msg::ability::LACKING).role(
                        "words",
                        Arg::said(crate::content::data_line::faith_words(&def.id, "silent")),
                    ),
                    None => msg::ability::UNANSWERED.into(),
                }
            }
        }
    }

    /// Its id in dumps: `no_knife`, `while:winded`.
    pub fn id(self, content: &Content) -> Cow<'static, str> {
        match self {
            Unavailable::NoKnife => "no_knife".into(),
            Unavailable::NotYet => "not_yet".into(),
            Unavailable::NoUnknownScroll => "no_unknown_scroll".into(),
            Unavailable::NoMana => "no_mana".into(),
            Unavailable::NoMagic => "no_magic".into(),
            Unavailable::NoFreeHand => "no_free_hand".into(),
            Unavailable::NotHere => "not_here".into(),
            Unavailable::Untrained(skill) => {
                format!("untrained:{}", content.skill(skill).id).into()
            }
            Unavailable::NothingToTreat => "nothing_to_treat".into(),
            Unavailable::NothingToMend => "nothing_to_mend".into(),
            Unavailable::FiresByItself => "fires_by_itself".into(),
            Unavailable::NotSoHeld => "not_so_held".into(),
            Unavailable::NoAllies => "no_allies".into(),
            Unavailable::Faithless => "faithless".into(),
            Unavailable::InBody(body) => format!("in_body:{}", content.creature(body).id).into(),
            Unavailable::Unanswered(faith) => {
                format!("unanswered:{}", content.faith(faith).id).into()
            }
            Unavailable::NotBeside => "not_beside".into(),
            Unavailable::NoCompanion => "no_companion".into(),
            Unavailable::Still => "still".into(),
            Unavailable::HaveCompanion => "have_companion".into(),
            Unavailable::NoTarget(target) => format!("no_target:{}", target.id()).into(),
            Unavailable::NoMaterial(crate::content::SpellMaterial::Gem(worth)) => {
                format!("no_material:gem:{worth}").into()
            }
            Unavailable::NoMaterial(crate::content::SpellMaterial::Herbs(count)) => {
                format!("no_material:herbs:{count}").into()
            }
            Unavailable::While(status) => format!("while:{}", content.status(status).id).into(),
            Unavailable::Short(resource) => {
                format!("short:{}", content.resource(resource).id).into()
            }
        }
    }
}

impl Ability {
    /// Every ability there is, in menu order: by [`Source`], then as each source lists its own.
    /// The one place abilities are registered (the wiki's table lists these).
    pub fn every(content: &Content) -> Vec<Ability> {
        // Skills: those used as actions, in skill order, each as its profession when it has a
        // recipe directory, else as its use once that is in the game, and a passive skill with a
        // use of its own (Survival's Forage) as that use.
        let professions = content.recipes().professions();
        // Music's (the `song_degrees` benefit's) are its songs, each in file order.
        let skills = (content.skills().iter().enumerate()).flat_map(|(i, def)| {
            let Ok(id) = u8::try_from(i).map(SkillId) else {
                return Vec::new();
            };
            if professions.contains(&id) {
                return vec![Ability::Profession(id)];
            }
            if def.benefits.iter().any(|b| b.effect == Effect::SongDegrees)
                && content.songs().iter().next().is_some()
            {
                return content
                    .songs()
                    .iter()
                    .map(|(s, _)| Ability::Song(s))
                    .collect();
            }
            match Ability::use_of(def) {
                Some(ability) => vec![ability],
                None => def
                    .is_active()
                    .then_some(Ability::Skill(id))
                    .into_iter()
                    .collect(),
            }
        });
        // Rigging traps: the use of the rigs' skill (Disable device).
        let rig = Ability::Rig;
        // Woodcraft's second use: wedging a door, while some skill gives it.
        let wedge = (content.skills().iter())
            .any(|def| def.benefits.iter().any(|b| b.effect == Effect::Wedge))
            .then_some(Ability::Wedge);
        // Survival's second use: marking a foe.
        let mark = Ability::Mark;
        // Appraise's use: the identification look, while the tuning names its skill.
        let eye = (content.tuning().merchants_eye).map(|_| Ability::MerchantsEye);
        // Writing scrolls, while there are blank scrolls.
        let scribe = content.blank_scroll().map(|_| Ability::Scribe);
        // Mending in the field (the material's profession's) and the field forge (Metalcraft's),
        // and every profession's salvage.
        let crafts = [Ability::Salvage, Ability::MakeDo, Ability::FieldForge];
        // Birth sign: the active gifts some sign grants, in their order.
        let signs = (SignActive::ALL.iter())
            .filter(|&&a| content.sign_active(a).is_some())
            .map(|&a| Ability::Sign(a));
        // Talents: the active ones the talent table has.
        let wind = (content.talents().iter())
            .flat_map(|(_, def)| &def.effects)
            .any(|e| matches!(e, TalentEffect::Vigour(VigourEffect::Vigour { .. })));
        let blood = (content.talents().iter())
            .flat_map(|(_, def)| &def.effects)
            .any(|e| matches!(e, TalentEffect::Magic(MagicEffect::BloodMagic { .. })));
        let fade = (content.talents().iter())
            .flat_map(|(_, def)| &def.effects)
            .any(|e| matches!(e, TalentEffect::Stealth(StealthEffect::Fade { .. })));
        // Resuming one's shape, while some status gives a form.
        let forms = (content.status_ids()).any(|(_, def)| def.form.is_some());
        let talents = (wind.then_some(Ability::Vigour))
            .into_iter()
            .chain(blood.then_some(Ability::BloodMagic))
            .chain(fade.then_some(Ability::Fade))
            .chain(forms.then_some(Ability::Resume));
        // Classes: the actives some class's table has, in their order.
        let classes = (ClassActive::ALL.iter())
            .filter(|&&a| content.class_active(a).is_some())
            .map(|&a| Ability::Class(a));
        // Every spell, by tier, then in path order: any may be learned.
        let spells = content
            .spells_by_difficulty()
            .into_iter()
            .map(Ability::Spell);
        // Weapon skills and fighting styles: what their values teach, by skill in file order,
        // then value, then path order.
        let mut taught: Vec<(WeaponSkillId, u16, WeaponAbilityId)> = (content.weapon_abilities())
            .iter()
            .enumerate()
            .flat_map(|(i, a)| {
                let id = WeaponAbilityId(i as u16);
                a.skills.iter().map(move |&s| (s, a.value, id))
            })
            .collect();
        taught.sort();
        let weapon_skills = taught.into_iter().map(|(s, _, id)| Ability::Weapon(s, id));
        // Here: what some special room's feature offers (Pray at an altar is the Faith group's).
        let here = offered(content, Offer::Drink).then_some(Ability::Drink);
        // Faith: Pray, while the game has faiths or an altar to pray at.
        let faith = (!content.faiths().is_empty() || offered(content, Offer::Pray))
            .then_some(Ability::Pray);
        let mut all: Vec<Ability> = (signs.chain(classes))
            .chain(faith)
            .chain(spells)
            .chain(talents)
            .chain(skills)
            .chain([rig])
            .chain(wedge)
            .chain([mark])
            .chain(eye)
            .chain(scribe)
            .chain(crafts)
            .chain(weapon_skills)
            .chain(here)
            .chain([Ability::Gather])
            .chain([Ability::Heel, Ability::Hold, Ability::SetOn, Ability::Give])
            .collect();
        all.sort_by_key(|a| a.source());
        all.dedup();
        all
    }

    /// The ability that is the use of skill `def`, once that use is in the game: Disable device's
    /// (the disarm effect's) is [`Ability::Disarm`], Open lock's (the pick effect's)
    /// [`Ability::PickLock`], the Steal skill's (the `steal` benefit) [`Ability::Steal`], Heal's
    /// (the heal effect's) [`Ability::Heal`], Handle animal's (the `tame` benefit)
    /// [`Ability::Tame`], Intimidate's (the `intimidate` benefit) [`Ability::Intimidate`],
    /// Survival's (the `forage` benefit) [`Ability::Forage`], Decipher script's (the `decipher`
    /// benefit) [`Ability::Decipher`], Bluff's (the
    /// `throw_voice` benefit) [`Ability::ThrowVoice`]. `None` for a
    /// skill whose use is to come, or that has none.
    fn use_of(def: &SkillDef) -> Option<Ability> {
        let gives = |effect| def.benefits.iter().any(|b| b.effect == effect);
        (gives(Effect::Disarm).then_some(Ability::Disarm))
            .or_else(|| gives(Effect::Listen).then_some(Ability::Listen))
            .or_else(|| gives(Effect::Pick).then_some(Ability::PickLock))
            .or_else(|| gives(Effect::Heal).then_some(Ability::Heal))
            .or_else(|| gives(Effect::Tame).then_some(Ability::Tame))
            .or_else(|| gives(Effect::Intimidate).then_some(Ability::Intimidate))
            .or_else(|| gives(Effect::Steal).then_some(Ability::Steal))
            .or_else(|| gives(Effect::ThrowVoice).then_some(Ability::ThrowVoice))
            .or_else(|| gives(Effect::Decipher).then_some(Ability::Decipher))
            .or_else(|| gives(Effect::Forage).then_some(Ability::Forage))
    }

    /// The ability a place's `offer` is used through; `None` for an anvil's Temper, a recipe of
    /// Metalcraft's (`data/recipes/metalcraft/temper.toml`): walking into the anvil asks for it
    /// all the same.
    pub fn offered(offer: Offer) -> Option<Ability> {
        match offer {
            Offer::Pray => Some(Ability::Pray),
            Offer::Temper => None,
            Offer::Drink => Some(Ability::Drink),
        }
    }

    /// Whether `actor` has it (whether or not they can use it now): a skill, if they are trained
    /// in it; disarming, if they are trained in Disable device (the skill with the disarm
    /// effect) or a talent lets them (the craftsperson's Tinker); picking locks, if they are
    /// trained in Open lock (the pick effect's) or a talent lets them (the `pick_lock` effect);
    /// stealing, if they are trained in a skill with the `steal` benefit or a talent lets them
    /// (the `steal` effect; it is listed only when stealing is in the game); treating
    /// oneself, if they are trained in a skill with the `heal` effect; foraging, if they are
    /// trained in Survival (the forage benefit's); rigging a trap, if they are trained in the
    /// rigs' skill (`data/rigs.toml`: Disable device); mending in the field, if they are trained
    /// in a profession (`data/stock.toml`; the item's own is asked as it is mended); the field
    /// forge, if they are trained in `data/rules/mend.toml`'s skill (Metalcraft); Merchant's
    /// eye, if their Appraise counts `[merchants_eye] from` (`data/rules/tuning.toml`); Vigour,
    /// if they hold the talent; throwing one's voice, if they are trained in Bluff (the
    /// `throw_voice` benefit's); a
    /// profession, if they are trained in its skill; salvage, everyone.
    pub(crate) fn had_by(self, actor: &Actor, content: &Content) -> bool {
        match self {
            Ability::Sign(active) => actor.talent_mods(content).sign.has_sign_active(active),
            // Rigging is the rigs' skill's: anyone trained in it rigs.
            Ability::Rig => actor.skills.get(content.rigs().skill).is_some(),
            // Mending is the professions', each its materials'.
            Ability::MakeDo => {
                (actor.skills.iter()).any(|(s, _)| content.stock().profession(s).is_some())
            }
            // The field forge is Metalcraft's.
            Ability::FieldForge => actor.skills.get(content.mend().forge_skill).is_some(),
            // The identification look is Appraise's from the tuning's `from`, what lifts the
            // skill counted.
            Ability::MerchantsEye => (content.tuning().merchants_eye)
                .is_some_and(|bar| actor.skill_value_of(content, bar.skill) >= bar.from),
            // A power held for a side is had only while the user leans to it (Smite).
            Ability::Class(active) => {
                actor.talent_mods(content).has_active(active)
                    && (content.class_active(active)).is_none_or(|def| def.held_for(actor))
            }
            Ability::Spell(spell) => actor.knows_spell(content, spell),
            Ability::Skill(id) => actor.skills.get(id).is_some(),
            Ability::Disarm => {
                actor.skills.trains_effect(content, Effect::Disarm)
                    || actor.talent_mods(content).delving.disarm
            }
            Ability::Listen => actor.skills.trains_effect(content, Effect::Listen),
            Ability::Wedge => actor.skills.trains_effect(content, Effect::Wedge),
            // A talent with the `pick_lock` or `steal` effect gives them without the skills.
            Ability::PickLock => {
                actor.skills.trains_effect(content, Effect::Pick)
                    || actor.talent_mods(content).stealth.pick_lock
            }
            Ability::Steal => {
                actor.skills.trains_effect(content, Effect::Steal)
                    || actor.talent_mods(content).stealth.steal
            }
            Ability::Forage => actor.skills.trains_effect(content, Effect::Forage),
            Ability::Decipher => actor.skills.trains_effect(content, Effect::Decipher),
            // Knowing a spell a scroll holds: no talent, no skill.
            Ability::Scribe => (actor.known_spells(content).into_iter())
                .any(|spell| content.scroll_of(spell).is_some()),
            Ability::Tame => actor.skills.trains_effect(content, Effect::Tame),
            // Trained in Music, at the song's `least` (0: trained at all).
            Ability::Song(id) => {
                let least = content.songs().get(id).least;
                actor.skills.trains_effect(content, Effect::SongDegrees)
                    && (least == 0
                        || (actor.skills).stands_above(
                            content,
                            Effect::SongDegrees,
                            &[],
                            least - 1,
                        ))
            }
            Ability::Heal => actor.skills.trains_effect(content, Effect::Heal),
            Ability::Intimidate => actor.skills.trains_effect(content, Effect::Intimidate),
            // At the least of its skill that marks, what lifts the skill counted.
            Ability::Mark => {
                let r = content.mark();
                actor.skill_value_of(content, r.skill) >= r.from
            }
            Ability::Vigour => actor.talent_mods(content).vigour.vigour.is_some(),
            Ability::BloodMagic => actor.talent_mods(content).magic.blood_magic.is_some(),
            Ability::Fade => actor.talent_mods(content).stealth.fade.is_some(),
            Ability::Resume => actor.shaped_by_itself(),
            Ability::ThrowVoice => actor.skills.trains_effect(content, Effect::ThrowVoice),
            Ability::Profession(skill) => actor.skills.get(skill).is_some(),
            Ability::Salvage => true,
            Ability::Weapon(skill, id) => actor.weapon_abilities(content).contains(&(skill, id)),
            // Everyone, while the game has faiths or an altar: the faithless see it greyed.
            Ability::Pray => {
                actor.rare().faith.is_some()
                    || !content.faiths().is_empty()
                    || offered(content, Offer::Pray)
            }
            // Everyone, where the place offers it.
            Ability::Drink | Ability::Gather => true,
            // Everyone who has allies.
            Ability::Heel | Ability::Hold | Ability::SetOn | Ability::Give => true,
        }
    }

    /// Its id in dumps: `steal`, or the skill's id.
    pub fn id(self, content: &Content) -> &str {
        match self {
            Ability::Sign(active) => active.id(),
            Ability::Class(active) => active.id(),
            Ability::Spell(spell) => content.spell_of(spell).map_or("", |s| &s.id),
            Ability::Skill(id) | Ability::Profession(id) => &content.skill(id).id,
            Ability::ThrowVoice => "throw_voice",
            Ability::Disarm => "disarm",
            Ability::Listen => "listen",
            Ability::PickLock => "pick_lock",
            Ability::Steal => "steal",
            Ability::Wedge => "wedge",
            Ability::Tame => "tame",
            Ability::Song(id) => &content.songs().get(id).id,
            Ability::Intimidate => "intimidate",
            Ability::Mark => "mark",
            Ability::Forage => "forage",
            Ability::Salvage => "salvage",
            Ability::MerchantsEye => "merchants_eye",
            Ability::MakeDo => "make_do_and_mend",
            Ability::FieldForge => "field_forge",
            Ability::Rig => "rig",
            Ability::Decipher => "decipher",
            Ability::Scribe => "scribe",
            Ability::Heal => "heal",
            Ability::Vigour => "vigour",
            Ability::BloodMagic => "blood_magic",
            Ability::Fade => "fade",
            Ability::Resume => crate::action::RESUME_SHAPE,
            Ability::Weapon(_, id) => &content.weapon_ability(id).id,
            Ability::Pray => "pray",
            Ability::Drink => "drink",
            Ability::Gather => "gather",
            Ability::Heel => "heel",
            Ability::Hold => "hold",
            Ability::SetOn => "set_on",
            Ability::Give => "give",
        }
    }

    /// Its name in the menu (a weapon ability's after its skill's: "Long blades: Deep cut"), in
    /// English: the data's, or for an ability the data does not name English's own word
    /// (`lang/en/lexicon/ability.toml`).
    pub fn name(self, content: &Content) -> Cow<'_, str> {
        let name: &str = match self {
            Ability::Weapon(skill, id) => {
                let skill = &content.weapon_skills().skill(skill).name;
                let name = &content.weapon_ability(id).name;
                return format!("{skill}: {name}").into();
            }
            // It opens a list: "Metalcraft…".
            Ability::Profession(id) => return format!("{}…", content.skill(id).name).into(),
            Ability::Sign(active) => content.sign_active(active).map_or("", |a| {
                // A gift's breath is named apart from its gift (Frost breath, Frost-breathed).
                (a.effects.iter().find_map(TalentEffect::active_name)).unwrap_or(&a.name)
            }),
            Ability::Class(active) => content.class_active(active).map_or("", |a| {
                // Stillness is named apart from Still mind, its talent.
                (a.effects.iter().find_map(TalentEffect::active_name)).unwrap_or(&a.name)
            }),
            Ability::Spell(spell) => content.spell_of(spell).map_or("", |s| &s.name),
            Ability::Skill(id) => &content.skill(id).name,
            Ability::Song(id) => &content.songs().get(id).name,
            _ => return own_word(content, self),
        };
        name.into()
    }

    /// What it does, in a line: the data's `description` as a line of data
    /// (`<kind>:<id>.description`), or for an ability the data does not describe its message
    /// (`lang/en/messages/ability_description.toml`).
    pub fn description(self, content: &Content) -> Msg {
        use crate::content::data_line::{description, profession_description, said};
        let talent = |def: Option<&crate::content::TalentDef>| {
            said(description("talent", def.map_or("", |a| a.id.as_str())))
        };
        let id = match self {
            Ability::Sign(active) => return talent(content.sign_active(active)),
            Ability::Rig => msg::ability_description::RIG,
            Ability::MakeDo => msg::ability_description::MAKE_DO_AND_MEND,
            Ability::FieldForge => msg::ability_description::FIELD_FORGE,
            Ability::MerchantsEye => msg::ability_description::MERCHANTS_EYE,
            Ability::Class(active) => return talent(content.class_active(active)),
            Ability::Song(id) => return said(description("song", &content.songs().get(id).id)),
            Ability::Spell(spell) => {
                let id = content.spell_of(spell).map_or("", |s| s.id.as_str());
                return said(crate::content::data_line::spell_description(id));
            }
            Ability::Skill(id) => return said(description("skill", &content.skill(id).id)),
            Ability::Profession(id) => {
                let skill = &content.skill(id).id;
                return said(match content.recipes().description(id) {
                    Some(_) => profession_description(skill),
                    None => description("skill", skill),
                });
            }
            Ability::Weapon(_, id) => {
                return said(description(
                    "weapon_ability",
                    &content.weapon_ability(id).id,
                ));
            }
            Ability::ThrowVoice => msg::ability_description::THROW_VOICE,
            Ability::Disarm => msg::ability_description::DISARM,
            Ability::Listen => msg::ability_description::LISTEN,
            Ability::PickLock => msg::ability_description::PICK_LOCK,
            Ability::Steal => msg::ability_description::STEAL,
            Ability::Wedge => msg::ability_description::WEDGE,
            Ability::Tame => msg::ability_description::TAME,
            Ability::Intimidate => msg::ability_description::INTIMIDATE,
            Ability::Mark => msg::ability_description::MARK,
            Ability::Forage => msg::ability_description::FORAGE,
            Ability::Salvage => msg::ability_description::SALVAGE,
            Ability::Decipher => msg::ability_description::DECIPHER,
            Ability::Scribe => msg::ability_description::SCRIBE,
            Ability::Heal => msg::ability_description::HEAL,
            Ability::Vigour => msg::ability_description::VIGOUR,
            Ability::BloodMagic => msg::ability_description::BLOOD_MAGIC,
            Ability::Fade => msg::ability_description::FADE,
            Ability::Resume => msg::ability_description::RESUME_SHAPE,
            Ability::Pray => msg::ability_description::PRAY,
            Ability::Drink => msg::ability_description::DRINK,
            Ability::Gather => msg::ability_description::GATHER,
            Ability::Heel => msg::ability_description::HEEL,
            Ability::Hold => msg::ability_description::HOLD,
            Ability::SetOn => msg::ability_description::SET_ON,
            Ability::Give => msg::ability_description::GIVE,
        };
        Msg::new(id)
    }

    /// Where it comes from: its group in the menu.
    pub const fn source(self) -> Source {
        match self {
            Ability::Sign(_) => Source::Sign,
            // Sic 'em is an order to one's companion, anyone's with the talent.
            Ability::Class(ClassActive::Sic) => Source::Ally,
            Ability::Class(_) => Source::Class,
            Ability::Spell(_) => Source::Spell,
            Ability::Skill(_)
            | Ability::Disarm
            | Ability::Listen
            | Ability::PickLock
            | Ability::Steal
            | Ability::Wedge
            | Ability::Tame
            | Ability::Song(_)
            | Ability::Intimidate
            | Ability::Mark
            | Ability::Forage
            | Ability::Profession(_)
            | Ability::Salvage
            | Ability::MerchantsEye
            | Ability::MakeDo
            | Ability::FieldForge
            | Ability::Rig
            | Ability::Decipher
            | Ability::ThrowVoice
            | Ability::Scribe
            | Ability::Heal => Source::Skill,
            Ability::Vigour | Ability::BloodMagic => Source::Talent,
            Ability::Fade | Ability::Resume => Source::Race,
            Ability::Weapon(..) => Source::WeaponSkill,
            Ability::Pray => Source::Faith,
            Ability::Drink | Ability::Gather => Source::Place,
            Ability::Heel | Ability::Hold | Ability::SetOn | Ability::Give => Source::Ally,
        }
    }

    /// Where it comes from for `actor`: [`Ability::source`], but a sign's or a class's active
    /// that only a profane gift of theirs gives is [`Source::Profane`] (a talent of theirs that
    /// gives it too keeps it its own: Hate-wyrm's heart's Fire breath, Kinbane's Rage), and
    /// a class active picked as a talent, no class's table giving it (War cry), is
    /// [`Source::Talent`].
    pub fn source_for(self, actor: &Actor, content: &Content) -> Source {
        let gives: fn(&TalentEffect, Self) -> bool = match self {
            Ability::Sign(_) => |e, a| e.sign_active().map(Ability::Sign) == Some(a),
            Ability::Class(_) => |e, a| e.active().map(Ability::Class) == Some(a),
            _ => return self.source(),
        };
        let book = content.talents();
        let (mut own, mut profane) = (false, false);
        for taken in actor.rare().talents.iter() {
            let Some(id) = book.id(&taken.id) else {
                continue;
            };
            if (book.get(id).effects.iter()).any(|e| gives(e, self)) {
                if content.profane().gift(id).is_some() {
                    profane = true;
                } else {
                    own = true;
                }
            }
        }
        if profane && !own {
            return Source::Profane;
        }
        if let Ability::Class(active) = self {
            let picked = content.class_active(active).is_some_and(|def| !def.granted);
            if self.source() == Source::Class && picked {
                return Source::Talent;
            }
        }
        self.source()
    }

    /// What it is good for, and why no creature ever considers it, if none does.
    pub fn purpose(self, content: &Content) -> (Tags, Option<&str>) {
        use ClassActive as C;
        use Tag::{Area, Craft, Dealings, Explore, Flee, Guard, Heal, Hinder, Magic, Melee};
        use Tag::{Ranged, Strengthen};
        // The reasons `player_only` is said for more than once.
        const MAKING: &str = "no AI can choose what to make, mend, or take apart";
        const LOOKING: &str = "no AI has a use for doors, locks, and traps yet";
        const LEADS: &str = "only the player leads allies";
        const SIGNLESS: &str = "no creature is born under a sign";
        const FAVOUR: &str = "only the player stands in a god's favour";
        const ASCETIC: &str = "no creature has an ascetic's training";
        const GIFTLESS: &str = "no creature has a gift of breath";
        let (tags, player_only): (&[Tag], &str) = match self {
            Ability::Weapon(_, id) => {
                let purpose = &content.weapon_ability(id).purpose;
                return (purpose.tags, purpose.player_only.as_deref());
            }
            Ability::Song(id) => {
                let purpose = &content.songs().get(id).purpose;
                return (purpose.tags, purpose.player_only.as_deref());
            }
            Ability::Spell(spell) => {
                let def = content.spell(spell);
                return (def.tags, castable(def).err());
            }
            Ability::Class(active) => match active {
                C::Rage => return (Tags::of(&[Strengthen]), None),
                C::WarCry => return (Tags::of(&[Hinder, Area]), None),
                C::LayOnHands => (&[Heal, Magic], FAVOUR),
                C::Smite => (&[Melee], FAVOUR),
                C::QuiveringPalm => (&[Melee], ASCETIC),
                C::StunningStrike => (&[Melee, Hinder], ASCETIC),
                C::HolyWrath => (&[Melee, Area, Strengthen], FAVOUR),
                C::Roundhouse => (&[Melee, Area], ASCETIC),
                C::StepOfTheWind => (&[Strengthen, Flee], ASCETIC),
                C::Stillness => (&[Heal, Flee], ASCETIC),
                C::Charge => return (Tags::of(&[Melee, Ranged]), None),
                C::Sic => (&[Dealings, Ranged], LEADS),
                C::Cackle => (&[Hinder, Area, Magic], "no creature has a witch's training"),
            },
            Ability::Sign(active) => match active {
                SignActive::HornsGrace => (&[Heal], SIGNLESS),
                // Chosen as a body's own gaze is (`World::gazes_at`).
                SignActive::TransfixingStare => return (Tags::of(&[Hinder]), None),
                SignActive::Blaze => (&[Melee, Area, Magic], SIGNLESS),
                SignActive::HoundsBay => (&[Hinder, Area, Flee], SIGNLESS),
                SignActive::FireBreath
                | SignActive::FrostBreath
                | SignActive::BileSpit
                | SignActive::RotBreath
                | SignActive::ThunderBreath => (&[Ranged, Area, Magic], GIFTLESS),
            },
            Ability::Vigour => return (Tags::of(&[Heal]), None),
            Ability::BloodMagic => (&[Strengthen], "no creature has a scholar's training"),
            Ability::Fade => (
                &[Guard, Flee],
                "a creature fades by itself as its turn begins",
            ),
            Ability::Resume => (&[Strengthen], "no creature takes another shape by itself"),
            Ability::Intimidate => return (Tags::of(&[Hinder]), None),
            Ability::Mark => (
                &[Strengthen],
                "a mark is shared by the player and their allies alone",
            ),
            Ability::Heal => (&[Heal], "no AI tends wounds yet"),
            Ability::ThrowVoice => (&[Flee], "no AI has a use for a false noise yet"),
            Ability::Disarm | Ability::Listen | Ability::PickLock | Ability::Wedge => {
                (&[Explore], LOOKING)
            }
            Ability::Skill(_) => (&[Explore], "its use is not in the game yet"),
            Ability::MerchantsEye | Ability::Decipher => {
                (&[Explore], "a creature knows what it carries")
            }
            Ability::Forage | Ability::Gather => (
                &[Explore, Craft],
                "creatures neither lack food nor gather for a craft",
            ),
            Ability::Profession(_)
            | Ability::Salvage
            | Ability::MakeDo
            | Ability::FieldForge
            | Ability::Rig => (&[Craft], MAKING),
            Ability::Scribe => (&[Craft, Magic], MAKING),
            Ability::Drink => (&[Heal], "no AI seeks out a spring yet"),
            Ability::Pray => (&[Dealings], FAVOUR),
            Ability::Steal => (&[Dealings], "a thieving creature robs by a blow of its own"),
            Ability::Tame => (&[Dealings], "only the player keeps a beast"),
            Ability::Heel | Ability::Hold | Ability::SetOn | Ability::Give => (&[Dealings], LEADS),
        };
        (Tags::of(tags), Some(player_only))
    }

    /// What it asks for before it is used (a spell: by its shape in `content`).
    pub fn aim(self, content: &Content) -> Aim {
        match self {
            Ability::Sign(active) if active.aimed() => Aim::Cell,
            Ability::Sign(_) => Aim::Nothing,
            Ability::Class(active) if active.aimed() => Aim::Direction,
            Ability::Spell(spell) if aims_item(content, spell) => Aim::Item(ItemList::Identify),
            Ability::Spell(spell) if aims_corpse(content, spell) => Aim::Corpse,
            Ability::Spell(spell) if aimed(content, spell) => Aim::Cell,
            Ability::Spell(_) => Aim::Nothing,
            Ability::Class(active) if active.aims_cell() => Aim::Cell,
            Ability::Weapon(_, id) => match content.weapon_ability(id).active.map(|a| a.aim) {
                Some(ActiveAim::Direction) => Aim::Direction,
                Some(ActiveAim::Cell) => Aim::Cell,
                Some(ActiveAim::Nothing) | None => Aim::Nothing,
            },
            Ability::Class(_)
            | Ability::Song(_)
            | Ability::Skill(_)
            | Ability::Vigour
            | Ability::BloodMagic
            | Ability::Fade
            | Ability::Resume
            | Ability::Forage
            | Ability::Pray
            | Ability::Heel
            | Ability::Hold
            | Ability::Drink => Aim::Nothing,
            Ability::Salvage => Aim::Item(ItemList::Salvage),
            Ability::MerchantsEye => Aim::Item(ItemList::Identify),
            Ability::MakeDo => Aim::Item(ItemList::MakeDo),
            Ability::Rig => Aim::Rig,
            Ability::Give => Aim::Item(ItemList::Give),
            Ability::Decipher => Aim::Item(ItemList::Decipher),
            Ability::Scribe => Aim::Spell,
            Ability::Profession(_) => Aim::Recipes,
            Ability::ThrowVoice | Ability::SetOn | Ability::Intimidate | Ability::Mark => Aim::Cell,
            Ability::Heal => Aim::Ailment,
            Ability::Disarm
            | Ability::Listen
            | Ability::PickLock
            | Ability::Steal
            | Ability::Wedge
            | Ability::Tame
            | Ability::FieldForge
            | Ability::Gather => Aim::Direction,
        }
    }

    /// What it costs, as an action of this kind (`data/actions.toml`; the rules then price it as
    /// that action); `None` for one with no use yet.
    pub const fn cost(self) -> Option<ActionKind> {
        match self {
            Ability::Sign(active) => Some(active.cost()),
            Ability::Class(active) => Some(active.cost()),
            Ability::Spell(_) => Some(ActionKind::Cast),
            // A profession's recipes are priced as their own actions.
            Ability::Skill(_) | Ability::Weapon(..) | Ability::Profession(_) => None,
            Ability::ThrowVoice => Some(ActionKind::ThrowVoice),
            Ability::Disarm => Some(ActionKind::Disarm),
            // A listen is a turn of keeping still.
            Ability::Listen => Some(ActionKind::Wait),
            Ability::PickLock => Some(ActionKind::PickLock),
            Ability::Steal => Some(ActionKind::Steal),
            // A wedging is a turn of work.
            Ability::Wedge => Some(ActionKind::Wait),
            Ability::Tame => Some(ActionKind::Tame),
            Ability::Song(_) => Some(ActionKind::Song),
            Ability::Intimidate => Some(ActionKind::Intimidate),
            // Priced by its own rules (`data/rules/mark.toml`), blocked as a wait.
            Ability::Mark => Some(ActionKind::Wait),
            Ability::Forage => Some(ActionKind::Forage),
            Ability::Salvage => Some(ActionKind::Salvage),
            Ability::MerchantsEye => Some(ActionKind::Read),
            // A turn of it; each takes its own `seconds` of them.
            Ability::MakeDo | Ability::FieldForge | Ability::Rig => Some(ActionKind::Craft),
            Ability::Decipher => Some(ActionKind::Decipher),
            Ability::Scribe => Some(ActionKind::Scribe),
            Ability::Heal => Some(ActionKind::Heal),
            Ability::Vigour => Some(ActionKind::HoldBack),
            Ability::BloodMagic | Ability::Resume => Some(ActionKind::Wait),
            // The prayer is a cast's time (an altar's its own, `world/fixtures/pray.rs`).
            Ability::Pray => Some(ActionKind::Cast),
            Ability::Give => Some(ActionKind::Wear),
            Ability::Drink => Some(ActionKind::Drink),
            Ability::Gather => Some(ActionKind::Gather),
            // An order takes no time: it is priced as nothing; so does fading from sight.
            Ability::Heel | Ability::Hold | Ability::SetOn | Ability::Fade => None,
        }
    }

    /// How far a cell it aims at may be, in cells (a disc, as ranges are), with what `content`
    /// says of it; `None` for one that aims at no cell. A spell's is its data's base
    /// ([`crate::content::SpellData::base_range`]; a caster's own is [`Actor::spell_reach`]); a
    /// birth sign's active's is its talent effect's `range`
    /// ([`crate::talent::SignEffect::range`]); throwing one's voice reads `data/rules/tuning.toml`.
    pub fn reach(self, content: &Content) -> Option<i32> {
        match self {
            Ability::Spell(spell) => content.spell_of(spell).and_then(|s| s.base_range()),
            Ability::Intimidate => Some(content.intimidate().range),
            Ability::Class(ClassActive::Sic) => content.sic_range(),
            Ability::ThrowVoice => Some(content.tuning().throw_voice.range),
            Ability::Sign(active) => (content.talents().iter())
                .flat_map(|(_, talent)| &talent.effects)
                .find(|effect| effect.sign_active() == Some(active))
                .and_then(|effect| match effect {
                    TalentEffect::Sign(sign) => sign.range(),
                    _ => None,
                }),
            _ => None,
        }
    }

    /// [`Ability::reach`] at `time`: a full moon lengthens the Transfixing stare's (the flavour;
    /// [`Content::full_moon_reach`]).
    pub fn reach_at(self, content: &Content, time: crate::time::GameTime) -> Option<i32> {
        let reach = self.reach(content)?;
        Some(match self {
            Ability::Sign(SignActive::TransfixingStare) => reach + content.full_moon_reach(time),
            _ => reach,
        })
    }

    /// The action it is, aimed `dir` when it asks for a direction; `None` for one with no use
    /// yet, one that asks for a direction without it, or one that asks for a cell
    /// ([`Ability::action_at`]).
    pub fn action(self, content: &Content, dir: Option<Dir>) -> Option<Action> {
        match (self, dir) {
            (Ability::Class(active), dir) if active.aimed() => {
                dir.map(|dir| Action::Use(active, Some(dir)))
            }
            (Ability::Class(active), _) if active.aims_cell() => None,
            (Ability::Class(active), _) => Some(Action::Use(active, None)),
            (Ability::Sign(active), _) if active.aimed() => None,
            (Ability::Sign(active), _) => Some(Action::Gift(active, None)),
            (Ability::Spell(spell), _) if aimed(content, spell) || aims_item(content, spell) => {
                None
            }
            (Ability::Spell(spell), _) => Some(Action::Cast(spell_name(content, spell)?, None)),
            (Ability::Weapon(_, id), dir) => {
                let ability = content.weapon_ability(id);
                match (ability.active.map(|a| a.aim), dir) {
                    (Some(ActiveAim::Direction), Some(dir)) => {
                        Some(Action::Act(ability.id.clone(), dir))
                    }
                    (Some(ActiveAim::Nothing), _) => Some(Action::Cast(ability.id.clone(), None)),
                    _ => None,
                }
            }
            // A profession opens its screen.
            (
                Ability::Skill(_)
                | Ability::Profession(_)
                | Ability::ThrowVoice
                | Ability::Intimidate
                | Ability::Mark,
                _,
            ) => None,
            // The first thing there is to treat; the menu names one when there are several.
            (Ability::Heal, _) => Some(Action::Heal {
                what: None,
                ally: None,
            }),
            (Ability::Vigour, _) => Some(Action::UseTalent(TalentActive::Vigour)),
            (Ability::BloodMagic, _) => Some(Action::UseTalent(TalentActive::BloodMagic)),
            (Ability::Fade, _) => Some(Action::UseTalent(TalentActive::Fade)),
            (Ability::Resume, _) => Some(Action::Resume),
            (Ability::Disarm, Some(dir)) => Some(Action::Disarm(dir)),
            (Ability::Listen, Some(dir)) => Some(Action::Listen(dir)),
            (Ability::PickLock, Some(dir)) => Some(Action::PickLock(dir)),
            (Ability::Steal, Some(dir)) => Some(Action::Steal(dir)),
            (Ability::Wedge, Some(dir)) => Some(Action::Wedge(dir)),
            (Ability::Tame, Some(dir)) => Some(Action::Tame(dir)),
            (Ability::Gather, Some(dir)) => Some(Action::Gather(dir)),
            (Ability::FieldForge, Some(dir)) => Some(Action::FieldForge(Some(dir))),
            (
                Ability::Disarm
                | Ability::Listen
                | Ability::PickLock
                | Ability::Steal
                | Ability::Wedge
                | Ability::Tame
                | Ability::FieldForge
                | Ability::Gather,
                None,
            ) => None,
            (Ability::Song(id), _) => Some(Action::Sing(content.songs().get(id).id.clone())),
            (Ability::Pray, _) => Some(Action::Pray),
            (Ability::Drink, _) => Some(Action::Drink),
            (Ability::Forage, _) => Some(Action::Forage),
            // Bare, the rules ask what for.
            (Ability::MerchantsEye, _) => Some(Action::MerchantsEye(None)),
            (Ability::MakeDo, _) => Some(Action::MakeDo(None)),
            (Ability::Rig, _) => Some(Action::BareRig),
            // It asks for an item ([`Ability::action_on`]).
            (Ability::Salvage | Ability::Decipher, _) => None,
            // It asks for a spell (the scribe list).
            (Ability::Scribe, _) => None,
            (Ability::Heel, _) => Some(Action::Order(Command::Heel)),
            (Ability::Hold, _) => Some(Action::Order(Command::Hold)),
            // It asks for a cell ([`Ability::action_at`]).
            (Ability::SetOn | Ability::Give, _) => None,
        }
    }

    /// The action it is, worked or cast on inventory stack `item`, for one that asks for a stack
    /// the player carries (Identify, Decipher, Merchant's eye); `None` for any other.
    pub fn action_on(self, content: &Content, item: usize) -> Option<Action> {
        match self {
            Ability::Decipher => Some(Action::Decipher { item }),
            Ability::Salvage => Some(Action::Salvage { item }),
            Ability::Give => Some(Action::Give { item, ally: None }),
            Ability::MerchantsEye => Some(Action::MerchantsEye(Some(item))),
            Ability::MakeDo => Some(Action::MakeDo(Some(item))),
            Ability::Spell(spell) if aims_item(content, spell) => {
                Some(Action::CastOn(spell_name(content, spell)?, item))
            }
            _ => None,
        }
    }

    /// The action it is, aimed at level cell `at`, for one that asks for a cell; `None` for any
    /// other.
    pub fn action_at(self, content: &Content, at: Pos) -> Option<Action> {
        match self {
            Ability::ThrowVoice => Some(Action::ThrowVoice(at)),
            Ability::Intimidate => Some(Action::Intimidate(at)),
            Ability::Mark => Some(Action::Mark(at)),
            Ability::SetOn => Some(Action::Order(Command::SetOn(at))),
            Ability::Sign(active) if active.aimed() => Some(Action::Gift(active, Some(at))),
            Ability::Spell(spell) if aimed(content, spell) => {
                Some(Action::Cast(spell_name(content, spell)?, Some(at)))
            }
            Ability::Class(active) if active.aims_cell() => Some(Action::UseAt(active, at)),
            Ability::Weapon(_, id) => {
                let ability = content.weapon_ability(id);
                (ability.active.map(|a| a.aim) == Some(ActiveAim::Cell))
                    .then(|| Action::Cast(ability.id.clone(), Some(at)))
            }
            Ability::Sign(_)
            | Ability::Spell(_)
            | Ability::Class(_)
            | Ability::Skill(_)
            | Ability::Disarm
            | Ability::Listen
            | Ability::PickLock
            | Ability::Steal
            | Ability::Wedge
            | Ability::Tame
            | Ability::Song(_)
            | Ability::Forage
            | Ability::Profession(_)
            | Ability::Salvage
            | Ability::MerchantsEye
            | Ability::MakeDo
            | Ability::FieldForge
            | Ability::Rig
            | Ability::Decipher
            | Ability::Scribe
            | Ability::Heal
            | Ability::Vigour
            | Ability::BloodMagic
            | Ability::Fade
            | Ability::Resume
            | Ability::Pray
            | Ability::Drink
            | Ability::Gather
            | Ability::Heel
            | Ability::Hold
            | Ability::Give => None,
        }
    }

    /// Whether `actor` may use it now, as far as they themselves tell: what is about them is
    /// asked by whoever knows it (module docs).
    pub(crate) fn fit(self, actor: &Actor, content: &Content) -> Fit {
        if !self.had_by(actor, content) {
            return Fit::No;
        }
        self.unavailable(actor, content)
            .map_or(Fit::Ready, Fit::Blocked)
    }

    /// Why `actor`, who has it, cannot use it now; `None` when it can. Its own reasons come first,
    /// then a status of the actor's that blocks the kind of action it costs
    /// ([`Unavailable::While`]), then a spell's mana ([`Actor::spell_cost`]).
    fn unavailable(self, actor: &Actor, content: &Content) -> Option<Unavailable> {
        // A prayer is priced as a cast, but is none.
        let kind = self.cost().filter(|_| self != Ability::Pray);
        if kind.is_some_and(|kind| actor.hole_refuses(content, kind)) {
            return Some(Unavailable::NoMagic);
        }
        let own = match self {
            Ability::Class(active) => {
                (class_cooldown(actor, content, active).map(Unavailable::While))
                    .or_else(|| class_short(actor, content, class_cost(actor, content, active)?))
                    .or_else(|| still(actor, content, active))
                    .or_else(|| wrath_short(actor, content, active))
                    .or_else(|| {
                        // Lay on hands spends all the mana held: none is too little.
                        (active == ClassActive::LayOnHands).then(|| {
                            (actor.effects.blocking(content, ActionKind::Cast))
                                .map(Unavailable::While)
                                .or((actor.mana < 1).then_some(Unavailable::NoMana))
                        })?
                    })
            }
            // A status that denies a component it needs (Silenced a spoken one; the spell
            // components design §4), then hands too full to gesture (§8,
            // `world/magic/free_hand.rs`), then a material the pack lacks (§9,
            // `world/magic/material.rs`).
            Ability::Spell(spell) => content.spell_of(spell).and_then(|def| {
                let full = || actor.hands_full_for(content, def);
                (actor.effects.denying(content, &def.components))
                    .map(Unavailable::While)
                    .or_else(|| full().then_some(Unavailable::NoFreeHand))
                    .or_else(|| {
                        (def.material)
                            .filter(|&m| m.picks(content, &actor.inventory).is_none())
                            .map(Unavailable::NoMaterial)
                    })
            }),
            Ability::Song(id) => song_unavailable(actor, content, id),
            Ability::Sign(active) => (actor.talent_mods(content).sign.sign_cooldown(active))
                .filter(|&cooldown| actor.effects.has(cooldown))
                .map(Unavailable::While),
            Ability::Skill(_) => Some(Unavailable::NotYet),
            Ability::Weapon(_, id) => weapon_unavailable(actor, content, id),
            Ability::Heal => (crate::heal::treatable(actor, content).is_empty())
                .then_some(Unavailable::NothingToTreat),
            Ability::Gather => crate::world::unskilled(actor, content).map(Unavailable::Untrained),
            // Writing spends mana, which a status that blocks casting keeps (Raging).
            Ability::Scribe => (actor.effects)
                .blocking(content, ActionKind::Cast)
                .map(Unavailable::While),
            Ability::ThrowVoice
            | Ability::Disarm
            | Ability::Listen
            | Ability::PickLock
            | Ability::Steal
            | Ability::Wedge
            | Ability::Intimidate
            | Ability::Mark
            | Ability::Forage
            | Ability::MerchantsEye
            | Ability::MakeDo
            | Ability::FieldForge
            | Ability::Rig
            | Ability::BloodMagic
            // Had only while it can be used.
            | Ability::Resume
            // The list says what may be salvaged; the rules refuse the rest.
            | Ability::Salvage
            // Whether the pack holds an unknown scroll is the perception's to say.
            | Ability::Decipher
            // Whether the player has a companion is the perception's to say.
            | Ability::Tame
            | Ability::Drink
            // The profession's screen says why each recipe cannot be made now.
            | Ability::Profession(_)
            // Whether anyone is there to hear an order is the perception's to say.
            | Ability::Heel
            | Ability::Hold
            | Ability::SetOn
            | Ability::Give => None,
            Ability::Vigour => (actor.talent_mods(content).vigour.vigour)
                .map(|w| w.cooldown)
                .filter(|&cooldown| actor.effects.has(cooldown))
                .map(Unavailable::While),
            // Invisible already, its cooldown, or a status that blocks casting (Silenced).
            Ability::Fade => (actor.talent_mods(content).stealth.fade)
                .and_then(|fading| crate::world::fade_refused(content, actor, fading))
                .map(Unavailable::While),
            // Away from an altar (the perception asks the altar first).
            Ability::Pray => match actor.rare().faith {
                None => Some(Unavailable::Faithless),
                Some(faith) => (!content.faith(faith).hears_anywhere())
                    .then_some(Unavailable::Unanswered(faith)),
            },
        };
        own.or_else(|| {
            let kind = self.cost()?;
            // A body refuses by the action's own kind (`World::kind_of`): a prayer is priced as
            // a cast, and what blocks casting blocks it, but no body refuses it (a bear prays).
            let body = if self == Ability::Pray {
                ActionKind::Pray
            } else {
                kind
            };
            if crate::world::body_refuses(content, actor, body) {
                return Some(Unavailable::InBody(actor.creature));
            }
            let blocked = actor.effects.blocking(content, kind);
            blocked.map(Unavailable::While)
        })
        .or_else(|| match self {
            Ability::Spell(spell) => {
                let def = content.spell_of(spell)?;
                (actor.mana < actor.spell_cost(content, def)).then_some(Unavailable::NoMana)
            }
            _ => None,
        })
    }
}

/// Why `actor` cannot sing song `id` now: it costs one thing (a Virtuoso's nothing), its
/// resource (Inspire's inspiration), or its mana, which a status that blocks casting (Raging)
/// keeps from being spent. A status that blocks the `song` action (Silenced) is asked after.
fn song_unavailable(actor: &Actor, content: &Content, id: SongId) -> Option<Unavailable> {
    match actor.song(content, id)?.cost? {
        SongCost::Resource(cost) => short_of(actor, content, cost),
        SongCost::Mana(mana) => {
            let cost = actor.mana_cost(content, mana);
            let blocked = (cost > 0)
                .then(|| actor.effects.blocking(content, ActionKind::Cast))
                .flatten();
            (blocked.map(Unavailable::While)).or((actor.mana < cost).then_some(Unavailable::NoMana))
        }
    }
}

/// Whether some special room's feature offers `offer` (a spring's Drink, an altar's Pray).
fn offered(content: &Content, offer: Offer) -> bool {
    (content.room_effects().defs().iter())
        .any(|e| e.offers.as_ref().is_some_and(|(o, _)| *o == offer))
}

/// The status of `actor`'s that keeps it from using class active `active` now: its cooldown,
/// or for Rage the rage itself and what follows it.
pub(crate) fn class_cooldown(
    actor: &Actor,
    content: &Content,
    active: ClassActive,
) -> Option<StatusId> {
    let mods = actor.talent_mods(content);
    let cooldowns: Vec<StatusId> = match active {
        ClassActive::Rage => (mods.martial.rage_status(content).into_iter())
            .flat_map(|s| [Some(s), content.status(s).follows.map(|r| r.id())])
            .flatten()
            .collect(),
        // The ascetic's tricks and Smite cost
        // stamina, and Lay on hands all the mana held instead
        // (their talents' `resource`, [`short_of`]), as War cry Rage.
        ClassActive::LayOnHands
        | ClassActive::Smite
        | ClassActive::HolyWrath
        | ClassActive::WarCry
        | ClassActive::Roundhouse
        | ClassActive::StunningStrike
        | ClassActive::QuiveringPalm
        | ClassActive::StepOfTheWind
        | ClassActive::Stillness
        | ClassActive::Cackle
        | ClassActive::Sic
        | ClassActive::Charge => Vec::new(),
    };
    cooldowns.into_iter().find(|&s| actor.effects.has(s))
}

/// Stillness with nothing to end (the ascetic's): `actor` suffers none of its statuses.
fn still(actor: &Actor, content: &Content, active: ClassActive) -> Option<Unavailable> {
    if active != ClassActive::Stillness {
        return None;
    }
    let mods = actor.talent_mods(content);
    let ends = mods.martial.stillness.as_ref()?;
    (!ends.iter().any(|&s| actor.effects.has(s))).then_some(Unavailable::Still)
}

/// Why `actor` cannot use weapon ability `id` now: a triggered one fires by itself; an active
/// one while what it holds is not for it, while its cooldown lasts (none in the catalogue),
/// while it holds less stamina than the ability costs it, and while a status blocks the action
/// it is.
fn weapon_unavailable(
    actor: &Actor,
    content: &Content,
    id: WeaponAbilityId,
) -> Option<Unavailable> {
    let Some(active) = content.weapon_ability(id).active else {
        return Some(Unavailable::FiresByItself);
    };
    if !actor.holds_for(content, id) {
        return Some(Unavailable::NotSoHeld);
    }
    let cooldown = active.cooldown.filter(|&s| actor.effects.has(s));
    let stamina = content.resource_id(crate::content::STAMINA);
    let cost = stamina.map(|resource| ResourceCost {
        resource,
        amount: actor.weapon_stamina(content, id),
    });
    (cooldown.map(Unavailable::While))
        .or_else(|| short_of(actor, content, cost?))
        .or_else(|| (actor.effects.blocking(content, active.action)).map(Unavailable::While))
}

/// Whether `spell` asks for a cell before it is cast: anything but a spell on oneself.
fn aimed(content: &Content, spell: SpellId) -> bool {
    content.spell_of(spell).is_some_and(|s| s.aimed())
}

/// Whether `spell` is aimed at a corpse the caster sees.
fn aims_corpse(content: &Content, spell: SpellId) -> bool {
    content.spell_of(spell).is_some_and(|s| s.aims_corpse())
}

/// Whether `spell` is cast on a stack the caster carries (Identify).
fn aims_item(content: &Content, spell: SpellId) -> bool {
    content.spell_of(spell).is_some_and(|s| s.aims_item())
}

/// The id `spell` is cast by (`use:ID`), if the content has it.
fn spell_name(content: &Content, spell: SpellId) -> Option<String> {
    content.spell_of(spell).map(|s| s.id.clone())
}

/// What class active `active` costs `actor` in an alternative resource:
/// its talent's `resource`; `None` when it costs none. The one reading of the cost: `use_class`
/// spends it.
pub(crate) fn class_cost(
    actor: &Actor,
    content: &Content,
    active: ClassActive,
) -> Option<ResourceCost> {
    let cost = content.class_active(active)?.resource?;
    // Onrǣs' onset: a charge costs nothing (`world/classes/onset.rs`).
    if active == ClassActive::Charge && actor.onset(content).is_some() {
        return None;
    }
    Some(cost)
}

/// Why `actor` cannot use an ability that costs `cost`:
/// [`Unavailable::Short`] while they do not hold the resource or hold less than it costs.
fn short_of(actor: &Actor, content: &Content, cost: ResourceCost) -> Option<Unavailable> {
    let held = actor.held(content, cost.resource);
    (held.is_none_or(|v| v < cost.amount)).then_some(Unavailable::Short(cost.resource))
}

/// Why `actor` cannot turn Holy wrath on (`world/classes/holy_wrath.rs`): without a turn's
/// stamina, or a turn's mana. Never while it is on: used then, it ends.
fn wrath_short(actor: &Actor, content: &Content, active: ClassActive) -> Option<Unavailable> {
    let wrath = (active == ClassActive::HolyWrath)
        .then(|| actor.talent_mods(content).faith.holy_wrath)
        .flatten()
        .filter(|w| !actor.effects.has(w.status))?;
    let stamina = content.everyone_resource().map(|resource| ResourceCost {
        resource,
        amount: wrath.stamina,
    });
    (stamina.and_then(|cost| short_of(actor, content, cost)))
        .or((actor.mana < wrath.mana).then_some(Unavailable::NoMana))
}

/// [`short_of`] for a class active: an Oath its wielder holds pays the shortfall of its
/// resource in hit points (`world/classes/oath_paid.rs`), so they are never short of that one.
pub(crate) fn class_short(
    actor: &Actor,
    content: &Content,
    cost: ResourceCost,
) -> Option<Unavailable> {
    if actor.oath_pays(content, cost) {
        return None;
    }
    short_of(actor, content, cost)
}

/// One of the player's abilities, as they know it: for the abilities menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnAbility {
    pub ability: Ability,
    /// Its group in the menu: [`Ability::source_for`] the player.
    pub source: Source,
    /// Why it cannot be used now; `None` when it can.
    pub unavailable: Option<Unavailable>,
}

/// English's own word for `ability`, one the data does not name (`lang/en/lexicon/ability.toml`):
/// its base, empty where English lacks it (content made without the game's English).
fn own_word(content: &Content, ability: Ability) -> Cow<'static, str> {
    use crate::lang::Lexicon as _;
    let id = format!("ability:{}", content.ability_key(ability));
    let word = content.english().lexicon().word(&id);
    word.map_or_else(String::new, |w| w.base).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::Stack;
    use crate::test_support::{Noticed, beside, object, outfit, scene, trained, weapon_values};

    /// The menu's groups come in [`Source`]'s order; a skill with a use of its own or a recipe
    /// directory is listed as that alone; the weapon skills' come by skill, then by the value
    /// that teaches them.
    #[test]
    fn every_ability_is_registered_in_menu_order() {
        let content = crate::test_support::builtin();
        assert!(Source::ALL.is_sorted());
        let every = Ability::every(&content);
        assert!(every.is_sorted_by_key(|a| a.source()));
        for (i, a) in every.iter().enumerate() {
            assert!(!every[..i].contains(a), "{a:?} twice");
        }
        let skill = |id: &str| content.skill_id(id).expect(id);
        for (id, listed) in [
            ("steal", Ability::Steal),
            ("disable_device", Ability::Disarm),
            ("open_lock", Ability::PickLock),
            ("metalcraft", Ability::Profession(skill("metalcraft"))),
            ("woodcraft", Ability::Profession(skill("woodcraft"))),
        ] {
            assert_eq!(every.iter().filter(|&&a| a == listed).count(), 1, "{id}");
            assert!(!every.contains(&Ability::Skill(skill(id))), "{id}");
            assert_eq!(listed.source(), Source::Skill, "{id}");
        }
        for trade in [Ability::MakeDo, Ability::FieldForge, Ability::Rig] {
            assert!(every.contains(&trade), "{trade:?}");
            assert_eq!(trade.source(), Source::Skill, "{trade:?}");
        }
        let taught: Vec<(WeaponSkillId, u16)> = (every.iter())
            .filter_map(|a| match a {
                Ability::Weapon(skill, id) => Some((*skill, content.weapon_ability(*id).value)),
                _ => None,
            })
            .collect();
        assert!(taught.len() > 1 && taught.is_sorted(), "{taught:?}");
    }

    #[test]
    fn no_two_abilities_share_an_id_or_a_name() {
        let content = crate::test_support::builtin();
        let every = Ability::every(&content);
        for (i, a) in every.iter().enumerate() {
            for b in &every[i + 1..] {
                // One weapon ability may be taught by several skills: the same row.
                if matches!((a, b), (Ability::Weapon(_, x), Ability::Weapon(_, y)) if x == y) {
                    continue;
                }
                assert_ne!(a.id(&content), b.id(&content), "{a:?} and {b:?}");
                assert_ne!(a.name(&content), b.name(&content), "{a:?} and {b:?}");
            }
        }
    }

    /// Every ability says what it is good for, and one no creature considers says why. What a hole
    /// in the world refuses is magic, and a spell that harms several is of an area.
    #[test]
    fn every_ability_says_what_it_is_good_for() {
        let content = crate::test_support::builtin();
        for ability in Ability::every(&content) {
            let (tags, player_only) = ability.purpose(&content);
            assert!(!tags.is_empty(), "{ability:?}");
            assert_ne!(player_only, Some(""), "{ability:?}");
            let magic = ability != Ability::Pray
                && matches!(ability.cost(), Some(ActionKind::Cast | ActionKind::Scribe));
            assert!(!magic || tags.has(Tag::Magic), "{ability:?}");
            if let Ability::Spell(spell) = ability {
                let several = crate::content::harms_an_area(content.spell(spell));
                assert!(!several || tags.has(Tag::Area), "{ability:?}");
            }
        }
    }

    /// The check is asked of a creature as of the player: not its own, held wrong, and too short
    /// of stamina to pay; with the stamina, ready.
    #[test]
    fn whether_an_ability_fits_is_asked_of_anyone() {
        let mut w = scene("####\n#@.#\n####").world();
        let content = w.content().clone();
        let goblin = beside(&mut w, "goblin", Dir::E, 10, Noticed::ByPlayer);
        let id = |id: &str| content.weapon_ability_id(id).expect(id);
        let blades = content
            .weapon_skills()
            .id("long_blades")
            .expect("long blades");
        let strike = Ability::Weapon(blades, id("vital_strike"));
        let fit = |w: &crate::World| strike.fit(&w.state().actors[&goblin], &content);
        outfit(&mut w, goblin, []);
        let value = content.weapon_ability(id("vital_strike")).value;
        weapon_values(&mut w, goblin, &[("long_blades", value - 1)]);
        assert_eq!(fit(&w), Fit::No);
        weapon_values(&mut w, goblin, &[("long_blades", value)]);
        assert_eq!(fit(&w), Fit::Blocked(Unavailable::NotSoHeld));
        let sword = Stack::one(object(&w, "long_sword"));
        outfit(&mut w, goblin, [sword]);
        let stamina = content.everyone_resource().expect("stamina");
        let full = w.state().actors[&goblin].resource_max(&content, stamina);
        assert!(w.spend_resource(goblin, stamina, full, &mut Vec::new()));
        assert_eq!(fit(&w), Fit::Blocked(Unavailable::Short(stamina)));
        w.grant_resource(goblin, stamina);
        assert_eq!(fit(&w), Fit::Ready);
    }

    /// Every ability's description is said by a key English has, a message or a line of data
    /// each language translates, never English written in code.
    #[test]
    fn every_ability_says_its_description_by_a_key() {
        let content = crate::test_support::builtin();
        for ability in Ability::every(&content) {
            let description = ability.description(&content);
            assert_ne!(description.id, crate::lang::LITERAL, "{ability:?}");
            let english = crate::messages::english_msg(&content, &description);
            assert!(
                !english.is_empty() && !english.starts_with('['),
                "{ability:?}: {english}"
            );
        }
    }

    /// A skill's use asks for a direction or a cell, is no action without one, and costs its
    /// action's kind.
    #[test]
    fn a_use_asks_for_where_and_becomes_its_action() {
        let content = crate::test_support::builtin();
        let at = Pos::new(3, 4);
        for (ability, id, cost, action) in [
            (
                Ability::Steal,
                "steal",
                ActionKind::Steal,
                Action::Steal(Dir::W),
            ),
            (
                Ability::Disarm,
                "disarm",
                ActionKind::Disarm,
                Action::Disarm(Dir::W),
            ),
            (
                Ability::PickLock,
                "pick_lock",
                ActionKind::PickLock,
                Action::PickLock(Dir::W),
            ),
            (
                Ability::ThrowVoice,
                "throw_voice",
                ActionKind::ThrowVoice,
                Action::ThrowVoice(at),
            ),
        ] {
            let voice = ability == Ability::ThrowVoice;
            let aim = if voice { Aim::Cell } else { Aim::Direction };
            let became = match voice {
                true => ability.action_at(&content, at),
                false => ability.action(&content, Some(Dir::W)),
            };
            assert_eq!(became, Some(action), "{id}");
            assert_eq!(ability.action(&content, None), None, "{id}: without one");
            assert_eq!((ability.id(&content), ability.aim(&content)), (id, aim));
            assert_eq!(
                (ability.source(), ability.cost()),
                (Source::Skill, Some(cost)),
                "{id}"
            );
            assert_eq!(ability.reach(&content).is_some(), voice, "{id}");
        }
    }

    /// Only one trained in Steal has it to use, greyed with nobody beside them to rob.
    #[test]
    fn stealing_is_had_by_those_trained_in_it() {
        let nobody = Unavailable::NoTarget(crate::beside::Target::Mark);
        for (value, had) in [(None, None), (Some(10), Some(Some(nobody)))] {
            let mut w = scene("###\n#@#\n###").character("human,warrior").world();
            trained(&mut w, "steal", value);
            let listed = w
                .perception()
                .abilities()
                .into_iter()
                .find(|a| a.ability == Ability::Steal);
            assert_eq!(listed.map(|a| a.unavailable), had, "{value:?}");
        }
    }

    /// A class active that only a profane gift gives is listed under Profane (the rage design
    /// §6): a warrior made Kinbane.
    #[test]
    fn rage_from_a_gift_lists_under_profane() {
        let content = crate::test_support::builtin();
        let spec: crate::character::CharacterSpec = "human,warrior".parse().expect("a character");
        let mut w =
            crate::World::with_character(content, "showcase", Some(1), Some(&spec)).expect("world");
        w.apply(&Action::Profane("fury_hearted".into()));
        let rage = (w.perception().abilities().into_iter())
            .find(|a| a.ability == Ability::Class(ClassActive::Rage))
            .map(|a| a.source);
        assert_eq!(rage, Some(Source::Profane));
    }
}
