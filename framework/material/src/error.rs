// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What went wrong, in sentences for the user, and as the answer of a web service.

use crate::layout::lay_out;
use io::json::Json;
use std::fmt;

/// The kind of a failure. `Error::answer` turns it into a status and a code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// The request is not JSON.
    Json,
    /// There is no such `op`.
    Op,
    /// The request lacks something, or has something that belongs to no such request.
    Args,
    /// There is no such entry.
    Missing,
    /// The entry belongs to the program.
    BuiltIn,
    /// The list or the item has changed since it was read. This is its revision now.
    Changed(i64),
    /// The name belongs to another entry.
    Taken,
    /// Something still uses the entry.
    InUse,
    /// A value breaks a rule.
    Wrong,
    /// An edit of a document names no entry, or one that no part has. The word is "material" or "look".
    Assign(&'static str),
    /// A file cannot be read or written.
    Store,
}

/// What is wrong, one sentence for each fault. A file is reported with all its faults at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    /// The kind.
    pub why: Why,
    /// The sentences, at least one.
    pub faults: Vec<String>,
}

impl Error {
    /// An error with one sentence.
    pub fn new(why: Why, fault: impl Into<String>) -> Error {
        Error { why, faults: vec![fault.into()] }
    }

    pub(crate) fn unless_empty(why: Why, faults: Vec<String>) -> Result<(), Error> {
        if faults.is_empty() { Ok(()) } else { Err(Error { why, faults }) }
    }

    /// The status of HTTP and the body of an answer. `kind` is "material", "look" or "stock", for the code.
    pub fn answer(&self, kind: &str) -> (u16, String) {
        let (status, code) = match self.why {
            Why::Json => (400, "api/json".to_string()),
            Why::Op => (400, "api/op".to_string()),
            Why::Args => (400, "api/args".to_string()),
            Why::Missing => (404, format!("api/{kind}")),
            Why::BuiltIn => (409, "api/built-in".to_string()),
            Why::Changed(_) => (409, "api/changed".to_string()),
            Why::Taken => (409, format!("api/{kind}-exists")),
            Why::InUse => (409, "api/in-use".to_string()),
            Why::Wrong => (422, format!("api/{kind}")),
            Why::Assign(kind) => (422, format!("api/{kind}")),
            Why::Store => (500, "api/store".to_string()),
        };
        let mut error = vec![("code", Json::Text(code)), ("message", Json::Text(self.to_string()))];
        if let Why::Changed(revision) = self.why {
            error.push(("details", Json::object([("revision", Json::Number(revision as f64))])));
        }
        (status, lay_out(&Json::object([("error", Json::object(error))])))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.faults.join("\n"))
    }
}

impl std::error::Error for Error {}
