//! Loading `data/particles/` (docs/design/particles.md §4.1, §9.7): a table of files, each
//! holding kinds (`[[particle]]`), masks (`[[mask]]`), placements of their own (`[[placement]]`),
//! or the limits (`[limits]`, in exactly one file). A mod replaces whole files, so it changes one
//! family of kinds, or the limits, without copying the rest.

use super::kind::KindSpec;
use super::limits::ParticleLimits;
use super::mask::{CONTENT_MASKS, ContentMask, MaskNames};
use super::placement::{Host, Placement};
use super::{ParticleKindId, Particles, chain};
use crate::content::{Content, ContentError, ContentFiles, duplicate_id};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The name of the table: `data/particles.toml`, then `data/particles/**/*.toml`.
const TABLE: &str = "particles";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    particle: Vec<KindSpec>,
    #[serde(default)]
    mask: Vec<ContentMask>,
    #[serde(default)]
    placement: Vec<Placement>,
    limits: Option<ParticleLimits>,
}

/// Loads and checks the particle table by itself; [`Particles::check_world`] checks it against
/// the terrains and creatures once they are loaded.
pub(in crate::content) fn load(files: &ContentFiles) -> Result<Particles, ContentError> {
    let mut parsed: Vec<(&str, File)> = Vec::new();
    for (path, text) in files.table(TABLE) {
        let file = toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
        parsed.push((path, file));
    }
    let mut table = Particles::default();
    // The limits first: everything else is checked against them as the file gives them.
    let mut limits: Option<&str> = None;
    for (path, file) in &parsed {
        let Some(own) = file.limits else {
            continue;
        };
        if let Some(first) = limits.replace(path) {
            return Err(ContentError::new(
                path,
                format!("`[limits]` is set twice (also in {first})"),
            ));
        }
        (own.check()).map_err(|m| ContentError::new(path, format!("`[limits]`: {m}")))?;
        table.limits = own;
    }
    // The masks next: kinds and placements name them.
    let mut seen: BTreeMap<&str, &str> = BTreeMap::new();
    for (path, file) in &parsed {
        for mask in &file.mask {
            mask.check().map_err(|m| ContentError::new(path, m))?;
            if let Some(first) = seen.insert(&mask.id, path) {
                return Err(duplicate_id("mask", &mask.id, path, first));
            }
            if table.masks.len() == CONTENT_MASKS {
                return Err(ContentError::new(
                    path,
                    format!(
                        "mask `{}`: the content has at most {CONTENT_MASKS} masks of its own",
                        mask.id
                    ),
                ));
            }
            table.masks.push(mask.clone());
            table.mask_files.push(path.to_string());
        }
    }
    table.names = MaskNames(table.masks.iter().map(|m| m.id.clone()).collect());
    let with_kinds = parsed.iter().find(|(_, file)| !file.particle.is_empty());
    if let (None, Some((path, _))) = (limits, with_kinds) {
        return Err(ContentError::new(
            path,
            "particle kinds are checked against the limits file: `[limits]` is missing \
             (data/particles/limits.toml)",
        ));
    }
    let mut kind_files: Vec<String> = Vec::new();
    let mut thens: Vec<Option<String>> = Vec::new();
    let mut placements: Vec<(&str, Placement)> = Vec::new();
    for (path, file) in parsed {
        for mut spec in file.particle {
            let id = spec.id.clone();
            if let Some(first) = table.ids.get(&id) {
                let first = &kind_files[usize::from(first.0)];
                return Err(duplicate_id("particle", &id, path, first));
            }
            thens.push(spec.then.take());
            let kind = (spec.resolve(&table.names))
                .map_err(|m| ContentError::new(path, format!("particle `{id}`: {m}")))?;
            let slots = kind.slots();
            if slots > u64::from(table.limits.emitter) {
                let what = if kind.is_burst() {
                    "its `count` is".to_string()
                } else {
                    "`rate` × `life` keeps".to_string()
                };
                return Err(ContentError::new(
                    path,
                    format!(
                        "particle `{id}`: {what} {slots} particles an emitter: the limit \
                         `emitter` is {}",
                        table.limits.emitter
                    ),
                ));
            }
            table
                .ids
                .insert(id, ParticleKindId(table.kinds.len() as u16));
            table.kinds.push(kind);
            kind_files.push(path.to_string());
        }
        placements.extend(file.placement.into_iter().map(|p| (path, p)));
    }
    if let Some(limits) = limits
        && table.kinds.len() > table.limits.kinds as usize
    {
        return Err(ContentError::new(
            limits,
            format!(
                "the content has {} particle kinds: the limit `kinds` is {}",
                table.kinds.len(),
                table.limits.kinds
            ),
        ));
    }
    chain::link(&mut table.kinds, &thens, &kind_files, &table.ids)?;
    for (path, mut placement) in placements {
        (table.place(&mut placement, Host::Free))
            .map_err(|m| ContentError::new(path, format!("placement: {m}")))?;
        table.placements.push(placement);
        table.placement_files.push(path.to_string());
    }
    Ok(table)
}

impl Particles {
    /// Checks what names the rest of the content, once it is loaded: each mask's terrains exist
    /// (and are resolved), and each `creatures` placement's tag is some creature's.
    pub(in crate::content) fn check_world(
        &mut self,
        content: &Content,
    ) -> Result<(), ContentError> {
        for (mask, file) in self.masks.iter_mut().zip(&self.mask_files) {
            mask.terrain.clear();
            for name in &mask.terrain_names {
                let terrain = content.terrain_id(name).ok_or_else(|| {
                    ContentError::new(file, format!("mask `{}`: no terrain `{name}`", mask.id))
                })?;
                mask.terrain.push(terrain);
            }
        }
        for (placement, file) in self.placements.iter().zip(&self.placement_files) {
            let Some(tag) = &placement.tag else {
                continue;
            };
            if !(content.creature_defs().iter()).any(|c| c.tags.contains(tag)) {
                return Err(ContentError::new(
                    file,
                    format!(
                        "placement: `{}`: no creature has the tag `{tag}`",
                        placement.name
                    ),
                ));
            }
        }
        Ok(())
    }
}
