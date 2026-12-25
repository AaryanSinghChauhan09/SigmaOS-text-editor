//! Minimal language table — comment syntax for `toggle_comment`.

/// Comment syntax for a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentSyntax {
    /// Line comment prefix (e.g. `//`, `#`).
    pub line: &'static str,
    /// Block comment delimiters, if any.
    pub block: Option<(&'static str, &'static str)>,
}

/// Look up comment syntax by file extension.
pub fn for_extension(ext: &str) -> Option<CommentSyntax> {
    let e = ext.to_ascii_lowercase();
    let e = e.as_str();
    Some(match e {
        "rs" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "java" | "js" | "jsx" | "ts" | "tsx"
        | "go" | "swift" | "kt" | "scala" | "css" | "scss" | "jsonc" | "proto" | "sol"
        | "rs.bk" => CommentSyntax {
            line: "//",
            block: Some(("/*", "*/")),
        },
        "py" | "rb" | "pl" | "pm" | "sh" | "bash" | "zsh" | "fish" | "yaml" | "yml" | "toml"
        | "ini" | "cfg" | "conf" | "dockerfile" | "mk" | "make" | "cmake" | "r" | "jl" | "ex"
        | "exs" | "erl" | "hrl" | "lisp" | "clj" | "cljs" | "scm" | "ss" | "hs" | "ml" | "fs"
        | "nim" | "cr" | "d" | "v" | "zig" | "nix" | "dhall" => CommentSyntax {
            line: "#",
            block: None,
        },
        "lua" | "sql" | "hs.lua" => CommentSyntax {
            line: "--",
            block: Some(("--[[", "]]")),
        },
        "html" | "htm" | "xml" | "svg" | "vue" | "svelte" => CommentSyntax {
            line: "<!--",
            block: Some(("<!--", "-->")),
        },
        "css2" => CommentSyntax {
            line: "/*",
            block: Some(("/*", "*/")),
        },
        _ => return None,
    })
}

/// Toggle line comments on selected lines (all-or-nothing per line).
/// Returns number of lines changed.
pub fn toggle_line_comments(
    buf: &mut crate::buffer::TextBuffer,
    start_line: usize,
    end_line: usize,
    prefix: &str,
) -> usize {
    let start = start_line.min(buf.line_count().saturating_sub(1));
    let end = end_line.min(buf.line_count().saturating_sub(1)).max(start);
    // decide direction by first non-empty line
    let mut commented = false;
    for i in start..=end {
        if let Some(l) = buf.line(i) {
            if !l.trim().is_empty() {
                commented = l.trim_start().starts_with(prefix);
                break;
            }
        }
    }
    let mut changed = 0;
    for i in start..=end {
        let Some(line) = buf.line(i) else { continue };
        if line.trim().is_empty() {
            continue;
        }
        let indent_cols = line.chars().take_while(|c| c.is_whitespace()).count();
        let prefix_cols = prefix.chars().count();
        if commented {
            // remove prefix sitting right after the indent
            let range = crate::buffer::Range {
                start: crate::buffer::Pos {
                    line: i,
                    col: indent_cols,
                },
                end: crate::buffer::Pos {
                    line: i,
                    col: indent_cols + prefix_cols,
                },
            };
            if buf.delete(range).is_ok() {
                changed += 1;
            }
        } else {
            // insert prefix after indentation: "  // code"
            let at = crate::buffer::Pos {
                line: i,
                col: indent_cols,
            };
            if buf.insert(at, prefix).is_ok() {
                changed += 1;
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::TextBuffer;

    #[test]
    fn lookup_common_exts() {
        assert_eq!(for_extension("rs").unwrap().line, "//");
        assert_eq!(for_extension("PY").unwrap().line, "#");
        assert!(for_extension("xyz").is_none());
    }

    #[test]
    fn toggle_comments_on_and_off() {
        // Arrange
        let mut b = TextBuffer::from_text("let x = 1;\nlet y = 2;\n");
        // Act — comment lines 0..1
        let n = toggle_line_comments(&mut b, 0, 1, "//");
        // Assert
        assert_eq!(n, 2);
        assert_eq!(b.line(0), Some("//let x = 1;"));
        // Act — uncomment
        let n2 = toggle_line_comments(&mut b, 0, 1, "//");
        // Assert
        assert_eq!(n2, 2);
        assert_eq!(b.line(0), Some("let x = 1;"));
    }
}
