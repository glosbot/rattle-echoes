// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Named values given by texts, as `width = 2 * d0 + 5 mm`, for the dimensions of a sketch.
//!
//! Operators: `+ - * / % ^`; `^` joins from the right and binds more tightly than the sign in front (`-2^2` is -4);
//! `%` is the remainder, with the sign of the left side. Numbers may carry a unit directly behind them or behind a
//! parenthesis: `mm cm m um in ft deg rad`. A power directly behind a unit is refused: write `(10 mm)^2`.
//! Constants: `PI`, `E`. Functions: `sin cos tan asin acos atan atan2(y; x) sqrt abs sign floor ceil round min max
//! hypot exp ln log if(condition; a; b)`, with conditions of `< <= > >= == !=`, `and`, `or`, `not`. Arguments are
//! separated by `;` or `,`, so there is no decimal comma.
//!
//! Units are checked. In `+ - %`, comparisons, `min`, `max`, `hypot` and `atan2` a bare number beside a length counts
//! as millimetres and beside an angle as degrees; so does the argument of `sin`, `cos` and `tan`. Areas and other
//! powers take no bare numbers. A radian is a unit here: the length of an arc is `r * (a / 1 rad)`. `floor`, `ceil`
//! and `round` work on millimetres and degrees. Only the taken branch of `if` is worked out, but all names of a formula
//! count as needed.

mod eval;
mod lex;
mod parse;
mod quantity;
mod template;

pub use quantity::{Quantity, Unit};
pub use template::text;

use num::{Error, Result};

use eval::{Names, evaluate_node};
use parse::{Node, parse};

/// How much of a formula an error message repeats, in characters.
const QUOTED: usize = 60;

/// Named values given by texts. The order in which they were set decides nothing but the order of results that do not
/// depend on each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Formulas {
    entries: Vec<(String, String)>,
}

impl Formulas {
    /// Gives `name` the formula `text`, replacing an earlier one in its place. A name is letters, digits and `_`, does
    /// not begin with a digit and is no function, unit, constant or word of the formulas. The text has to be readable;
    /// whether its names exist is only checked by `values`. Refused otherwise, and nothing changes.
    pub fn set(&mut self, name: &str, text: &str) -> Result<()> {
        let mut letters = name.chars();
        if !(letters.next().is_some_and(lex::begins_name) && letters.all(lex::continues_name)) {
            return Err(Error::refused(format!("'{name}' is not a name")));
        }
        if let Some(kind) = parse::reserved(name) {
            return Err(Error::refused(format!("'{name}' is {kind} and cannot be a name")));
        }
        read(text).map_err(|e| labelled(name, e))?;
        match self.entries.iter_mut().find(|e| e.0 == name) {
            Some(entry) => entry.1 = text.to_string(),
            None => self.entries.push((name.to_string(), text.to_string())),
        }
        Ok(())
    }

    /// Takes a formula away. False when there is none of this name.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.0 != name);
        self.entries.len() < before
    }

    /// The names in the order in which they were first set.
    pub fn names(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.0.as_str()).collect()
    }

    /// All names that the formulas use, each once.
    pub fn needed(&self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for (name, text) in &self.entries {
            read(text).map_err(|e| labelled(name, e))?.names(&mut names);
        }
        Ok(names)
    }

    /// Works out all formulas, each after those it needs, and returns them in that order (`known` is not repeated).
    /// `known` are values from outside, such as measured dimensions. Refused: a name both here and in `known` or twice
    /// in `known`, formulas that need each other in a ring, a name that is neither here nor in `known`, and whatever a
    /// formula cannot work out.
    pub fn values(&self, known: &[(String, Quantity)]) -> Result<Vec<(String, Quantity)>> {
        let mut names = outside(known)?;
        let mut trees = Vec::with_capacity(self.entries.len());
        for (name, text) in &self.entries {
            if names.contains_key(name) {
                return Err(Error::refused(format!("{name} has a formula and is also given from outside")));
            }
            trees.push(read(text).map_err(|e| labelled(name, e))?);
        }
        let mut out = Vec::with_capacity(trees.len());
        for at in self.order(&trees, &names)? {
            let name = &self.entries[at].0;
            let value = evaluate_node(&trees[at], &names).map_err(|e| labelled(name, e))?;
            names.insert(name.clone(), value);
            out.push((name.clone(), value));
        }
        Ok(out)
    }

    /// The places of the entries, each behind all that it needs. A depth-first search with its own stack, so that a
    /// long row of formulas cannot use up the program's.
    fn order(&self, trees: &[Node], known: &Names) -> Result<Vec<usize>> {
        let places: std::collections::BTreeMap<&str, usize> =
            self.entries.iter().enumerate().map(|(at, e)| (e.0.as_str(), at)).collect();
        let needed: Vec<Vec<String>> = trees.iter().map(used).collect();
        // 0: not seen, 1: on the stack, 2: placed.
        let mut state = vec![0u8; trees.len()];
        let mut order = Vec::with_capacity(trees.len());
        for start in 0..trees.len() {
            if state[start] != 0 {
                continue;
            }
            state[start] = 1;
            let mut stack = vec![(start, 0usize)];
            while let Some(&(at, next)) = stack.last() {
                let Some(name) = needed[at].get(next) else {
                    state[at] = 2;
                    order.push(at);
                    stack.pop();
                    continue;
                };
                let top = stack.len() - 1;
                stack[top].1 += 1;
                match places.get(name.as_str()) {
                    Some(&other) if state[other] == 0 => {
                        state[other] = 1;
                        stack.push((other, 0));
                    }
                    Some(&other) if state[other] == 1 => return Err(self.ring(&stack, other)),
                    Some(_) => {}
                    None if known.contains_key(name) => {}
                    None => {
                        let (from, text) = &self.entries[at];
                        let text = quoted(text);
                        return Err(Error::refused(format!("unknown name {name} in {from} = {text}")));
                    }
                }
            }
        }
        Ok(order)
    }

    /// The error for a ring that closes at the entry `back`.
    fn ring(&self, stack: &[(usize, usize)], back: usize) -> Error {
        let from = stack.iter().position(|s| s.0 == back).unwrap_or(0);
        let ring: Vec<usize> = stack[from..].iter().map(|s| s.0).collect();
        let links: Vec<String> = ring
            .iter()
            .enumerate()
            .map(|(i, &at)| format!("{} needs {}", self.entries[at].0, self.entries[ring[(i + 1) % ring.len()]].0))
            .collect();
        Error::refused(links.join(", "))
    }
}

/// The value of one formula with the names of `known`. Errors as for `Formulas::values`.
pub fn evaluate(text: &str, known: &[(String, Quantity)]) -> Result<Quantity> {
    let names = outside(known)?;
    let tree = read(text)?;
    if let Some(name) = used(&tree).iter().find(|n| !names.contains_key(*n)) {
        return Err(Error::refused(format!("unknown name {name} in formula {}", quoted(text))));
    }
    evaluate_node(&tree, &names).map_err(|e| Error { text: format!("{} in formula {}", e.text, quoted(text)), ..e })
}

/// The names that a formula uses, each once, in the order of the text. Refused when the text cannot be read.
pub fn needs(text: &str) -> Result<Vec<String>> {
    Ok(used(&read(text)?))
}

fn used(tree: &Node) -> Vec<String> {
    let mut names = Vec::new();
    tree.names(&mut names);
    names
}

/// The tree of a formula; an error says which text it is about.
fn read(text: &str) -> Result<Node> {
    parse(text).map_err(|e| Error { text: format!("{} in formula {}", e.text, quoted(text)), ..e })
}

fn outside(known: &[(String, Quantity)]) -> Result<Names> {
    let mut names = Names::new();
    for (name, value) in known {
        if names.insert(name.clone(), *value).is_some() {
            return Err(Error::refused(format!("{name} is given from outside twice")));
        }
    }
    Ok(names)
}

fn labelled(name: &str, e: Error) -> Error {
    Error { text: format!("{name}: {}", e.text), ..e }
}

/// The text in quotes, cut when it is long.
fn quoted(text: &str) -> String {
    match text.char_indices().nth(QUOTED) {
        Some((at, _)) => format!("\"{}...\"", &text[..at]),
        None => format!("\"{text}\""),
    }
}
