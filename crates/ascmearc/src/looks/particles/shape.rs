//! The shapes a kind's values are written in (docs/design/particles.md §3, "One shape, one
//! meaning"): a pair in brackets is `[x, y]` on a field of the two axes and `[min, max]`, a random
//! range, on every other field that takes one. A shape a field gives no meaning is refused with
//! the shape to write instead.

use toml::Value;

fn number(value: &Value) -> Option<f32> {
    match value {
        Value::Integer(n) => Some(*n as f32),
        Value::Float(n) => Some(*n as f32),
        _ => None,
    }
}

fn pair(value: &Value) -> Option<[f32; 2]> {
    match value.as_array()?.as_slice() {
        [a, b] => Some([number(a)?, number(b)?]),
        _ => None,
    }
}

/// A place or a motion on the two axes: `[x, y]`, never one number.
pub(super) fn xy(field: &str, value: Option<&Value>) -> Result<[f32; 2], String> {
    let Some(value) = value else {
        return Ok([0.0, 0.0]);
    };
    if let Some(n) = number(value) {
        return Err(format!(
            "`{field}` is `[x, y]`, not one number: write `{field} = [{n}, {n}]`"
        ));
    }
    pair(value).ok_or_else(|| format!("`{field}` is `[x, y]`: two numbers"))
}

/// A number, or `[min, max]`: a random range, each particle drawing its own value in it. One
/// number means exactly that number.
pub(super) fn range(field: &str, value: &Value) -> Result<[f32; 2], String> {
    if let Some(n) = number(value) {
        return Ok([n, n]);
    }
    let [min, max] =
        pair(value).ok_or_else(|| format!("`{field}` is a number or a range, `[min, max]`"))?;
    if min > max {
        return Err(format!(
            "`{field} = [{min}, {max}]`: a range is `[min, max]`, and {min} is above {max}"
        ));
    }
    Ok([min, max])
}

/// A glyph's size: a number, or `{ from, to }` over the life. Never a pair: no random size is
/// offered.
pub(super) fn scale(value: Option<&Value>) -> Result<[f32; 2], String> {
    let Some(value) = value else {
        return Ok([1.0, 1.0]);
    };
    if let Some(n) = number(value) {
        return Ok([n, n]);
    }
    if let Some([a, b]) = pair(value) {
        return Err(format!(
            "`scale = [{a}, {b}]`: `scale` takes no range; write `{{ from = {a}, to = {b} }}` \
             to change it over the life"
        ));
    }
    let shape = || "`scale` is a number or `{ from, to }`".to_string();
    let table = value.as_table().ok_or_else(shape)?;
    let (Some(from), Some(to), 2) = (
        table.get("from").and_then(number),
        table.get("to").and_then(number),
        table.len(),
    ) else {
        return Err(shape());
    };
    Ok([from, to])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Value {
        let table: toml::Table = toml::from_str(&format!("v = {text}")).expect("toml");
        table["v"].clone()
    }

    #[test]
    fn a_pair_means_what_its_field_says() {
        assert_eq!(xy("offset", Some(&value("[1, -0.5]"))), Ok([1.0, -0.5]));
        assert_eq!(xy("offset", None), Ok([0.0, 0.0]));
        assert_eq!(range("life", &value("0.3")), Ok([0.3, 0.3]), "exactly that");
        assert_eq!(range("life", &value("[0.35, 0.5]")), Ok([0.35, 0.5]));
        assert_eq!(scale(None), Ok([1.0, 1.0]));
        assert_eq!(scale(Some(&value("0.5"))), Ok([0.5, 0.5]));
        assert_eq!(
            scale(Some(&value("{ from = 0.4, to = 0.7 }"))),
            Ok([0.4, 0.7])
        );
    }

    #[test]
    fn a_shape_with_no_meaning_is_refused_with_the_one_to_write() {
        assert_eq!(
            xy("offset", Some(&value("0.5"))).unwrap_err(),
            "`offset` is `[x, y]`, not one number: write `offset = [0.5, 0.5]`"
        );
        assert_eq!(
            xy("area", Some(&value("[1, 2, 3]"))).unwrap_err(),
            "`area` is `[x, y]`: two numbers"
        );
        assert_eq!(
            range("life", &value("[0.5, 0.3]")).unwrap_err(),
            "`life = [0.5, 0.3]`: a range is `[min, max]`, and 0.5 is above 0.3"
        );
        assert_eq!(
            range("ring", &value("\"wide\"")).unwrap_err(),
            "`ring` is a number or a range, `[min, max]`"
        );
        assert_eq!(
            scale(Some(&value("[0.4, 0.7]"))).unwrap_err(),
            "`scale = [0.4, 0.7]`: `scale` takes no range; write `{ from = 0.4, to = 0.7 }` to \
             change it over the life"
        );
        for bad in ["{ from = 0.4 }", "{ from = 0.4, to = 1, by = 2 }", "true"] {
            assert_eq!(
                scale(Some(&value(bad))).unwrap_err(),
                "`scale` is a number or `{ from, to }`"
            );
        }
    }
}
