// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a build has to tell besides its bodies.

use num::{Error, Fault};

/// What a build has to tell besides its bodies. Many models catch an error and go on, so each one is kept here, once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Asked for and not there, or beyond a limit of ours: the build is not complete, whatever the model did about it.
    pub missing: Vec<String>,
    /// Errors in Fusion's name. Some models expect them and try another way.
    pub refused: Vec<String>,
    /// Failed checks of our own.
    pub broken: Vec<String>,
    /// Rules of ours that the design needed and that nobody has compared with Fusion. Nothing is missing, but the result
    /// could be another one there. The newest is the last.
    pub assumed: Vec<String>,
    /// What a log of Fusion told instead of our kernel: refusals, and which edges were rounded. Each says which log.
    pub logged: Vec<String>,
    /// The log and the message boxes of the model, in their order.
    pub said: Vec<String>,
}

impl Report {
    /// Writes an error into the list for its kind, unless its text is there already.
    pub fn note(&mut self, error: &Error) {
        let list = match error.fault {
            Fault::Missing | Fault::Limit | Fault::Name => &mut self.missing,
            Fault::Refused | Fault::Argument => &mut self.refused,
            Fault::Broken => &mut self.broken,
        };
        if !list.contains(&error.text) {
            list.push(error.text.clone());
        }
    }

    /// Takes over what another one tells: each error and each rule once, and everything that was said.
    pub fn join(&mut self, other: &Report) {
        let lists = [
            (&mut self.missing, &other.missing),
            (&mut self.refused, &other.refused),
            (&mut self.broken, &other.broken),
            (&mut self.assumed, &other.assumed),
            (&mut self.logged, &other.logged),
        ];
        for (list, new) in lists {
            for text in new {
                if !list.contains(text) {
                    list.push(text.clone());
                }
            }
        }
        self.said.extend(other.said.iter().cloned());
    }

    /// Writes down that the design needed this rule, which nobody has compared with Fusion. Each once.
    pub fn assume(&mut self, rule: impl Into<String>) {
        let rule = rule.into();
        if !self.assumed.contains(&rule) {
            self.assumed.push(rule);
        }
    }
}
