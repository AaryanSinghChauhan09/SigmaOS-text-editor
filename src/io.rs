//! File I/O — load with BOM/EOL handling, atomic save with optional backup.

use crate::buffer::TextBuffer;
use std::fs;
use std::path::Path;

/// Encoding detected on load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// UTF-8 (with or without BOM).
    Utf8,
    /// UTF-16 LE (BOM `FF FE`).
    Utf16Le,
    /// UTF-16 BE (BOM `FE FF`).
    Utf16Be,
}

/// Loaded file + metadata.
#[derive(Debug)]
pub struct LoadedFile {
    /// Buffer contents.
    pub buffer: TextBuffer,
    /// Detected encoding.
    pub encoding: Encoding,
    /// Whether a BOM was present.
    pub had_bom: bool,
    /// Original EOL style: true = CRLF dominant.
    pub crlf: bool,
}

/// Load a text file; rejects binary-looking content (>30% NUL in first 8KiB).
pub fn load(path: &Path) -> Result<LoadedFile, IoError> {
    let bytes = fs::read(path).map_err(|e| IoError::Read {
        path: path.display().to_string(),
        err: e.to_string(),
    })?;
    let (encoding, had_bom, body) = decode_bom(&bytes);
    // NUL-heuristic only applies to BOM-less/UTF-8 content; UTF-16 is full of NULs
    if encoding == Encoding::Utf8 && looks_binary(body) {
        return Err(IoError::Binary(path.display().to_string()));
    }
    let (text, crlf) = decode_text(encoding, body)?;
    let mut buffer = TextBuffer::from_text(&text);
    buffer.dirty = false;
    Ok(LoadedFile {
        buffer,
        encoding,
        had_bom,
        crlf,
    })
}

/// Save buffer atomically (tmp+rename); optional `.bak` of previous file.
pub fn save(path: &Path, buffer: &TextBuffer, backup: bool) -> Result<(), IoError> {
    if backup && path.exists() {
        let bak = path.with_extension("bak");
        fs::copy(path, &bak).map_err(|e| IoError::Write {
            path: bak.display().to_string(),
            err: e.to_string(),
        })?;
    }
    let text = buffer.to_text();
    let tmp = path.with_extension("tmp-sigmaos-editor");
    fs::write(&tmp, text).map_err(|e| IoError::Write {
        path: tmp.display().to_string(),
        err: e.to_string(),
    })?;
    fs::rename(&tmp, path).map_err(|e| IoError::Write {
        path: path.display().to_string(),
        err: e.to_string(),
    })?;
    Ok(())
}

fn looks_binary(bytes: &[u8]) -> bool {
    let probe = &bytes[..bytes.len().min(8192)];
    if probe.is_empty() {
        return false;
    }
    let nuls = probe.iter().filter(|&&b| b == 0).count();
    nuls * 10 > probe.len() * 3 // >30% NUL
}

fn decode_bom(bytes: &[u8]) -> (Encoding, bool, &[u8]) {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (Encoding::Utf8, true, &bytes[3..])
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        (Encoding::Utf16Le, true, &bytes[2..])
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        (Encoding::Utf16Be, true, &bytes[2..])
    } else {
        (Encoding::Utf8, false, bytes)
    }
}

fn decode_text(enc: Encoding, body: &[u8]) -> Result<(String, bool), IoError> {
    match enc {
        Encoding::Utf8 => {
            let text = String::from_utf8_lossy(body).to_string();
            let crlf = text.matches("\r\n").count() > text.matches('\n').count() / 2
                && text.contains("\r\n");
            Ok((text, crlf))
        }
        Encoding::Utf16Le => {
            let units: Vec<u16> = body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect();
            let text: String = char::decode_utf16(units)
                .map(|r| r.unwrap_or('\u{FFFD}'))
                .collect();
            Ok((text, false))
        }
        Encoding::Utf16Be => {
            let units: Vec<u16> = body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect();
            let text: String = char::decode_utf16(units)
                .map(|r| r.unwrap_or('\u{FFFD}'))
                .collect();
            Ok((text, false))
        }
    }
}

/// I/O errors.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum IoError {
    /// Read failure.
    #[error("read {path}: {err}")]
    Read {
        /// path.
        path: String,
        /// error.
        err: String,
    },
    /// Write failure.
    #[error("write {path}: {err}")]
    Write {
        /// path.
        path: String,
        /// error.
        err: String,
    },
    /// Binary file refused.
    #[error("binary file refused: {0}")]
    Binary(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ed-io-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn load_utf8_and_save_roundtrip() {
        // Arrange
        let d = tmpdir("rt");
        let p = d.join("a.txt");
        std::fs::write(&p, "hello\nworld\n").unwrap();
        // Act
        let f = load(&p).unwrap();
        assert_eq!(f.encoding, Encoding::Utf8);
        assert!(!f.had_bom);
        save(&p, &f.buffer, false).unwrap();
        // Assert
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "hello\nworld\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn load_utf8_bom_detected() {
        // Arrange
        let d = tmpdir("bom");
        let p = d.join("bom.txt");
        std::fs::write(&p, b"\xEF\xBB\xBFcontent\n").unwrap();
        // Act
        let f = load(&p).unwrap();
        // Assert
        assert!(f.had_bom);
        assert_eq!(f.buffer.line(0), Some("content"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn load_utf16le() {
        // Arrange — "hi\n" in UTF-16LE with BOM
        let d = tmpdir("u16");
        let p = d.join("u16.txt");
        let mut bytes = vec![0xFF, 0xFE];
        for u in "hi\n".encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&p, &bytes).unwrap();
        // Act
        let f = load(&p).unwrap();
        // Assert
        assert_eq!(f.encoding, Encoding::Utf16Le);
        assert_eq!(f.buffer.line(0), Some("hi"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn binary_refused() {
        // Arrange
        let d = tmpdir("bin");
        let p = d.join("x.bin");
        std::fs::write(&p, vec![0u8; 100]).unwrap();
        // Act
        let res = load(&p);
        // Assert
        assert!(matches!(res, Err(IoError::Binary(_))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_backup_copies_original() {
        // Arrange
        let d = tmpdir("bak");
        let p = d.join("f.txt");
        std::fs::write(&p, "old\n").unwrap();
        let mut f = load(&p).unwrap();
        f.buffer
            .insert(crate::buffer::Pos { line: 0, col: 3 }, "!")
            .unwrap();
        // Act
        save(&p, &f.buffer, true).unwrap();
        // Assert
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "old!\n");
        assert_eq!(std::fs::read_to_string(d.join("f.bak")).unwrap(), "old\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn crlf_detected() {
        // Arrange
        let d = tmpdir("crlf");
        let p = d.join("win.txt");
        std::fs::write(&p, "a\r\nb\r\nc\r\n").unwrap();
        // Act
        let f = load(&p).unwrap();
        // Assert
        assert!(f.crlf);
        let _ = std::fs::remove_dir_all(&d);
    }
}
