// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Adobe's standard encoding, which PostScript fonts use to name the two letters that an accented one is built from: the
//! number of the standard name for each code (CFF specification, appendices A and B).

/// Ranges of codes: the first one, how many, and the standard name's number of the first one.
static RANGES: [(u8, u8, u16); 14] = [
    (32, 95, 1),
    (161, 15, 96),
    (177, 4, 111),
    (182, 8, 115),
    (191, 1, 123),
    (193, 8, 124),
    (202, 2, 132),
    (205, 4, 134),
    (225, 1, 138),
    (227, 1, 139),
    (232, 4, 140),
    (241, 1, 144),
    (245, 1, 145),
    (248, 4, 146),
];

/// The number of the name that the code has in the standard encoding, `None` for a code without one.
pub(super) fn name_number(code: u8) -> Option<u16> {
    let code = u16::from(code);
    for &(first, count, number) in &RANGES {
        let first = u16::from(first);
        if code >= first && code < first + u16::from(count) {
            return Some(number + code - first);
        }
    }
    None
}
