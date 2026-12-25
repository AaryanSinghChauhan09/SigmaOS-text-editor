# SigmaOS-text-editor — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-text-editor` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Text editing engine — line buffer, cursor, undo/redo, literal search/replace, language-aware comments, atomic I/O
- **Working State:** **Implemented — engine + CLI complete**
- **Declared Maturity:** `Beta`
- **Test Evidence:** 30 unit tests (buffer insert/delete/replace incl. multiline + unicode cols, CRLF normalization, stats, cursor clamping; search find/find_next/replace_all incl. case-insensitive; undo/redo inverse ops + redo invalidation + limit eviction; comment toggle on/off; io UTF-8/UTF-16LE BOM, binary refusal, atomic save + .bak, CRLF detect); fmt/clippy clean; e2e verified: info/find/replace/comment/lines against a Rust fixture
- **Primary Language & Build:** `Rust` (`Cargo.toml`)

## 2. Architecture

- `src/buffer.rs` — `TextBuffer` line model: `Pos`/`Range`, insert (incl. multiline splice), delete (cross-line merge), replace, char↔byte col mapping (unicode-safe), stats, cursor clamp.
- `src/undo.rs` — `History` of inverse `Edit`s (Insert/Delete/Replace); redo stack cleared on new edit, optional entry cap.
- `src/search.rs` — literal `find_all`/`find_next` (ASCII case-fold option), `replace_all` back-to-front so positions stay valid.
- `src/lang.rs` — extension→comment-syntax table + `toggle_line_comments` (indent-preserving, all-or-nothing direction).
- `src/io.rs` — `load` (UTF-8 BOM, UTF-16LE/BE decode, >30% NUL binary refusal, CRLF detection) + atomic `save` (tmp+rename, optional `.bak`).
- `src/main.rs` — `sigmaos-text-editor` CLI: info/stats/find/replace/comment/lines, `--json`, `--dry-run`, `--backup`.

## 3. What's next

- Interactive TUI frontend (crossterm) or GTK source view consuming the buffer API.
- Syntax highlighting token stream per `lang.rs` table.
- Regex search, whole-word/selection-scoped replace.
- Multi-cursor, rectangular selection, macro recording.
