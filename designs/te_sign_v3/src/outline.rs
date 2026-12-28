// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The silhouette of the sign.

use crate::artwork::Size;
use crate::plane::Point;

/// The outer border of the drawing, in its unit. A script went around the strokes to find it, after it had joined ends that
/// are less than 2 units apart.
const CORNERS: [Point; 32] = [
    (19.0, 330.5),
    (132.0, 453.5),
    (133.0, 455.5),
    (156.498, 580.0),
    (242.398, 622.0),
    (253.998, 738.0),
    (305.498, 812.5),
    (368.998, 992.0),
    (459.998, 831.5),
    (512.998, 705.0),
    (596.998, 622.0),
    (652.498, 580.0),
    (652.498, 513.0),
    (757.502, 330.5),
    (634.998, 277.0),
    (607.498, 215.0),
    (550.73, 225.983),
    (534.96, 188.253),
    (495.429, 145.751),
    (445.855, 168.876),
    (390.766, 145.751),
    (376.48, 157.136),
    (356.998, 91.0),
    (329.998, 65.0),
    (310.998, 47.0),
    (275.5, 110.0),
    (242.398, 171.846),
    (209.159, 197.871),
    (166.5, 228.5),
    (153.498, 237.0),
    (91.5, 277.0),
    (87.5, 281.0),
];

/// The silhouette in millimetres, anticlockwise.
pub fn outline(size: Size) -> Vec<Point> {
    CORNERS.iter().map(|corner| size.place(*corner)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artwork::{BOUNDS, LINES};
    use crate::plane::{Bounds, contains, distance, distance_to_border, signed_area};

    #[test]
    fn the_silhouette_goes_once_around_the_strokes() {
        assert_eq!(Bounds::of(&CORNERS), BOUNDS);
        assert!(CORNERS[0] != CORNERS[31]);
        // No stroke goes farther out than the ends that were joined.
        for (from, to) in LINES {
            for end in [from, to] {
                assert!(contains(&CORNERS, end) || distance_to_border(end, &CORNERS) < 2.0, "{end:?}");
            }
        }
    }

    #[test]
    fn on_the_sign_it_goes_anticlockwise() {
        let size = Size { width: 2076.45, height: 2641.6 };
        let outline = outline(size);
        assert!(signed_area(&outline) > 0.0);
        let bounds = Bounds::of(&outline);
        assert!(distance(bounds.low, (0.0, 0.0)) < 1e-9 && distance(bounds.high, (size.width, size.height)) < 1e-9);
    }
}
