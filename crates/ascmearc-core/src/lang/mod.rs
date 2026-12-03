//! The languages (`docs/dev/localization.md`): `ascmearc-lang`, the message-and-phrase core,
//! re-exported whole, and the game's layer over it, which the core knows nothing of:
//!
//! - the message log's line, [`Entry`] (its turn, its folded repeats, `passing`), and its
//!   rendering with the language's repeat mark ([`render_entry`]);
//! - the lines core says without a template of their own: a literal line ([`literal`]) and a line
//!   of data said alone ([`data_line`]), which every language defines ([`from_toml`]);
//! - what the game reads from a `lang.toml` beside the core's fields: the repeat mark and
//!   `[race_registers]`, a race's register (a speaker's group, to the core);
//! - the layout of the data files of lines, dialogue's and a narrator's ([`parse_data`]).

pub use ascmearc_lang::*;

mod data_lines;
mod entry;
mod layer;

pub use data_lines::{add_data_file, parse_data, value_template};
pub use entry::{Entry, render_entry};
pub use layer::{
    DATA_LINE, DATA_LINE_ROLE, LITERAL, data_line, english, from_toml, literal, literal_text,
};
