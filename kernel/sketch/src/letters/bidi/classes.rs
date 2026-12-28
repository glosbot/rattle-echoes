// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the tables say of one character.

use super::tables;

/// The values of the property Bidi_Class, in the order in which `tests/bidi_tables.py` numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    L,
    R,
    Al,
    En,
    Es,
    Et,
    An,
    Cs,
    Nsm,
    Bn,
    B,
    S,
    Ws,
    On,
    Lre,
    Lro,
    Rle,
    Rlo,
    Pdf,
    Lri,
    Rli,
    Fsi,
    Pdi,
}

static CLASSES: [Class; 23] = {
    use Class::*;
    [L, R, Al, En, Es, Et, An, Cs, Nsm, Bn, B, S, Ws, On, Lre, Lro, Rle, Rlo, Pdf, Lri, Rli, Fsi, Pdi]
};

impl Class {
    pub(super) fn removed_by_x9(self) -> bool {
        matches!(self, Class::Lre | Class::Rle | Class::Lro | Class::Rlo | Class::Pdf | Class::Bn)
    }

    pub(super) fn isolate_initiator(self) -> bool {
        matches!(self, Class::Lri | Class::Rli | Class::Fsi)
    }
}

pub(super) fn class_of(character: char) -> Class {
    let code = u32::from(character);
    // The first stretch begins at 0, so there is always one at or before the character.
    let after = tables::RANGES.partition_point(|&entry| entry >> 8 <= code);
    CLASSES[(tables::RANGES[after - 1] & 0xFF) as usize]
}

/// A paired bracket (BD14, BD15).
#[derive(Clone, Copy)]
pub(super) struct Bracket {
    pub(super) opening: bool,
    /// The closing bracket of its pair in canonical form: equal for two that belong together.
    pub(super) pair: u32,
}

/// Only for a character whose class is still ON.
pub(super) fn bracket(character: char) -> Option<Bracket> {
    let code = u32::from(character);
    let pair_in =
        |table: &[u32]| table.binary_search_by_key(&code, |&entry| entry >> 16).ok().map(|at| table[at] & 0xFFFF);
    match pair_in(&tables::OPENING) {
        Some(pair) => Some(Bracket { opening: true, pair }),
        None => pair_in(&tables::CLOSING).map(|pair| Bracket { opening: false, pair }),
    }
}
