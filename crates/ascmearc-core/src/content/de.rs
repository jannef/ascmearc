//! What many files' serde forms share: one value or a list of them, and the plain defaults a
//! field's `#[serde(default = "...")]` names.

use serde::Deserialize;

/// One value as written (`trigger = "hit"`) or a list of them (`["hit", "kill"]`). Read by
/// its shape, not by trying each (serde's `untagged`), so an error inside one is its own.
#[derive(Clone, Debug)]
pub(crate) enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for OneOrMany<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = toml::Value::deserialize(d)?;
        let many = matches!(value, toml::Value::Array(_));
        let read = if many {
            Vec::deserialize(value).map(OneOrMany::Many)
        } else {
            T::deserialize(value).map(OneOrMany::One)
        };
        read.map_err(D::Error::custom)
    }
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
