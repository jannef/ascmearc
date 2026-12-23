//! Grid geometry: [`Pos`] and [`Dir`] are the floor generators' own (`ascmearc-floors`), under one
//! name here, and what the game alone says of them.

pub use ascmearc_floors::{Dir, Pos};

/// The compass word as a sentence says it, a message id (`messages/words.toml`):
/// `north-east` ("You hear a voice to the north-east.").
pub const fn compass_word(dir: Dir) -> crate::lang::MessageId {
    match dir {
        Dir::N => crate::msg::words::DIR_NORTH,
        Dir::NE => crate::msg::words::DIR_NORTH_EAST,
        Dir::E => crate::msg::words::DIR_EAST,
        Dir::SE => crate::msg::words::DIR_SOUTH_EAST,
        Dir::S => crate::msg::words::DIR_SOUTH,
        Dir::SW => crate::msg::words::DIR_SOUTH_WEST,
        Dir::W => crate::msg::words::DIR_WEST,
        Dir::NW => crate::msg::words::DIR_NORTH_WEST,
    }
}
