// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use std::fmt;

/// Why something cannot be read or written, and where. Everything that comes from outside may be damaged, so readers never
/// stop the program.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    /// Where in the file, in words: "line 12, #345".
    pub place: String,
    /// What is wrong there, as the end of a sentence that the place begins.
    pub message: String,
}

impl Error {
    /// An error at a place.
    pub fn new(place: impl Into<String>, message: impl Into<String>) -> Error {
        Error { place: place.into(), message: message.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.message)
    }
}

impl std::error::Error for Error {}

/// For a caller that needs one kind of error for everything: the file cannot be used, which is no fault of the program.
impl From<Error> for num::Error {
    fn from(error: Error) -> num::Error {
        num::Error::refused(error.to_string())
    }
}
