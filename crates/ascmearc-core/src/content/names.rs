//! Names for new characters (`assets/data/names.toml`): one list by race id. Character
//! creation's Name step offers one at random (`character::random_name`), and so does a run told
//! no name for a character that is not its scenario's own (`character::default_name`).
//! Names are flavour: not in the content fingerprint.

use super::{Content, ContentError};
use crate::character::check_name;
use std::collections::BTreeMap;

/// Every race's names, by race id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    by_race: BTreeMap<String, Vec<String>>,
}

impl Names {
    /// Reads `text` (a list by race id), each a race of `content`.
    pub(super) fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let by_race: BTreeMap<super::Ref<super::RaceDef>, Vec<String>> =
            toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let races = &content.races().list;
        let by_race: BTreeMap<String, Vec<String>> = (by_race.into_iter())
            .map(|(r, names)| (races[r.id()].id.clone(), names))
            .collect();
        for (race, names) in &by_race {
            for name in names {
                match check_name(name) {
                    Ok(checked) if checked == name => {}
                    Ok(_) => return Err(err(format!("{race}: `{name}` has spaces around it"))),
                    Err(why) => return Err(err(format!("{race}: {why}"))),
                }
            }
        }
        Ok(Self { by_race })
    }

    /// The names offered to a character of `race`, in file order. Empty without any.
    pub fn offered(&self, race: &str) -> Vec<&str> {
        (self.by_race.get(race).into_iter().flatten())
            .map(String::as_str)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Names, ContentError> {
        let content = crate::test_support::builtin();
        super::super::table::tests::in_builtin(|| Names::parse("data/names.toml", text, &content))
    }

    #[test]
    fn names_are_offered_by_race() {
        let names = parse("dwarf = [\"Borin\", \"Brakka\"]\n").expect("valid");
        assert_eq!(names.offered("dwarf"), ["Borin", "Brakka"]);
        assert!(names.offered("elf").is_empty());
        assert!(names.offered("gnome").is_empty());
    }

    #[test]
    fn bad_names_and_races_are_refused() {
        for (text, why) in [
            ("orc = [\"Grok\"]\n", "unknown race `orc`"),
            ("dwarf = [\"\"]\n", "cannot be empty"),
            ("dwarf = [\" Borin\"]\n", "spaces around it"),
            (
                "dwarf = [\"Brakka Stonefist Ironhand\"]\n",
                "longer than 20",
            ),
        ] {
            let err = parse(text).expect_err(text);
            assert!(err.message.contains(why), "{text}: {}", err.message);
        }
    }
}
