//! The message model: what a program says, with the words not yet chosen. A [`Msg`] is a template
//! id and typed arguments by role, kept as it is (in a log, a save) and rendered later in any
//! language. Rendering a message is a pure function of (message, language):
//! [`crate::Language::render`].

use crate::phrase::Phrase;
use crate::plural::PluralRules;
use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// A template's id, `"<file>.<entry>"` (`combat.hit`). A program may generate its constants from
/// its template files at build time, so a typo is a compile error; a loaded save gives an owned
/// one.
///
/// Deliberately not `Display`: an id is never text for the reader, so `format!("{}", id)` must
/// not compile. The reader sees a message only through [`crate::Language::render`]; a dump, a
/// checker, or a key takes the id with [`MessageId::as_str`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct MessageId(Cow<'static, str>);

impl MessageId {
    /// A generated constant: `MessageId::new("combat.hit")`.
    pub const fn new(id: &'static str) -> Self {
        Self(Cow::Borrowed(id))
    }

    /// An id read at runtime (a save, a test).
    pub fn owned(id: impl Into<String>) -> Self {
        Self(Cow::Owned(id.into()))
    }

    /// The id as written: `"combat.hit"`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A role an argument fills: a short lower-case word the template declares (`actor`, `target`,
/// `what`, `who`, `count`, `flavour`). Not `Display`, like [`MessageId`]: [`Role::as_str`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct Role(Cow<'static, str>);

impl Role {
    /// A role by its name: `Role::new("actor")`.
    pub const fn new(role: &'static str) -> Self {
        Self(Cow::Borrowed(role))
    }

    /// The role's name as written: `"actor"`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&'static str> for Role {
    fn from(role: &'static str) -> Self {
        Self::new(role)
    }
}

/// A `BTreeMap<Role, _>` is looked up by `&str` (the role's order is its text's).
impl alloc::borrow::Borrow<str> for Role {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl From<String> for Role {
    fn from(role: String) -> Self {
        Self(Cow::Owned(role))
    }
}

/// An argument of a message, by kind. Ordered (by its parts, an order that means nothing) so a
/// set can hold one copy of each, as core's interned names do.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Arg {
    /// A thing or a creature, as perceived when it was said ([`Phrase`]).
    Phrase(Phrase),
    /// A count or amount; the language decides digits or words. In the `flavour` role, which of
    /// a template's alternatives the program picked.
    Number(i64),
    /// Verbatim text: a name typed by the user, a label word.
    Text(String),
    /// Items the language joins ("gold, ruby, and jet").
    List(Vec<Arg>),
    /// A line whose text lives outside the templates, by its key (a line of dialogue,
    /// `dialogue:town.patron.lines.3`), with the args it was filled with, and, for speech, who
    /// said it as far as the register goes: the speaker's own `register`, and the `group` they
    /// belong to, which the language maps to a register ([`crate::Registers::for_speaker`]). The
    /// language looks the key up in its lines ([`crate::Language::add_data_line`]) and renders it
    /// in that register.
    Said {
        /// The line's key among the language's lines.
        key: String,
        /// The args the line's slots are filled with, by role.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "BTreeMap::is_empty")
        )]
        args: BTreeMap<Role, Arg>,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        /// The speaker's own register, if they have one: it wins over their group's.
        register: Option<String>,
        /// The speaker's group, which the language maps to a register. Serialized as `race`.
        #[cfg_attr(
            feature = "serde",
            serde(default, rename = "race", skip_serializing_if = "Option::is_none")
        )]
        group: Option<String>,
    },
    /// A value the host writes at render time, by its id: a command whose key the host fills in
    /// as bound (this argument, or `{key:help}` in a template), through [`crate::Keys`].
    Key(String),
    /// A message inside this one: a template's id and its args, rendered in the same language
    /// and register as the line it stands in. In a list said `lines`, several lines said as one;
    /// in a list said `and`, items that each take their own form (a template per item, picking by
    /// the item's own features).
    Msg {
        /// The nested message's template id.
        id: MessageId,
        /// Its args, by role.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "BTreeMap::is_empty")
        )]
        args: BTreeMap<Role, Arg>,
    },
}

impl From<Msg> for Arg {
    fn from(msg: Msg) -> Self {
        Self::Msg {
            id: msg.id,
            args: msg.args,
        }
    }
}

impl From<MessageId> for Arg {
    fn from(id: MessageId) -> Self {
        Msg::new(id).into()
    }
}

impl From<Phrase> for Arg {
    fn from(phrase: Phrase) -> Self {
        Self::Phrase(phrase)
    }
}

impl From<i64> for Arg {
    fn from(n: i64) -> Self {
        Self::Number(n)
    }
}

impl Arg {
    /// Verbatim text, the same in every language. Language-neutral only: a name the user typed,
    /// a label word, an internal error; prose is a message or a line instead.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// An id from the program's data, as the data writes it: a debugging line's or a refusal's
    /// "no such {id}". Language-neutral, as [`Arg::text`].
    pub fn id(id: impl Into<String>) -> Self {
        Self::Text(id.into())
    }

    /// Notation every language writes alike: dice ("2d6+1"), a signed number ("+2"), a
    /// critical range ("19-20"), digits with a unit symbol. Language-neutral, as [`Arg::text`].
    pub fn notation(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Nothing: a role a line leaves empty ("" in every language).
    pub fn empty() -> Self {
        Self::Text(String::new())
    }

    /// The line keyed `key`, filled with nothing yet: [`Arg::with`] adds args.
    pub fn said(key: impl Into<String>) -> Self {
        Self::Said {
            key: key.into(),
            args: BTreeMap::new(),
            register: None,
            group: None,
        }
    }

    /// A line with one more arg (a role it fills); anything but a line is unchanged.
    pub fn with(mut self, role: impl Into<Role>, arg: impl Into<Arg>) -> Self {
        if let Self::Said { args, .. } = &mut self {
            args.insert(role.into(), arg.into());
        }
        self
    }

    /// A line said by a speaker of `register` (their own) and of `group` (which the language
    /// maps to a register); anything but a line is unchanged.
    pub fn spoken_by(mut self, own: Option<String>, of_group: Option<String>) -> Self {
        if let Self::Said {
            register, group, ..
        } = &mut self
        {
            *register = own;
            *group = of_group;
        }
        self
    }

    /// The value of a feature of this argument, for a template's variants (`by =
    /// "actor.person"`): a phrase's `person`, `number`, or `gender`; a number's or a list's
    /// `number`, its count's plural category under `plurals` (`one`, `few`, `other`, …). None
    /// for a feature the argument has not.
    pub fn feature(&self, feature: &str, plurals: &PluralRules) -> Option<&'static str> {
        match self {
            Arg::Phrase(phrase) => phrase.feature(feature, plurals),
            Arg::Number(n) if feature == "number" => Some(plurals.category(*n).name()),
            Arg::List(items) if feature == "number" => {
                let len = i64::try_from(items.len()).unwrap_or(i64::MAX);
                Some(plurals.category(len).name())
            }
            _ => None,
        }
    }
}

/// A message as a program says it: an id and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    /// The id of the template that says it.
    pub id: MessageId,
    /// The arguments, by the role each fills.
    pub args: BTreeMap<Role, Arg>,
}

impl Msg {
    /// A message with no arguments yet: [`Msg::role`] adds them.
    pub fn new(id: MessageId) -> Self {
        Self {
            id,
            args: BTreeMap::new(),
        }
    }

    /// Fills a role: `Msg::new(id).role("who", phrase).role("count", 3)`.
    pub fn role(mut self, role: impl Into<Role>, arg: impl Into<Arg>) -> Self {
        self.args.insert(role.into(), arg.into());
        self
    }
}

impl From<MessageId> for Msg {
    fn from(id: MessageId) -> Self {
        Self::new(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIT: MessageId = MessageId::new("combat.hit");

    #[test]
    fn a_message_builds_its_roles() {
        let msg = Msg::new(HIT)
            .role("count", 3)
            .role("who", Arg::text("Hild"));
        assert_eq!(msg.args.len(), 2);
        assert_eq!(msg.args.get("who"), Some(&Arg::Text("Hild".into())));
        let rules = PluralRules::default();
        assert_eq!(
            msg.args
                .get("count")
                .and_then(|a| a.feature("number", &rules)),
            Some("other")
        );
        assert_eq!(Arg::Number(1).feature("number", &rules), Some("one"));
        assert_eq!(Arg::Text("x".into()).feature("number", &rules), None);
        let dual = PluralRules::default()
            .with(crate::Category::Two, "n = 2")
            .expect("parses");
        assert_eq!(Arg::Number(2).feature("number", &dual), Some("two"));
        assert_eq!(Arg::Number(-2).feature("number", &dual), Some("two"));
        let pair = Arg::List(vec![Arg::Number(1), Arg::Number(1)]);
        assert_eq!(pair.feature("number", &dual), Some("two"));
        assert_eq!(pair.feature("number", &rules), Some("other"));
    }

    #[test]
    #[cfg(feature = "toml")]
    fn a_said_line_serializes_its_group_as_race_and_round_trips() {
        let said = Arg::said("dialogue:a.b.lines.0")
            .with("who", Arg::Key("help".into()))
            .spoken_by(Some("irish".into()), Some("goblin".into()));
        let lines = BTreeMap::from([("line".to_string(), said.clone())]);
        let text = toml::to_string(&lines).expect("serializes");
        assert!(text.contains("race = \"goblin\""), "{text}");
        assert!(text.contains("register = \"irish\""), "{text}");
        assert!(text.contains("key = \"help\""), "{text}");
        let back: BTreeMap<String, Arg> = toml::from_str(&text).expect("parses");
        assert_eq!(back.get("line"), Some(&said));
    }
}
