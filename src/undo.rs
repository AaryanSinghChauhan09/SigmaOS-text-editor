//! Undo/redo via inverse operations.

use crate::buffer::{Pos, Range, TextBuffer};

/// One reversible edit.
#[derive(Debug, Clone)]
pub enum Edit {
    /// Text was inserted at pos.
    Insert { pos: Pos, text: String },
    /// Text was deleted from range.
    Delete { range: Range, text: String },
    /// Range replaced: old text + position.
    Replace {
        range: Range,
        old: String,
        new: String,
    },
}

/// Undo/redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// Max entries (0 = unlimited).
    limit: usize,
}

impl History {
    /// New history.
    pub fn new() -> Self {
        Self::default()
    }

    /// With entry cap.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// Record an edit (clears redo).
    pub fn push(&mut self, edit: Edit) {
        self.undo.push(edit);
        if self.limit > 0 && self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Undo; returns description of undone edit.
    pub fn undo(&mut self, buf: &mut TextBuffer) -> Option<String> {
        let edit = self.undo.pop()?;
        let desc = apply_inverse(buf, &edit);
        self.redo.push(edit);
        desc.ok()
    }

    /// Redo; returns description.
    pub fn redo(&mut self, buf: &mut TextBuffer) -> Option<String> {
        let edit = self.redo.pop()?;
        let desc = apply_forward(buf, &edit);
        self.undo.push(edit);
        desc.ok()
    }

    /// Whether undo available.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether redo available.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Counts.
    pub fn counts(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
}

fn apply_inverse(buf: &mut TextBuffer, edit: &Edit) -> Result<String, ()> {
    match edit {
        Edit::Insert { pos, text } => {
            let n = text.chars().count();
            let end = buf.pos_at(buf.offset(*pos) + n);
            buf.delete(Range { start: *pos, end }).map_err(|_| ())?;
            Ok(format!("undo insert '{text}'"))
        }
        Edit::Delete { range, text } => {
            buf.insert(range.start, text).map_err(|_| ())?;
            Ok(format!("undo delete '{text}'"))
        }
        Edit::Replace { range, old, .. } => {
            buf.replace(*range, old).map_err(|_| ())?;
            Ok("undo replace".to_string())
        }
    }
}

fn apply_forward(buf: &mut TextBuffer, edit: &Edit) -> Result<String, ()> {
    match edit {
        Edit::Insert { pos, text } => {
            buf.insert(*pos, text).map_err(|_| ())?;
            Ok(format!("redo insert '{text}'"))
        }
        Edit::Delete { range, .. } => {
            buf.delete(*range).map_err(|_| ())?;
            Ok("redo delete".to_string())
        }
        Edit::Replace { range, new, .. } => {
            buf.replace(*range, new).map_err(|_| ())?;
            Ok("redo replace".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_undo_redo() {
        // Arrange
        let mut b = TextBuffer::from_text("ab\n");
        let mut h = History::new();
        // Act — record insert
        b.insert(Pos { line: 0, col: 1 }, "X").unwrap();
        h.push(Edit::Insert {
            pos: Pos { line: 0, col: 1 },
            text: "X".into(),
        });
        assert_eq!(b.line(0), Some("aXb"));
        // undo
        assert!(h.undo(&mut b).is_some());
        assert_eq!(b.line(0), Some("ab"));
        // redo
        assert!(h.redo(&mut b).is_some());
        assert_eq!(b.line(0), Some("aXb"));
    }

    #[test]
    fn delete_undo_restores() {
        // Arrange
        let mut b = TextBuffer::from_text("hello world\n");
        let mut h = History::new();
        // Act — delete " world"
        let range = Range {
            start: Pos { line: 0, col: 5 },
            end: Pos { line: 0, col: 11 },
        };
        let deleted = b.delete(range).unwrap();
        h.push(Edit::Delete {
            range,
            text: deleted,
        });
        assert_eq!(b.line(0), Some("hello"));
        // undo
        h.undo(&mut b).unwrap();
        // Assert
        assert_eq!(b.line(0), Some("hello world"));
    }

    #[test]
    fn replace_undo_redo() {
        // Arrange
        let mut b = TextBuffer::from_text("foo bar\n");
        let mut h = History::new();
        let range = Range {
            start: Pos { line: 0, col: 0 },
            end: Pos { line: 0, col: 3 },
        };
        let old = b.replace(range, "baz").unwrap();
        h.push(Edit::Replace {
            range,
            old,
            new: "baz".into(),
        });
        assert_eq!(b.line(0), Some("baz bar"));
        // Act + Assert
        h.undo(&mut b).unwrap();
        assert_eq!(b.line(0), Some("foo bar"));
        h.redo(&mut b).unwrap();
        assert_eq!(b.line(0), Some("baz bar"));
    }

    #[test]
    fn new_edit_clears_redo() {
        // Arrange
        let mut b = TextBuffer::from_text("ab\n");
        let mut h = History::new();
        b.insert(Pos { line: 0, col: 0 }, "X").unwrap();
        h.push(Edit::Insert {
            pos: Pos { line: 0, col: 0 },
            text: "X".into(),
        });
        h.undo(&mut b).unwrap();
        assert!(h.can_redo());
        // Act — new edit
        b.insert(Pos { line: 0, col: 0 }, "Y").unwrap();
        h.push(Edit::Insert {
            pos: Pos { line: 0, col: 0 },
            text: "Y".into(),
        });
        // Assert
        assert!(!h.can_redo());
    }

    #[test]
    fn limit_evicts_oldest() {
        // Arrange
        let mut h = History::with_limit(2);
        let mut b = TextBuffer::from_text("x\n");
        // Act
        for t in ["a", "b", "c"] {
            b.insert(Pos { line: 0, col: 0 }, t).unwrap();
            h.push(Edit::Insert {
                pos: Pos { line: 0, col: 0 },
                text: t.into(),
            });
        }
        // Assert — only 2 undos available
        assert_eq!(h.counts().0, 2);
    }
}
