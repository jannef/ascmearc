//! Templates (#3022; `docs/dev/character.md` "Profane gifts, templates, and the craving"): layers a
//! body carries whatever its species, one file each in `data/templates/`. The half-elf is the
//! first: a human given the `half_elf` template (a race's `lineage`, [`super::Lineage`]).
//!
//! A template is a talent: each is registered in the [`TalentBook`] as a talent of the `template`
//! tree, `granted` (never picked), so what it does is read through `TalentMods` where its rule
//! lives, and a save holds it in `Actor::boons` as any talent given for life. [`TemplateTable`]
//! adds what a talent lacks: the body tags it `needs`, its one-time pull on alignment, its lines,
//! and its relations (`excludes`, made symmetric here; `replaces`).

use super::talent::{Needs, TalentBook, TalentDef, TalentEffect, TalentId};
use super::{Content, ContentError};
use serde::Deserialize;
use std::collections::BTreeMap;

/// A template: its talent and what the table adds to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateDef {
    /// The talent it is (name, description, effects).
    pub talent: TalentId,
    pub id: String,
    /// The traits its bearer must have, every one, to take it (none: anyone).
    pub needs: Vec<super::TraitId>,
    /// Its one-time pull on the holder's alignment as it is taken (good if positive; 0: none).
    pub alignment: i32,
    /// Said as it takes, if anything.
    pub line: Option<String>,
    /// Said when another template's `replaces` takes it.
    pub undone: Option<String>,
    /// The templates it cannot be held with (symmetric).
    pub excludes: Vec<TalentId>,
    /// The templates it takes away as it is taken.
    pub replaces: Vec<TalentId>,
}

/// Every template, in path order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TemplateTable {
    templates: Vec<TemplateDef>,
    by_talent: BTreeMap<TalentId, usize>,
}

impl TemplateTable {
    /// Every template, in path order.
    pub fn iter(&self) -> impl Iterator<Item = &TemplateDef> {
        self.templates.iter()
    }

    /// The template talent `talent` is, if it is one.
    pub fn template(&self, talent: TalentId) -> Option<&TemplateDef> {
        self.by_talent.get(&talent).map(|&i| &self.templates[i])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateFile {
    #[serde(default)]
    template: Vec<TemplateSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateSpec {
    id: String,
    name: String,
    description: String,
    needs: Vec<String>,
    #[serde(default)]
    alignment: i32,
    line: Option<String>,
    undone: Option<String>,
    #[serde(default)]
    effects: Vec<TalentEffect>,
    #[serde(default)]
    excludes: Vec<String>,
    #[serde(default)]
    replaces: Vec<String>,
}

/// The tree the templates are talents of.
pub const TREE: &str = "template";

/// Reads `data/templates/` into the table and registers each template as a talent of the
/// `template` tree in `book`. Content without talents has no templates.
pub(super) fn parse<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    book: &mut TalentBook,
    content: &Content,
) -> Result<TemplateTable, ContentError> {
    let mut specs: Vec<(&str, TemplateSpec)> = Vec::new();
    for (file, text) in files {
        let parsed: TemplateFile =
            toml::from_str(text).map_err(|e| ContentError::new(file, e.to_string()))?;
        specs.extend(parsed.template.into_iter().map(|t| (file, t)));
    }
    let mut table = TemplateTable::default();
    if specs.is_empty() || book.is_empty() {
        return Ok(table);
    }
    let tree = (book.tree_id(TREE)).ok_or_else(|| {
        ContentError::new(
            specs[0].0,
            "templates need the `template` tree in data/talents/trees/",
        )
    })?;
    // Every template a talent first, so a relation may name one defined after it.
    for (file, spec) in &specs {
        let err = |m: String| ContentError::new(file, format!("template `{}`: {m}", spec.id));
        if spec.id.is_empty() || spec.id.contains(':') || spec.id.contains(char::is_whitespace) {
            return Err(err("no template id".into()));
        }
        if book.id(&spec.id).is_some() {
            return Err(err("its id is a talent's already".into()));
        }
        let needs = (spec.needs.iter())
            .map(|t| content.declared("needs", t))
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        for effect in &spec.effects {
            effect.check(content, None).map_err(err)?;
        }
        let talent = book.add(
            file,
            TalentDef {
                id: spec.id.clone(),
                name: spec.name.clone(),
                tree,
                choice: None,
                description: spec.description.clone(),
                needs: Needs::default(),
                effects: spec.effects.clone(),
                effects_while: Vec::new(),
                needs_slots: (spec.effects.iter().enumerate())
                    .filter(|(_, e)| e.needs_slots())
                    .map(|(i, _)| i)
                    .collect(),
                systems: Vec::new(),
                granted: true,
                flaw: false,
                resource: None,
                side: None,
            },
        )?;
        table.by_talent.insert(talent, table.templates.len());
        table.templates.push(TemplateDef {
            talent,
            id: spec.id.clone(),
            needs,
            alignment: spec.alignment,
            line: spec.line.clone(),
            undone: spec.undone.clone(),
            excludes: Vec::new(),
            replaces: Vec::new(),
        });
    }
    // The relations, each naming another template.
    for (i, (file, spec)) in specs.iter().enumerate() {
        let err = |m: String| ContentError::new(file, format!("template `{}`: {m}", spec.id));
        let resolve = |field: &str, ids: &[String]| -> Result<Vec<TalentId>, ContentError> {
            let mut out = Vec::new();
            for id in ids {
                let other = (book.id(id))
                    .filter(|t| table.by_talent.contains_key(t))
                    .ok_or_else(|| err(format!("`{field}` names no template `{id}`")))?;
                if *id == spec.id {
                    return Err(err(format!("`{field}` names the template itself")));
                }
                if !out.contains(&other) {
                    out.push(other);
                }
            }
            Ok(out)
        };
        let excludes = resolve("excludes", &spec.excludes)?;
        let replaces = resolve("replaces", &spec.replaces)?;
        for taken in &replaces {
            let other = &table.templates[table.by_talent[taken]];
            if other.undone.is_none() {
                return Err(err(format!(
                    "takes `{}` away, which has no `undone` line",
                    other.id
                )));
            }
        }
        let me = table.templates[i].talent;
        for other in &excludes {
            let j = table.by_talent[other];
            if !table.templates[j].excludes.contains(&me) {
                table.templates[j].excludes.push(me);
            }
        }
        let template = &mut table.templates[i];
        for other in excludes {
            if !template.excludes.contains(&other) {
                template.excludes.push(other);
            }
        }
        template.replaces = replaces;
    }
    Ok(table)
}

#[cfg(test)]
#[path = "template_tests.rs"]
mod tests;
