// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Why something did not work.

use std::fmt;

/// What a function of the kernel returns that can fail.
pub type Result<T> = std::result::Result<T, Error>;

/// The kind of an error. It decides what a caller can do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nobody has written it yet. The text names the function.
    Missing,
    /// It cannot be done with these inputs, by any program: a rounding larger than its edge, a loft through one section.
    /// The caller may try other sizes or another way.
    Refused,
    /// This program cannot do it, though the inputs make sense and another program could: a face that needs too many
    /// triangles, a font that is not on this computer. Unlike `Refused` it says nothing about the design. A caller goes
    /// on as after `Missing`: whatever it makes without the step is not complete.
    Limit,
    /// An argument of the wrong type, one too many or one too few.
    Argument,
    /// The object has no property or function of this name, or the property cannot be set.
    Name,
    /// A check of the kernel failed: a fault in the kernel, never in the design.
    Broken,
}

impl Fault {
    /// Whether another program could have an answer where this one has none: `Missing` and `Limit`. Nobody may take such
    /// an error for a property of the design.
    pub fn lacks_answer(self) -> bool {
        matches!(self, Fault::Missing | Fault::Limit)
    }
}

/// Why something did not work, for the program (`fault`) and for people (`text`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The kind.
    pub fault: Fault,
    /// One sentence without a full stop, short enough for a line in a log.
    pub text: String,
    /// What it takes to repeat a check that failed, as the text of a file. It can hold thousands of triangles.
    pub case: Option<String>,
}

impl Error {
    /// A function, or a part of one, that is not written yet. `package` names the piece of work that brings it.
    pub fn missing(function: &str, package: &str) -> Error {
        Error { fault: Fault::Missing, text: format!("{function} is not written yet (package {package})"), case: None }
    }

    /// It cannot be done with these inputs. The text says what stands in the way.
    pub fn refused(text: impl Into<String>) -> Error {
        Error { fault: Fault::Refused, text: text.into(), case: None }
    }

    /// A limit of this program. The text says what is too much for it, and the limit; the words that it is a limit of ours
    /// are added here, so that every log has them.
    pub fn limit(text: impl fmt::Display) -> Error {
        Error { fault: Fault::Limit, text: format!("{text} (a limit of this program)"), case: None }
    }

    /// An argument that a script passed is wrong. The text says what was expected.
    pub fn argument(text: impl Into<String>) -> Error {
        Error { fault: Fault::Argument, text: text.into(), case: None }
    }

    /// A script asked for a property or function that is not there.
    pub fn name(text: impl Into<String>) -> Error {
        Error { fault: Fault::Name, text: text.into(), case: None }
    }

    /// A check of the kernel failed. The text says which.
    pub fn broken(text: impl Into<String>) -> Error {
        Error { fault: Fault::Broken, text: text.into(), case: None }
    }

    /// The same error with what it takes to repeat it, see `case`.
    pub fn with_case(self, case: String) -> Error {
        Error { case: Some(case), ..self }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Error {}
