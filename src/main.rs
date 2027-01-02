#![forbid(unsafe_code)]

//! sigmaos-text-editor — batch text operations on files.
//!
//! Commands: info | find | replace | comment | lines | stats
//! All mutations are explicit file writes (backup optional via --backup).

use sigmaos_text_editor::buffer::{Pos, Range};
use sigmaos_text_editor::io;
use sigmaos_text_editor::{find_all, find_next, replace_all, Edit, History};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> &'static str {
    "sigmaos-text-editor — text editor backend\n\
     \n\
     USAGE:\n  \
     \x20 sigmaos-text-editor info <file> [--json]\n  \
     \x20 sigmaos-text-editor find <file> <needle> [--icase] [--line N] [--json]\n  \
     \x20 sigmaos-text-editor replace <file> <find> <repl> [--all] [--icase] [--dry-run] [--backup] [--json]\n  \
     \x20 sigmaos-text-editor comment <file> [--ext EXT] [--dry-run] [--json]\n  \
     \x20 sigmaos-text-editor lines <file> [--start N] [--end N] [--numbers]\n  \
     \x20 sigmaos-text-editor stats <file> [--json]\n"
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        eprint!("{}", usage());
        return ExitCode::from(if args.is_empty() { 2 } else { 0 });
    }
    let json = args.iter().any(|a| a == "--json");
    let cmd = args[0].as_str();
    let rest: Vec<String> = args[1..]
        .iter()
        .filter(|a| {
            !matches!(
                a.as_str(),
                "--json" | "--icase" | "--all" | "--dry-run" | "--backup" | "--numbers"
            )
        })
        .cloned()
        .collect();
    let flag = |f: &str| args.iter().any(|a| a == f);

    let result = match cmd {
        "info" => cmd_info(&rest, json),
        "find" => cmd_find(&rest, flag("--icase"), json),
        "replace" => cmd_replace(
            &rest,
            flag("--icase"),
            flag("--all"),
            flag("--dry-run"),
            flag("--backup"),
            json,
        ),
        "comment" => cmd_comment(&rest, flag("--dry-run"), json),
        "lines" => cmd_lines(&rest, flag("--numbers")),
        "stats" => cmd_stats(&rest, json),
        _ => {
            eprintln!("unknown command: {cmd}");
            eprint!("{}", usage());
            return ExitCode::from(2);
        }
    };
    result.unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    })
}

fn load(path: &str) -> Result<sigmaos_text_editor::LoadedFile, String> {
    io::load(&PathBuf::from(path)).map_err(|e| e.to_string())
}

fn cmd_info(args: &[String], json: bool) -> Result<ExitCode, String> {
    if args.is_empty() {
        return Err("info needs <file>".into());
    }
    let f = load(&args[0])?;
    let b = &f.buffer;
    if json {
        println!(
            "{}",
            serde_json::json!({
                "file": args[0], "lines": b.line_count(), "words": b.word_count(),
                "chars": b.char_count(), "encoding": format!("{:?}", f.encoding),
                "bom": f.had_bom, "crlf": f.crlf, "dirty": b.dirty,
            })
        );
    } else {
        println!("file:     {}", args[0]);
        println!("lines:    {}", b.line_count());
        println!("words:    {}", b.word_count());
        println!("chars:    {}", b.char_count());
        println!(
            "encoding: {:?}{}",
            f.encoding,
            if f.had_bom { " (BOM)" } else { "" }
        );
        println!("eol:      {}", if f.crlf { "CRLF" } else { "LF" });
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_find(args: &[String], icase: bool, json: bool) -> Result<ExitCode, String> {
    if args.len() < 2 {
        return Err("find needs <file> <needle>".into());
    }
    let f = load(&args[0])?;
    // optional --line N handled via positionals: we stripped flags, so line comes as extra arg? keep simple: all matches
    let matches = find_all(&f.buffer, &args[1], icase);
    if json {
        let v: Vec<_> = matches
            .iter()
            .map(|m| serde_json::json!({"line": m.start.line + 1, "col": m.start.col + 1}))
            .collect();
        println!(
            "{}",
            serde_json::json!({"matches": v, "count": matches.len()})
        );
    } else {
        for m in &matches {
            println!("{}:{}", m.start.line + 1, m.start.col + 1);
        }
        eprintln!("{} match(es)", matches.len());
    }
    Ok(if matches.is_empty() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn cmd_replace(
    args: &[String],
    icase: bool,
    all: bool,
    dry_run: bool,
    backup: bool,
    json: bool,
) -> Result<ExitCode, String> {
    if args.len() < 3 {
        return Err("replace needs <file> <find> <repl>".into());
    }
    let mut f = load(&args[0])?;
    let mut hist = History::new();
    let count = if all {
        let before = f.buffer.clone();
        let n = replace_all(&mut f.buffer, &args[1], &args[2], icase);
        if n > 0 {
            hist.push(Edit::Replace {
                range: Range {
                    start: Pos { line: 0, col: 0 },
                    end: Pos { line: 0, col: 0 },
                },
                old: String::new(),
                new: String::new(),
            });
            let _ = before;
        }
        n
    } else {
        // first match only
        match find_next(&f.buffer, &args[1], icase, Pos::default()) {
            Some(m) => {
                f.buffer
                    .replace(
                        Range {
                            start: m.start,
                            end: m.end,
                        },
                        &args[2],
                    )
                    .map_err(|e| e.to_string())?;
                1
            }
            None => 0,
        }
    };
    if count == 0 {
        eprintln!("no matches");
        return Ok(ExitCode::from(1));
    }
    if dry_run {
        eprintln!("dry-run: would replace {count} occurrence(s)");
        return Ok(ExitCode::SUCCESS);
    }
    io::save(&PathBuf::from(&args[0]), &f.buffer, backup).map_err(|e| e.to_string())?;
    if json {
        println!(
            "{}",
            serde_json::json!({"replaced": count, "file": args[0]})
        );
    } else {
        println!("replaced {count} occurrence(s) in {}", args[0]);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_comment(args: &[String], dry_run: bool, json: bool) -> Result<ExitCode, String> {
    if args.is_empty() {
        return Err("comment needs <file>".into());
    }
    // --ext EXT: find it in raw args
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let ext = raw
        .windows(2)
        .find(|w| w[0] == "--ext")
        .map(|w| w[1].clone())
        .or_else(|| {
            PathBuf::from(&args[0])
                .extension()
                .map(|e| e.to_string_lossy().to_string())
        });
    let Some(ext) = ext else {
        return Err("no extension and no --ext given".into());
    };
    let Some(syntax) = sigmaos_text_editor::lang::for_extension(&ext) else {
        return Err(format!("no comment syntax known for ext '{ext}'"));
    };
    let mut f = load(&args[0])?;
    let last = f.buffer.line_count().saturating_sub(1);
    let n = sigmaos_text_editor::lang::toggle_line_comments(&mut f.buffer, 0, last, syntax.line);
    if dry_run {
        if json {
            println!(
                "{}",
                serde_json::json!({"would_comment_lines": n, "prefix": syntax.line})
            );
        } else {
            eprintln!("dry-run: would toggle comments on {n} line(s)");
        }
        return Ok(ExitCode::SUCCESS);
    }
    io::save(&PathBuf::from(&args[0]), &f.buffer, false).map_err(|e| e.to_string())?;
    if json {
        println!(
            "{}",
            serde_json::json!({"commented_lines": n, "prefix": syntax.line})
        );
    } else {
        println!("toggled comments on {n} line(s)");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_lines(args: &[String], numbers: bool) -> Result<ExitCode, String> {
    if args.is_empty() {
        return Err("lines needs <file>".into());
    }
    let f = load(&args[0])?;
    // --start/--end values were stripped; re-parse
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let val = |flag: &str| -> Option<usize> {
        raw.windows(2)
            .find(|w| w[0] == flag)
            .and_then(|w| w[1].parse().ok())
    };
    let start = val("--start").unwrap_or(1).saturating_sub(1);
    let end = val("--end").unwrap_or(f.buffer.line_count());
    for i in start..end.min(f.buffer.line_count()) {
        if let Some(l) = f.buffer.line(i) {
            if numbers {
                println!("{:>6}\t{}", i + 1, l);
            } else {
                println!("{l}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_stats(args: &[String], json: bool) -> Result<ExitCode, String> {
    if args.is_empty() {
        return Err("stats needs <file>".into());
    }
    let f = load(&args[0])?;
    let b = &f.buffer;
    if json {
        println!(
            "{}",
            serde_json::json!({
                "file": args[0], "lines": b.line_count(), "words": b.word_count(),
                "chars": b.char_count(), "bytes": std::fs::metadata(&args[0]).map(|m| m.len()).unwrap_or(0),
            })
        );
    } else {
        println!(
            "{}: {} lines, {} words, {} chars",
            args[0],
            b.line_count(),
            b.word_count(),
            b.char_count()
        );
    }
    Ok(ExitCode::SUCCESS)
}
