// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rule N0: both brackets of a pair get one direction, so that they stay around what they enclose.

use super::classes::{Class, bracket};
use super::resolve::{Sequence, direction};

/// How many opening brackets may wait for their partner (BD16).
const DEPTH: usize = 63;

/// The bracket pairs of a sequence as places in it, sorted by the opening one (BD16).
fn pairs(sequence: &Sequence, paragraph: &[char], classes: &[Class]) -> Vec<(usize, usize)> {
    let mut open: Vec<(u32, usize)> = Vec::with_capacity(DEPTH);
    let mut found = Vec::new();
    for (place, &at) in sequence.places.iter().enumerate() {
        // Only a character that is still ON counts; an override has taken that away.
        if classes[at] != Class::On {
            continue;
        }
        match bracket(paragraph[at]) {
            Some(here) if here.opening => {
                if open.len() == DEPTH {
                    break;
                }
                open.push((here.pair, place));
            }
            Some(here) => {
                if let Some(depth) = open.iter().rposition(|&(pair, _)| pair == here.pair) {
                    found.push((open[depth].1, place));
                    open.truncate(depth);
                }
            }
            None => {}
        }
    }
    found.sort_unstable();
    found
}

/// N0 on the types that the W rules have left.
pub(super) fn resolve(
    types: &mut [Class],
    sequence: &Sequence,
    paragraph: &[char],
    original: &[Class],
    classes: &[Class],
    embedding: Class,
) {
    let pairs = pairs(sequence, paragraph, classes);
    if pairs.is_empty() {
        return;
    }
    // How many strong types of each direction stand before each place. Inside a pair nothing has been changed when its
    // turn comes, so these counts stay right for it.
    let mut counts = Vec::with_capacity(types.len() + 1);
    let mut count = [0usize; 2];
    counts.push(count);
    for &class in types.iter() {
        if let Some(side) = direction(class) {
            count[usize::from(side == Class::R)] += 1;
        }
        counts.push(count);
    }
    let own = usize::from(embedding == Class::R);
    let opposite = if embedding == Class::R { Class::L } else { Class::R };
    // The last strong type before the opening bracket, carried forward from pair to pair.
    let (mut before, mut seen) = (sequence.start, 0);
    for (open, close) in pairs {
        for &class in &types[seen..open] {
            before = direction(class).unwrap_or(before);
        }
        seen = open;
        let inside = |side: usize| counts[close][side] > counts[open + 1][side];
        let side = if inside(own) {
            embedding
        } else if inside(1 - own) {
            if before == opposite { opposite } else { embedding }
        } else {
            continue;
        };
        for place in [open, close] {
            types[place] = side;
            // Marks that sit on the bracket go with it.
            let marks = sequence.places[place + 1..].iter().take_while(|&&at| original[at] == Class::Nsm).count();
            types[place + 1..place + 1 + marks].fill(side);
        }
    }
}
