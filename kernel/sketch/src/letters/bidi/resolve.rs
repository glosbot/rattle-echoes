// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rules for weak types (W1 to W7), neutral types (N1, N2) and implicit levels (I1, I2), on one isolating run
//! sequence.

use super::brackets;
use super::classes::Class;

/// An isolating run sequence (BD13).
pub(super) struct Sequence<'a> {
    /// The places of its characters in the paragraph, without the removed ones.
    pub(super) places: &'a [usize],
    pub(super) level: u8,
    /// sos, L or R.
    pub(super) start: Class,
    /// eos, L or R.
    pub(super) end: Class,
}

/// W1 to W7, each over the whole sequence before the next.
fn weak(types: &mut [Class], start: Class) {
    use Class::{Al, An, Cs, En, Es, Et, L, Nsm, On, Pdi, R};
    let mut previous = start;
    for class in types.iter_mut() {
        if *class == Nsm {
            *class = if previous.isolate_initiator() || previous == Pdi { On } else { previous };
        }
        previous = *class;
    }
    let mut strong = start; // W2: the last of R, L and Al
    for class in types.iter_mut() {
        match *class {
            R | L | Al => strong = *class,
            En if strong == Al => *class = An,
            _ => {}
        }
    }
    for class in types.iter_mut() {
        if *class == Al {
            *class = R;
        }
    }
    for at in 1..types.len().saturating_sub(1) {
        let (before, after) = (types[at - 1], types[at + 1]);
        match types[at] {
            Es if before == En && after == En => types[at] = En,
            Cs if before == after && matches!(before, En | An) => types[at] = before,
            _ => {}
        }
    }
    let mut at = 0;
    while at < types.len() {
        if types[at] != Et {
            at += 1;
            continue;
        }
        let end = at + types[at..].iter().take_while(|&&class| class == Et).count();
        if at > 0 && types[at - 1] == En || types.get(end) == Some(&En) {
            types[at..end].fill(En);
        }
        at = end;
    }
    for class in types.iter_mut() {
        if matches!(*class, Es | Et | Cs) {
            *class = On;
        }
    }
    let mut strong = start; // W7: the last of R and L
    for class in types.iter_mut() {
        match *class {
            R | L => strong = *class,
            En if strong == L => *class = L,
            _ => {}
        }
    }
}

/// The neutral or isolate formatting characters of BD: "NI".
fn neutral(class: Class) -> bool {
    matches!(class, Class::B | Class::S | Class::Ws | Class::On) || class.isolate_initiator() || class == Class::Pdi
}

/// How a type counts beside neutrals: numbers as R.
pub(super) fn direction(class: Class) -> Option<Class> {
    match class {
        Class::L => Some(Class::L),
        Class::R | Class::En | Class::An => Some(Class::R),
        _ => None,
    }
}

/// N1 and N2: neutrals between two sides of one direction take it, the others that of the embedding.
fn neutrals(types: &mut [Class], sequence: &Sequence, embedding: Class) {
    let mut before = sequence.start;
    let mut at = 0;
    while at < types.len() {
        if !neutral(types[at]) {
            before = direction(types[at]).unwrap_or(before);
            at += 1;
            continue;
        }
        let end = at + types[at..].iter().take_while(|&&class| neutral(class)).count();
        let after = types.get(end).map_or(sequence.end, |&class| direction(class).unwrap_or(sequence.end));
        types[at..end].fill(if before == after { before } else { embedding });
        at = end;
    }
}

/// Resolves one sequence and writes the levels of its characters. `original` holds the classes of the paragraph,
/// `classes` those after the overrides.
pub(super) fn sequence(
    sequence: &Sequence,
    paragraph: &[char],
    original: &[Class],
    classes: &[Class],
    levels: &mut [u8],
) {
    let mut types: Vec<Class> = sequence.places.iter().map(|&at| classes[at]).collect();
    weak(&mut types, sequence.start);
    let embedding = if sequence.level % 2 == 1 { Class::R } else { Class::L };
    brackets::resolve(&mut types, sequence, paragraph, original, classes, embedding);
    neutrals(&mut types, sequence, embedding);
    for (&at, &class) in sequence.places.iter().zip(&types) {
        levels[at] += match (sequence.level % 2, class) {
            (0, Class::R) => 1,
            (0, Class::An | Class::En) => 2,
            (1, Class::L | Class::An | Class::En) => 1,
            _ => 0,
        };
    }
}
