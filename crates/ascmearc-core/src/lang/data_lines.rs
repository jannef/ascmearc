//! A translation's files of lines of data (`docs/dev/localization.md` "Lines of data"): how the
//! game lays them out, keyed by the data's path, read into a language's lines ([`add_data_file`]).

use super::{LangError, Language, Template, Templates};
use serde::Deserialize;

/// Reads one file of a translation's lines of data, `what` its path for errors, every key
/// `<kind>:` and the data's path: `lang/<code>/data/<kind>.toml` (`[dazed] start = …` is
/// `status:dazed.start`) and `lang/<code>/dialogue/<file>.toml` (kind `dialogue`). Keyed by the
/// data's path: a table nests the key (`[ascmearc.servant]`), an array numbers its lines from 0
/// (`lines = [ … ]` is `ascmearc.servant.lines.0`, …), and a string, or a table with a `text` or
/// a `by`, is one line's template (`{ by = "player.gender", female = "…", else = "…" }`). An
/// `address` table without `by` is one by the player's gender, as the data writes it (`address =
/// { male = "m'lord", female = "m'lady", other = "guv'nor" }`). `of` (the hash of the English,
/// `cargo xtask lang`'s) is skipped.
pub fn parse_data(what: &str, kind: &str, text: &str) -> Result<Templates, LangError> {
    let table: toml::Table =
        toml::from_str(text).map_err(|e| LangError::parse(what, e.message()))?;
    let mut templates = Templates::default();
    for (key, value) in &table {
        let key = format!("{kind}:{key}");
        data_value(&key, value, &mut templates).map_err(|m| LangError::parse(what, m))?;
    }
    Ok(templates)
}

/// One line's template from its TOML value: a string, or a table with a `text` or a `by`
/// (`Template`'s `Deserialize`), or why not. The data's lines and a translation's are read
/// alike: `DialogueLine`, the checker (`xtask/src/lang/data.rs`).
pub fn value_template(value: &toml::Value) -> Result<Template, String> {
    Template::deserialize(value.clone()).map_err(|e| e.message().to_string())
}

/// Adds a translation's file of lines of data ([`parse_data`]) to `language`: a key it has wins
/// over English's.
pub fn add_data_file(
    language: &mut Language,
    what: &str,
    kind: &str,
    text: &str,
) -> Result<(), LangError> {
    language.add_data_lines(parse_data(what, kind, text)?);
    Ok(())
}

/// One value of a data file at key `key` into `templates` ([`parse_data`]).
fn data_value(key: &str, value: &toml::Value, templates: &mut Templates) -> Result<(), String> {
    match value {
        toml::Value::Array(lines) => {
            for (i, line) in lines.iter().enumerate() {
                let template = value_template(line).map_err(|m| format!("`{key}.{i}`: {m}"))?;
                templates.insert(format!("{key}.{i}"), template);
            }
        }
        // How the speaker addresses the player, by gender, as the data writes it.
        toml::Value::Table(t)
            if key.rsplit('.').next() == Some("address")
                && !t.contains_key("text")
                && !t.contains_key("by") =>
        {
            let mut by_gender = t.clone();
            by_gender.insert("by".into(), "player.gender".into());
            let template = value_template(&toml::Value::Table(by_gender))
                .map_err(|m| format!("`{key}`: {m}"))?;
            templates.insert(key, template);
        }
        toml::Value::Table(t) if !t.contains_key("text") && !t.contains_key("by") => {
            for (name, value) in t.iter().filter(|(name, _)| *name != "of") {
                data_value(&format!("{key}.{name}"), value, templates)?;
            }
        }
        other => {
            let template = value_template(other).map_err(|m| format!("`{key}`: {m}"))?;
            templates.insert(key, template);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{Line, Segment};

    #[test]
    fn a_dialogue_file_keys_its_lines_by_the_datas_path() {
        let file = r#"
[ascmearc.servant]
lines = ["Yer lordship.", { text = "Yer ladyship.", of = "abc123" }]
address = { male = "m'lord", female = "m'lady", other = "guv'nor" }
[ascmearc.servant.stipend]
handover = "'Ere it is."
"#;
        let t = parse_data("dialogue/servants.toml", "dialogue", file).expect("parses");
        assert_eq!(
            t.ids().collect::<Vec<_>>(),
            [
                "dialogue:ascmearc.servant.address",
                "dialogue:ascmearc.servant.lines.0",
                "dialogue:ascmearc.servant.lines.1",
                "dialogue:ascmearc.servant.stipend.handover",
            ]
        );
        assert_eq!(
            t.get("dialogue:ascmearc.servant.lines.1"),
            Some(&Template::Line(Line::parse("Yer ladyship.")))
        );
        assert!(matches!(
            t.get("dialogue:ascmearc.servant.address"),
            Some(Template::Variants { role, .. }) if role == "player"
        ));
        let error = parse_data("d.toml", "k", "[a]\nlines = [3]\n").expect_err("bad");
        assert_eq!(error.file(), "d.toml");
        assert!(error.message().contains("`k:a.lines.0`"), "{error}");
        // `{{` and `}}` are literal braces in a line of data too, and written back doubled.
        let braces =
            parse_data("d.toml", "k", "[a]\nlines = [\"{{gold}} {who}\"]\n").expect("parses");
        let braces = braces.get("k:a.lines.0").expect("the line");
        let who = Segment::Slot {
            role: "who".into(),
            form: "bare".into(),
        };
        assert!(
            matches!(braces, Template::Line(line)
                if line.segments() == [Segment::Text("{gold} ".into()), who]),
            "{braces:?}"
        );
        assert_eq!(braces.written(), "{{gold}} {who:bare}");
    }
}
