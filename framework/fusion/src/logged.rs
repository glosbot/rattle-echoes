// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Roundings of which a log tells what Fusion did.
//!
//! Where our kernel cannot make a rounding yet, nobody knows from that what Fusion does with it. For a few roundings a
//! log of a build tells. Whoever builds such a design gives them to the `App` before. Each counts for one call, and the
//! report names it. For every other call the kernel answers, also when it has no answer.

use crate::{App, Error, Result};
use ::body::Topology;
use design::Report;

/// One rounding of a build that was logged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoggedRounding {
    /// The name of the component whose features were asked for it.
    pub component: &'static str,
    /// Its radius in millimetres. No other rounding in this component has it.
    pub radius: f64,
    /// What Fusion did.
    pub did: Did,
}

/// What Fusion did with a rounding. A log is named with its date, its file and its line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Did {
    /// It gave an error.
    Refused {
        /// The log that says so.
        log: &'static str,
    },
    /// The design chose one edge there, and on our body it chooses two. Only the first one is rounded.
    RoundedOne {
        /// The lengths of the two edges in millimetres, first the one that is rounded.
        edges: [f64; 2],
        /// The log that gives the number. None when it is only that of a similar design.
        log: Option<&'static str>,
        /// What no log tells: the report has it among the rules that nobody has compared with Fusion.
        assumed: &'static str,
    },
}

impl App {
    /// What the logs tell about the build that comes now. This replaces what was told before.
    pub fn know_logged(&self, known: Vec<LoggedRounding>) {
        *self.logged().borrow_mut() = known;
    }

    /// What a log tells about this rounding. It is an answer to one call, so it is gone afterwards.
    pub(crate) fn logged_rounding(&self, component: &str, radii: &[f64]) -> Option<LoggedRounding> {
        /// Two radii are the same one within this part of a millimetre.
        const NEAR: f64 = 1e-9;
        let [radius] = radii else { return None };
        let mut known = self.logged().borrow_mut();
        let this = |one: &LoggedRounding| one.component == component && (one.radius - radius).abs() < NEAR;
        let place = known.iter().position(this)?;
        Some(known.remove(place))
    }
}

impl LoggedRounding {
    /// The edges that are left to the kernel, or Fusion's refusal. An error of ours when the step has other edges than
    /// those that the log is known for.
    pub(crate) fn answer(&self, topology: &Topology, chosen: &[u32], report: &mut Report) -> Result<Vec<u32>> {
        /// An edge is the one that is meant within this part of a millimetre.
        const NEAR: f64 = 1e-3;
        let (edges, log, assumed) = match self.did {
            Did::RoundedOne { edges, log, assumed } => (edges, log, assumed),
            Did::Refused { log } => {
                report.logged.push(log.to_string());
                return Err(Error::refused(log));
            }
        };
        let length = |edge: &u32| topology.edges[*edge as usize].length;
        let find = |wanted: f64| chosen.iter().find(|edge| (length(edge) - wanted).abs() < NEAR);
        let (2, Some(rounded), Some(_)) = (chosen.len(), find(edges[0]), find(edges[1])) else {
            let lengths: Vec<String> = chosen.iter().map(|edge| format!("{:.4}", length(edge))).collect();
            return Err(Error::limit(format!(
                "a rounding of which a log tells something, for two edges of {:.4} and {:.4} mm; here are those of {} mm",
                edges[0],
                edges[1],
                lengths.join(", ")
            )));
        };
        report.logged.extend(log.map(String::from));
        report.assume(assumed);
        Ok(vec![*rounded])
    }
}
