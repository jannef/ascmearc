//! The kinds of creature (`assets/data/rules/foes.toml`; `docs/dev/creatures.md` "Kinds of
//! creature"): the creature tags that name a kind of creature one can be sworn against (a
//! talent's `choice = "tag"`: Sworn foe, Slayer's Oath) or forge a bane for (an affix of effect
//! `bane` is made once per kind). Any other tag (a trait, a role, an element, a campaign's
//! group) is never offered as a kind.

use super::Content;
use serde::Deserialize;

/// The kinds of creature as the file gives them, in its order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoeRules {
    /// Creature tags, each once.
    #[serde(deserialize_with = "super::Ref::<super::TraitDef>::names")]
    pub kinds: Vec<String>,
}

impl super::table::Rules for FoeRules {
    const PATH: &'static str = "data/rules/foes.toml";
    type File = Self;

    fn resolve(parsed: Self, _: &super::Content) -> Result<Self, String> {
        for (i, kind) in parsed.kinds.iter().enumerate() {
            if parsed.kinds[..i].contains(kind) {
                return Err(format!("`kinds`: `{kind}` twice"));
            }
        }
        Ok(parsed)
    }
}

impl Content {
    /// The kinds of creature, in the file's order: the tags a talent taken for a kind may be
    /// taken for, and the banes.
    pub fn foe_kinds(&self) -> &[String] {
        &self.foes.kinds
    }

    /// Whether tag `tag` is a kind of creature ([`Content::foe_kinds`]).
    pub fn is_foe_kind(&self, tag: &str) -> bool {
        self.foe_kinds().iter().any(|k| k == tag)
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/foes.toml";

    /// The built-in content without the uniques' banes, which name a kind: Scrift's
    /// `of_undead_bane=4` and the Oath's `of_undead_bane=2`.
    fn without_banes() -> ContentFiles {
        let mut files = ContentFiles::builtin();
        files.replace_in_table("uniques", "\"of_undead_bane=4\", ", "");
        files.replace_in_table("uniques", ", \"of_undead_bane=2\"", "");
        files
    }

    /// The built-in content with `text` for the list; the uniques' undead-banes go with the
    /// kinds a list may leave out.
    fn with(text: &str) -> Result<Content, String> {
        let mut files = without_banes();
        files.insert(PATH, text);
        Content::load(&files).map_err(|e| e.message)
    }

    #[test]
    fn bad_lists_are_refused() {
        let err = with("kinds = [\"orc\", \"orc\"]\n").expect_err("twice");
        assert!(err.contains("twice"), "{err}");
        let err = with("kinds = [\"elf\"]\n").expect_err("no trait");
        assert!(err.contains("unknown trait `elf`"), "{err}");
        assert!(with("kinds = []\n").is_ok(), "no kinds");
    }
}
