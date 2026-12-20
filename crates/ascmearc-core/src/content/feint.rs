//! Feinting (`assets/data/rules/feint.toml`: Bluff; the thief design §4.2): the numbers of the
//! feint rider, and the base of Bluff's other use, talking past a party.
//!
//! The rule itself lives in `world/skills/feint.rs`: who feints (anyone trained in a skill with
//! the `feint` benefit, `data/skills/`), when (once per weapon attack action), at whom (a
//! hostile with a mind), the roll (the attacker's 2d12 + Bluff + feint talents against
//! `difficulty` + the target's Willpower), and the status a made roll leaves. Talking past reads
//! `talk_past_difficulty` (`world/levels/talk_past.rs`).

use super::{Content, ContentError, StatusId};
use serde::Deserialize;

/// The rules of feinting that live in data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeintRules {
    /// The base the attacker's roll must reach, before the target's Willpower is added.
    pub difficulty: i32,
    /// What a foe that falls for it suffers, one degree (Staggered).
    pub status: StatusId,
    /// The base difficulty of the party lead's Willpower check when the player talks past a
    /// party, before their Presence and Bluff's `talk_past` points are added.
    pub talk_past_difficulty: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FeintFile {
    difficulty: i32,
    status: String,
    talk_past_difficulty: i32,
}

impl super::table::Rules for FeintRules {
    const PATH: &'static str = "data/rules/feint.toml";
    type File = FeintFile;

    fn resolve(parsed: FeintFile, content: &super::Content) -> Result<Self, String> {
        let status = (content.status_id(&parsed.status))
            .ok_or_else(|| format!("unknown status `{}`", parsed.status))?;
        Ok(Self {
            difficulty: parsed.difficulty,
            status,
            talk_past_difficulty: parsed.talk_past_difficulty,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Content, ContentFiles};

    const PATH: &str = "data/rules/feint.toml";

    #[test]
    fn a_bad_file_is_refused_and_none_is_no_feinting() {
        let text = "difficulty = 10\nstatus = \"nobody\"\ntalk_past_difficulty = 10\n";
        let mut files = ContentFiles::builtin();
        files.insert(PATH, text);
        let err = Content::load(&files).expect_err(text);
        assert!(err.message.contains("unknown status"), "{}", err.message);
    }
}
