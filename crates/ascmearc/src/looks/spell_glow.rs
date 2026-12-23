//! Spell glow (`assets/data/looks/spell_glow.toml`): the school of every buff's and hex's status, and
//! each school's colour.
//!
//! The renderer makes the glyph of every actor the player sees with a glowing status glow in its
//! school's colour (`crates/ascmearc/src/ui/spell_glow.rs`, docs/dev/rendering.md "Spell glow").
//! A glowing status sheds no light.
//!
//! Load-time checks: every row's status exists, once, and has `seen` (a glow shows only what look
//! mode may say, so a row without it would never be drawn); its school has a colour; the status
//! is a buff or hex spell's (which says whether its glow is a buff's or a hex's), never a sleep's
//! (`sleeps`: never glows). A buff or hex spell's status without a row simply does not glow.

use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{
    Content, ContentError, Ref, School, SpellPurpose, StatusDef, StatusId,
};
use serde::Deserialize;
use std::collections::BTreeMap;

/// One glowing status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlowingStatus {
    /// The school whose colour it glows in.
    pub school: School,
    /// A hex's, else a buff's.
    pub hex: bool,
}

/// Every glowing status and the schools' colours.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpellGlow {
    statuses: BTreeMap<StatusId, GlowingStatus>,
    /// By [`School::ALL`] position; set for every school that glows.
    colors: [Rgb; School::ALL.len()],
}

impl SpellGlow {
    /// The row of `status`, if it glows.
    pub fn of(&self, status: StatusId) -> Option<&GlowingStatus> {
        self.statuses.get(&status)
    }

    /// The colour of `school`.
    pub fn color(&self, school: School) -> Rgb {
        self.colors[school_index(school)]
    }
}

/// `school`'s position in [`School::ALL`].
pub fn school_index(school: School) -> usize {
    (School::ALL.iter().position(|&s| s == school)).expect("School::ALL has every school")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    school: Vec<SchoolRow>,
    #[serde(default)]
    status: Vec<StatusRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchoolRow {
    id: School,
    color: Rgb,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRow {
    status: Ref<StatusDef>,
    school: School,
    /// For a status no spell lays (a lure quest's binding, `world/people/lure.rs`): whether it is a
    /// `"buff"` or a `"hex"`. A spell's status takes its spell's kind and names none.
    kind: Option<RowKind>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RowKind {
    Buff,
    Hex,
}

/// Parses and checks `data/looks/spell_glow.toml` against the loaded statuses and spells.
pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<SpellGlow, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let mut colors: [Option<Rgb>; School::ALL.len()] = [None; School::ALL.len()];
    for row in &file.school {
        let slot = &mut colors[school_index(row.id)];
        if slot.is_some() {
            return Err(err(format!("school `{}` is listed twice", row.id.id())));
        }
        *slot = Some(row.color);
    }
    // Which statuses buff and hex spells lay, and of which kind.
    let mut spell_kind: BTreeMap<StatusId, bool> = BTreeMap::new();
    for spell in content.spells() {
        let hex = match spell.kind {
            SpellPurpose::Buff => false,
            SpellPurpose::Hex => true,
            _ => continue,
        };
        // Asleep never glows (a den's sleepers would all be marked), Slumber's either.
        if let Some((status, _)) = spell.effect.laid()
            && !content.status(status).sleeps
        {
            spell_kind.entry(status).or_insert(hex);
        }
    }
    let mut glow = SpellGlow::default();
    for row in &file.status {
        let status = row.status.id();
        let name = &content.status(status).id;
        if content.status(status).seen.is_none() {
            return Err(err(format!(
                "status `{name}` glows but has no `seen`: a glow shows only what others see \
                 (data/status/)"
            )));
        }
        if colors[school_index(row.school)].is_none() {
            return Err(err(format!(
                "status `{name}`: school `{}` has no colour (`[[school]]`)",
                row.school.id()
            )));
        }
        let hex = match (spell_kind.get(&status), row.kind) {
            (Some(&hex), None) => hex,
            (Some(_), Some(_)) => {
                return Err(err(format!(
                    "status `{name}`: a spell lays it, so its `kind` is the spell's"
                )));
            }
            (None, Some(kind)) => matches!(kind, RowKind::Hex),
            (None, None) => {
                return Err(err(format!(
                    "status `{name}` glows but no buff or hex spell lays it: a glow is a spell's \
                     mark, or a binding's with its `kind`"
                )));
            }
        };
        let school = row.school;
        let row = GlowingStatus { school, hex };
        if glow.statuses.insert(status, row).is_some() {
            return Err(err(format!("status `{name}` is listed twice")));
        }
    }
    for (i, color) in colors.iter().enumerate() {
        glow.colors[i] = color.unwrap_or(Rgb::WHITE);
    }
    Ok(glow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{CONTENT, LOOKS};

    const SHIPPED: &str = include_str!("../../../../assets/data/looks/spell_glow.toml");

    fn refused(text: &str, content: &Content) -> String {
        let read = content.naming(|| parse("spell_glow.toml", text, content));
        read.expect_err(text).message
    }

    #[test]
    fn bad_files_are_refused() {
        let blessed = "[[status]]\nstatus = \"blessed\"\nschool = \"enchantment\"\n";
        assert!(SHIPPED.contains(blessed));
        let cases = [
            (
                SHIPPED.replace("status = \"blessed\"", "status = \"blest\""),
                "unknown status `blest`",
            ),
            (
                SHIPPED.replace("school = \"enchantment\"", "school = \"alchemy\""),
                "unknown variant `alchemy`",
            ),
            (
                SHIPPED.replace("id = \"abjuration\"\ncolor = \"#80b4e0\"\n", "id = \"abjuration\"\ncolor = \"#80b4e0\"\n\n[[school]]\nid = \"abjuration\"\ncolor = \"#000000\"\n"),
                "listed twice",
            ),
            (
                SHIPPED.replace("[[school]]\nid = \"enchantment\"\ncolor = \"#d07ab0\"\n", ""),
                "school `enchantment` has no colour",
            ),
            (format!("{SHIPPED}\n{blessed}"), "`blessed` is listed twice"),
            (
                format!("{SHIPPED}\n[[status]]\nstatus = \"raging\"\nschool = \"conjuration\"\n"),
                "no buff or hex spell lays it",
            ),
        ];
        for (text, why) in cases {
            let said = refused(&text, &CONTENT);
            assert!(said.contains(why), "{why}: {said}");
        }
    }

    #[test]
    fn a_glowing_status_must_be_seen() {
        let mut files = ascmearc_assets::files();
        files.edit_table("status", |text| text.replace("seen = \"swaying\"\n", ""));
        let content = Content::load(&files).expect("the statuses load");
        let said = refused(SHIPPED, &content);
        assert!(
            said.contains("`barkskin` glows but has no `seen`"),
            "{said}"
        );
    }

    #[test]
    fn glamour_glows_as_illusion() {
        let glamoured = CONTENT.status_id("glamoured").expect("status");
        let row = LOOKS.spell_glow.of(glamoured).expect("glows");
        assert_eq!(row.school, School::Illusion);
    }
}
