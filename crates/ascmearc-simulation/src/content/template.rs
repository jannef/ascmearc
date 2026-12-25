//! Templates (`docs/dev/character.md` "Profane gifts, templates, and the craving"): layers a
//! body carries whatever its species, one file each in `data/templates/`. The half-elf is the
//! first: a human given the `half_elf` template (a race's `lineage`, [`super::Lineage`]).
//!
//! A template is a talent: each is registered in the [`TalentBook`] as a talent of the `template`
//! tree, `granted` (never picked), so what it does is read through `TalentMods` where its rule
//! lives, and a save holds it in `Actor::boons` as any talent given for life. [`TemplateTable`]
//! adds what a talent lacks: the body tags it `needs`, its layer, its one-time pull on alignment, its
//! lines, what it `replaces`, and what it makes of a creature type (`content/layered.rs`).

use super::layered::{Changes, Layer};
use super::parsed::{Parsed, read_rows};
use super::talent::{Needs, TalentBook, TalentDef, TalentEffect, TalentId};
use super::{Content, ContentError};
use serde::Deserialize;
use std::collections::BTreeMap;

/// A template: its talent and what the table adds to it.
#[derive(Clone, Debug)]
pub struct TemplateDef {
    /// The talent it is (name, description, effects).
    pub talent: TalentId,
    pub id: String,
    /// Its bearer has no other template of this layer.
    pub layer: Layer,
    /// The traits its bearer must have, every one, to take it (none: anyone).
    pub needs: Vec<super::TraitId>,
    /// The traits its bearer may have none of.
    pub refuses: Vec<super::TraitId>,
    /// What it makes of a creature type (`content/layered.rs`): one takes such a template by
    /// becoming another type ([`Content::with_template`]), never by holding its talent alone.
    pub creature: Option<Changes>,
    /// Its one-time pull on the holder's alignment as it is taken (good if positive; 0: none).
    pub alignment: i32,
    /// Said as it takes, if anything.
    pub line: Option<String>,
    /// Said when another template's `replaces` takes it.
    pub undone: Option<String>,
    /// The templates it takes away as it is taken.
    pub replaces: Vec<TalentId>,
}

/// Every template, in path order.
#[derive(Clone, Debug, Default)]
pub struct TemplateTable {
    templates: Vec<TemplateDef>,
    by_talent: BTreeMap<TalentId, usize>,
}

impl TemplateDef {
    /// Whether a body may take it, by the traits it `is`.
    pub fn fits(&self, is: impl Fn(super::TraitId) -> bool) -> bool {
        self.needs.iter().all(|&t| is(t)) && !self.refuses.iter().any(|&t| is(t))
    }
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

    /// The layer of the template talent `talent` is.
    pub(super) fn layer(&self, talent: TalentId) -> Option<Layer> {
        self.template(talent).map(|t| t.layer)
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
    layer: Layer,
    name: String,
    description: String,
    #[serde(deserialize_with = "super::Ref::<super::TraitDef>::ids")]
    needs: Vec<super::TraitId>,
    #[serde(default, deserialize_with = "super::Ref::<super::TraitDef>::ids")]
    refuses: Vec<super::TraitId>,
    creature: Option<Changes>,
    #[serde(default)]
    alignment: i32,
    line: Option<String>,
    undone: Option<String>,
    #[serde(default)]
    effects: Vec<TalentEffect>,
    #[serde(default, deserialize_with = "super::Ref::<TalentDef>::names")]
    replaces: Vec<String>,
}

/// The tree the templates are talents of.
pub const TREE: &str = "template";

/// Reads `data/templates/` into the table and registers each template as a talent of the
/// `template` tree in `book`. Content without talents has no templates.
pub(super) fn parse(
    files: Vec<Parsed>,
    book: &mut TalentBook,
    content: &Content,
) -> Result<TemplateTable, ContentError> {
    let specs = read_rows(files, |f: TemplateFile| f.template)?;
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
        for effect in &spec.effects {
            effect.check(content, None).map_err(err)?;
        }
        if let Some(changes) = &spec.creature {
            changes.check(spec.layer, content).map_err(err)?;
        }
        let talent = book.add(TalentDef {
            id: spec.id.clone(),
            name: spec.name.clone(),
            tree,
            choice: None,
            description: spec.description.clone(),
            needs: Needs::default(),
            effects: spec.effects.clone(),
            effects_while: Vec::new(),
            powers: Vec::new(),
            needs_slots: (spec.effects.iter().enumerate())
                .filter(|(_, e)| e.needs_slots())
                .map(|(i, _)| i)
                .collect(),
            systems: Vec::new(),
            granted: true,
            flaw: false,
            resource: None,
            side: None,
        });
        table.by_talent.insert(talent, table.templates.len());
        table.templates.push(TemplateDef {
            talent,
            id: spec.id.clone(),
            layer: spec.layer,
            needs: spec.needs.clone(),
            refuses: spec.refuses.clone(),
            creature: spec.creature.clone(),
            alignment: spec.alignment,
            line: spec.line.clone(),
            undone: spec.undone.clone(),
            replaces: Vec::new(),
        });
    }
    // The relation, naming other templates.
    for (i, (file, spec)) in specs.iter().enumerate() {
        let err = |m: String| ContentError::new(file, format!("template `{}`: {m}", spec.id));
        let mut replaces = Vec::new();
        for id in &spec.replaces {
            let other = book.id(id).expect("a `Ref` read it");
            if !table.by_talent.contains_key(&other) {
                return Err(err(format!("`replaces` names no template `{id}`")));
            }
            if *id == spec.id {
                return Err(err("`replaces` names the template itself".into()));
            }
            replaces.push(other);
        }
        for taken in &replaces {
            let other = &table.templates[table.by_talent[taken]];
            if other.undone.is_none() {
                return Err(err(format!(
                    "takes `{}` away, which has no `undone` line",
                    other.id
                )));
            }
        }
        table.templates[i].replaces = replaces;
        let left = spec.creature.as_ref().and_then(|c| c.raised_from);
        let first = (table.templates[..i].iter())
            .find(|t| left.is_some() && t.creature.as_ref().and_then(|c| c.raised_from) == left);
        if let Some(first) = first {
            return Err(err(format!("`{}` rises from the same remains", first.id)));
        }
    }
    Ok(table)
}

#[cfg(test)]
#[path = "template_tests.rs"]
mod tests;
