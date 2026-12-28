// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Scripts whose letters join, as Arabic: which form each letter takes.

use super::unicode::{Joining, joining};

/// Bits of the features that hold for single letters. The names are those of the features.
pub(super) const ALL: u32 = 1;
pub(super) const ISOL: u32 = 1 << 1;
pub(super) const FINA: u32 = 1 << 2;
pub(super) const FIN2: u32 = 1 << 3;
pub(super) const FIN3: u32 = 1 << 4;
pub(super) const MEDI: u32 = 1 << 5;
pub(super) const MED2: u32 = 1 << 6;
pub(super) const INIT: u32 = 1 << 7;

/// The forms in the order in which a font changes them.
pub(super) const FORMS: [(&str, u32); 7] =
    [("isol", ISOL), ("fina", FINA), ("fin2", FIN2), ("fin3", FIN3), ("medi", MEDI), ("med2", MED2), ("init", INIT)];

/// The form of the letter with number `at` in a text, 0 for what has none. Marks in between are passed over.
pub(super) fn form(text: &[char], at: usize) -> u32 {
    let seen = |character: &char| Some(joining(*character)).filter(|&kind| kind != Joining::Passed);
    let own = joining(text[at]);
    if matches!(own, Joining::No | Joining::Causing | Joining::Passed) {
        return 0;
    }
    let before = text[..at].iter().rev().find_map(seen).unwrap_or(Joining::No);
    let after = text[at + 1..].iter().find_map(seen).unwrap_or(Joining::No);
    let to_right = |kind: Joining| {
        matches!(kind, Joining::Right | Joining::Both | Joining::Causing | Joining::Alaph | Joining::Dalath)
    };
    let to_left = |kind: Joining| matches!(kind, Joining::Left | Joining::Both | Joining::Causing);
    let joins = (to_right(own) && to_left(before), to_left(own) && to_right(after));
    if own == Joining::Alaph {
        // It has forms of its own at the end behind a letter that doesn't join it, and in the middle of a word.
        return match (joins.0, before, after) {
            (true, _, Joining::No) => FINA,
            (true, ..) => MED2,
            (false, Joining::No, _) => ISOL,
            (false, Joining::Dalath, Joining::No) => FIN3,
            (false, _, Joining::No) => FIN2,
            _ => ISOL,
        };
    }
    match joins {
        (false, false) => ISOL,
        (true, false) => FINA,
        (false, true) => INIT,
        (true, true) => MEDI,
    }
}
