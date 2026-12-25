//! Literal search + replace over the buffer.

use crate::buffer::{Pos, Range, TextBuffer};

/// A search match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    /// Match start.
    pub start: Pos,
    /// Match end (exclusive).
    pub end: Pos,
}

/// Find all occurrences of `needle` (literal). `case_insensitive` folds ASCII.
pub fn find_all(buf: &TextBuffer, needle: &str, case_insensitive: bool) -> Vec<Match> {
    if needle.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let n_chars = needle.chars().count();
    for line_i in 0..buf.line_count() {
        let Some(line) = buf.line(line_i) else {
            continue;
        };
        let hay = if case_insensitive {
            line.to_lowercase()
        } else {
            line.to_string()
        };
        let ndl = if case_insensitive {
            needle.to_lowercase()
        } else {
            needle.to_string()
        };
        // byte-level find then map to char cols
        let mut byte_start = 0;
        while let Some(rel) = hay[byte_start..].find(&ndl) {
            let byte_pos = byte_start + rel;
            let char_col = line[..byte_pos].chars().count();
            out.push(Match {
                start: Pos {
                    line: line_i,
                    col: char_col,
                },
                end: Pos {
                    line: line_i,
                    col: char_col + n_chars,
                },
            });
            byte_start = byte_pos + ndl.len().max(1);
        }
    }
    out
}

/// Find first match at/after `from`.
pub fn find_next(
    buf: &TextBuffer,
    needle: &str,
    case_insensitive: bool,
    from: Pos,
) -> Option<Match> {
    find_all(buf, needle, case_insensitive)
        .into_iter()
        .find(|m| {
            m.start.line > from.line || (m.start.line == from.line && m.start.col >= from.col)
        })
}

/// Replace all occurrences; returns count replaced.
pub fn replace_all(
    buf: &mut TextBuffer,
    needle: &str,
    replacement: &str,
    case_insensitive: bool,
) -> usize {
    let matches = find_all(buf, needle, case_insensitive);
    if matches.is_empty() {
        return 0;
    }
    // replace from last to first so positions stay valid
    let mut count = 0;
    for m in matches.into_iter().rev() {
        if buf
            .replace(
                Range {
                    start: m.start,
                    end: m.end,
                },
                replacement,
            )
            .is_ok()
        {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::TextBuffer;

    fn pos(l: usize, c: usize) -> Pos {
        Pos { line: l, col: c }
    }

    #[test]
    fn find_all_literal() {
        // Arrange
        let b = TextBuffer::from_text("foo bar foo\nbaz foo\n");
        // Act
        let m = find_all(&b, "foo", false);
        // Assert
        assert_eq!(m.len(), 3);
        assert_eq!(m[0].start, pos(0, 0));
        assert_eq!(m[1].start, pos(0, 8));
        assert_eq!(m[2].start, pos(1, 4));
    }

    #[test]
    fn find_case_insensitive() {
        // Arrange
        let b = TextBuffer::from_text("Foo foo FOO\n");
        // Act
        let m = find_all(&b, "foo", true);
        // Assert
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn find_empty_needle_returns_none() {
        // Arrange
        let b = TextBuffer::from_text("x\n");
        // Act + Assert
        assert!(find_all(&b, "", false).is_empty());
    }

    #[test]
    fn find_next_skips_earlier() {
        // Arrange
        let b = TextBuffer::from_text("a x a x\n");
        // Act
        let m = find_next(&b, "x", false, pos(0, 3)).unwrap();
        // Assert
        assert_eq!(m.start, pos(0, 6));
    }

    #[test]
    fn replace_all_counts() {
        // Arrange
        let mut b = TextBuffer::from_text("a-b-c\n");
        // Act
        let n = replace_all(&mut b, "-", "+", false);
        // Assert
        assert_eq!(n, 2);
        assert_eq!(b.line(0), Some("a+b+c"));
    }

    #[test]
    fn replace_all_case_insensitive() {
        // Arrange
        let mut b = TextBuffer::from_text("Foo FOO foo\n");
        // Act
        let n = replace_all(&mut b, "foo", "bar", true);
        // Assert
        assert_eq!(n, 3);
        assert_eq!(b.line(0), Some("bar bar bar"));
    }
}
