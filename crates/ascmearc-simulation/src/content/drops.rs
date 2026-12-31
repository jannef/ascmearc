//! Material drops: what a creature's body leaves where it dies, by creature tag. One file per
//! tag, `data/drops/<tag>.toml` (its file name is the tag), with `bodiless` and `[[drop]]` rows.
//! The loader resolves every creature type's rows once ([`resolve`]): every tag file it carries in
//! path order; a tag row only for a type that leaves a corpse unless its file is `bodiless`; each
//! chance scaled by its size's `drops` (`sizes.toml`: a small one rolls at half). The roll is
//! `world/items/material_drops.rs`.

use super::PER_MILLE;
use super::table::Ref;
use super::{Content, ContentError, ObjectDef, ObjectId};
use crate::content::Trait;
use crate::dice::Dice;
use serde::Deserialize;

/// One drop row as written.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DropSpec {
    /// `count` of this object.
    object: Ref<ObjectDef>,
    /// How many, as dice (`"1d2"`, `"1"`).
    count: Dice,
    /// The chance in percent, 1 to 100.
    chance: u8,
}

/// A tag file as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TagFileSpec {
    #[serde(default)]
    bodiless: bool,
    drop: Vec<DropSpec>,
}

/// One drop row, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drop {
    pub object: ObjectId,
    /// How many of it, as dice; a roll below 1 gives nothing.
    pub count: Dice,
    /// The chance in per mille ([`PER_MILLE`]): as written × 10 in a tag file, and for a
    /// creature's resolved row scaled by its size.
    pub chance: u16,
}

/// A tag file, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagDrops {
    /// The tag (the file's name).
    pub tag: String,
    /// Whether its rows apply to a creature that leaves no corpse too (the skeleton's bone).
    pub bodiless: bool,
    /// Its rows, chances as written (× 10, per mille).
    pub rows: Vec<Drop>,
}

/// The tag files of `data/drops/` (and the campaigns'), in path order.
pub(super) fn parse<'a>(
    files: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Vec<TagDrops>, ContentError> {
    let mut out: Vec<TagDrops> = Vec::new();
    for (path, text) in files {
        let name = path.rsplit('/').next().unwrap_or(path);
        if name == "README.toml" {
            continue;
        }
        let tag = name.trim_end_matches(".toml").to_string();
        let err = |m: String| ContentError::new(path, m);
        content.declared("the file's name", &tag).map_err(err)?;
        if out.iter().any(|t| t.tag == tag) {
            return Err(err(format!("the tag `{tag}` has a drops file already")));
        }
        let spec: TagFileSpec = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let rows = (spec.drop.iter())
            .map(resolve_row)
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        out.push(TagDrops {
            tag,
            bodiless: spec.bodiless,
            rows,
        });
    }
    Ok(out)
}

/// `spec` resolved: its chance per mille as written.
fn resolve_row(spec: &DropSpec) -> Result<Drop, String> {
    if !(1..=100).contains(&spec.chance) {
        return Err(format!("drop: chance {} is not 1 to 100", spec.chance));
    }
    Ok(Drop {
        object: spec.object.id(),
        count: spec.count,
        chance: u16::from(spec.chance) * 10,
    })
}

/// Every creature type's resolved rows, in [`Content::every_creature`]'s order (the module docs):
/// its tags' files' rows in path order (a corpse needed unless the file is bodiless; none for an
/// animated thing), each chance scaled by its size's `drops`.
pub(super) fn resolve(content: &Content, tags: &[TagDrops]) -> Vec<Vec<Drop>> {
    let rows_of = |def: &super::CreatureDef| {
        let percent = u32::from(content.size(content.size_of(def)).drops);
        (tags.iter())
            .filter(|file| {
                def.animated.is_none()
                    && (content.trait_id(&file.tag)).is_some_and(|t| def.traits.has(t))
                    && (!def.traits.has(Trait::NoCorpse) || file.bodiless)
            })
            .flat_map(|file| file.rows.iter().cloned())
            .map(|mut row| {
                let scaled = u32::from(row.chance) * percent / 100;
                row.chance = u16::try_from(scaled.min(PER_MILLE)).unwrap_or(1000);
                row
            })
            .filter(|row| row.chance > 0)
            .collect()
    };
    content.every_creature().map(rows_of).collect()
}
