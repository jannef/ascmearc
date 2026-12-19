//! The templates (docs/design/polymorph.md §3): the layers a body carries whatever its species,
//! with the bodies each fits and what it does, on the races page beside the lineages that give
//! them (the half-elf).

use super::talents::effects_text;
use super::util::{Term, anchored};
use ascmearc_core::content::Content;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("templates.md", templates)];

/// Every template in file order: the bodies it fits (its needed tags), its pull on alignment,
/// and what it does.
pub(super) fn templates(content: &Content) -> String {
    let book = content.talents();
    let mut out = String::from("| Template | Fits | What it does |\n|---|---|---|\n");
    let mut any = false;
    for template in content.templates().iter() {
        any = true;
        let def = book.get(template.talent);
        let fits = match template.needs.is_empty() {
            true => "any body".to_string(),
            // The tags are the sorts of creatures (quests.md's table of sorts).
            false => format!(
                "a body of the [{}](quests.md#sorts-of-creatures) sort",
                (template.needs.iter())
                    .map(|&t| content.trait_name(t))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
        };
        let mut does = effects_text(content, def);
        if template.alignment != 0 {
            let _ = write!(
                does,
                "; alignment {:+} once, as it is given",
                template.alignment
            );
        }
        let _ = writeln!(
            out,
            "| {} | {fits} | {does} |",
            anchored(Term::Talent, &def.id, &def.name),
        );
    }
    if !any {
        return "There are no templates.\n".into();
    }
    out
}
