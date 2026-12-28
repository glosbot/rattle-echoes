// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Why a design stopped.

use crate::Place;
use num::{Error, Fault};
use std::fmt;

/// What every function of a design gives back.
pub type Result<T> = std::result::Result<T, Stop>;

/// The error that ends a build. The person who chose the parameters reads its text.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    /// The name of Python's class: `ValueError`, or one that a design declared itself, with its module: `plan.PlanError`.
    pub kind: String,
    /// The message without its kind.
    pub text: String,
    /// The line of the design at which Fusion refused, or at which the design gave up.
    pub place: Option<Place>,
    /// Our own Fusion does not have yet what the design asked for, or reached a limit of its own. `attempt` never goes on
    /// after this.
    pub missing: bool,
}

impl Stop {
    /// `raise kind(text)`
    #[track_caller]
    pub fn new(kind: &str, text: impl Into<String>) -> Stop {
        Stop { kind: kind.to_string(), text: text.into(), place: Some(Place::here()), missing: false }
    }

    /// `raise ValueError(text)`: the parameters or the open document do not suit the design.
    #[track_caller]
    pub fn value(text: impl Into<String>) -> Stop {
        Stop::new("ValueError", text)
    }

    /// `raise RuntimeError(text)`: something did not come out as the design needs it.
    #[track_caller]
    pub fn runtime(text: impl Into<String>) -> Stop {
        Stop::new("RuntimeError", text)
    }

    /// `raise KeyError(key)`. Python shows the key in quotation marks.
    #[track_caller]
    pub fn key(key: &str) -> Stop {
        Stop::new("KeyError", format!("'{key}'"))
    }

    /// Whether it is of this kind, for a design that catches one kind of error.
    pub fn is(&self, kind: &str) -> bool {
        self.kind == kind
    }

    /// The last line of Python's message with its kind.
    pub fn last_line(&self) -> String {
        let whole = if self.text.is_empty() { self.kind.clone() } else { format!("{}: {}", self.kind, self.text) };
        whole.trim_end().lines().last().unwrap_or_default().to_string()
    }
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.text)?;
        match &self.place {
            Some(place) => write!(f, " ({place})"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for Stop {}

/// `try: … except: pass`. The original goes on when Fusion refuses this step, and so does the design. What our own Fusion
/// does not have yet still ends the build: the original never counted on that.
pub fn attempt<T>(step: Result<T>) -> Result<Option<T>> {
    match step {
        Ok(value) => Ok(Some(value)),
        Err(stop) if stop.missing => Err(stop),
        Err(_) => Ok(None),
    }
}

/// An error of our own Fusion, under the name that Python gives it. Fusion writes a number before the text of every
/// refusal, and a design that logs what it caught shows it. `fusion` leaves that number to this place.
impl From<Error> for Stop {
    fn from(error: Error) -> Stop {
        let kind = match error.fault {
            Fault::Refused | Fault::Broken => "RuntimeError",
            Fault::Argument => "TypeError",
            Fault::Name => "AttributeError",
            Fault::Missing | Fault::Limit => "NotImplementedError",
        };
        let text = if error.fault == Fault::Refused { format!("3 : {}", error.text) } else { error.text };
        Stop { kind: kind.to_string(), text, place: None, missing: error.fault.lacks_answer() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_refusal_begins_with_the_number_of_fusion() {
        let line = |error: Error| Stop::from(error).last_line();
        assert_eq!(line(Error::refused("no profile")), "RuntimeError: 3 : no profile");
        assert_eq!(line(Error::argument("one too many")), "TypeError: one too many");
        assert_eq!(line(Error::name("no such name")), "AttributeError: no such name");
        assert_eq!(line(Error::broken("a check failed")), "RuntimeError: a check failed");
        let missing = Stop::from(Error { fault: Fault::Missing, text: "add".to_string(), case: None });
        assert_eq!((missing.last_line().as_str(), missing.missing), ("NotImplementedError: add", true));
    }

    #[test]
    fn a_limit_of_ours_ends_the_build_where_a_refusal_does_not() {
        let step = |error: Error| attempt::<()>(Err(Stop::from(error)));
        assert_eq!(step(Error::refused("the rounding is too large")), Ok(None));
        let stop = step(Error::limit("too many triangles")).unwrap_err();
        assert_eq!(stop.last_line(), "NotImplementedError: too many triangles (a limit of this program)");
    }
}
