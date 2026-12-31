//! What every spell of a damage type does beyond its damage (`[types]` in `data/spells.toml`): the
//! table and its
//! checks. A type without an entry does nothing beyond damage; weapon blows never read it.
//! `world/magic/spell_type.rs` holds the rules.

use super::spell::BurstIce;
use super::table::Ref;
use super::{LightId, LightPreset, StatusDef, StatusId};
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
    /// Whether it eats the gear of those it harms: a piece the player wears takes acid's item
    /// damage (`world/combat/corrode.rs`).
    pub corrodes: bool,
    /// The light every cell it reaches (and its caster's) gives until the player's next action
    /// (`world/magic/flash.rs`).
    pub flash: Option<LightId>,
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
        corrodes: spec.corrodes,
        flash: spec.flash.map(Ref::id),
    })
}

#[cfg(test)]
mod tests {
    use crate::content::spell_def::SpellRules;
    use crate::content::table::Rules as _;
    use crate::content::table::tests::refused_edits;
    use crate::test_support::builtin;

    #[test]
    fn a_type_without_an_entry_has_no_rule() {
        let content = builtin();
        let of = |id: &str| content.spell_type(content.damage_type_id(id));
        assert!(of("fire").is_some());
        assert!(content.spell_type(None).is_none());
        assert!(of("slashing").is_none(), "a blow's type has no entry");
    }

    #[test]
    fn every_status_and_light_is_checked_at_load() {
        let cold = "cold = { words = \"numbs\", rider = { status = \"sluggish\", severity = 1 }, ends = [\"burning\"], frost = 100, douses = true }";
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
            ("nether = { douses = true }", "unknown damage type `nether`"),
        ] {
            let read = |text: &str| SpellRules::read(text, &builtin());
            refused_edits("data/spells.toml", read, &[(cold, line, says)]);
        }
    }
}
