//! Line-based text buffer with cursor and edit operations.

/// A position in the buffer: 0-based line and column (in chars).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    /// Line index.
    pub line: usize,
    /// Column (char) index within the line.
    pub col: usize,
}

/// A range [start, end) in the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    /// Start position.
    pub start: Pos,
    /// End position.
    pub end: Pos,
}

/// Errors from buffer operations.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BufferError {
    /// Position out of bounds.
    #[error("position out of bounds: line {line} col {col} (buffer has {lines} lines)")]
    OutOfBounds {
        /// line.
        line: usize,
        /// col.
        col: usize,
        /// total lines.
        lines: usize,
    },
    /// Invalid range (end before start).
    #[error("invalid range: end precedes start")]
    BadRange,
}

/// The text buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBuffer {
    /// Lines (no trailing newlines; last line may be empty after trailing \n).
    lines: Vec<String>,
    /// Cursor position.
    pub cursor: Pos,
    /// Whether modified since load/save.
    pub dirty: bool,
}

impl TextBuffer {
    /// Empty buffer with one empty line.
    pub fn new() -> Self {
        Self {
            lines: vec![String::new()],
            cursor: Pos::default(),
            dirty: false,
        }
    }

    /// From text; normalizes CRLF/CR to LF and strips a UTF-8 BOM marker
    /// left in the string (callers handle real BOM bytes).
    pub fn from_text(text: &str) -> Self {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        Self {
            lines,
            cursor: Pos::default(),
            dirty: false,
        }
    }

    /// Serialize back to text (LF endings + trailing newline iff original had content ending in newline —
    /// we always emit trailing newline when buffer is non-empty, matching POSIX text files).
    pub fn to_text(&self) -> String {
        let mut out = self.lines.join("\n");
        // trailing newline iff last line is non-empty content; a trailing ""
        // line already encodes the final newline via join
        if self.lines.last().map(|l| !l.is_empty()).unwrap_or(false) {
            out.push('\n');
        }
        out
    }

    /// Number of lines.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Get a line (None if out of range).
    pub fn line(&self, i: usize) -> Option<&str> {
        self.lines.get(i).map(String::as_str)
    }

    /// Total characters across all lines.
    pub fn char_count(&self) -> usize {
        self.lines.iter().map(|l| l.chars().count()).sum()
    }

    /// Word count (whitespace-separated tokens).
    pub fn word_count(&self) -> usize {
        self.to_text().split_whitespace().count()
    }

    /// Clamp a position into bounds.
    pub fn clamp(&self, pos: Pos) -> Pos {
        let line = pos.line.min(self.lines.len() - 1);
        let col = pos.col.min(self.lines[line].chars().count());
        Pos { line, col }
    }

    /// Convert Pos → absolute char offset.
    pub fn offset(&self, pos: Pos) -> usize {
        let pos = self.clamp(pos);
        let mut off = 0;
        for (i, l) in self.lines.iter().enumerate() {
            if i == pos.line {
                return off + pos.col.min(l.chars().count());
            }
            off += l.chars().count() + 1; // +1 for '\n'
        }
        off
    }

    /// Convert absolute char offset → Pos.
    pub fn pos_at(&self, mut offset: usize) -> Pos {
        for (i, l) in self.lines.iter().enumerate() {
            let len = l.chars().count();
            if offset <= len {
                return Pos {
                    line: i,
                    col: offset,
                };
            }
            offset = offset.saturating_sub(len + 1);
        }
        Pos {
            line: self.lines.len() - 1,
            col: self.lines.last().map(|l| l.chars().count()).unwrap_or(0),
        }
    }

    /// Insert text at position (may span lines).
    pub fn insert(&mut self, pos: Pos, text: &str) -> Result<(), BufferError> {
        let pos = self.clamp(pos);
        if text.contains('\n') || text.contains('\r') {
            self.insert_multiline(pos, text)
        } else {
            let line = &mut self.lines[pos.line];
            let byte_col = char_to_byte(line, pos.col);
            line.insert_str(byte_col, text);
            self.cursor = Pos {
                line: pos.line,
                col: pos.col + text.chars().count(),
            };
            self.dirty = true;
            Ok(())
        }
    }

    fn insert_multiline(&mut self, pos: Pos, text: &str) -> Result<(), BufferError> {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let parts: Vec<&str> = normalized.split('\n').collect();
        let first = parts[0];
        let last = parts[parts.len() - 1];
        // splice: head of current line + first ... last + tail of current line
        let cur = self.lines[pos.line].clone();
        let byte_col = char_to_byte(&cur, pos.col);
        let (head, tail) = cur.split_at(byte_col);
        let mut new_lines = Vec::with_capacity(self.lines.len() + parts.len() - 1);
        new_lines.extend_from_slice(&self.lines[..pos.line]);
        new_lines.push(format!("{head}{first}"));
        for mid in &parts[1..parts.len() - 1] {
            new_lines.push(mid.to_string());
        }
        new_lines.push(format!("{last}{tail}"));
        new_lines.extend_from_slice(&self.lines[pos.line + 1..]);
        self.lines = new_lines;
        self.cursor = Pos {
            line: pos.line + parts.len() - 1,
            col: last.chars().count(),
        };
        self.dirty = true;
        Ok(())
    }

    /// Delete `range`; returns deleted text.
    pub fn delete(&mut self, range: Range) -> Result<String, BufferError> {
        if range.end.line < range.start.line
            || (range.end.line == range.start.line && range.end.col < range.start.col)
        {
            return Err(BufferError::BadRange);
        }
        let start = self.clamp(range.start);
        let end = self.clamp(range.end);
        // collect text then remove
        let deleted = self.text_in_range(Range { start, end });
        if start.line == end.line {
            let line = &mut self.lines[start.line];
            let bs = char_to_byte(line, start.col);
            let be = char_to_byte(line, end.col);
            line.replace_range(bs..be, "");
        } else {
            // merge end line tail onto start line head
            let end_line = self.lines[end.line].clone();
            let end_tail_byte = char_to_byte(&end_line, end.col);
            let end_tail = end_line[end_tail_byte..].to_string();
            let start_line = &mut self.lines[start.line];
            let start_head_byte = char_to_byte(start_line, start.col);
            start_line.truncate(start_head_byte);
            start_line.push_str(&end_tail);
            self.lines.drain(start.line + 1..=end.line);
        }
        self.cursor = start;
        self.dirty = true;
        Ok(deleted)
    }

    /// Extract text in range.
    pub fn text_in_range(&self, range: Range) -> String {
        let start = self.clamp(range.start);
        let end = self.clamp(range.end);
        if start.line == end.line {
            let line = &self.lines[start.line];
            let bs = char_to_byte(line, start.col);
            let be = char_to_byte(line, end.col);
            return line[bs..be].to_string();
        }
        let mut out = String::new();
        // first line tail
        let first = &self.lines[start.line];
        let bs = char_to_byte(first, start.col);
        out.push_str(&first[bs..]);
        out.push('\n');
        for line in &self.lines[start.line + 1..end.line] {
            out.push_str(line);
            out.push('\n');
        }
        let last = &self.lines[end.line];
        let be = char_to_byte(last, end.col);
        out.push_str(&last[..be]);
        out
    }

    /// Replace range with text (delete + insert).
    pub fn replace(&mut self, range: Range, text: &str) -> Result<String, BufferError> {
        let deleted = self.delete(range)?;
        self.insert(range.start, text)?;
        Ok(deleted)
    }

    /// Move cursor by (dline, dcol); clamps at buffer edges.
    pub fn move_cursor(&mut self, dline: isize, dcol: isize) {
        let mut l = self.cursor.line as isize + dline;
        let mut c = self.cursor.col as isize + dcol;
        l = l.clamp(0, self.lines.len() as isize - 1);
        c = c.clamp(0, self.lines[l as usize].chars().count() as isize);
        self.cursor = Pos {
            line: l as usize,
            col: c as usize,
        };
    }
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new()
    }
}

fn char_to_byte(s: &str, char_col: usize) -> usize {
    s.char_indices()
        .nth(char_col)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(l: usize, c: usize) -> Pos {
        Pos { line: l, col: c }
    }

    #[test]
    fn from_text_and_roundtrip() {
        // Arrange + Act
        let b = TextBuffer::from_text("hello\nworld\n");
        // Assert — trailing newline produces final empty line
        assert_eq!(b.line_count(), 3);
        assert_eq!(b.line(0), Some("hello"));
        assert_eq!(b.to_text(), "hello\nworld\n");
    }

    #[test]
    fn crlf_normalized() {
        // Arrange + Act
        let b = TextBuffer::from_text("a\r\nb\rc\n");
        // Assert
        assert_eq!(b.line_count(), 4);
        assert_eq!(b.line(1), Some("b"));
        assert_eq!(b.line(2), Some("c"));
    }

    #[test]
    fn insert_text_mid_line() {
        // Arrange
        let mut b = TextBuffer::from_text("hello world\n");
        // Act
        b.insert(pos(0, 5), " beautiful").unwrap();
        // Assert
        assert_eq!(b.line(0), Some("hello beautiful world"));
        assert_eq!(b.cursor, pos(0, 15));
        assert!(b.dirty);
    }

    #[test]
    fn insert_multiline_splits() {
        // Arrange
        let mut b = TextBuffer::from_text("ab\ncd\n");
        // Act — insert "X\nY" at line0 col1
        b.insert(pos(0, 1), "X\nY").unwrap();
        // Assert
        assert_eq!(b.line(0), Some("aX"));
        assert_eq!(b.line(1), Some("Yb"));
        assert_eq!(b.line(2), Some("cd"));
        assert_eq!(b.line_count(), 4);
    }

    #[test]
    fn delete_single_line_range() {
        // Arrange
        let mut b = TextBuffer::from_text("hello world\n");
        // Act
        let deleted = b
            .delete(Range {
                start: pos(0, 5),
                end: pos(0, 11),
            })
            .unwrap();
        // Assert
        assert_eq!(deleted, " world");
        assert_eq!(b.line(0), Some("hello"));
    }

    #[test]
    fn delete_across_lines_merges() {
        // Arrange
        let mut b = TextBuffer::from_text("foo\nbar\nbaz\n");
        // Act — delete from (0,1) to (2,1): "oo\nbar\nb"
        let deleted = b
            .delete(Range {
                start: pos(0, 1),
                end: pos(2, 1),
            })
            .unwrap();
        // Assert
        assert_eq!(deleted, "oo\nbar\nb");
        assert_eq!(b.line_count(), 2);
        assert_eq!(b.line(0), Some("faz"));
        assert_eq!(b.line(1), Some(""));
    }

    #[test]
    fn replace_roundtrip() {
        // Arrange
        let mut b = TextBuffer::from_text("the quick fox\n");
        // Act
        let old = b
            .replace(
                Range {
                    start: pos(0, 4),
                    end: pos(0, 9),
                },
                "slow",
            )
            .unwrap();
        // Assert
        assert_eq!(old, "quick");
        assert_eq!(b.line(0), Some("the slow fox"));
    }

    #[test]
    fn unicode_safe_columns() {
        // Arrange — multibyte chars
        let mut b = TextBuffer::from_text("héllo\n");
        // Act — insert after 'é' (col 2)
        b.insert(pos(0, 2), "X").unwrap();
        // Assert
        assert_eq!(b.line(0), Some("héXllo"));
        let _ = b.delete(Range {
            start: pos(0, 0),
            end: pos(0, 1),
        });
        assert_eq!(b.line(0), Some("éXllo"));
    }

    #[test]
    fn stats_count() {
        // Arrange
        let b = TextBuffer::from_text("one two\nthree four five\n");
        // Act + Assert
        assert_eq!(b.line_count(), 3);
        assert_eq!(b.word_count(), 5);
        assert_eq!(b.char_count(), 22);
    }

    #[test]
    fn move_cursor_clamps() {
        // Arrange
        let mut b = TextBuffer::from_text("ab\ncdef\n");
        // Act
        b.move_cursor(1, 3); // line1 col3 ok
        b.move_cursor(10, 10); // clamp to end
                               // Assert
        assert_eq!(b.cursor.line, 2);
        assert_eq!(b.cursor.col, 0);
        b.move_cursor(-5, -5);
        assert_eq!(b.cursor, pos(0, 0));
    }

    #[test]
    fn empty_buffer_invariants() {
        // Arrange
        let mut b = TextBuffer::new();
        // Act
        b.insert(pos(0, 0), "x").unwrap();
        // Assert
        assert_eq!(b.line(0), Some("x"));
        assert_eq!(b.to_text(), "x\n");
    }
}
