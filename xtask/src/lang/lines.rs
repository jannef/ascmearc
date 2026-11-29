//! A language file's lines as `--stamp` edits them (#2221): each line with its own ending, so a
//! line the stamper leaves alone is written back byte for byte (a `\r\n` file stays one), and
//! with whether it starts inside a multi-line string, so no stamper reads a line of a string's
//! text as a key or a header.

/// One line of a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line<'a> {
    /// The line without its ending.
    pub body: &'a str,
    /// `\n`, `\r\n`, or nothing on a last line without one.
    pub end: &'a str,
    /// Whether the line starts inside a multi-line string (`"""` or `'''`).
    pub quoted: bool,
}

impl Line<'_> {
    /// The body's leading whitespace.
    pub fn indent(&self) -> &str {
        &self.body[..self.body.len() - self.body.trim_start().len()]
    }

    /// Pushes `body`, a line written in this one's place, with this line's ending.
    pub fn push_as(&self, out: &mut String, body: &str) {
        out.push_str(body);
        out.push_str(self.end);
    }

    /// Pushes `body`, a new line, after this one (which `out` ends with).
    pub fn push_after(&self, out: &mut String, body: &str) {
        match self.end {
            "" => {
                out.push('\n');
                out.push_str(body);
            }
            end => {
                out.push_str(body);
                out.push_str(end);
            }
        }
    }
}

/// The lines of `text`; their bodies and endings joined are `text`.
pub fn split(text: &str) -> Vec<Line<'_>> {
    let mut open = Quote::None;
    (text.split_inclusive('\n'))
        .map(|line| {
            let body = line.strip_suffix('\n').unwrap_or(line);
            let body = body.strip_suffix('\r').unwrap_or(body);
            let quoted = open != Quote::None;
            open = scan(body.as_bytes(), open);
            Line {
                body,
                end: &line[body.len()..],
                quoted,
            }
        })
        .collect()
}

/// The string a scan is in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Quote {
    None,
    Basic,
    Literal,
    MultiBasic,
    MultiLiteral,
}

/// The multi-line string `line` leaves open, starting in `open` (`None` or a multi-line one).
fn scan(line: &[u8], open: Quote) -> Quote {
    let mut state = open;
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        match state {
            Quote::None if rest[0] == b'#' => break,
            Quote::None if rest.starts_with(b"\"\"\"") => (state, i) = (Quote::MultiBasic, i + 3),
            Quote::None if rest.starts_with(b"'''") => (state, i) = (Quote::MultiLiteral, i + 3),
            Quote::None if rest[0] == b'"' => (state, i) = (Quote::Basic, i + 1),
            Quote::None if rest[0] == b'\'' => (state, i) = (Quote::Literal, i + 1),
            Quote::Basic | Quote::MultiBasic if rest[0] == b'\\' => i += 2,
            Quote::Basic if rest[0] == b'"' => (state, i) = (Quote::None, i + 1),
            Quote::Literal if rest[0] == b'\'' => (state, i) = (Quote::None, i + 1),
            Quote::MultiBasic if rest.starts_with(b"\"\"\"") => (state, i) = (Quote::None, i + 3),
            Quote::MultiLiteral if rest.starts_with(b"'''") => (state, i) = (Quote::None, i + 3),
            _ => i += 1,
        }
    }
    match state {
        // A one-line string left open is the parser's error, not a string going on.
        Quote::Basic | Quote::Literal => Quote::None,
        multi => multi,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_endings_and_know_multi_line_strings() {
        let text =
            "a = \"x\"\r\nb = \"\"\"\n[not_a_header]\nc = 1 \"\"\"\n# '''\nd = 'it''s'\ne = 2";
        let lines = split(text);
        let joined: String = lines
            .iter()
            .map(|l| format!("{}{}", l.body, l.end))
            .collect();
        assert_eq!(joined, text);
        assert_eq!(lines[0].end, "\r\n");
        assert_eq!(lines[0].body, "a = \"x\"");
        let quoted: Vec<bool> = lines.iter().map(|l| l.quoted).collect();
        assert_eq!(quoted, [false, false, true, true, false, false, false]);
        assert_eq!(lines[6].end, "");
    }
}
