// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The paragraph level, the explicit embeddings, overrides and isolates (P2 to X9), and the isolating run sequences
//! (X10) that the other rules work on.

use super::classes::{Class, class_of};
use super::resolve::{self, Sequence};
use super::{Base, Levels};

/// The deepest embedding level that the codes can ask for (BD2).
const MAX_DEPTH: u8 = 125;

/// Which isolate initiators and PDI belong together (BD9), and what P2 finds in the paragraph and in each isolate.
struct Isolates {
    /// For an isolate initiator, the place of its matching PDI.
    matching: Vec<Option<usize>>,
    /// For a PDI, whether an isolate initiator matches it.
    closes: Vec<bool>,
    /// For an isolate initiator, whether the first strong letter inside it runs right to left.
    right_to_left: Vec<bool>,
    /// The same for the paragraph itself.
    paragraph: bool,
}

/// One pass over the paragraph; strong letters count for the innermost isolate that is open around them.
fn isolates(classes: &[Class]) -> Isolates {
    let length = classes.len();
    let mut found = Isolates {
        matching: vec![None; length],
        closes: vec![false; length],
        right_to_left: vec![false; length],
        paragraph: false,
    };
    let mut open: Vec<(usize, bool)> = Vec::new(); // place of the initiator, whether it has its strong letter
    let mut decided = false; // whether the paragraph has its strong letter
    for (at, &class) in classes.iter().enumerate() {
        match class {
            Class::Lri | Class::Rli | Class::Fsi => open.push((at, false)),
            Class::Pdi => {
                if let Some((initiator, _)) = open.pop() {
                    found.matching[initiator] = Some(at);
                    found.closes[at] = true;
                }
            }
            Class::B => open.clear(),
            Class::L | Class::R | Class::Al => {
                let right = class != Class::L;
                match open.last_mut() {
                    Some((initiator, strong)) if !*strong => {
                        found.right_to_left[*initiator] = right;
                        *strong = true;
                    }
                    None if !decided => {
                        found.paragraph = right;
                        decided = true;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    found
}

/// An entry of the directional status stack of X1.
#[derive(Clone, Copy)]
struct Status {
    level: u8,
    /// The class that an override gives to all characters.
    forced: Option<Class>,
    isolate: bool,
}

/// The least level above `level` that is odd (`right`) or even, if it is not too deep.
fn next_level(level: u8, right: bool) -> Option<u8> {
    let next = if right { (level + 1) | 1 } else { (level + 2) & !1 };
    (next <= MAX_DEPTH).then_some(next)
}

/// X1 to X8: the level of each character, and its class where an override changes it.
fn embed(classes: &mut [Class], base: u8, isolates: &Isolates) -> Vec<u8> {
    let start = Status { level: base, forced: None, isolate: false };
    let mut stack = vec![start];
    let (mut overflow_isolates, mut overflow_embeddings, mut valid_isolates) = (0usize, 0usize, 0usize);
    let mut levels = Vec::with_capacity(classes.len());
    for (at, class) in classes.iter_mut().enumerate() {
        // The stack always holds its first entry.
        let mut top = stack[stack.len() - 1];
        match *class {
            Class::Rle | Class::Lre | Class::Rlo | Class::Lro => {
                levels.push(top.level);
                let right = matches!(*class, Class::Rle | Class::Rlo);
                let forced = match *class {
                    Class::Rlo => Some(Class::R),
                    Class::Lro => Some(Class::L),
                    _ => None,
                };
                match next_level(top.level, right) {
                    Some(level) if overflow_isolates == 0 && overflow_embeddings == 0 => {
                        stack.push(Status { level, forced, isolate: false });
                    }
                    _ if overflow_isolates == 0 => overflow_embeddings += 1,
                    _ => {}
                }
            }
            Class::Rli | Class::Lri | Class::Fsi => {
                levels.push(top.level);
                let right = *class == Class::Rli || *class == Class::Fsi && isolates.right_to_left[at];
                *class = top.forced.unwrap_or(*class);
                match next_level(top.level, right) {
                    Some(level) if overflow_isolates == 0 && overflow_embeddings == 0 => {
                        valid_isolates += 1;
                        stack.push(Status { level, forced: None, isolate: true });
                    }
                    _ => overflow_isolates += 1,
                }
            }
            Class::Pdi => {
                if overflow_isolates > 0 {
                    overflow_isolates -= 1;
                } else if valid_isolates > 0 {
                    overflow_embeddings = 0;
                    while !stack[stack.len() - 1].isolate {
                        stack.pop();
                    }
                    stack.pop();
                    valid_isolates -= 1;
                }
                top = stack[stack.len() - 1];
                levels.push(top.level);
                *class = top.forced.unwrap_or(*class);
            }
            Class::Pdf => {
                levels.push(top.level);
                if overflow_isolates == 0 {
                    if overflow_embeddings > 0 {
                        overflow_embeddings -= 1;
                    } else if !top.isolate && stack.len() > 1 {
                        stack.pop();
                    }
                }
            }
            Class::B => {
                levels.push(base);
                stack = vec![start];
                (overflow_isolates, overflow_embeddings, valid_isolates) = (0, 0, 0);
            }
            Class::Bn => levels.push(top.level),
            _ => {
                levels.push(top.level);
                *class = top.forced.unwrap_or(*class);
            }
        }
    }
    levels
}

pub(super) fn levels(paragraph: &[char], base: Base) -> Levels {
    let original: Vec<Class> = paragraph.iter().map(|&c| class_of(c)).collect();
    let isolates = isolates(&original);
    let base = match base {
        Base::LeftToRight => 0,
        Base::RightToLeft => 1,
        Base::Auto => u8::from(isolates.paragraph),
    };
    let mut classes = original.clone();
    let explicit = embed(&mut classes, base, &isolates);

    // X9: the rules from here on do not see the removed characters. X10: level runs of the rest (BD7).
    let kept: Vec<usize> = (0..paragraph.len()).filter(|&at| !original[at].removed_by_x9()).collect();
    let mut runs: Vec<std::ops::Range<usize>> = Vec::new(); // places in `kept`
    let mut run_of = vec![0; paragraph.len()];
    for (place, &at) in kept.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if explicit[kept[run.start]] == explicit[at] => run.end = place + 1,
            _ => runs.push(place..place + 1),
        }
        run_of[at] = runs.len() - 1;
    }

    let mut levels = explicit.clone();
    let mut taken = vec![false; runs.len()];
    let mut places = Vec::new();
    for first in 0..runs.len() {
        // A run that begins with the PDI of an isolate is reached from the run that ends with its initiator (BD13).
        let begin = kept[runs[first].start];
        if taken[first] || original[begin] == Class::Pdi && isolates.closes[begin] {
            continue;
        }
        places.clear();
        let mut run = first;
        loop {
            taken[run] = true;
            places.extend_from_slice(&kept[runs[run].clone()]);
            let last = kept[runs[run].end - 1];
            match isolates.matching[last] {
                Some(pdi) if !taken[run_of[pdi]] && kept[runs[run_of[pdi]].start] == pdi => run = run_of[pdi],
                _ => break,
            }
        }
        // sos and eos: the direction of the higher level on each side of the sequence.
        let level = explicit[begin];
        let before = runs[first].start.checked_sub(1).map_or(base, |place| explicit[kept[place]]);
        let last = kept[runs[run].end - 1];
        let open = original[last].isolate_initiator() && isolates.matching[last].is_none();
        let after = match kept.get(runs[run].end) {
            Some(&next) if !open => explicit[next],
            _ => base,
        };
        let strong = |level: u8| if level % 2 == 1 { Class::R } else { Class::L };
        let sequence = Sequence {
            places: &places,
            level,
            start: strong(level.max(before)),
            end: strong(explicit[last].max(after)),
        };
        resolve::sequence(&sequence, paragraph, &original, &classes, &mut levels);
    }

    // The removed characters take the level of the one before them, so that they split no run.
    let mut previous = base;
    for (level, class) in levels.iter_mut().zip(&original) {
        if class.removed_by_x9() {
            *level = previous;
        }
        previous = *level;
    }
    Levels { base, levels }
}
