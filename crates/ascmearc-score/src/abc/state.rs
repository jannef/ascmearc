//! What the parser carries from line to line: the definitions and dialect switches in force.

use alloc::rc::Rc;

use super::ast::{MacroDef, Reading, UserDefinition};
use super::decoration::DEFAULT_SYMBOLS;
use alloc::string::ToString;
use alloc::vec::Vec;

/// Where a field or directive stands (§3's table: which fields are allowed where).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    FileHeader,
    TuneHeader,
    Body,
    Inline,
}

/// The file header's settings are the defaults; each tune starts from a copy and, at its end,
/// the file header's defaults apply again (ABC 2.1 §2.2.2). The definitions are shared
/// until a tune changes them, so a tunebook of many tunes under a long file header copies
/// nothing.
#[derive(Clone, Debug)]
pub(crate) struct State {
    /// `U:` (§4.16): the last definition of a letter wins.
    user: Rc<Vec<(char, UserDefinition)>>,
    /// `m:` (§9), in the order defined.
    macros: Rc<Vec<MacroDef>>,
    /// `$` typesets a score line-break (§6.1.1; the default).
    pub dollar_breaks: bool,
    /// `!` typesets a score line-break (`I:linebreak !`, deprecated).
    pub bang_breaks: bool,
    /// Decorations are written `+...+` (`I:decoration +`, deprecated).
    pub plus_decorations: bool,
    /// Strict or loose (§2.1): the file's first line, or an `I:abc-version` (§3.1.17).
    pub reading: Reading,
}

impl Default for State {
    fn default() -> Self {
        State {
            user: Rc::new(
                DEFAULT_SYMBOLS
                    .iter()
                    .map(|(c, name)| (*c, UserDefinition::Decoration((*name).to_string())))
                    .collect(),
            ),
            macros: Rc::new(Vec::new()),
            dollar_breaks: true,
            bang_breaks: false,
            plus_decorations: false,
            reading: Reading::Strict,
        }
    }
}

impl State {
    pub fn define(&mut self, symbol: char, definition: UserDefinition) {
        let user = Rc::make_mut(&mut self.user);
        user.retain(|(c, _)| *c != symbol);
        if definition != UserDefinition::Nil {
            user.push((symbol, definition));
        }
    }

    pub fn macros(&self) -> &[MacroDef] {
        &self.macros
    }

    pub fn add_macro(&mut self, def: MacroDef) {
        Rc::make_mut(&mut self.macros).push(def);
    }

    pub fn symbol(&self, symbol: char) -> Option<&UserDefinition> {
        self.user
            .iter()
            .find(|(c, _)| *c == symbol)
            .map(|(_, definition)| definition)
    }

    pub fn loose(&self) -> bool {
        self.reading == Reading::Loose
    }

    /// The character that delimits decorations: `!`, or `+` under `I:decoration +`.
    pub fn decoration_delimiter(&self) -> char {
        if self.plus_decorations { '+' } else { '!' }
    }
}
