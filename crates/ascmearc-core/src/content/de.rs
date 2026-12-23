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

/// Every `kind` the enum `E` (`#[serde(tag = "kind")]`) reads, as serde's derive lists them for its
/// "unknown variant" error: `E` is read with a kind none has, and the error keeps the list.
pub(crate) fn kinds<E: serde::de::DeserializeOwned>() -> &'static [&'static str] {
    #[derive(Debug)]
    struct Expected(&'static [&'static str]);
    impl std::fmt::Display for Expected {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "expected {:?}", self.0)
        }
    }
    impl std::error::Error for Expected {}
    impl serde::de::Error for Expected {
        fn custom<T: std::fmt::Display>(_: T) -> Self {
            Expected(&[])
        }
        fn unknown_variant(_: &str, expected: &'static [&'static str]) -> Self {
            Expected(expected)
        }
    }
    let nothing = std::iter::once(("kind", ""));
    let read = E::deserialize(serde::de::value::MapDeserializer::new(nothing));
    read.err().map_or(&[], |Expected(kinds)| kinds)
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
