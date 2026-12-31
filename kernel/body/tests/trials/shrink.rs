// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A trial that fails, made small: fewer solids, no turns, round numbers, as long as the same thing still goes wrong.

use crate::recipe::{PLACE, Solid, Trial};
use crate::rules::{self, Wrong};

/// What went wrong without its numbers and without the name of the operation.
pub fn kind(rule: &str, text: &str) -> String {
    let text = text.split_once(": ").filter(|(first, _)| ["join", "cut", "common"].contains(first));
    let text = text.map_or(String::new(), |found| found.1.to_string());
    let words = text.split_whitespace().filter(|word| !word.contains(|c: char| c.is_ascii_digit()));
    format!("{rule} {}", words.collect::<Vec<_>>().join(" "))
}

/// The same, for a text that need not begin with an operation.
pub fn kind_of(wrong: &Wrong) -> String {
    let text = wrong.text.lines().next().unwrap_or("");
    let text = if ["join: ", "cut: ", "common: "].iter().any(|work| text.starts_with(work)) {
        text.to_string()
    } else {
        format!("join: {text}")
    };
    kind(wrong.rule, &text)
}

fn still(trial: &Trial, wanted: &str) -> bool {
    let found = std::panic::catch_unwind(|| rules::broken(trial));
    found.map_or(wanted.starts_with("panic"), |wrong| wrong.iter().any(|wrong| kind_of(wrong) == wanted))
}

/// Rounder values of a number, the roundest first.
fn rounder(x: f64) -> Vec<f64> {
    let mut all = vec![0.0];
    for digits in [1, 2, 3, 5, 8] {
        let short: f64 = format!("{x:.*e}", digits - 1).parse().unwrap_or(x);
        all.push(short);
    }
    // Close to a whole number or a half: the number without the hair, and the hair with few digits.
    let near = (x * 2.0).round() / 2.0;
    all.insert(1, near);
    let hair: f64 = format!("{:.0e}", x - near).parse().unwrap_or(0.0);
    all.push(near + hair);
    all.retain(|&y| y != x && (y - x).abs() <= x.abs().max(1.0) * 0.5);
    all.dedup();
    all
}

fn written(x: f64) -> usize {
    format!("{x:?}").len()
}

/// The trial with all solids turned back by the turn of one of them, and moved so that this one is at the origin.
fn straightened(trial: &Trial) -> Vec<Trial> {
    let mut all = Vec::new();
    for one in &trial.solids {
        let n = &one.numbers;
        let axis = num::Vec3::new(n[3], n[4], n[5]).unit().unwrap_or(num::Vec3::Z);
        let back = |solid: &Solid| solid.carried(axis, -n[6]);
        let first = back(one);
        let origin = num::Vec3::new(first.numbers[0], first.numbers[1], first.numbers[2]);
        let solids = trial.solids.iter().map(|solid| back(solid).shifted(-origin)).collect();
        all.push(Trial { name: trial.name.clone(), solids });
    }
    all
}

pub fn shrink(trial: &Trial, wanted: &str) -> Trial {
    let mut best = trial.clone();
    if !still(&best, wanted) {
        return best;
    }
    for _ in 0..3 {
        let before = best.text();
        let mut i = 0;
        while best.solids.len() > 2 && i < best.solids.len() {
            let mut less = best.clone();
            less.solids.remove(i);
            if still(&less, wanted) {
                best = less;
            } else {
                i += 1;
            }
        }
        if best.solids.iter().any(|solid| solid.numbers[6] != 0.0) {
            if let Some(found) = straightened(&best).into_iter().find(|trial| still(trial, wanted)) {
                best = found;
            }
        }
        for s in 0..best.solids.len() {
            // No turn at all.
            let mut plain = best.clone();
            plain.solids[s].numbers[3..PLACE].copy_from_slice(&[0.0, 0.0, 1.0, 0.0]);
            if plain.text() != best.text() && still(&plain, wanted) {
                best = plain;
            }
            for k in 0..best.solids[s].numbers.len() {
                // The counts of a letter and of a strip stay.
                let kind = best.solids[s].kind.as_str();
                if k == PLACE + 1 && (kind == "letter" || kind == "strip") {
                    continue;
                }
                let x = best.solids[s].numbers[k];
                for y in rounder(x) {
                    if written(y) >= written(x) {
                        continue;
                    }
                    let mut other = best.clone();
                    other.solids[s].numbers[k] = y;
                    if still(&other, wanted) {
                        best = other;
                        break;
                    }
                }
            }
        }
        if best.text() == before {
            break;
        }
    }
    best
}
