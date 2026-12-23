//! Loading `data/looks/particles/` (docs/design/particles.md §4.1, §9.7): a table of files, each
//! holding kinds (`[[particle]]`), masks (`[[mask]]`), placements (`[[placement]]`),
//! or the limits (`[limits]`, in exactly one file). A mod replaces whole files, so it changes one
//! family of kinds, or the limits, without copying the rest.

use super::kind::KindSpec;
use super::limits::ParticleLimits;
use super::mask::{CONTENT_MASKS, ContentMask, MaskNames};
use super::placement::{Host, Placement};
use super::{ParticleKindId, Particles, chain};
use crate::looks::EffectLook;
use ascmearc_simulation::content::{Content, ContentError, ContentFiles, Ref, Table, duplicate_id};
use serde::Deserialize;
use std::collections::BTreeMap;
use toml::Spanned;

/// The name of the table: `data/looks/particles/**/*.toml`.
pub(in crate::looks) const TABLE: &str = "looks/particles";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    particle: Vec<KindSpec>,
    #[serde(default)]
    mask: Vec<ContentMask>,
    #[serde(default)]
    placement: Vec<Spanned<Placement>>,
    limits: Option<ParticleLimits>,
}

/// Loads and checks the particle table. What its placements are on is `content`'s; `effects` are
/// its spell effects' looks, in their order.
pub(in crate::looks) fn load(
    files: &ContentFiles,
    content: &Content,
    effects: &[EffectLook],
) -> Result<Particles, ContentError> {
    let mut kinds = Table::default();
    // The kinds named first: a kind's `then`, and the placements, name any.
    let files = files.parsed(TABLE)?;
    kinds.name_rows(&files, "particle")?;
    let mut parsed: Vec<(&str, File)> = Vec::new();
    let mut texts: Vec<&str> = Vec::new();
    for file in files {
        texts.push(file.text);
        parsed.push((file.path, file.read()?));
    }
    let mut table = Particles {
        kinds,
        ..Particles::default()
    };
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
        }
    }
    table.names = MaskNames(table.masks.iter().map(|m| m.id.clone()).collect());
    let with_kinds = parsed.iter().find(|(_, file)| !file.particle.is_empty());
    if let (None, Some((path, _))) = (limits, with_kinds) {
        return Err(ContentError::new(
            path,
            "particle kinds are checked against the limits file: `[limits]` is missing \
             (data/looks/particles/limits.toml)",
        ));
    }
    let mut thens: Vec<Option<ParticleKindId>> = Vec::new();
    let mut placements: Vec<(&str, usize, Placement)> = Vec::new();
    for ((path, file), text) in parsed.into_iter().zip(texts) {
        for mut spec in file.particle {
            let id = spec.id.clone();
            thens.push(spec.then.take().map(Ref::id));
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
            table.kinds.fill([kind]);
        }
        placements.extend(file.placement.into_iter().map(|p| {
            let line = text[..p.span().start].matches('\n').count() + 1;
            (path, line, p.into_inner())
        }));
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
    chain::link(&mut table.kinds, &thens)?;
    for (path, line, mut placement) in placements {
        let err = |m: String| ContentError::new(path, format!("line {line}: placement: {m}"));
        let sources = placement.sources().map_err(err)?;
        for &source in &sources {
            let host = Host::of(source, content, effects);
            table.place(&mut placement, host).map_err(err)?;
            (table.placed.entry(source).or_default()).push(placement.clone());
        }
        if sources.is_empty() {
            table.place(&mut placement, Host::Free).map_err(err)?;
            table.placements.push(placement);
        }
    }
    Ok(table)
}
