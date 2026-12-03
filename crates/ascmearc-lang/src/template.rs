//! Message templates: the wording of each message in one language.
//!
//! # Lines
//!
//! A line is text with placeholders: `"{actor:The} hit{actor:s} {target:the}."`.
//!
//! - `{role:form}` says the argument in `role` in `form`; `{role}` alone is `{role:bare}`.
//! - A form whose first letter is upper-case capitalizes the result: `{actor:The}`.
//! - `{{` and `}}` are a literal `{` and `}`: `{{gold}}` reads "{gold}".
//! - Parsing is total ([`Line::parse`]): a `{` that opens no well-formed placeholder (a role and
//!   a form, each non-empty, with no space, brace, or colon in it) is text.
//!
//! What a placeholder says depends on its argument ([`Arg`](crate::Arg)):
//!
//! - **A phrase**: the language's [`Morphology`](crate::Morphology) says it in the form (English
//!   `a`, `the`, `counted`, `s`, …, [`en::FORMS`](crate::en::FORMS); Finnish's cases,
//!   [`fi`](crate::fi)). A form the module does not list is an error, and the next language is
//!   tried. A lexicon id the lexicon lacks is said as `[id]`.
//! - **A number**: `num` says it in words up to the language's `number_words`, in digits beyond;
//!   `ord` as an ordinal.
//! - **Text**: as written, in any form (capitalized by an upper-case one).
//! - **A list**: `and` and `or` join the items, each said `bare`, with that conjunction; `lines`
//!   says them one after another, each `bare`; any other form says each item in that form and
//!   joins them with "and".
//! - **A line by its key** ([`Arg::Said`](crate::Arg::Said)): the language's line of that key
//!   ([`Language::add_data_line`](crate::Language::add_data_line)), filled with its own
//!   arguments, in the speaker's register.
//! - **A nested message** ([`Arg::Msg`](crate::Arg::Msg)): its own template, in the same
//!   language and register.
//! - **A key** ([`Arg::Key`](crate::Arg::Key)), and `{key:<command>}` in any line: the key the
//!   host has bound to the command ([`Keys`](crate::Keys)). `key` is a reserved role.
//!
//! Two forms belong to the renderer, not a morphology, so every language has them:
//!
//! - `label`, a name shown alone (a heading, a list row): a lexicon word's own `label` form,
//!   text as written, else the phrase `bare` with a capital ([`LABEL_FORM`](crate::LABEL_FORM)).
//! - `address`, in a line said by key: how its speaker addresses the one in the role
//!   (`{hearer:address}`), the `address` line nearest the line's key up its dotted scope
//!   (`town.patron.lines.3` finds `town.patron.address`), rendered with the line's arguments.
//!   Elsewhere the form is unknown.
//!
//! # Template files
//!
//! A template file is TOML with one entry per message: `[hit]` in the file read with prefix
//! `combat` is the message `combat.hit`. An entry is one of:
//!
//! ```toml
//! # A line; the same as `[greet] text = "Hello, {who}."`.
//! greet = "Hello, {who}."
//!
//! # Alternatives: the message's `flavour` number picks one, wrapping; without it, the first.
//! [miss]
//! text = ["{actor:The} miss{actor:es}.", "{actor:The} swing{actor:s} wide."]
//!
//! # Variants by a feature of a role, one key per value, with an optional `else`.
//! [take]
//! by = "what.number"
//! one = "{who:The} take{who:s} {what:a}."
//! other = "{who:The} take{who:s} {what:counted}."
//!
//! # Variants nest.
//! [greet_back]
//! by = "who.person"
//! you = "You nod."
//! [greet_back.other]
//! by = "who.gender"
//! female = "{who:The} nods to you. She smiles."
//! else = "{who:The} nods to you."
//! ```
//!
//! Read and rendered (the `toml` feature):
//!
//! ```
//! # #[cfg(feature = "toml")] {
//! use ascmearc_lang::{Gender, Language, MessageId, Msg, NoLexicon, Phrase, written_key};
//!
//! let mut english = Language::default();
//! english.add_templates("talk", r#"
//! [greet_back]
//! by = "who.person"
//! you = "You nod."
//! [greet_back.other]
//! by = "who.gender"
//! female = "{who:The} nods to you. She smiles."
//! else = "{who:The} nods to you."
//! "#).unwrap();
//! let greet = |who: Phrase| Msg::new(MessageId::new("talk.greet_back")).role("who", who);
//! let hild = Phrase::literal("Hild").gender(Gender::Female);
//! assert_eq!(
//!     english.render(&greet(hild), &NoLexicon, &written_key),
//!     "Hild nods to you. She smiles."
//! );
//! # }
//! ```
//!
//! The features a variant selects on:
//!
//! - `person`: `you` for [`Person::You`](crate::Person::You), else `other`;
//! - `number`: the count's plural category under the language's
//!   [`PluralRules`](crate::PluralRules) (`one` and `other` in English; [`crate::plural`]), for
//!   a phrase, a number, or a list (its length). Where the language says a phrase's number
//!   otherwise than its count does ([`Morphology::plural`](crate::Morphology::plural)), one
//!   thing said as plural takes `other` and several said as one take `one`;
//! - `gender`: `male`, `female`, `other`, or `neuter` ([`Gender`](crate::Gender));
//! - `slot.form`, in a nested message: the form of the slot it is said in (`ill = "…"`, `else =
//!   "…"`), so a message that names a thing can inflect it. A message said alone says its
//!   `else`.
//!
//! A value with no key and no `else` is a [`RenderError::NoVariant`](crate::RenderError), and
//! the next language is tried. An entry's `of` key is no variant: it is left for a translation
//! tool's stamp (the hash of the source it was translated from).
//!
//! A template reads from any format serde reads (`Template`'s `Deserialize`, the `serde`
//! feature); `Templates::parse` reads a TOML file of them (the `toml` feature). Without either,
//! a program builds a [`Template`] in code.

#[cfg(feature = "toml")]
use crate::lang::LangError;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
#[cfg(feature = "serde")]
use value::Value;

#[cfg(feature = "serde")]
mod value;

/// A piece of a line: text as written, or a placeholder.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Segment {
    /// Text as written, braces unescaped.
    Text(String),
    /// `{role:form}`; a form whose first letter is upper-case capitalizes the result.
    Slot {
        /// The role whose argument is said.
        role: String,
        /// The form it is said in, as written (`The`).
        form: String,
    },
}

/// One line of a template, parsed ([`Line::parse`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line(Vec<Segment>);

impl Line {
    /// The line's pieces, in order.
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }

    /// Parses `"{actor:The} hit{actor:s} {target:the}."`. Never fails: a brace that does not open
    /// a well-formed placeholder (a role and an optional form, non-empty, no spaces or braces in
    /// either; `{role}` is `{role:bare}`) is kept as text. `{{` and `}}` are a literal `{` and
    /// `}`, so `{{gold}}` reads "{gold}".
    pub fn parse(text: &str) -> Self {
        let mut segments = Vec::new();
        let mut plain = String::new();
        let mut rest = text;
        while let Some(open) = rest.find(['{', '}']) {
            let (before, from_brace) = rest.split_at(open);
            plain.push_str(before);
            if let Some(after) = (from_brace.strip_prefix("{{")).or(from_brace.strip_prefix("}}")) {
                plain.push_str(&from_brace[..1]);
                rest = after;
                continue;
            }
            if let Some(after) = from_brace.strip_prefix('}') {
                plain.push('}');
                rest = after;
                continue;
            }
            let Some((slot, after)) = placeholder(from_brace) else {
                plain.push('{');
                rest = &from_brace[1..];
                continue;
            };
            if !plain.is_empty() {
                segments.push(Segment::Text(core::mem::take(&mut plain)));
            }
            segments.push(slot);
            rest = after;
        }
        plain.push_str(rest);
        if !plain.is_empty() {
            segments.push(Segment::Text(plain));
        }
        Self(segments)
    }

    /// The roles the line names, in order, each once.
    pub fn roles(&self) -> Vec<&str> {
        let mut roles: Vec<&str> = Vec::new();
        for segment in &self.0 {
            if let Segment::Slot { role, .. } = segment
                && !roles.contains(&role.as_str())
            {
                roles.push(role);
            }
        }
        roles
    }
}

/// `{role:form}` at the start of `text`, and what follows it.
fn placeholder(text: &str) -> Option<(Segment, &str)> {
    let inner = text.strip_prefix('{')?;
    let close = inner.find('}')?;
    // `{role}` is `{role:bare}`.
    let (role, form) = inner[..close]
        .split_once(':')
        .unwrap_or((&inner[..close], "bare"));
    let well_formed =
        |s: &str| !s.is_empty() && !s.chars().any(|c| c.is_whitespace() || c == '{' || c == ':');
    if !well_formed(role) || !well_formed(form) {
        return None;
    }
    Some((
        Segment::Slot {
            role: role.to_string(),
            form: form.to_string(),
        },
        &inner[close + 1..],
    ))
}

/// One message's template.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Template {
    /// One line.
    Line(Line),
    /// Numbered alternatives; the entry's `flavour` number picks one (wrapping).
    Alternatives(Vec<Line>),
    /// Variants by a feature of a role.
    Variants {
        /// The role whose feature is read (`what` of `by = "what.number"`).
        role: String,
        /// The feature (`number`).
        feature: String,
        /// The template for each value of the feature.
        variants: BTreeMap<String, Template>,
        /// The `else`: the template for any other value.
        otherwise: Option<Box<Template>>,
    },
}

/// One template from any format serde reads: a string (a line), an array of strings
/// (alternatives), or a table (`text`, or `by` and its variants), as in a template file: how a
/// program reads lines kept in its own files. A value of another shape is refused with the reason.
#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Template {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        parse_template(&value).map_err(serde::de::Error::custom)
    }
}

impl Template {
    /// The template as written, slots and all (`Hello, {hearer:address}.`; a literal brace
    /// doubled, as [`Line::parse`] reads it back); alternatives and variants (in key order,
    /// `else` last) joined by ` | `: a line's source text, as a translation tool hashes it.
    pub fn written(&self) -> String {
        let line = |line: &Line| -> String {
            (line.0.iter())
                .map(|segment| match segment {
                    Segment::Text(text) => text.replace('{', "{{").replace('}', "}}"),
                    Segment::Slot { role, form } => format!("{{{role}:{form}}}"),
                })
                .collect()
        };
        match self {
            Template::Line(l) => line(l),
            Template::Alternatives(lines) => lines.iter().map(line).collect::<Vec<_>>().join(" | "),
            Template::Variants {
                variants,
                otherwise,
                ..
            } => (variants.values().chain(otherwise.iter().map(Box::as_ref)))
                .map(Template::written)
                .collect::<Vec<_>>()
                .join(" | "),
        }
    }

    /// Every slot of the template, `(role, form)`, in order, across every variant.
    pub fn slots(&self) -> Vec<(&str, &str)> {
        let mut slots = Vec::new();
        self.collect_slots(&mut slots);
        slots
    }

    fn collect_slots<'a>(&'a self, into: &mut Vec<(&'a str, &'a str)>) {
        let line = |line: &'a Line, into: &mut Vec<(&'a str, &'a str)>| {
            for segment in &line.0 {
                if let Segment::Slot { role, form } = segment {
                    into.push((role, form));
                }
            }
        };
        match self {
            Template::Line(l) => line(l, into),
            Template::Alternatives(lines) => lines.iter().for_each(|l| line(l, into)),
            Template::Variants {
                variants,
                otherwise,
                ..
            } => {
                for variant in variants.values().chain(otherwise.iter().map(Box::as_ref)) {
                    variant.collect_slots(into);
                }
            }
        }
    }

    /// Every role named anywhere in the template, including the one its variants select on.
    pub fn roles(&self) -> Vec<String> {
        let mut roles: Vec<String> = Vec::new();
        self.collect_roles(&mut roles);
        roles
    }

    fn collect_roles(&self, into: &mut Vec<String>) {
        let mut add = |role: &str| {
            if !into.iter().any(|r| r == role) {
                into.push(role.to_string());
            }
        };
        match self {
            Template::Line(line) => line.roles().into_iter().for_each(&mut add),
            Template::Alternatives(lines) => {
                for line in lines {
                    line.roles().into_iter().for_each(&mut add);
                }
            }
            Template::Variants {
                role,
                variants,
                otherwise,
                ..
            } => {
                add(role);
                for variant in variants.values().chain(otherwise.iter().map(Box::as_ref)) {
                    variant.collect_roles(into);
                }
            }
        }
    }
}

/// The templates of one language, by message id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Templates {
    entries: BTreeMap<String, Template>,
}

impl Templates {
    /// Reads one template file; `prefix` is the file's name (`combat`), so `[hit]` in it is
    /// `combat.hit`. An entry is a table (`text`, or `by` and its variants) or, as a shorthand, a
    /// plain string. An error names the prefix: the program knows the file's path.
    #[cfg(feature = "toml")]
    pub fn parse(prefix: &str, text: &str) -> Result<Self, LangError> {
        let table: BTreeMap<String, Value> =
            toml::from_str(text).map_err(|e| LangError::parse(prefix, e.message()))?;
        let mut templates = Self::default();
        for (name, value) in table {
            let template = parse_template(&value)
                .map_err(|m| LangError::parse(prefix, format!("[{name}]: {m}")))?;
            templates
                .entries
                .insert(format!("{prefix}.{name}"), template);
        }
        Ok(templates)
    }

    /// Adds the template of message `id`; an id it has already takes the new one.
    pub fn insert(&mut self, id: impl Into<String>, template: Template) {
        self.entries.insert(id.into(), template);
    }

    /// Adds another file's templates; a repeated id takes the later one.
    pub fn extend(&mut self, other: Templates) {
        self.entries.extend(other.entries);
    }

    /// The template of message `id`.
    pub fn get(&self, id: &str) -> Option<&Template> {
        self.entries.get(id)
    }

    /// The message ids, in order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// The number of templates.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it has no template.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The keys of an entry table that are not variants.
#[cfg(feature = "serde")]
const RESERVED: [&str; 3] = ["of", "by", "else"];

#[cfg(feature = "serde")]
fn parse_template(value: &Value) -> Result<Template, String> {
    match value {
        Value::String(text) => Ok(Template::Line(Line::parse(text))),
        Value::Array(lines) => parse_alternatives(lines),
        Value::Table(entry) => parse_entry(entry),
        other => Err(format!(
            "a template is a string, an array of strings, or a table, not {}",
            other.type_str()
        )),
    }
}

#[cfg(feature = "serde")]
fn parse_alternatives(lines: &[Value]) -> Result<Template, String> {
    if lines.is_empty() {
        return Err("`text` lists no alternatives".to_string());
    }
    lines
        .iter()
        .map(|line| {
            line.as_str()
                .map(Line::parse)
                .ok_or_else(|| "every alternative is a string".to_string())
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Template::Alternatives)
}

#[cfg(feature = "serde")]
fn parse_entry(entry: &BTreeMap<String, Value>) -> Result<Template, String> {
    if let Some(text) = entry.get("text") {
        return match text {
            Value::String(text) => Ok(Template::Line(Line::parse(text))),
            Value::Array(lines) => parse_alternatives(lines),
            _ => Err("`text` is a string or an array of strings".to_string()),
        };
    }
    let Some(by) = entry.get("by") else {
        return Err("no `text` and no `by`".to_string());
    };
    let by = by.as_str().ok_or("`by` is a string, `<role>.<feature>`")?;
    let (role, feature) = by
        .split_once('.')
        .filter(|(r, f)| !r.is_empty() && !f.is_empty())
        .ok_or_else(|| format!("`by = \"{by}\"` is not `<role>.<feature>`"))?;
    let mut variants = BTreeMap::new();
    for (key, value) in entry {
        if RESERVED.contains(&key.as_str()) {
            continue;
        }
        let variant = parse_template(value).map_err(|m| format!("`{key}`: {m}"))?;
        variants.insert(key.clone(), variant);
    }
    let otherwise = entry
        .get("else")
        .map(|v| parse_template(v).map_err(|m| format!("`else`: {m}")))
        .transpose()?
        .map(Box::new);
    if variants.is_empty() && otherwise.is_none() {
        return Err(format!("`by = \"{by}\"` has no variants"));
    }
    Ok(Template::Variants {
        role: role.to_string(),
        feature: feature.to_string(),
        variants,
        otherwise,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Segment {
        Segment::Text(s.to_string())
    }

    fn slot(role: &str, form: &str) -> Segment {
        Segment::Slot {
            role: role.to_string(),
            form: form.to_string(),
        }
    }

    #[test]
    fn a_line_splits_into_text_and_placeholders() {
        let line = Line::parse("{actor:The} hit{actor:s} {target:the}.");
        assert_eq!(
            line.0,
            [
                slot("actor", "The"),
                text(" hit"),
                slot("actor", "s"),
                text(" "),
                slot("target", "the"),
                text("."),
            ]
        );
        assert_eq!(line.roles(), ["actor", "target"]);
        assert_eq!(Line::parse("").0, []);
        assert_eq!(Line::parse("{a:b}").0, [slot("a", "b")]);
    }

    #[test]
    fn a_line_writes_its_braces_back_doubled() {
        // `{{` and `}}` are literal braces, and written back doubled.
        let braces = Template::Line(Line::parse("{{gold}} {who}"));
        assert_eq!(
            braces,
            Template::Line(Line(vec![
                Segment::Text("{gold} ".into()),
                slot("who", "bare")
            ]))
        );
        assert_eq!(braces.written(), "{{gold}} {who:bare}");
        let slots = Template::Line(Line::parse("{a:the} {b:Name}"));
        assert_eq!(slots.slots(), [("a", "the"), ("b", "Name")]);
    }

    /// Widths belong to the screen, not the text (owner, 2026-11-20): `width` is no key, and
    /// in a table of variants it is a variant that is no template.
    #[test]
    #[cfg(feature = "toml")]
    fn a_width_is_no_key() {
        let file = "[count]\nby = \"n.number\"\none = \"one\"\nelse = \"many\"\nwidth = 20\n";
        assert!(Templates::parse("ui.x", file).is_err());
    }

    #[test]
    fn a_brace_that_opens_no_placeholder_is_text() {
        for raw in [
            "{", "}", "{}", "{:}", "{a:}", "{:b}", "{a b:c}", "{a:b c}", "{a::b}", "x {oops",
        ] {
            let line = Line::parse(raw);
            let flat: String = line
                .0
                .iter()
                .map(|s| match s {
                    Segment::Text(t) => t.clone(),
                    Segment::Slot { role, form } => format!("{{{role}:{form}}}"),
                })
                .collect();
            assert_eq!(flat, raw, "{raw:?} round trips");
        }
        assert_eq!(Line::parse("{a:b").0, [text("{a:b")]);
        assert_eq!(Line::parse("{a:{b}").0, [text("{a:"), slot("b", "bare")]);
    }

    #[test]
    fn a_placeholder_without_a_form_is_bare() {
        assert_eq!(Line::parse("{gold}").0, [slot("gold", "bare")]);
        assert_eq!(
            Line::parse("{gold} gp, {a b}").0,
            [slot("gold", "bare"), text(" gp, {a b}")]
        );
        assert_eq!(Line::parse("{gold}").roles(), ["gold"]);
    }

    #[test]
    fn doubled_braces_are_literal_braces() {
        assert_eq!(Line::parse("{{gold}}").0, [text("{gold}")]);
        assert_eq!(Line::parse("{{a:b}}").0, [text("{a:b}")]);
        assert_eq!(
            Line::parse("{{{gold}}}").0,
            [text("{"), slot("gold", "bare"), text("}")]
        );
        assert_eq!(
            Line::parse("a }} b {{ c").0,
            [text("a } b { c")],
            "a doubled brace is one brace wherever it stands"
        );
        assert!(Line::parse("{{gold}}").roles().is_empty());
    }

    #[test]
    #[cfg(feature = "toml")]
    fn a_file_gives_lines_alternatives_and_variants() {
        let templates = Templates::parse(
            "combat",
            r#"
locked = "The door is locked."

[hit]
text = "{actor:The} hit{actor:s} {target:the}."

[crit]
text = ["{actor:The} smite{actor:s} {target:the}!", "A terrible blow!"]

[hit_fi]
of = "a3f9c1"
by = "actor.person"
you = "Osut {target:ill}."
other = { by = "target.number", one = "{actor:Nom} osuu {target:ill}.", else = "{actor:Nom} osuu niihin." }
"#,
        )
        .expect("parses");
        assert_eq!(templates.len(), 4);
        assert_eq!(
            templates.ids().collect::<Vec<_>>(),
            [
                "combat.crit",
                "combat.hit",
                "combat.hit_fi",
                "combat.locked"
            ]
        );
        assert_eq!(
            templates.get("combat.locked"),
            Some(&Template::Line(Line::parse("The door is locked.")))
        );
        assert!(matches!(
            templates.get("combat.crit"),
            Some(Template::Alternatives(lines)) if lines.len() == 2
        ));
        let Some(Template::Variants {
            role,
            feature,
            variants,
            otherwise,
        }) = templates.get("combat.hit_fi")
        else {
            panic!("variants");
        };
        assert_eq!((role.as_str(), feature.as_str()), ("actor", "person"));
        assert_eq!(variants.keys().collect::<Vec<_>>(), ["other", "you"]);
        assert!(otherwise.is_none());
        assert!(matches!(
            variants.get("other"),
            Some(Template::Variants {
                otherwise: Some(_),
                ..
            })
        ));
        assert_eq!(
            templates.get("combat.hit_fi").map(Template::roles),
            Some(vec!["actor".to_string(), "target".to_string()])
        );
    }

    /// A template reads from any format through serde, with the shape rules and their words.
    #[test]
    #[cfg(feature = "toml")]
    fn a_template_deserializes_from_a_format_with_its_reasons() {
        let read = |text: &str| toml::from_str::<BTreeMap<String, Template>>(text);
        let table = read(
            "a = \"{x:the}\"\nb = [\"one\", \"two\"]\nc = { by = \"x.number\", one = \"1\" }\n",
        )
        .expect("templates");
        assert_eq!(table["a"], Template::Line(Line::parse("{x:the}")));
        assert!(matches!(&table["b"], Template::Alternatives(lines) if lines.len() == 2));
        assert!(matches!(&table["c"], Template::Variants { role, .. } if role == "x"));
        for (bad, says) in [
            (
                "a = 3",
                "a template is a string, an array of strings, or a table, not integer",
            ),
            ("a = []", "`text` lists no alternatives"),
            ("a = { by = \"x\" }", "is not `<role>.<feature>`"),
        ] {
            let error = read(bad).expect_err(bad);
            assert!(error.message().contains(says), "{bad}: {error}");
        }
    }

    #[test]
    #[cfg(feature = "toml")]
    fn a_bad_entry_is_refused_with_its_name() {
        for (bad, says) in [
            ("[x]\nof = \"1\"", "no `text` and no `by`"),
            ("[x]\ntext = 3", "`text` is a string"),
            ("[x]\ntext = []", "no alternatives"),
            ("[x]\ntext = [1]", "every alternative is a string"),
            ("x = 3", "not integer"),
            ("[x]\nby = 3", "`by` is a string"),
            ("[x]\nby = \"actor\"", "not `<role>.<feature>`"),
            ("[x]\nby = \"actor.person\"", "has no variants"),
            (
                "[x]\nby = \"actor.person\"\nyou = 3",
                "`you`: a template is",
            ),
            (
                "[x]\nby = \"a.b\"\nelse = { text = 1 }",
                "`else`: `text` is",
            ),
            ("[x", ""),
        ] {
            let error = Templates::parse("t", bad).expect_err(bad);
            assert_eq!(error.file(), "t");
            assert!(error.message().contains(says), "{bad}: {error}");
            if bad.starts_with("[x]") {
                assert!(error.message().starts_with("[x]: "), "{error}");
            }
        }
    }
}
