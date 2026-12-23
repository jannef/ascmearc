//! The characters a terminal is given: the atlas's own, trusted
//! to the terminal's font, but for one it would not draw a column wide, and every character but
//! ASCII under `--ascii`; those go through [`FALLBACK`], and a character it lacks is `?`.

use unicode_width::UnicodeWidthChar;

/// The game's characters past ASCII (its tiles, particles, and UI), each with the ASCII one
/// nearest to it in shape. Sorted, for the search.
const FALLBACK: &[(char, char)] = &[
    ('¡', 'i'),
    ('¦', '|'),
    ('°', 'o'),
    ('·', '.'),
    ('Å', 'A'),
    ('Æ', 'A'),
    ('ß', 's'),
    ('ä', 'a'),
    ('æ', 'a'),
    ('é', 'e'),
    ('ð', 'd'),
    ('þ', 'p'),
    ('ā', 'a'),
    ('Ē', 'E'),
    ('ē', 'e'),
    ('ī', 'i'),
    ('ı', 'i'),
    ('ł', 'l'),
    ('Ō', 'O'),
    ('ō', 'o'),
    ('ŧ', 't'),
    ('Ū', 'U'),
    ('ū', 'u'),
    ('ƿ', 'w'),
    ('Ǣ', 'A'),
    ('ǣ', 'a'),
    ('ȳ', 'y'),
    ('Π', 'n'),
    ('Ω', '&'),
    ('δ', 'd'),
    ('π', 'n'),
    ('ψ', 'Y'),
    ('ᛟ', 'X'),
    ('–', '-'),
    ('—', '-'),
    ('†', '+'),
    ('‡', '+'),
    ('•', '*'),
    ('…', '.'),
    ('′', '\''),
    ('⁄', '/'),
    ('←', '<'),
    ('↑', '^'),
    ('→', '>'),
    ('↓', 'v'),
    ('↔', '-'),
    ('↖', '\\'),
    ('↗', '/'),
    ('↘', '\\'),
    ('↙', '/'),
    ('⇐', '<'),
    ('⇑', '^'),
    ('⇒', '>'),
    ('⇓', 'v'),
    ('⇖', '\\'),
    ('⇗', '/'),
    ('⇘', '\\'),
    ('⇙', '/'),
    ('−', '-'),
    ('∖', '\\'),
    ('∙', '.'),
    ('√', 'v'),
    ('∩', 'n'),
    ('≈', '~'),
    ('≋', '~'),
    ('≠', '#'),
    ('≡', '='),
    ('≤', '<'),
    ('≥', '>'),
    ('⊏', 'c'),
    ('⊓', 'n'),
    ('⊔', 'u'),
    ('⊟', '#'),
    ('⊠', '#'),
    ('⋅', '.'),
    ('⌂', '^'),
    ('⌈', '['),
    ('⌉', ']'),
    ('⌊', '['),
    ('⌋', ']'),
    ('─', '-'),
    ('━', '-'),
    ('│', '|'),
    ('┌', '+'),
    ('┐', '+'),
    ('└', '+'),
    ('┘', '+'),
    ('═', '='),
    ('║', '|'),
    ('╓', '+'),
    ('╤', '+'),
    ('╥', '+'),
    ('█', '#'),
    ('░', ':'),
    ('▒', '%'),
    ('▓', '#'),
    ('■', '#'),
    ('□', '#'),
    ('▣', '#'),
    ('▫', '.'),
    ('▭', '='),
    ('▮', '#'),
    ('▯', '#'),
    ('▲', '^'),
    ('▶', '>'),
    ('◆', '*'),
    ('◉', 'o'),
    ('○', 'o'),
    ('◌', 'o'),
    ('●', 'o'),
    ('◐', 'o'),
    ('◑', 'o'),
    ('◦', 'o'),
    ('☼', '*'),
    ('☽', ')'),
    ('☾', '('),
    ('♙', 'i'),
    ('♠', '&'),
    ('♣', '&'),
    ('♥', '*'),
    ('♦', '*'),
    ('♧', '&'),
    ('♫', 'd'),
    ('✳', '*'),
    ('➔', '>'),
    ('⟶', '>'),
];

/// The character the terminal is given for `c`: `c` itself when it is ASCII, or a column wide
/// and not `ascii`; else its [`FALLBACK`], or `?`.
pub fn shown(c: char, ascii: bool) -> char {
    if c.is_ascii() || (!ascii && c.width() == Some(1)) {
        return c;
    }
    match FALLBACK.binary_search_by_key(&c, |&(from, _)| from) {
        Ok(i) => FALLBACK[i].1,
        Err(_) => '?',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terminals_font_is_trusted_with_a_character_a_column_wide() {
        assert_eq!(shown('·', false), '·');
        assert_eq!(shown('#', false), '#');
    }

    #[test]
    fn ascii_draws_the_nearest_ascii_and_a_question_mark_for_the_rest() {
        assert!(FALLBACK.iter().all(|&(from, to)| shown(from, true) == to));
        assert_eq!(shown('#', true), '#');
        assert_eq!(shown('☃', true), '?');
    }

    #[test]
    fn a_character_wider_than_a_column_falls_back_without_ascii_too() {
        assert_eq!(shown('日', false), '?');
    }

    #[test]
    fn the_table_is_sorted_and_names_only_characters_past_ascii() {
        assert!(FALLBACK.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(
            FALLBACK
                .iter()
                .all(|&(from, to)| !from.is_ascii() && to.is_ascii())
        );
    }
}
