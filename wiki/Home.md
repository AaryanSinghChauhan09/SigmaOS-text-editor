# SigmaOS-text-editor

Text editing engine — line buffer, cursor, undo/redo, literal search/replace, language-aware comments, atomic I/O

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-text-editor`
- **Depends on:** none declared
- **Test evidence:** `30 unit tests; cargo test green; e2e info/find/replace/comment/lines verified`
- **Next milestone:** TUI/GTK frontend, syntax highlighting, regex search

## Modules

- `buffer`
- `io`
- `lang`
- `search`
- `undo`

## Overview

Text editing engine for SigmaOS — line-based buffer with cursor,
undo/redo history, literal search/replace, language-aware line
comments, and atomic file I/O with BOM/EOL detection.

Inspired by the editing cores of `gedit`, `mousepad`, and `kate`.
This crate owns buffer/search/edit logic; GUI frontends render on top.

## Commands

```sh
sigmaos-text-editor info <file> [--json]
sigmaos-text-editor stats <file> [--json]
sigmaos-text-editor find <file> <needle> [--icase] [--json]
sigmaos-text-editor replace <file> <find> <repl> [--all] [--icase] [--dry-run] [--backup] [--json]
sigmaos-text-editor comment <file> [--ext EXT] [--dry-run] [--json]
sigmaos-text-editor lines <file> [--start N] [--end N] [--numbers]
```

`replace` and `comment` write the file in place; pass `--backup` to keep
a `.bak` copy. `comment` toggges the language's line-comment prefix
(`//`, `#`, `--`, `<!--`) after indentation, resolved from the file
extension or `--ext`.

## Library

```rust
use sigmaos_text_editor::{TextBuffer, History, Edit, find_all, replace_all};

let mut buf = TextBuffer::from_text("hello\nworld\n");
buf.insert(Pos{line:0,col:5}, " beautiful").unwrap();
let mut hist = History::new();
hist.push(Edit::Insert{pos: Pos{line:0,col:5}, text:" beautiful".into()});
hist.undo(&mut buf); // back to "hello"
```

## Build & Test

```sh
cargo build
cargo test            # 30 tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-text-editor)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
