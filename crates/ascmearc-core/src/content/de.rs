//! What many files' serde forms share: one value or a list of them, and the plain defaults a
//! field's `#[serde(default = "...")]` names.

use serde::Deserialize;

/// One value as written (`trigger = "hit"`) or a list of them (`["hit", "kill"]`).
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T> OneOrMany<T> {
    pub(crate) fn as_slice(&self) -> &[T] {
        match self {
            OneOrMany::One(one) => std::slice::from_ref(one),
            OneOrMany::Many(many) => many,
        }
    }

    pub(crate) fn into_vec(self) -> Vec<T> {
        match self {
            OneOrMany::One(one) => vec![one],
            OneOrMany::Many(many) => many,
        }
    }
}

pub(crate) fn yes() -> bool {
    true
}

/// `#[serde(default = "de::n_u8::<100>")]`: the number given.
pub(crate) fn n_u8<const N: u8>() -> u8 {
    N
}

pub(crate) fn n_u16<const N: u16>() -> u16 {
    N
}

pub(crate) fn n_u32<const N: u32>() -> u32 {
    N
}

pub(crate) fn n_i32<const N: i32>() -> i32 {
    N
}
