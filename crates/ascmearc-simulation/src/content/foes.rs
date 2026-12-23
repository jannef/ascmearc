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
    use super::FoeRules;
    use crate::content::table::tests::read_rules;
    use crate::test_support::refused_by;

    #[test]
    fn a_kind_is_a_trait_listed_once() {
        refused_by(
            read_rules::<FoeRules>,
            &[
                ("kinds = [\"orc\", \"orc\"]", "`orc` twice"),
                ("kinds = [\"elf\"]", "unknown trait `elf`"),
            ],
        );
        let none = read_rules::<FoeRules>("kinds = []").expect("no kinds");
        assert!(none.kinds.is_empty());
    }
}
