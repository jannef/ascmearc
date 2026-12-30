//! Rolled quests: a `[[quest]]`
//! whose target is drawn as the quest is given, from a **`pick`** (a pool drawn by a rule from
//! data that already exists) or a list of authored **`[[quest.variant]]`**s. The quest stays one
//! template in data; what was drawn is a [`Roll`], kept in the quest's record (saved), and
//! [`QuestDef::rolled`] makes the quest as given from the two. Texts name the roll through role
//! slots in the base form, as dialogue does (`{target:a}`, `{target:Name}`, `{branch:name}`,
//! `{where:Name}`; `docs/dev/localization.md` "Dialogue"), which it fills ([`QuestDef::words`]);
//! each text is said by its key (`content/data_line.rs`).
//!
//! - `pick = { creatures = ["cealdhlaw", ...] }`: a creature type that is no unique, from the
//!   populations of those branches the player can enter, that a floor's own danger draws there
//!   (a kill quest).
//! - `pick = { tags = ["goblin", ...] }`: a tag carried by a type in the population of a branch
//!   of the quest's campaign the player can enter (a kill quest).
//! - `pick = { objects = { class = "scrolls", loot = true } }`: an object type of that item class,
//!   with `loot` only those loot can hold (a bring quest).
//! - `[[quest.variant]]` (`id`, `target`, `weight`, `fallback`, `reveals`, `where`, and any of the
//!   texts): an authored option, drawn by weight; what it gives replaces the quest's own. A
//!   `fallback` variant is drawn only when no other can be (`world/people/quest_roll.rs`).
//!
//! A kill the player's Beast-friend talent forbids (a creature type of an animal faction, or a
//! tag one carries) is left out of the pool as the quest is given (`world/people/quest_roll.rs`).
//!
//! The pool is in content order (creature, object, and tag order; variants in file order), never
//! a hash order; the draw is the world's (`world/people/quest_roll.rs`).

use super::Content;
use super::campaign::ours;
use super::creature::CreatureId;
use super::danger;
use super::data_line::QUEST_TEXTS;
use super::dialogue::{ID_SHAPE, is_id};
use super::dialogue_line::DIALOGUE_FORMS;
use super::item_class::ItemClassId;
use super::object::ObjectId;
use super::quest::{Goal, KillTarget, QuestDef, QuestKind, QuestTexts, Reveal};
use super::traits::TRAIT_TARGET;
use crate::lang::template::Template;
use crate::lang::{Arg, Line, Phrase, Role, Segment, written_key};
use crate::text::article;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What a rolled quest drew as it was given (saved in its record): a creature type's, a tag's
/// (`trait:goblin`), or an object type's id, the variant drawn, if any, and how many it asks for.
/// Ids, not indices, so adding content keeps saves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roll {
    pub target: String,
    #[serde(default)]
    pub variant: Option<String>,
    pub count: u32,
}

/// A pool a quest's target is drawn from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The creature types that are no uniques of these branches' populations (branch ids).
    Creatures(Vec<String>),
    /// These tags.
    Tags(Vec<String>),
    /// The object types of an item class; with `loot`, those loot can hold only.
    Objects { class: ItemClassId, loot: bool },
}

/// An authored option of a rolled quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub id: String,
    /// What it asks for, as a quest's `target` is written (`wystan`, `trait:goblin`, an object).
    pub target: String,
    /// How likely it is drawn, against the others' weights.
    pub weight: u32,
    /// Drawn only when no variant that is not a fallback can be (Leofric's rats for a
    /// Beast-friend: `skeletal`).
    pub fallback: bool,
    /// The hidden location it reveals, instead of the quest's.
    pub reveals: Option<Reveal>,
    /// Where its goal lies, instead of the quest's `where`.
    pub where_: Option<String>,
    /// Its own words, each instead of the quest's.
    pub offer: Option<String>,
    pub accept: Option<String>,
    pub reminder: Option<String>,
    pub done: Option<String>,
}

/// How a quest's target is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rolled {
    Pick(Pick),
    Variants(Vec<Variant>),
}

/// A quest's `pick` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PickSpec {
    #[serde(
        default,
        deserialize_with = "super::Ref::<super::DungeonDef>::some_names"
    )]
    creatures: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    objects: Option<ObjectsSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectsSpec {
    class: super::table::Ref<super::ItemClassDef>,
    #[serde(default)]
    loot: bool,
}

/// A `[[quest.variant]]` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VariantSpec {
    id: String,
    target: String,
    weight: Option<u32>,
    #[serde(default)]
    fallback: bool,
    reveals: Option<Reveal>,
    #[serde(rename = "where")]
    where_: Option<String>,
    offer: Option<String>,
    accept: Option<String>,
    reminder: Option<String>,
    done: Option<String>,
}

/// One target a roll may draw: its id as a [`Roll`] keeps it, the variant (by index) it comes
/// from, and its weight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub target: String,
    pub variant: Option<usize>,
    pub weight: u32,
}

impl Rolled {
    /// Every target a roll may draw now, for a quest of campaign `campaign`, in content order:
    /// of the branches `open` says the player can enter, for a pick of creatures or tags. Empty
    /// when nothing is open.
    pub fn candidates(
        &self,
        content: &Content,
        campaign: Option<&str>,
        open: &dyn Fn(&str) -> bool,
    ) -> Vec<Candidate> {
        let one = |target: String| Candidate {
            target,
            variant: None,
            weight: 1,
        };
        match self {
            Rolled::Pick(Pick::Creatures(branches)) => {
                let open: Vec<&String> = branches.iter().filter(|b| open(b)).collect();
                (0..content.creature_defs().len())
                    .map(|i| CreatureId(i as u16))
                    .chain(content.layered_creatures().map(|(c, _)| c))
                    .filter(|&c| !content.creature(c).unique && content.family(c) == c)
                    .filter(|&c| content.creature(c).animated.is_none())
                    .filter(|&c| open.iter().any(|b| content.lives_in(b, c)))
                    // A family by its own id (`animated_blade`).
                    .map(|c| one(content.family_key(c).to_string()))
                    .collect()
            }
            Rolled::Pick(Pick::Tags(tags)) => {
                let open: Vec<&str> = (content.branches_of(campaign))
                    .filter(|b| open(b))
                    .collect();
                let mut tags: Vec<&String> = tags.iter().collect();
                tags.sort();
                tags.dedup();
                (tags.into_iter())
                    .filter(|tag| {
                        (content.kinds_in(tag, campaign))
                            .filter(|&c| content.creature(c).animated.is_none())
                            .any(|c| open.iter().any(|b| content.lives_in(b, c)))
                    })
                    .map(|tag| one(format!("{TRAIT_TARGET}{tag}")))
                    .collect()
            }
            Rolled::Pick(Pick::Objects { class, loot }) => (content.object_defs().iter())
                .filter(|o| o.class == *class && (!loot || o.frequency > 0 && o.sold.is_none()))
                .map(|o| one(o.id.clone()))
                .collect(),
            Rolled::Variants(variants) => (variants.iter().enumerate())
                .map(|(i, v)| Candidate {
                    target: v.target.clone(),
                    variant: Some(i),
                    weight: v.weight,
                })
                .collect(),
        }
    }
}

impl Content {
    /// The dungeon branches of campaign `campaign`'s runs (its own and those outside every
    /// campaign), in table order; no portal branch, where no quest sends anyone.
    pub(super) fn branches_of<'a>(
        &'a self,
        campaign: Option<&'a str>,
    ) -> impl Iterator<Item = &'a str> + 'a {
        (self.dungeons())
            .filter(|d| d.portal.is_none())
            .filter(move |d| ours(d.campaign.as_deref(), campaign))
            .map(|d| d.id.as_str())
    }

    /// [`Content::quest_objects`], walked once at load: every quest's objects, each rolled
    /// quest's drawn from every branch it may send the player to.
    pub(super) fn gather_quest_objects(&self) -> BTreeMap<Option<String>, BTreeSet<ObjectId>> {
        let open = |_: &str| true;
        let mut by_campaign: BTreeMap<Option<String>, BTreeSet<ObjectId>> = BTreeMap::new();
        for def in self.quests().iter() {
            let fixed = (!def.is_rolled()).then(|| def.hand_in().map(|(o, _)| o));
            let rolled =
                (def.candidates(self, &open).into_iter()).filter_map(|c| self.object_id(&c.target));
            (by_campaign.entry(def.campaign.clone()).or_default())
                .extend(fixed.flatten().into_iter().chain(rolled));
        }
        by_campaign
            .entry(None)
            .or_default()
            .extend(self.quest_unique_objects());
        by_campaign
    }

    /// Whether creature type `creature`, or another of its family, is of branch `branch`'s
    /// population and weighs something at the danger of one of its floors: one that comes only out
    /// of its depth is hardly met.
    fn lives_in(&self, branch: &str, creature: CreatureId) -> bool {
        let kin: Vec<_> = match self.creature(creature).family {
            None => vec![creature],
            of => (self.creatures.ids())
                .filter_map(|(id, def)| (def.family == of).then_some(id))
                .collect(),
        };
        (self.dungeon(branch).into_iter())
            .flat_map(|d| d.folk())
            .any(|(rule, depth, s)| {
                let kinds: Vec<_> = (kin.iter().copied())
                    .filter(|c| s.population.contains(c))
                    .collect();
                !kinds.is_empty()
                    && (self
                        .draw_candidates(&kinds, &BTreeSet::new(), &s.odds)
                        .iter())
                    .any(|&c| rule.dangers(depth).any(|d| danger::weighs(c, d)))
            })
    }
}

impl QuestDef {
    /// Whether its target is drawn as it is given.
    pub fn is_rolled(&self) -> bool {
        self.roll.is_some()
    }

    /// Every target a roll of it may draw now ([`Rolled::candidates`]); empty for a quest that
    /// is not rolled.
    pub fn candidates(&self, content: &Content, open: &dyn Fn(&str) -> bool) -> Vec<Candidate> {
        (self.roll.as_ref()).map_or_else(Vec::new, |r| {
            r.candidates(content, self.campaign.as_deref(), open)
        })
    }

    /// Its variant `id`, by index.
    pub fn variant(&self, id: &str) -> Option<(usize, &Variant)> {
        match &self.roll {
            Some(Rolled::Variants(variants)) => {
                variants.iter().enumerate().find(|(_, v)| v.id == id)
            }
            _ => None,
        }
    }

    /// The quest as given with `roll`: its goal after the drawn target, a variant's texts (and
    /// their keys), `reveals`, and `where` instead of its own, and what its texts name in
    /// `words`. A roll
    /// that names nothing of the content (a guard: saves are checked as they load) leaves it as
    /// it is.
    pub fn rolled(&self, content: &Content, roll: &Roll) -> QuestDef {
        let mut def = self.clone();
        let Ok(goal) = goal_for(content, self, &roll.target, roll.count) else {
            return def;
        };
        def.goal = goal;
        if let Some((_, v)) = roll.variant.as_deref().and_then(|id| self.variant(id)) {
            let pick =
                |own: &Option<String>, quest: &String| own.clone().unwrap_or_else(|| quest.clone());
            def.texts = QuestTexts {
                offer: pick(&v.offer, &self.texts.offer),
                accept: v.accept.clone().or_else(|| self.texts.accept.clone()),
                reminder: pick(&v.reminder, &self.texts.reminder),
                done: pick(&v.done, &self.texts.done),
            };
            if let Some(r) = &v.reveals {
                def.reveals = vec![r.clone()];
            }
            if v.where_.is_some() {
                def.where_ = v.where_.clone();
            }
            let theirs = [&v.offer, &v.accept, &v.reminder, &v.done, &v.where_];
            for (field, text) in QUEST_TEXTS.into_iter().zip(theirs) {
                if text.is_some() {
                    let key =
                        super::data_line::quest(&self.id, &format!("variant.{}.{field}", v.id));
                    def.variant_keys.insert(field, key);
                }
            }
        }
        // Its words name the draw: `where` is a line of its own, naming the rest.
        def.words = words(content, &def, &roll.target);
        let where_ = def.where_.as_ref().map(|_| def.said(WHERE));
        def.words
            .insert(WHERE.into(), where_.unwrap_or(Arg::empty()));
        // As given, it is drawn: nothing about it is rolled any more.
        def.roll = None;
        def
    }
}

/// The goal of `def` (a template) after target `target` and count `count`.
fn goal_for(content: &Content, def: &QuestDef, target: &str, count: u32) -> Result<Goal, String> {
    Ok(match &def.goal {
        Goal::Kill { level, what, .. } => Goal::Kill {
            target: kill_target(content, target)?,
            count,
            level: level.clone(),
            what: what.clone(),
        },
        Goal::Bring { to, .. } => Goal::Bring {
            object: object(content, target)?,
            count,
            to: *to,
        },
        other => other.clone(),
    })
}

/// A kill target as a quest writes it: a creature type, or `trait:` and a trait some type has.
fn kill_target(content: &Content, target: &str) -> Result<KillTarget, String> {
    match target.strip_prefix(TRAIT_TARGET) {
        Some(tag) if content.kinds_tagged(tag).next().is_some() => {
            Ok(KillTarget::Trait(tag.into()))
        }
        Some(tag) => Err(format!("trait `{tag}`: no creature has it")),
        None => (content.creature_id(target))
            .filter(|_| target != "player")
            .map(KillTarget::Creature)
            .ok_or_else(|| format!("unknown creature `{target}`")),
    }
}

fn object(content: &Content, target: &str) -> Result<ObjectId, String> {
    content
        .object_id(target)
        .ok_or_else(|| format!("unknown object `{target}`"))
}

/// Whether roll `roll` names only what `content` has, for quest `def` (a guard for saves).
pub(crate) fn roll_known(content: &Content, def: &QuestDef, roll: &Roll) -> bool {
    let variant = roll
        .variant
        .as_deref()
        .is_none_or(|v| def.variant(v).is_some());
    variant && goal_for(content, def, &roll.target, roll.count).is_ok()
}

/// What a quest's slots name, for one roll: its args by role.
type Words = BTreeMap<Role, Arg>;

/// The roles a rolled quest's texts may name (module docs).
pub(super) const ROLES: [&str; 5] = ["target", "count", "members", "branch", WHERE];

/// The role of the filled `where`.
const WHERE: &str = "where";

/// The words of quest `def` (with its goal after the roll) for target `target`, `where` aside:
/// `target`, what it is after as a phrase counted as it asks; `count`; `members`, a tag's
/// types; `branch`, the first branch it lives in.
fn words(content: &Content, def: &QuestDef, target: &str) -> Words {
    let mut words = Words::new();
    let mut put = |role: &'static str, arg: Arg| {
        words.insert(Role::new(role), arg);
    };
    match &def.goal {
        Goal::Kill {
            target: kill,
            count,
            what,
            ..
        } => {
            let named = match (what, kill) {
                // Called as the quest says, one or many alike.
                (Some(_), _) => content.quest_what_phrase(&def.id),
                (None, KillTarget::Creature(c)) => {
                    let one = Phrase::id(format!("creature:{}", content.creature(*c).id));
                    one.count(*count)
                }
                (None, KillTarget::Trait(tag)) => content.trait_phrase(tag).count(*count),
            };
            put("target", Arg::Phrase(named));
            put("count", Arg::Number(i64::from(*count)));
            if let KillTarget::Trait(tag) = kill {
                put("members", Arg::List(def.member_phrases(content, tag)));
            }
            let branch = branch_of(content, def, kill).unwrap_or_default();
            put("branch", Arg::id(branch));
        }
        Goal::Bring { object, count, .. } => {
            let what = Phrase::id(format!("object:{}", content.object(*object).id));
            put("target", Arg::Phrase(what.count(*count)));
            put("count", Arg::Number(i64::from(*count)));
        }
        _ => put("target", Arg::id(target)),
    }
    words
}

/// The name of the first branch the kill target `kill` lives in: of the pick's, in its order,
/// for a pick of creatures; else of the quest's campaign's, in table order.
fn branch_of(content: &Content, def: &QuestDef, kill: &KillTarget) -> Option<String> {
    let lives = |b: &str| match kill {
        KillTarget::Creature(c) => content.lives_in(b, *c),
        KillTarget::Trait(tag) => {
            (content.kinds_in(tag, def.campaign.as_deref())).any(|c| content.lives_in(b, c))
        }
    };
    let found = match &def.roll {
        Some(Rolled::Pick(Pick::Creatures(branches))) => {
            branches.iter().map(String::as_str).find(|b| lives(b))
        }
        _ => content
            .branches_of(def.campaign.as_deref())
            .find(|b| lives(b)),
    };
    found.map(|b| content.place_name(b))
}

/// `text` with its slots filled from `words`, in English: what the giver says. A text is said by
/// a person, so its slots take the base form only (`{target:a}`, `{target:Name}`,
/// `{branch:name}`: [`DIALOGUE_FORMS`]) and name only [`ROLES`]; a placeholder of the old shape
/// (`{a_target}`), an unknown role or form, or one `words` lacks, is an error naming it.
fn fill(content: &Content, text: &str, words: &Words) -> Result<String, String> {
    if let Some(old) = old_placeholder(text) {
        return Err(format!(
            "`{{{old}}}`: a slot is `{{role:form}}`, `{{target:a}}`"
        ));
    }
    let line = Line::parse(text);
    for segment in line.segments() {
        if let Segment::Slot { role, form } = segment {
            if !ROLES.contains(&role.as_str()) {
                return Err(format!("unknown role `{role}` in `{{{role}:{form}}}`"));
            }
            if !DIALOGUE_FORMS.contains(&form.to_lowercase().as_str()) || form == "address" {
                let forms = (DIALOGUE_FORMS.iter())
                    .filter(|f| **f != "address")
                    .copied()
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!("`{{{role}:{form}}}`: a quest's text takes {forms}"));
            }
        }
    }
    let english = content.english();
    (english.try_line(
        &Template::Line(line),
        words,
        content.lexicon(),
        &written_key,
    ))
    .map_err(|e| format!("\"{text}\": {e}"))
}

/// A placeholder of the shape before roles (`{target}`, `{A_target}`), if `text` has one.
pub(super) fn old_placeholder(text: &str) -> Option<&str> {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after.find('}')?;
        let inner = &after[..close];
        if !inner.is_empty() && inner.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Some(inner);
        }
        rest = after;
    }
    None
}

/// Parses a quest's `pick` (for a quest of kind `kind` in campaign `campaign`).
pub(super) fn parse_pick(
    spec: PickSpec,
    kind: QuestKind,
    content: &Content,
    campaign: Option<&str>,
) -> Result<Pick, String> {
    let want = |k: QuestKind, what: &str| {
        if kind == k {
            Ok(())
        } else {
            Err(format!("a pick of {what} is for a {} quest", k.id()))
        }
    };
    match (spec.creatures, spec.tags, spec.objects) {
        (Some(branches), None, None) => {
            want(QuestKind::Kill, "creatures")?;
            for b in &branches {
                let d = content.dungeon(b).expect("a `Ref` read it");
                if d.portal.is_some() {
                    return Err(format!("`pick`: `{b}` is a pit's, no dungeon branch"));
                }
                if !ours(d.campaign.as_deref(), campaign) {
                    return Err(format!("`pick`: branch `{b}` is another campaign's"));
                }
            }
            Ok(Pick::Creatures(branches))
        }
        (None, Some(tags), None) => {
            want(QuestKind::Kill, "tags")?;
            for tag in &tags {
                super::quest::check_trait(content, campaign, tag)?;
            }
            Ok(Pick::Tags(tags))
        }
        (None, None, Some(objects)) => {
            want(QuestKind::Bring, "objects")?;
            Ok(Pick::Objects {
                class: objects.class.id(),
                loot: objects.loot,
            })
        }
        _ => Err("`pick` has exactly one of `creatures`, `tags`, and `objects`".into()),
    }
}

/// Parses a quest's variants (for a quest of kind `kind` in campaign `campaign`).
pub(super) fn parse_variants(
    specs: Vec<VariantSpec>,
    kind: QuestKind,
    content: &Content,
    campaign: Option<&str>,
) -> Result<Vec<Variant>, String> {
    let mut variants: Vec<Variant> = Vec::new();
    for spec in specs {
        let bad = |m: String| format!("variant `{}`: {m}", spec.id);
        if !is_id(&spec.id) {
            return Err(bad(ID_SHAPE.into()));
        }
        if variants.iter().any(|v| v.id == spec.id) {
            return Err(bad("a second variant of that id".into()));
        }
        match kind {
            QuestKind::Kill => {
                if let Some(tag) = spec.target.strip_prefix(TRAIT_TARGET) {
                    super::quest::check_trait(content, campaign, tag).map_err(bad)?;
                } else {
                    kill_target(content, &spec.target).map_err(bad)?;
                }
            }
            QuestKind::Bring => _ = object(content, &spec.target).map_err(bad)?,
            _ => return Err(format!("a {} quest has no variants", kind.id())),
        }
        let weight = spec.weight.unwrap_or(1);
        let reveals = match spec.reveals {
            Some(r) => Some(super::quest::reveal(content, campaign, r).map_err(bad)?),
            None => None,
        };
        variants.push(Variant {
            id: spec.id,
            target: spec.target,
            weight,
            fallback: spec.fallback,
            reveals,
            where_: spec.where_,
            offer: spec.offer,
            accept: spec.accept,
            reminder: spec.reminder,
            done: spec.done,
        });
    }
    if variants.is_empty() {
        return Err("a quest's variants are at least one".into());
    }
    // The draw sums the weights in a `u32`.
    if crate::rng::weight_sum(variants.iter().map(|v| v.weight)).is_none() {
        return Err(crate::rng::WEIGHTS_OVERFLOW.into());
    }
    Ok(variants)
}

/// The checks of a rolled quest `def`, made for every target its pool can hold (whatever the
/// player can reach): its pool is not empty, and every text fills with no unknown or unclosed
/// placeholder.
pub(super) fn check(content: &Content, def: &QuestDef) -> Result<(), String> {
    let all = def.candidates(content, &|_| true);
    if all.is_empty() {
        return Err("`pick`: the pool is empty".into());
    }
    for c in &all {
        let variant = c.variant.and_then(|i| match &def.roll {
            Some(Rolled::Variants(v)) => Some(v[i].id.clone()),
            _ => None,
        });
        let roll = Roll {
            target: c.target.clone(),
            variant,
            count: def.count(),
        };
        check_roll(content, def, &roll).map_err(|e| format!("drawing `{}`: {e}", c.target))?;
    }
    Ok(())
}

/// Checks one roll of `def`: as [`check`] says.
fn check_roll(content: &Content, def: &QuestDef, roll: &Roll) -> Result<(), String> {
    let goal = goal_for(content, def, &roll.target, roll.count)?;
    // Fill as `rolled` does, but strictly, so a bad placeholder is an error.
    let mut raw = def.clone();
    raw.goal = goal;
    let variant = roll
        .variant
        .as_deref()
        .and_then(|v| def.variant(v))
        .map(|(_, v)| v);
    let texts = [
        variant
            .and_then(|v| v.offer.clone())
            .unwrap_or_else(|| def.texts.offer.clone()),
        variant
            .and_then(|v| v.reminder.clone())
            .unwrap_or_else(|| def.texts.reminder.clone()),
        variant
            .and_then(|v| v.done.clone())
            .unwrap_or_else(|| def.texts.done.clone()),
    ];
    let accept = variant
        .and_then(|v| v.accept.clone())
        .or_else(|| def.texts.accept.clone());
    let where_ = variant
        .and_then(|v| v.where_.clone())
        .or_else(|| def.where_.clone());
    raw.where_ = where_.clone();
    let mut words = words(content, &raw, &roll.target);
    if let Some(w) = &where_ {
        if Line::parse(w).roles().contains(&WHERE) {
            return Err("`where` cannot name `where`".into());
        }
        fill(content, w, &words)?;
    }
    // `where` is checked on its own above; the texts that name it are checked with it empty.
    words.insert(WHERE.into(), Arg::empty());
    for text in texts.iter().chain(accept.iter()) {
        fill(content, text, &words)?;
    }
    Ok(())
}

/// One creature called `name` with its article: "a goblin war chief"; a unique's ("the fire
/// drake"), or a unique's proper name alone ("Black Wystan").
pub fn one_of(name: &str, unique: bool) -> String {
    match (unique, name.chars().next()) {
        (true, Some(c)) if c.is_uppercase() => name.to_string(),
        (true, _) => format!("the {name}"),
        (false, _) => format!("{} {name}", article(name)),
    }
}
