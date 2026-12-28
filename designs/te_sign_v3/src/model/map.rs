// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Whether the drawing of the strokes came out as large as the sign.

use crate::artwork::{LINES, Size};
use crate::plane::Bounds;
use cad::*;

/// How far a side of the drawing may be away from where it should be, in millimetres.
const NEAR: f64 = 0.1;

/// Measures the lines of the sketch and gives a line of text for each thing that is wrong.
#[track_caller]
pub fn check(strokes: &Sketch, size: Size) -> Result<Vec<String>> {
    let lines = strokes.sketch_curves()?.sketch_lines()?;
    if lines.count()? != LINES.len() {
        return Ok(vec![format!("map: {} lines != {} segments", lines.count()?, LINES.len())]);
    }
    let mut ends = Vec::new();
    for i in 0..lines.count()? {
        for end in [lines.item(i)?.start_sketch_point()?.geometry()?, lines.item(i)?.end_sketch_point()?.geometry()?] {
            ends.push((end.x()? * 10.0, end.y()? * 10.0));
        }
    }
    Ok(faults(Bounds::of(&ends), size))
}

/// What is wrong with a drawing that goes so far.
fn faults(drawn: Bounds, size: Size) -> Vec<String> {
    let mut faults = Vec::new();
    if (drawn.width() - size.width).abs() > NEAR || (drawn.height() - size.height).abs() > NEAR {
        faults.push("map: drawn extents do not match GT size".to_string());
    }
    if drawn.low.0.abs() > NEAR || drawn.low.1.abs() > NEAR {
        faults.push("map: bottom-left not at origin".to_string());
    }
    faults
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { width: 100.0, height: 200.0 };

    #[test]
    fn a_drawing_must_have_the_size_and_the_place_of_the_sign() {
        assert!(faults(Bounds { low: (0.05, 0.0), high: (100.0, 200.05) }, SIZE).is_empty());
        let wide = Bounds { low: (0.0, 0.0), high: (100.2, 200.0) };
        assert_eq!(faults(wide, SIZE), ["map: drawn extents do not match GT size"]);
        let moved = Bounds { low: (1.0, 0.0), high: (101.0, 200.0) };
        assert_eq!(faults(moved, SIZE), ["map: bottom-left not at origin"]);
    }
}
