// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The drawing of the iceberg and the size of the sign. Everything that follows the lines of the sign comes from here.
//!
//! The lines are the middles of the strokes of `00_gt/te_logo.svg` (viewBox 0 0 762 999), each once. Their unit is that of
//! the file, with y down.

use crate::plane::{Bounds, Line, Point};
use cad::python;
use cad::{Result, Stop};

/// An inch in millimetres.
pub const INCH: f64 = 25.4;

/// The box around the drawing. The size of the sign is measured between its sides, not between those of the viewBox.
pub const BOUNDS: Bounds = Bounds { low: (19.0, 47.0), high: (757.502, 992.0) };

/// The size of the sign in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// From left to right.
    pub width: f64,
    /// From bottom to top.
    pub height: f64,
}

impl Size {
    /// Out of feet and inches, as the sign was measured.
    pub fn of_feet_and_inches(width: (i64, f64), height: (i64, f64)) -> Result<Size> {
        let (across, up) = (width.1, height.1);
        if !(0.0..12.0).contains(&across) || !(0.0..12.0).contains(&up) {
            let (across, up) = (python::text(across), python::text(up));
            return Err(Stop::value(format!("Inches must be in [0, 12): got width={across}, height={up}")));
        }
        let length = |(feet, inches): (i64, f64)| ((feet * 12) as f64 + inches) * INCH;
        let size = Size { width: length(width), height: length(height) };
        if size.width <= 0.0 || size.height <= 0.0 {
            let (across, up) = (python::text(size.width), python::text(size.height));
            return Err(Stop::value(format!("Sign size must be positive: width={across}mm, height={up}mm")));
        }
        Ok(size)
    }

    /// Where a point of the drawing lies on the sign: in millimetres from its lower left corner, y up. The drawing is
    /// stretched to both sizes, so a circle of the drawing is none on the sign.
    pub fn place(&self, point: Point) -> Point {
        let across = self.width / BOUNDS.width();
        let up = self.height / BOUNDS.height();
        ((point.0 - BOUNDS.low.0) * across, (BOUNDS.high.1 - point.1) * up)
    }
}

/// The strokes S01 to S73.
pub const LINES: [Line; 73] = [
    ((253.998, 738.0), (305.498, 812.5)),
    ((253.998, 738.0), (408.231, 533.479)),
    ((253.998, 738.0), (242.398, 622.0)),
    ((253.998, 738.0), (305.498, 761.375)),
    ((512.998, 705.0), (596.998, 622.0)),
    ((596.998, 622.0), (652.498, 580.0)),
    ((652.498, 580.0), (652.498, 513.0)),
    ((652.498, 513.0), (757.502, 330.5)),
    ((757.502, 330.5), (634.998, 277.0)),
    ((634.998, 277.0), (607.498, 215.0)),
    ((607.498, 215.0), (550.73, 225.983)),
    ((550.73, 225.983), (534.96, 188.253)),
    ((534.96, 188.253), (495.429, 145.751)),
    ((495.429, 145.751), (445.855, 168.876)),
    ((445.855, 168.876), (390.766, 145.751)),
    ((390.766, 145.751), (376.48, 157.136)),
    ((376.48, 157.136), (356.998, 91.0)),
    ((356.998, 91.0), (329.998, 65.0)),
    ((329.998, 65.0), (310.998, 47.0)),
    ((310.998, 47.0), (242.398, 171.846)),
    ((242.398, 171.846), (209.159, 197.871)),
    ((209.159, 197.871), (153.498, 237.0)),
    ((153.498, 237.0), (91.5, 277.0)),
    ((91.5, 277.0), (19.0, 330.5)),
    ((19.0, 330.5), (133.0, 455.5)),
    ((133.0, 455.5), (156.498, 580.0)),
    ((512.998, 705.0), (408.231, 533.479)),
    ((512.998, 705.0), (459.998, 831.5)),
    ((408.231, 533.479), (459.998, 831.5)),
    ((408.231, 533.479), (242.398, 622.0)),
    ((408.231, 533.479), (296.5, 442.0)),
    ((296.5, 442.0), (156.498, 580.0)),
    ((156.498, 580.0), (242.398, 622.0)),
    ((305.498, 812.5), (368.998, 992.0)),
    ((305.498, 812.5), (305.498, 761.375)),
    ((459.998, 831.5), (368.998, 992.0)),
    ((459.998, 831.5), (368.998, 744.0)),
    ((368.998, 744.0), (368.998, 992.0)),
    ((305.498, 761.375), (439.501, 713.5)),
    ((446.499, 384.0), (275.5, 110.0)),
    ((446.499, 384.0), (166.5, 228.5)),
    ((166.5, 228.5), (257.0, 330.0)),
    ((257.0, 330.0), (446.499, 384.0)),
    ((446.499, 384.0), (407.499, 532.981)),
    ((407.499, 532.981), (541.499, 532.981)),
    ((446.499, 384.0), (541.499, 532.981)),
    ((446.499, 384.0), (414.0, 237.0)),
    ((446.499, 384.0), (511.23, 298.981)),
    ((446.499, 384.0), (297.461, 443.0)),
    ((356.0, 91.5), (320.434, 182.0)),
    ((541.499, 532.981), (756.498, 330.0)),
    ((541.499, 532.981), (652.499, 513.0)),
    ((541.499, 532.981), (596.499, 623.5)),
    ((541.499, 532.981), (491.5, 330.0)),
    ((491.5, 330.0), (756.498, 330.0)),
    ((756.498, 330.0), (511.23, 298.981)),
    ((756.498, 330.0), (606.999, 283.0)),
    ((377.0, 156.5), (385.463, 291.379)),
    ((606.999, 216.5), (606.999, 283.0)),
    ((414.0, 237.0), (511.23, 298.981)),
    ((414.0, 237.0), (526.715, 189.0)),
    ((526.715, 189.0), (446.499, 169.771)),
    ((446.499, 169.771), (385.463, 291.379)),
    ((511.23, 298.981), (606.999, 283.0)),
    ((511.23, 298.981), (551.499, 225.5)),
    ((385.463, 291.379), (275.5, 289.034)),
    ((385.463, 291.379), (209.0, 197.5)),
    ((242.5, 171.0), (296.777, 243.75)),
    ((132.0, 453.5), (296.5, 440.499)),
    ((296.5, 440.499), (256.5, 331.999)),
    ((256.5, 331.999), (132.0, 453.5)),
    ((132.0, 453.5), (87.5, 281.0)),
    ((132.0, 453.5), (167.0, 229.5)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_lies_close_around_the_strokes() {
        let ends: Vec<Point> = LINES.iter().flat_map(|line| [line.0, line.1]).collect();
        assert_eq!(Bounds::of(&ends), BOUNDS);
    }

    #[test]
    fn the_drawing_fills_the_sign() {
        let size = Size::of_feet_and_inches((6, 9.75), (8, 8.0)).expect("the measured size");
        assert!((size.width - 2076.45).abs() < 1e-9 && (size.height - 2641.6).abs() < 1e-9);
        assert_eq!(size.place((19.0, 992.0)), (0.0, 0.0));
        let corner = size.place((757.502, 47.0));
        assert!((corner.0 - size.width).abs() < 1e-9 && (corner.1 - size.height).abs() < 1e-9);
    }

    #[test]
    fn a_size_needs_less_than_twelve_inches_and_more_than_nothing() {
        let text = |width, height| Size::of_feet_and_inches(width, height).expect_err("no size").text;
        assert_eq!(text((6, 12.0), (8, 0.0)), "Inches must be in [0, 12): got width=12.0, height=0.0");
        assert_eq!(text((0, 0.0), (8, 0.0)), "Sign size must be positive: width=0.0mm, height=2438.3999999999996mm");
    }
}
