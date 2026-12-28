// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The nearest point of a piece of a curve against the best of many points on it.

use geom::{Curve, Frame, Segment};
use num::Vec3;

const STEPS: usize = 2000;

#[test]
fn nearest_point_of_a_piece_beats_every_sample() {
    let mut state = 1u64;
    let mut random = |low: f64, high: f64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((state >> 11) as f64 / (1u64 << 53) as f64)
    };
    let frame = Frame::new(Vec3::new(5.0, -3.0, 2.0), Vec3::new(1.0, 2.0, 3.0), Vec3::X).unwrap();
    let mut inside = 0;
    for number in 0..3000 {
        let curve = match number % 4 {
            0 => Curve::Line { origin: frame.origin, direction: frame.x },
            1 => Curve::Circle { frame, radius: 10.0 },
            2 => Curve::Ellipse { frame, major: 10.0, minor: random(0.5, 10.0) },
            _ => Curve::Ellipse { frame, major: random(0.5, 10.0), minor: 10.0 },
        };
        let start = random(-10.0, 10.0);
        let end = start + random(-6.28, 6.28);
        let piece = Segment { curve, start, end };
        let p = frame.point(Vec3::new(random(-12.0, 12.0), random(-12.0, 12.0), random(-5.0, 5.0)));
        let t = piece.nearest(p);
        assert!(start.min(end) <= t && t <= start.max(end), "{piece:?}: {t}");
        inside += usize::from(t != start && t != end);
        let distance = |t: f64| (piece.curve.point(t) - p).length();
        for step in 0..=STEPS {
            let other = start + (end - start) * (step as f64 / STEPS as f64);
            assert!(distance(t) <= distance(other) + 1e-12, "{piece:?}, {p:?}: {t} is farther than {other}");
        }
    }
    assert!(inside > 1000, "only {inside} cases were not at an end");
}
