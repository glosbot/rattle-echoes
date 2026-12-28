// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is done for each line of a paragraph: L1 and L2.

use std::ops::Range;

use super::Levels;
use super::classes::{Class, class_of};

/// The levels of the characters `line` of a paragraph, with rule L1: segment and paragraph separators, and the white
/// space and isolate codes before them or at the end of the line, get the level of the paragraph.
///
/// Panics if `line` doesn't lie in `paragraph` and in `levels`, which are those of [`super::levels`] for it.
pub fn of_line(levels: &Levels, paragraph: &[char], line: Range<usize>) -> Vec<u8> {
    let characters = &paragraph[line.clone()];
    let mut found = levels.levels[line].to_vec();
    // Backwards: whether only white space lies between here and a separator or the end of the line.
    let mut trailing = true;
    for (level, &character) in found.iter_mut().zip(characters).rev() {
        match class_of(character) {
            Class::B | Class::S => {
                *level = levels.base;
                trailing = true;
            }
            class
                if class == Class::Ws || class.isolate_initiator() || class == Class::Pdi || class.removed_by_x9() =>
            {
                if trailing {
                    *level = levels.base;
                }
            }
            _ => trailing = false,
        }
    }
    let mut previous = levels.base;
    for (level, &character) in found.iter_mut().zip(characters) {
        if class_of(character).removed_by_x9() {
            *level = previous;
        }
        previous = *level;
    }
    found
}

/// The stretches of one level of a line in the order in which they stand from left to right (L2), each with whether it
/// runs right to left: then its last character stands leftmost.
pub fn runs(levels: &[u8]) -> Vec<(Range<usize>, bool)> {
    let mut found: Vec<(Range<usize>, u8)> = Vec::new();
    for (at, &level) in levels.iter().enumerate() {
        match found.last_mut() {
            Some((run, last)) if *last == level => run.end = at + 1,
            _ => found.push((at..at + 1, level)),
        }
    }
    let highest = found.iter().map(|run| run.1).max().unwrap_or(0);
    if let Some(lowest_odd) = found.iter().map(|run| run.1).filter(|level| level % 2 == 1).min() {
        // From the highest level down, turn around each sequence of runs that are at least that high.
        for level in (lowest_odd..=highest).rev() {
            for sequence in found.chunk_by_mut(|a, b| a.1 >= level && b.1 >= level) {
                if sequence[0].1 >= level {
                    sequence.reverse();
                }
            }
        }
    }
    found.into_iter().map(|(run, level)| (run, level % 2 == 1)).collect()
}

/// The places of the characters of a line from left to right (L2), as indices into `levels`. All are there, also the
/// ones that show nothing ([`super::removed`]).
pub fn order(levels: &[u8]) -> Vec<usize> {
    let mut found = Vec::with_capacity(levels.len());
    for (run, right_to_left) in runs(levels) {
        if right_to_left {
            found.extend(run.rev());
        } else {
            found.extend(run);
        }
    }
    found
}
