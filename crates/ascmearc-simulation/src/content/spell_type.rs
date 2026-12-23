//! What every spell of a damage type does beyond its damage (`[types]` in `data/spells.toml`): the
//! table and its
//! checks. A type without an entry does nothing beyond damage; weapon blows never read it.
//! `world/magic/spell_type.rs` holds the rules.

use super::spell::BurstIce;
use super::table::Ref;
use super::{Content, DamageTypeId, LightId, LightPreset, StatusDef, StatusId};
use crate::ice;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TypeSpec {
    words: Option<String>,
    rider: Option<TypeRider>,
    #[serde(default)]
    ends: Vec<Ref<StatusDef>>,
    #[serde(default)]
    heat: bool,
    frost: Option<u16>,
    #[serde(default)]
    douses: bool,
    fire: Option<FireSpec>,
    arc: Option<ArcSpec>,
    conducts: Option<ConductsSpec>,
    #[serde(default)]
    shove: bool,
    #[serde(default)]
    shatter: bool,
    #[serde(default)]
    doors: bool,
    bite: Option<TypeBite>,
    #[serde(default, deserialize_with = "super::Ref::<super::TraitDef>::names")]
    immune_tags: Vec<String>,
    #[serde(default)]
    corrodes: bool,
    flash: Option<Ref<LightPreset>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArcSpec {
    chance: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConductsSpec {
    reach: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FireSpec {
    light: Ref<LightPreset>,
    burns: u32,
}

/// A status laid on every creature a spell of the type harms, written `{ status, severity,
/// chance }`; a creature's burst writes its riders the same way (`burst.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeRider {
    #[serde(deserialize_with = "Ref::<StatusDef>::read")]
    pub status: StatusId,
    pub severity: u16,
    /// In percent, one draw a creature; at 100 no draw.
    #[serde(default = "super::de::n_u8::<100>")]
    pub chance: u8,
}

/// Harm made more against a target low on hit points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeBite {
    /// It bites a target below this share of its maximum hit points, in percent.
    pub below_percent: u8,
    /// The harm against one, in percent, rounded down.
    pub percent: u16,
}

/// What a spell of a damage type does beyond its damage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpellType {
    /// The rule as the player reads it after the roll (`burns one in four`).
    pub words: Option<String>,
    pub rider: Option<TypeRider>,
    /// The statuses it ends on every creature it harms.
    pub ends: Vec<StatusId>,
    /// What it does to the ice and water of the cells it reaches.
    pub ice: Option<BurstIce>,
    /// Whether it puts out the fires on those cells.
    pub douses: bool,
    /// The fire a burst leaves on its centre cell: its light, and the seconds it burns.
    pub fire: Option<(LightId, u32)>,
    /// The percent chance a single-target or line strike jumps to a creature beside the one it
    /// harmed (`world/magic/spell_arc.rs`).
    pub arc: Option<u8>,
    /// Water carries it from a creature it harmed (`world/magic/spell_arc.rs`): how far, as the
    /// cost the water's cells (each terrain's `conducts`) may add up to before nothing is left.
    /// The harm falls off evenly with the cost spent: whole at the creature, none at the reach.
    pub conducts: Option<u16>,
    /// Whether a big hit or a critical knocks the target a cell away.
    pub shove: bool,
    /// Whether a burst's blast shatters the thin ice it reaches.
    pub shatter: bool,
    /// Whether a burst's blast breaks the shut doors it reaches.
    pub doors: bool,
    /// More harm against a target low on hit points.
    pub bite: Option<TypeBite>,
    /// The creature tags immune to the type (`Content::load` lays it on their `resist`).
    pub immune_tags: Vec<String>,
    /// Whether it eats the gear of those it harms: a piece the player wears takes acid's item
    /// damage (`world/combat/corrode.rs`).
    pub corrodes: bool,
    /// The light every cell it reaches (and its caster's) gives until the player's next action
    /// (`world/magic/flash.rs`).
    pub flash: Option<LightId>,
}

/// Every creature type of a tag a type's `immune_tags` names is immune to that type: among its
/// `immune_kinds`, so all that reads them knows (the blow, the status's dose, the Knowledge skill,
/// the description, the wiki) and no creature file need say it. Once the creature types are in.
pub(super) fn lay_immunities(content: &mut Content) {
    let rules: Vec<(DamageTypeId, Vec<String>)> = (content.spell_rules.types.iter())
        .filter(|(_, rule)| !rule.immune_tags.is_empty())
        .map(|(&kind, rule)| (kind, rule.immune_tags.clone()))
        .collect();
    let traits = &content.traits;
    for (kind, tags) in rules {
        for def in &mut content.creatures {
            let immune = (tags.iter()).any(|t| traits.id(t).is_some_and(|t| def.traits.has(t)));
            if immune && !def.immune_kinds.contains(&kind) {
                def.immune_kinds.push(kind);
                def.immune_kinds.sort();
            }
        }
    }
}

/// Checks one `[types]` entry of `data/spells.toml`.
pub(super) fn resolve(spec: TypeSpec) -> Result<SpellType, String> {
    let ends = spec.ends.iter().map(|s| s.id()).collect();
    let ice = match (spec.heat, spec.frost) {
        (true, Some(_)) => return Err("`heat` or `frost`, not both".into()),
        (true, None) => Some(BurstIce::Melts),
        // The ice the simulation keeps is never thicker (`crate::ice::MAX`).
        (false, Some(mm)) if mm <= ice::MAX_MM => Some(BurstIce::Freezes(u32::from(mm) * 1000)),
        (false, Some(_)) => {
            return Err(format!("`frost` must be at most {} mm", ice::MAX_MM));
        }
        (false, None) => None,
    };
    let fire = spec.fire.map(|f| (f.light.id(), f.burns));
    let bite = spec.bite;
    Ok(SpellType {
        words: spec.words,
        rider: spec.rider,
        ends,
        ice,
        douses: spec.douses,
        fire,
        arc: spec.arc.map(|a| a.chance),
        conducts: match spec.conducts {
            Some(c) if c.reach == 0 => return Err("`conducts`: `reach` must be above 0".into()),
            c => c.map(|c| c.reach),
        },
        shove: spec.shove,
        shatter: spec.shatter,
        doors: spec.doors,
        bite,
        immune_tags: spec.immune_tags,
        corrodes: spec.corrodes,
        flash: spec.flash.map(Ref::id),
    })
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    /// The shipped content with `line` in place of the cold entry of `[types]`: what loading it
    /// says.
    fn loads(line: &str) -> Result<Content, String> {
        let mut files = ContentFiles::builtin();
        let text = files.get_optional("data/spells.toml").expect("the table");
        let text: String = (text.lines())
            .map(|l| if l.starts_with("cold = ") { line } else { l })
            .collect::<Vec<_>>()
            .join("\n");
        files.insert("data/spells.toml", &text);
        Content::load(&files).map_err(|e| e.message)
    }

    #[test]
    fn the_shipped_table_loads_and_a_type_without_an_entry_has_no_rule() {
        let content = crate::test_support::builtin();
        let of = |id: &str| content.spell_type(content.damage_type_id(id));
        assert!(of("fire").is_some());
        assert!(content.spell_type(None).is_none());
        assert!(of("slashing").is_none(), "a blow's type has no entry");
    }

    #[test]
    fn every_status_and_light_is_checked_at_load() {
        for (line, says) in [
            (
                "cold = { rider = { status = \"nope\", severity = 1 } }",
                "unknown status `nope`",
            ),
            ("cold = { ends = [\"nope\"] }", "unknown status `nope`"),
            (
                "cold = { fire = { light = \"nope\", burns = 60 } }",
                "unknown light `nope`",
            ),
            ("cold = { flash = \"nope\" }", "unknown light `nope`"),
            ("cold = { heat = true, frost = 100 }", "not both"),
            ("cold = { frost = 1001 }", "`frost`"),
            (
                "cold = { immune_tags = [\"Not A Tag\"] }",
                "unknown trait `Not A Tag`",
            ),
            ("cold = { nonsense = true }", "nonsense"),
            ("nether = { douses = true }", "unknown damage type `nether`"),
        ] {
            let e = loads(line).err().unwrap_or_else(|| panic!("{line} loads"));
            assert!(e.contains(says), "{line}: {e}");
        }
    }
}
