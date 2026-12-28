// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where in the source of a design something happened.

use std::fmt;
use std::panic::Location;

/// A line of the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The path of the file as the compiler was given it.
    pub file: String,
    /// Counted from 1.
    pub line: u32,
}

impl Place {
    /// The line that called the function in which this stands. That function needs `#[track_caller]`, and so does every
    /// helper that is not the place somebody wants to read.
    #[track_caller]
    pub fn here() -> Place {
        // Rust gives a reference and Rattle a value. What it says is taken out here, so nobody else sees that.
        let at = Location::caller();
        Place { file: at.file().to_string(), line: at.line() }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)
    }
}
