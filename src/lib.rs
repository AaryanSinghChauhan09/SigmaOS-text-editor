//! SigmaOS-text-editor — text buffer engine: line model, undo/redo,
//! literal search/replace, language-aware line comments, atomic I/O.
#![forbid(unsafe_code)]

pub mod buffer;
pub mod io;
pub mod lang;
pub mod search;
pub mod undo;

pub use buffer::{Pos, Range, TextBuffer};
pub use io::{Encoding, IoError, LoadedFile};
pub use lang::CommentSyntax;
pub use search::{find_all, find_next, replace_all, Match};
pub use undo::{Edit, History};
