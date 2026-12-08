//! Lists read from a save with room for their items and no more (#3292). A save's JSON gives no
//! list's length ahead of it, so a list is read into a `Vec` that grows as it goes, by doubling:
//! kept as read, it holds room for up to twice its items (an inventory of one stack, room for
//! four). [`vec`] gives that room back as soon as the list is read, so what is read next can take
//! it (`docs/dev/saves.md` "Memory after a load").

use serde::de::{Deserialize, Deserializer};

/// A `Vec` read with room for its items and no more (`deserialize_with`).
pub(crate) fn vec<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    let mut items = Vec::deserialize(d)?;
    items.shrink_to_fit();
    Ok(items)
}
