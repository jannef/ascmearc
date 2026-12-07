//! The profane gifts (docs/design/profane-gifts.md §6; `docs/dev/profane-gifts.md`): the
//! permanent changes to the body a layer boss's corpse draws, one file each in `data/profane/`.
//!
//! A gift is a talent: each is registered in the [`TalentBook`] as a talent of the `profane` tree,
//! `granted` (never picked) and a `flaw` when it is a bane, so what it does is read through
//! `TalentMods` where its rule lives, and a save holds it in `Actor::boons` as any talent given
//! for life. [`ProfaneTable`] adds what a talent lacks: the kind, the tier and weight a draw
//! reads, the lines, and the relations (`excludes`, made symmetric here between gifts, and free to
//! name any talent; `replaces`; `undoes`).
//!
//! A **signature** gift (`only`, weight 0) is one creature's own, given sure by its corpse's
//! `on_eat.gives` and never drawn; [`check_signatures`] ties the two together once creatures have
//! loaded. A profane corpse's draws are its `on_eat.profane` ([`ProfaneRolls`]). The whole
//! table is checked too ([`check_coverage`]): each tier holds a drawn gift of each kind, so no
//! roll is ever sure of its kind.

use super::talent::{Needs, TalentBook, TalentDef, TalentEffect, TalentId};
use super::{Content, ContentError};
use crate::talent::{
    BeastEffect, GrowthEffect, MagicEffect, OffenceEffect, ResourceEffect, VigourEffect,
};
use serde::Deserialize;
use std::collections::BTreeMap;

/// What a gift is to its holder: the wiki's grouping and the Talents page's mark (a bane is a
/// flaw).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GiftKind {
    Boon,
    Mixed,
    Bane,
}

impl GiftKind {
    pub const ALL: [GiftKind; 3] = [GiftKind::Boon, GiftKind::Mixed, GiftKind::Bane];

    /// The id in data and dumps: `boon`, `mixed`, `bane`.
    pub const fn id(self) -> &'static str {
        match self {
            GiftKind::Boon => "boon",
            GiftKind::Mixed => "mixed",
            GiftKind::Bane => "bane",
        }
    }
}

/// The table a meal's roll draws a gift from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GiftTier {
    Lesser,
    Greater,
    Dire,
}

impl GiftTier {
    pub const ALL: [GiftTier; 3] = [GiftTier::Lesser, GiftTier::Greater, GiftTier::Dire];

    /// The id in data and dumps: `lesser`, `greater`, `dire`.
    pub const fn id(self) -> &'static str {
        match self {
            GiftTier::Lesser => "lesser",
            GiftTier::Greater => "greater",
            GiftTier::Dire => "dire",
        }
    }
}

/// A profane gift: its talent and what the table adds to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GiftDef {
    /// The talent it is (name, description, effects).
    pub talent: TalentId,
    pub id: String,
    pub kind: GiftKind,
    pub tier: GiftTier,
    /// Its weight within its tier, 1 to 100.
    pub weight: u16,
    /// Said as it takes, before "You are <name>."
    pub line: String,
    /// Said when another gift's `replaces` or `undoes` takes it.
    pub undone: Option<String>,
    /// Said in place of `line` when its `undoes` takes a gift held.
    pub instead: Option<String>,
    /// The talents it cannot be held with: gifts (symmetric) or any other talent (Rage).
    pub excludes: Vec<TalentId>,
    /// The gifts it takes away as it is taken.
    pub replaces: Vec<TalentId>,
    /// The gifts it takes away instead of being taken, when one is held.
    pub undoes: Vec<TalentId>,
    /// The races it is never drawn for, by id.
    pub not_for: Vec<String>,
    /// The creature whose corpse gives it, sure (a signature, weight 0, never drawn).
    pub only: Option<String>,
    /// The campaign whose `data/profane/` holds it (`None`: shared).
    pub campaign: Option<String>,
}

impl GiftDef {
    /// Whether a meal's roll may draw it: every gift but a signature.
    pub fn drawn(&self) -> bool {
        self.weight > 0
    }
}

/// A profane corpse's draws (`on_eat.profane = { rolls = 1, tiers = { lesser = 100 } }`,
/// docs/design/profane-gifts.md §7.1): how many rolls, and each roll's odds of each tier in
/// percent, summing to 100.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfaneRolls {
    pub rolls: u8,
    pub tiers: BTreeMap<GiftTier, u8>,
}

impl ProfaneRolls {
    /// At least one roll, and tier weights summing to 100.
    pub(super) fn check(&self) -> Result<(), String> {
        if self.rolls == 0 {
            return Err("`profane` needs at least one roll".into());
        }
        let sum: u32 = self.tiers.values().map(|&w| u32::from(w)).sum();
        if sum != 100 {
            return Err(format!("`profane` tier weights sum to {sum}, not 100"));
        }
        Ok(())
    }

    /// The odds of `tier`, in percent.
    pub fn weight(&self, tier: GiftTier) -> u8 {
        self.tiers.get(&tier).copied().unwrap_or(0)
    }
}

/// Every gift, in path order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfaneTable {
    gifts: Vec<GiftDef>,
    by_talent: BTreeMap<TalentId, usize>,
}

impl ProfaneTable {
    pub fn is_empty(&self) -> bool {
        self.gifts.is_empty()
    }

    /// Every gift, in path order.
    pub fn iter(&self) -> impl Iterator<Item = &GiftDef> {
        self.gifts.iter()
    }

    /// The gift talent `talent` is, if it is one.
    pub fn gift(&self, talent: TalentId) -> Option<&GiftDef> {
        self.by_talent.get(&talent).map(|&i| &self.gifts[i])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GiftFile {
    #[serde(default)]
    gift: Vec<GiftSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GiftSpec {
    id: String,
    name: String,
    kind: GiftKind,
    tier: GiftTier,
    weight: u16,
    description: String,
    line: String,
    undone: Option<String>,
    instead: Option<String>,
    #[serde(default)]
    effects: Vec<GiftEffectSpec>,
    #[serde(default)]
    excludes: Vec<String>,
    #[serde(default)]
    replaces: Vec<String>,
    #[serde(default)]
    undoes: Vec<String>,
    #[serde(default)]
    not_for: Vec<String>,
    only: Option<String>,
}

/// One gift effect as written: a talent effect, what of the body it needs, if anything
/// (`needs = "slots"`, the default for the slot effects: dormant in a body without slots, a
/// beast's; `TalentDef::needs_slots`), and the status it counts only under, if any (`while =
/// "raging"`, as a talent's: `TalentDef::effects_while`).
#[derive(Deserialize)]
struct GiftEffectSpec {
    #[serde(default)]
    needs: Option<BodyNeed>,
    #[serde(rename = "while", default)]
    under: Option<String>,
    #[serde(flatten)]
    effect: TalentEffect,
}

/// What of the body a gift's effect needs to do anything.
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum BodyNeed {
    /// Equipment slots: a body whose type is `sapient` (`content::SAPIENT`).
    Slots,
}

/// The tree the gifts are talents of.
const TREE: &str = "profane";

/// Whether a gift may not carry `effect`: one handed out once that could not be taken back
/// cleanly, or a class's or a pick's business (§6.4). `stat` is the one hand-out allowed.
fn forbidden(effect: &TalentEffect) -> bool {
    effect.is_handed_down()
        || matches!(
            effect,
            TalentEffect::Vigour(VigourEffect::MaxHpPerLevels { .. })
                | TalentEffect::Magic(MagicEffect::MaxManaPerLevels { .. })
                | TalentEffect::Growth(GrowthEffect::WeaponValues { .. })
                | TalentEffect::Offence(OffenceEffect::WeaponMarks { .. })
                | TalentEffect::Growth(GrowthEffect::ExtraPick { .. })
                | TalentEffect::Growth(GrowthEffect::FreePick { .. })
                | TalentEffect::Growth(GrowthEffect::SchoolMarks { .. })
                | TalentEffect::Growth(GrowthEffect::SkillRolls { .. })
                | TalentEffect::Growth(GrowthEffect::TakeUpSkills { .. })
                | TalentEffect::Growth(GrowthEffect::Trains { .. })
                | TalentEffect::Resource(ResourceEffect::GrantsResource { .. })
                | TalentEffect::Beast(BeastEffect::Companion)
                | TalentEffect::Growth(GrowthEffect::XpPercent { .. })
                // No gift makes the player immune (the ratfolk craving is the one way).
                | TalentEffect::Vigour(VigourEffect::Immune { .. })
        )
}

/// Reads `data/profane/` into the table and registers each gift as a talent of the `profane`
/// tree in `book`. Content without talents has no gifts.
pub(super) fn parse<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    book: &mut TalentBook,
    content: &Content,
) -> Result<ProfaneTable, ContentError> {
    let mut specs: Vec<(&str, GiftSpec)> = Vec::new();
    for (file, text) in files {
        let parsed: GiftFile =
            toml::from_str(text).map_err(|e| ContentError::new(file, e.to_string()))?;
        specs.extend(parsed.gift.into_iter().map(|g| (file, g)));
    }
    let mut table = ProfaneTable::default();
    if specs.is_empty() || book.is_empty() {
        return Ok(table);
    }
    let tree = (book.tree_id(TREE)).ok_or_else(|| {
        ContentError::new(
            specs[0].0,
            "gifts need the `profane` tree in data/talents/trees/",
        )
    })?;
    // Every gift a talent first, so a relation may name one defined after it.
    for (file, spec) in &specs {
        let err = |m: String| ContentError::new(file, format!("gift `{}`: {m}", spec.id));
        if spec.id.is_empty() || spec.id.contains(':') || spec.id.contains(char::is_whitespace) {
            return Err(err("no gift id".into()));
        }
        if book.id(&spec.id).is_some() {
            return Err(err("its id is a talent's already".into()));
        }
        // A signature weighs 0 (never drawn); every other gift 1 to 100.
        match (&spec.only, spec.weight) {
            (Some(_), 0) => {}
            (Some(_), _) => return Err(err("a gift with `only` weighs 0".into())),
            (None, w) if !(1..=100).contains(&w) => {
                return Err(err(format!("weight {w} is not 1 to 100")));
            }
            (None, _) => {}
        }
        let (mut effects, mut effects_while, mut needs_slots) =
            (Vec::new(), Vec::new(), Vec::new());
        for e in &spec.effects {
            let effect = &e.effect;
            effect.check(content, None).map_err(err)?;
            if forbidden(effect) {
                return Err(err(format!("a gift may not carry {effect:?}")));
            }
            let Some(name) = &e.under else {
                if e.needs == Some(BodyNeed::Slots) || effect.needs_slots() {
                    needs_slots.push(effects.len());
                }
                effects.push(effect.clone());
                continue;
            };
            if e.needs.is_some() || !effect.may_be_conditional() {
                return Err(err(format!(
                    "`while = \"{name}\"` may not go with {effect:?}"
                )));
            }
            match content.status_id(name) {
                Some(status) => effects_while.push((status, effect.clone())),
                // Content without statuses has nothing to check it by: it does nothing.
                None if content.status_ids().next().is_none() => {}
                None => return Err(err(format!("`while` names an unknown status `{name}`"))),
            }
        }
        if let Some(race) = (spec.not_for.iter())
            .find(|r| !content.races().list.is_empty() && content.race(r).is_none())
        {
            return Err(err(format!("`not_for` names an unknown race `{race}`")));
        }
        let talent = book.add(TalentDef {
            id: spec.id.clone(),
            name: spec.name.clone(),
            tree,
            choice: None,
            description: spec.description.clone(),
            needs: Needs::default(),
            effects,
            effects_while,
            needs_slots,
            systems: Vec::new(),
            granted: true,
            flaw: spec.kind == GiftKind::Bane,
            resource: None,
            side: None,
        });
        table.by_talent.insert(talent, table.gifts.len());
        table.gifts.push(GiftDef {
            talent,
            id: spec.id.clone(),
            kind: spec.kind,
            tier: spec.tier,
            weight: spec.weight,
            line: spec.line.clone(),
            undone: spec.undone.clone(),
            instead: spec.instead.clone(),
            excludes: Vec::new(),
            replaces: Vec::new(),
            undoes: Vec::new(),
            not_for: spec.not_for.clone(),
            only: spec.only.clone(),
            campaign: super::campaign::of_path(file).map(str::to_string),
        });
    }
    // The relations, each naming another gift; `excludes` may name any talent (the rage design
    // §6: a gift may be kept from one who holds a talent).
    for (i, (file, spec)) in specs.iter().enumerate() {
        let err = |m: String| ContentError::new(file, format!("gift `{}`: {m}", spec.id));
        let resolve = |field: &str, ids: &[String]| -> Result<Vec<TalentId>, ContentError> {
            let any_talent = field == "excludes";
            let mut out = Vec::new();
            for id in ids {
                let gift = if any_talent {
                    (book.id(id)).ok_or_else(|| err(format!("`{field}` names no talent `{id}`")))?
                } else {
                    (book.id(id))
                        .filter(|t| table.by_talent.contains_key(t))
                        .ok_or_else(|| err(format!("`{field}` names no gift `{id}`")))?
                };
                if *id == spec.id {
                    return Err(err(format!("`{field}` names the gift itself")));
                }
                if !out.contains(&gift) {
                    out.push(gift);
                }
            }
            Ok(out)
        };
        let excludes = resolve("excludes", &spec.excludes)?;
        let replaces = resolve("replaces", &spec.replaces)?;
        let undoes = resolve("undoes", &spec.undoes)?;
        if !undoes.is_empty() && spec.instead.is_none() {
            return Err(err("`undoes` asks for an `instead` line".into()));
        }
        for taken in replaces.iter().chain(&undoes) {
            let other = &table.gifts[table.by_talent[taken]];
            if other.undone.is_none() {
                return Err(err(format!(
                    "takes `{}` away, which has no `undone` line",
                    other.id
                )));
            }
        }
        let me = table.gifts[i].talent;
        // Symmetric between gifts only: a talent that is no gift has no `excludes`.
        for other in &excludes {
            let Some(&j) = table.by_talent.get(other) else {
                continue;
            };
            if !table.gifts[j].excludes.contains(&me) {
                table.gifts[j].excludes.push(me);
            }
        }
        let gift = &mut table.gifts[i];
        for other in excludes {
            if !gift.excludes.contains(&other) {
                gift.excludes.push(other);
            }
        }
        gift.replaces = replaces;
        gift.undoes = undoes;
    }
    check_acyclic(&table, &specs)?;
    check_coverage(&table)?;
    Ok(table)
}

/// Each tier holds at least one drawn gift of each kind (docs/design/profane-gifts.md §6.5): a
/// boon, a mixed gift, and a bane, so every roll is a gamble.
fn check_coverage(table: &ProfaneTable) -> Result<(), ContentError> {
    for tier in GiftTier::ALL {
        for kind in GiftKind::ALL {
            if !(table.iter()).any(|g| g.drawn() && g.tier == tier && g.kind == kind) {
                return Err(ContentError::new(
                    "data/profane/",
                    format!("the {} tier holds no drawn {} gift", tier.id(), kind.id()),
                ));
            }
        }
    }
    Ok(())
}

/// Ties the signatures to their corpses, once creatures have loaded: a creature's `on_eat.gives`
/// names a gift whose `only` is that creature, and a gift's `only` names a creature whose `gives`
/// is that gift, of the gift's own campaign (or shared). A signature is never taken away by
/// another gift's `replaces` or `undoes`. Content without gifts (no talent table) checks nothing:
/// its corpses' `gives` give nothing.
pub(super) fn check_signatures(content: &Content) -> Result<(), ContentError> {
    let table = content.profane();
    if table.is_empty() {
        return Ok(());
    }
    let book = content.talents();
    let gift_of = |id: &str| book.id(id).and_then(|t| table.gift(t));
    for creature in content.creature_defs() {
        let Some(gives) = creature.on_eat.as_ref().and_then(|e| e.gives.as_deref()) else {
            continue;
        };
        let err = |m: String| {
            ContentError::new(
                "data/creatures/",
                format!("creature `{}`: {m}", creature.id),
            )
        };
        let gift = gift_of(gives).ok_or_else(|| err(format!("`gives` names no gift `{gives}`")))?;
        if gift.only.as_deref() != Some(creature.id.as_str()) {
            return Err(err(format!(
                "`gives` names `{gives}`, whose `only` is not it"
            )));
        }
    }
    for gift in table.iter() {
        let err =
            |m: String| ContentError::new("data/profane/", format!("gift `{}`: {m}", gift.id));
        if let Some(only) = &gift.only {
            let creature = (content.creature_id(only))
                .map(|c| content.creature(c))
                .ok_or_else(|| err(format!("`only` names no creature `{only}`")))?;
            let gives = creature.on_eat.as_ref().and_then(|e| e.gives.as_deref());
            if gives != Some(gift.id.as_str()) {
                return Err(err(format!(
                    "`only` names `{only}`, whose corpse does not give it"
                )));
            }
            if gift.campaign.is_some() && creature.campaign != gift.campaign {
                return Err(err(format!("`only` names `{only}`, of another campaign")));
            }
        }
        for taken in gift.replaces.iter().chain(&gift.undoes) {
            if table.gift(*taken).is_some_and(|g| g.only.is_some()) {
                return Err(err("`replaces` or `undoes` names a signature".into()));
            }
        }
    }
    Ok(())
}

/// `replaces` and `undoes` together never lead from a gift back to itself.
fn check_acyclic(table: &ProfaneTable, specs: &[(&str, GiftSpec)]) -> Result<(), ContentError> {
    for (start, gift) in table.gifts.iter().enumerate() {
        let mut seen = vec![false; table.gifts.len()];
        let mut stack: Vec<usize> = Vec::new();
        let next = |g: &GiftDef| -> Vec<usize> {
            (g.replaces.iter().chain(&g.undoes))
                .map(|t| table.by_talent[t])
                .collect()
        };
        stack.extend(next(gift));
        while let Some(i) = stack.pop() {
            if i == start {
                return Err(ContentError::new(
                    specs[start].0,
                    format!(
                        "gift `{}`: `replaces` and `undoes` lead back to it",
                        gift.id
                    ),
                ));
            }
            if !std::mem::replace(&mut seen[i], true) {
                stack.extend(next(&table.gifts[i]));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{GiftKind, GiftTier};
    use crate::content::{Content, ContentFiles};

    /// The built-in content with `data/profane/` replaced by `gifts` and a plain gift of each
    /// tier and kind (the coverage the loader asks of a whole table).
    fn load(gifts: &[(&str, &str)]) -> Result<Content, String> {
        let mut cover = Vec::new();
        for tier in GiftTier::ALL {
            for kind in GiftKind::ALL {
                let id = format!("cover_{}_{}", tier.id(), kind.id());
                let text = gift(&id, "")
                    .replace("\"boon\"", &format!("\"{}\"", kind.id()))
                    .replace("\"lesser\"", &format!("\"{}\"", tier.id()));
                cover.push((id, text));
            }
        }
        let cover = cover.iter().map(|(i, t)| (i.as_str(), t.as_str()));
        load_bare(cover.chain(gifts.iter().copied()))
    }

    /// The built-in content with `data/profane/` replaced by `gifts` alone.
    fn load_bare<'a>(
        gifts: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Content, String> {
        let mut files = ContentFiles::builtin();
        files.remove("data/profane/");
        for (name, text) in gifts {
            files.insert(&format!("data/profane/{name}.toml"), text);
        }
        Content::load(&files).map_err(|e| e.to_string())
    }

    fn gift(id: &str, extra: &str) -> String {
        format!(
            "[[gift]]\nid = \"{id}\"\nname = \"{id}\"\nkind = \"boon\"\ntier = \"lesser\"\n\
             weight = 5\ndescription = \"d\"\nline = \"l\"\nundone = \"u\"\n{extra}"
        )
    }

    #[test]
    fn the_gifts_are_talents_of_the_profane_tree_and_excludes_is_symmetric() {
        let content = crate::test_support::builtin();
        let book = content.talents();
        let id = |name: &str| book.id(name).expect(name);
        let profane = content.profane();
        let thick = profane.gift(id("thick_blooded")).expect("a gift");
        assert_eq!(thick.excludes, vec![id("glass_boned"), id("paper_skinned")]);
        let thin = profane.gift(id("paper_skinned")).expect("a gift");
        assert_eq!(thin.excludes, vec![id("thick_blooded"), id("scaled")]);
        let def = book.get(id("paper_skinned"));
        assert!(def.granted && def.flaw);
        assert!(!book.get(id("oak_hearted")).flaw);
        assert!(profane.gift(id("hardy")).is_none());
    }

    #[test]
    fn the_loader_refuses_a_bad_gift() {
        let refused = |gifts: &[(&str, &str)], says: &str| {
            let e = load(gifts).expect_err(says);
            assert!(e.contains(says), "{e}");
        };
        refused(&[("hardy", &gift("hardy", ""))], "a talent's already");
        refused(
            &[("a", &gift("a", "").replace("weight = 5", "weight = 0"))],
            "not 1 to 100",
        );
        refused(
            &[("a", &gift("a", "excludes = [\"b\"]\n"))],
            "names no talent `b`",
        );
        refused(
            &[("a", &gift("a", "not_for = [\"orcs\"]\n"))],
            "unknown race",
        );
        refused(
            &[(
                "a",
                &gift("a", "effects = [{ kind = \"extra_pick\", level = 3 }]\n"),
            )],
            "may not carry",
        );
        refused(
            &[("a", &gift("a", "undoes = [\"a\"]\ninstead = \"i\"\n"))],
            "itself",
        );
        refused(
            &[
                ("a", &gift("a", "undoes = [\"b\"]\n")),
                ("b", &gift("b", "")),
            ],
            "`instead`",
        );
        let undone_less = gift("b", "").replace("undone = \"u\"\n", "");
        refused(
            &[
                ("a", &gift("a", "replaces = [\"b\"]\n")),
                ("b", &undone_less),
            ],
            "no `undone`",
        );
        refused(
            &[
                ("a", &gift("a", "replaces = [\"b\"]\n")),
                ("b", &gift("b", "replaces = [\"a\"]\n")),
            ],
            "lead back",
        );
        assert!(
            load(&[
                ("a", &gift("a", "replaces = [\"b\"]\n")),
                ("b", &gift("b", ""))
            ])
            .is_ok()
        );
    }

    /// The whole table (P6, #1629; the limbs, #1808; #1828; Kinbane, #3000): 51 drawn gifts,
    /// 18 lesser, 15 greater, 18 dire, every tier holding each kind, the excludes symmetric between
    /// gifts, and the signatures never drawn.
    #[test]
    fn the_full_table_loads_with_every_tier_and_kind() {
        let content = crate::test_support::builtin();
        let table = content.profane();
        let drawn: Vec<_> = table.iter().filter(|g| g.drawn()).collect();
        for tier in GiftTier::ALL {
            for kind in GiftKind::ALL {
                assert!(
                    drawn.iter().any(|g| g.tier == tier && g.kind == kind),
                    "{tier:?} {kind:?}"
                );
            }
        }
        for gift in table.iter() {
            for other in &gift.excludes {
                let Some(other) = table.gift(*other) else {
                    continue;
                };
                assert!(
                    other.excludes.contains(&gift.talent),
                    "{} {}",
                    gift.id,
                    other.id
                );
            }
        }
        // The relations of §6.1–§6.3, each written once.
        let book = content.talents();
        let id = |name: &str| book.id(name).expect(name);
        let of = |name: &str| table.gift(id(name)).expect(name);
        let mut scaled = of("scaled").excludes.clone();
        scaled.sort();
        let mut want = vec![id("paper_skinned"), id("glass_boned"), id("hollowed")];
        want.sort();
        assert_eq!(scaled, want);
        assert!(of("thick_blooded").excludes.contains(&id("glass_boned")));
        assert_eq!(of("wyrm_blooded").replaces, vec![id("ember_veined")]);
        assert_eq!(of("palsied").undoes, vec![id("adder_quick")]);
    }

    #[test]
    fn the_loader_refuses_a_tier_without_each_kind() {
        let lone = gift("a", "");
        let e = load_bare([("a", lone.as_str())]).expect_err("a lone lesser boon");
        assert!(
            e.contains("the lesser tier holds no drawn mixed gift"),
            "{e}"
        );
    }

    /// The body's effects (#1628): a bar never on a grip, an opening only of a class's slot,
    /// slots, tags, and profiles that exist, a chance of 1 to 100.
    #[test]
    fn the_loader_refuses_a_bad_body_effect() {
        let refused = |effect: &str, says: &str| {
            let text = gift("a", &format!("effects = [{effect}]\n"));
            let e = load(&[("a", &text)]).expect_err(says);
            assert!(e.contains(says), "{e}");
        };
        let bars = |slot: &str| {
            format!("{{ kind = \"bars_slot\", slot = \"{slot}\", mark = \"m\", refused = \"r\" }}")
        };
        for grip in [
            "main_hand",
            "off_hand",
            "missile_weapon",
            "missiles",
            "tool",
            "third_hand",
            "tail",
        ] {
            refused(&bars(grip), "never bars a hand");
        }
        refused(&bars("wings"), "no such slot");
        refused(
            "{ kind = \"opens_slot\", slot = \"head\" }",
            "only a slot gated to a class",
        );
        refused(
            "{ kind = \"kin_to\", tag = \"no-such-tag\" }",
            "no creature carries tag",
        );
        refused(
            "{ kind = \"vision\", profile = \"x_ray\" }",
            "unknown vision profile",
        );
        refused(
            "{ kind = \"unarmed_on_hit\", status = \"bleeding\", chance = 0, severity = 1 }",
            "not 1 to 100",
        );
        // One breath per damage type (#1828): a type with no breath is refused.
        refused(
            "{ kind = \"fire_breath\", range = 8, length = 4, damage = \"2d6\", \
             damage_type = \"poison\", spell = \"fire_breath\", cooldown = \"drained\", \
             degrees = 1 }",
            "no breath does `poison` damage",
        );
        let head = gift("a", &format!("effects = [{}]\n", bars("head")));
        assert!(load(&[("a", &head)]).is_ok());
    }
}
