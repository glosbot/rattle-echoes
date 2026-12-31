// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sizes of sheets: ISO 216 and ISO 5457, ANSI/ASME Y14.1 and free ones.

use num::{Error, Result, Vec2};

/// The A sizes of ISO 216 in millimetres, short side first.
const A_SIZES: [(f64, f64); 5] = [(841.0, 1189.0), (594.0, 841.0), (420.0, 594.0), (297.0, 420.0), (210.0, 297.0)];

/// The elongated sizes of ISO 216 and ISO 5457: the A size, how often its short side, height and width. The first five
/// are the "specially elongated" ones, the others the "exceptional" ones. The widths are the standard's rounded numbers.
const LONG: [(u8, u8, f64, f64); 19] = [
    (3, 3, 420.0, 891.0),
    (3, 4, 420.0, 1189.0),
    (4, 3, 297.0, 630.0),
    (4, 4, 297.0, 841.0),
    (4, 5, 297.0, 1051.0),
    (0, 2, 1189.0, 1682.0),
    (0, 3, 1189.0, 2523.0),
    (1, 3, 841.0, 1783.0),
    (1, 4, 841.0, 2378.0),
    (2, 3, 594.0, 1261.0),
    (2, 4, 594.0, 1682.0),
    (2, 5, 594.0, 2102.0),
    (3, 5, 420.0, 1486.0),
    (3, 6, 420.0, 1783.0),
    (3, 7, 420.0, 2080.0),
    (4, 6, 297.0, 1261.0),
    (4, 7, 297.0, 1471.0),
    (4, 8, 297.0, 1682.0),
    (4, 9, 297.0, 1892.0),
];

/// The largest and the smallest side of a free size, in millimetres.
const SIDES: [f64; 2] = [50.0, 20_000.0];

/// A size of paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paper {
    /// A0 to A4 of ISO 5457, number 0 to 4. A0 to A3 lie across, A4 stands upright.
    A(u8),
    /// An elongated size: `Long(3, 3)` is A3×3. Only the sizes that ISO 216 lists; all lie across.
    Long(u8, u8),
    /// ANSI/ASME Y14.1 sizes A to E, across.
    Ansi(char),
    /// Any width and height in millimetres, from 50 to 20 000 each.
    Free(f64, f64),
}

impl Paper {
    /// Width and height in millimetres. An argument for a size that is none.
    pub fn size(self) -> Result<Vec2> {
        match self {
            Paper::A(number) => {
                let found = A_SIZES.get(usize::from(number));
                let (short, long) = *found.ok_or_else(|| Error::argument("the A sizes are A0 to A4"))?;
                Ok(if number == 4 { Vec2::new(short, long) } else { Vec2::new(long, short) })
            }
            Paper::Long(base, times) => {
                let found = LONG.iter().find(|(b, t, ..)| *b == base && *t == times);
                let found = found.ok_or_else(|| Error::argument(format!("ISO 216 lists no size A{base}×{times}")))?;
                Ok(Vec2::new(found.3, found.2))
            }
            Paper::Ansi(letter) => {
                // Inches of Y14.1
                let (wide, high) = match letter {
                    'A' => (11.0, 8.5),
                    'B' => (17.0, 11.0),
                    'C' => (22.0, 17.0),
                    'D' => (34.0, 22.0),
                    'E' => (44.0, 34.0),
                    _ => return Err(Error::argument("the ANSI sizes are A to E")),
                };
                // Times 254 and by 10, so that the millimetres come out as the standard writes them
                Ok(Vec2::new(wide * 254.0 / 10.0, high * 254.0 / 10.0))
            }
            Paper::Free(wide, high) => {
                let fits = |side: f64| (SIDES[0]..=SIDES[1]).contains(&side);
                if !(fits(wide) && fits(high)) {
                    return Err(Error::argument("a free size has sides from 50 to 20000 mm"));
                }
                Ok(Vec2::new(wide, high))
            }
        }
    }

    /// The name as written in a title block, such as A3, A3×3, ANSI B or 500×300.
    pub fn name(self) -> String {
        match self {
            Paper::A(number) => format!("A{number}"),
            Paper::Long(base, times) => format!("A{base}×{times}"),
            Paper::Ansi(letter) => format!("ANSI {letter}"),
            Paper::Free(wide, high) => format!("{}×{}", crate::sheet::number(wide), crate::sheet::number(high)),
        }
    }

    /// Whether the reference grid is labelled on the top and the right side only, as ISO 5457 says for A4.
    pub fn is_a4(self) -> bool {
        self == Paper::A(4)
    }
}
