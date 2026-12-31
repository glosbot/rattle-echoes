// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Limits and fits after ISO 286-1 and ISO 286-2: the grades IT5 to IT11 and the fundamental deviations of the usual
//! classes, for nominal sizes up to 500 mm. The numbers are those of the published tables, in micrometres.

use num::{Error, Result};

/// The upper ends of the size ranges, in millimetres. A range begins above the end of the one before it.
const RANGES: [f64; 13] = [3., 6., 10., 18., 30., 50., 80., 120., 180., 250., 315., 400., 500.];

/// The standard tolerances IT4 to IT11 of each range. IT4 is only needed for the holes of grade 5.
const GRADES: [[i32; 13]; 8] = [
    [3, 4, 4, 5, 6, 7, 8, 10, 12, 14, 16, 18, 20],
    [4, 5, 6, 8, 9, 11, 13, 15, 18, 20, 23, 25, 27],
    [6, 8, 9, 11, 13, 16, 19, 22, 25, 29, 32, 36, 40],
    [10, 12, 15, 18, 21, 25, 30, 35, 40, 46, 52, 57, 63],
    [14, 18, 22, 27, 33, 39, 46, 54, 63, 72, 81, 89, 97],
    [25, 30, 36, 43, 52, 62, 74, 87, 100, 115, 130, 140, 155],
    [40, 48, 58, 70, 84, 100, 120, 140, 160, 185, 210, 230, 250],
    [60, 75, 90, 110, 130, 160, 190, 220, 250, 290, 320, 360, 400],
];

// Upper deviations of the shafts e, f and g
const E: [i32; 13] = [-14, -20, -25, -32, -40, -50, -60, -72, -85, -100, -110, -125, -135];
const F: [i32; 13] = [-6, -10, -13, -16, -20, -25, -30, -36, -43, -50, -56, -62, -68];
const G: [i32; 13] = [-2, -4, -5, -6, -7, -9, -10, -12, -14, -15, -17, -18, -20];
// Lower deviations of the shafts k (grades 4 to 7), m, n and p
const K: [i32; 13] = [0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 4, 4, 5];
const M: [i32; 13] = [2, 4, 6, 7, 8, 9, 11, 13, 15, 17, 20, 21, 23];
const N: [i32; 13] = [4, 8, 10, 12, 15, 17, 20, 23, 27, 31, 34, 37, 40];
const P: [i32; 13] = [6, 12, 15, 18, 22, 26, 32, 37, 43, 50, 56, 62, 68];

/// Lower deviations of the shafts r and s, which have finer ranges above 50 mm: up to which size, r, s.
const R_S: [(f64, i32, i32); 22] = [
    (3., 10, 14),
    (6., 15, 19),
    (10., 19, 23),
    (18., 23, 28),
    (30., 28, 35),
    (50., 34, 43),
    (65., 41, 53),
    (80., 43, 59),
    (100., 51, 71),
    (120., 54, 79),
    (140., 63, 92),
    (160., 65, 100),
    (180., 68, 108),
    (200., 77, 122),
    (225., 80, 130),
    (250., 84, 140),
    (280., 94, 158),
    (315., 98, 170),
    (355., 108, 190),
    (400., 114, 208),
    (450., 126, 232),
    (500., 132, 252),
];

/// The two deviations of a class for a nominal size, in millimetres, the upper one first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deviations {
    /// The upper deviation ES or es.
    pub upper: f64,
    /// The lower deviation EI or ei.
    pub lower: f64,
}

/// The deviations of a class such as `H7` (a hole) or `g6` (a shaft) for a nominal size in millimetres. The holes E, F,
/// G, H, JS, K, N and P and the shafts e, f, g, h, js, k, m, n, p, r and s are written, with the grades 5 to 11. Other
/// classes and sizes above 500 mm are `missing`. A size that is not above 0 and a text that is no class are an
/// argument. K above grade 8 is only defined up to 3 mm.
pub fn deviations(size: f64, class: &str) -> Result<Deviations> {
    if !(size > 0.0 && size.is_finite()) {
        return Err(Error::argument("a fit needs a size above 0"));
    }
    let digits = class.find(|c: char| c.is_ascii_digit()).unwrap_or(class.len());
    let (letters, grade) = class.split_at(digits);
    let grade: u32 = grade.parse().map_err(|_| Error::argument(format!("{class} is no class of ISO 286")))?;
    if letters.is_empty() || !letters.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(Error::argument(format!("{class} is no class of ISO 286")));
    }
    let missing = || Error::missing(&format!("the class {class} of ISO 286"), "drawing");
    // A measured size may be off in the last digits and must not fall into the next range
    let size = (size * 1e6).round() / 1e6;
    let range = RANGES.iter().position(|&end| size <= end).ok_or_else(missing)?;
    if !(5..=11).contains(&grade) {
        return Err(missing());
    }
    let it = |grade: u32| GRADES[grade as usize - 4][range];
    let tolerance = it(grade);
    let delta = if range == 0 { 0 } else { tolerance - it(grade - 1) };
    let fine = || R_S.iter().find(|row| size <= row.0).ok_or_else(missing);
    // The lower deviation of a shaft that lies above its fundamental one, the upper one of one that lies below
    let above = |ei: i32| (2 * (ei + tolerance), 2 * ei);
    let below = |es: i32| (2 * es, 2 * (es - tolerance));
    // Twice the values, so that the half of an odd tolerance stays exact
    let (upper, lower) = match letters {
        "e" => below(E[range]),
        "f" => below(F[range]),
        "g" => below(G[range]),
        "h" => below(0),
        "js" | "JS" => (tolerance, -tolerance),
        "k" => above(if grade <= 7 { K[range] } else { 0 }),
        "m" => above(M[range]),
        "n" => above(N[range]),
        "p" => above(P[range]),
        "r" => above(fine()?.1),
        "s" => above(fine()?.2),
        "E" => above(-E[range]),
        "F" => above(-F[range]),
        "G" => above(-G[range]),
        "H" => above(0),
        "K" if grade <= 8 => below(-K[range] + delta),
        "K" if range == 0 => below(0),
        "N" if grade <= 8 => below(-N[range] + delta),
        "N" => below(if range == 0 { -4 } else { 0 }),
        "P" => below(-P[range] + if grade <= 7 { delta } else { 0 }),
        _ => return Err(missing()),
    };
    Ok(Deviations { upper: f64::from(upper) / 2000.0, lower: f64::from(lower) / 2000.0 })
}
