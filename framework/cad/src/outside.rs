// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a design asks for besides Fusion.

use crate::{Result, Stop};
use io::sha256;

/// The files that lie beside the designs, and the time. A program answers from the disk and the clock, a test from what
/// it brings.
///
/// Paths start at the folder that holds `design` and `lib`, with `/` between their parts. What lies outside that
/// folder starts with `../../`, as in `../../boards`.
pub trait Outside {
    /// The content of a file. Without the file it is Python's `FileNotFoundError`, see `missing`.
    fn read(&self, path: &str) -> Result<Vec<u8>>;

    /// The SHA-256 of a file as 64 hexadecimal digits.
    fn sha256(&self, path: &str) -> Result<String>;

    /// The whole path of a file or folder, for Fusion.
    fn path(&self, path: &str) -> String;

    /// Whether a file lies there. That can also be one that Fusion has just written for the design.
    fn exists(&self, path: &str) -> bool;

    /// The local time as `2026-01-01T00:00:00`.
    fn now(&self) -> String;

    /// The content of a file as a text.
    fn text(&self, path: &str) -> Result<String> {
        let text = String::from_utf8(self.read(path)?);
        text.map_err(|_| Stop::new("UnicodeDecodeError", format!("{path} is not UTF-8")))
    }

    /// The error for a file that is not there.
    fn missing(&self, path: &str) -> Stop {
        let path = self.path(path).replace('\\', "\\\\");
        Stop::new("FileNotFoundError", format!("[Errno 2] No such file or directory: '{path}'"))
    }
}

/// The files that a crate keeps for its designs, as texts in the program, and nothing else. Enough for a test, and for a
/// design that reads no others.
#[derive(Clone, Copy, Debug)]
pub struct Kept(pub &'static [(&'static str, &'static str)]);

impl Kept {
    /// For a design that reads no files.
    pub const NOTHING: Kept = Kept(&[]);

    fn find(&self, path: &str) -> Result<&'static str> {
        let found = self.0.iter().find(|(name, _)| *name == path);
        found.map(|(_, content)| *content).ok_or_else(|| self.missing(path))
    }
}

impl Outside for Kept {
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        Ok(self.find(path)?.as_bytes().to_vec())
    }

    fn sha256(&self, path: &str) -> Result<String> {
        Ok(sha256(self.find(path)?.as_bytes()))
    }

    fn path(&self, path: &str) -> String {
        path.to_string()
    }

    fn exists(&self, path: &str) -> bool {
        self.find(path).is_ok()
    }

    /// Always the same, so that the same build gives the same files.
    fn now(&self) -> String {
        "2026-01-01T00:00:00".to_string()
    }
}
