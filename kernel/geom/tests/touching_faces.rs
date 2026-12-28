// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round surfaces that touch along a circle and share nothing else, with the circles worked out by hand.

use geom::crossing::{Area, Crossing, Touch, surfaces};
use geom::{Frame, Segment, Surface};
use num::Vec3;
use std::f64::consts::TAU;

/// How exact the lines are asked for, in millimetres.
const EXACT: f64 = 1e-6;

fn ball(centre: Vec3, radius: f64) -> Area {
    Area::whole(Surface::Sphere { frame: Frame { origin: centre, ..Frame::WORLD }, radius })
}

fn at_share(segment: &Segment, share: f64) -> Vec3 {
    segment.curve.point(segment.start + (segment.end - segment.start) * share)
}

/// The touching curves of two areas that do not cross and have no single touching place.
fn only_curves(a: &Area, b: &Area) -> Vec<Segment> {
    let Crossing { lines, touches, unclear } = surfaces(a, b, EXACT).unwrap();
    assert!(lines.is_empty(), "{} lines, the first {} mm long", lines.len(), lines[0].segment.length());
    assert!(unclear.is_empty(), "{unclear:?}");
    let curve = |touch| match touch {
        Touch::Curve { segment, closed: true, .. } => segment,
        other => panic!("not only a closed curve: {other:?}"),
    };
    touches.into_iter().map(curve).collect()
}

/// A ball as thick as the tube of a ring, with its centre in the middle of the tube, is inside of the tube and touches it
/// in the circle around the tube there: every point of the ball is at most its radius away from that centre.
#[test]
fn a_ball_in_a_ring_touches_it_in_one_circle() {
    let turned = Frame::around(Vec3::new(40.0, -7.0, 3.0), Vec3::new(0.3, -0.5, 0.8)).unwrap();
    for (place, major, minor, angle) in [
        (Frame::WORLD, 5.0, 2.0, 0.0),
        (Frame::WORLD, 5.0, 2.0, 0.8f64.atan2(0.6)),
        (Frame::WORLD, 8.0, 1.0, 0.0),
        (turned, 5.0, 2.0, 1.1),
        (turned, 8.0, 1.0, -2.9),
    ] {
        let ring = Area::whole(Surface::Torus { frame: place, major, minor });
        let out = place.x * angle.cos() + place.y * angle.sin();
        let centre = place.origin + out * major;
        let ball = ball(centre, minor);
        for (a, b) in [(&ring, &ball), (&ball, &ring)] {
            let curves = only_curves(a, b);
            assert_eq!(curves.len(), 1, "major {major}, angle {angle}");
            assert!((curves[0].length() - TAU * minor).abs() < 1e-5, "{}", curves[0].length());
            for i in 0..=100 {
                let p = at_share(&curves[0], i as f64 / 100.0) - centre;
                assert!((p.length() - minor).abs() < 2e-6 && p.dot(out.cross(place.z)).abs() < 2e-5, "{p:?}");
            }
        }
    }
}

/// Of the crossing of a ring with a rod as thick as its tube, along the tube, the touching circle is one part. The rod
/// leaves the tube on both sides of it, above and below the ring.
#[test]
fn a_rod_along_a_ring_crosses_it_beside_the_circle_in_which_it_touches() {
    let ring = Area::whole(Surface::Torus { frame: Frame::WORLD, major: 5.0, minor: 2.0 });
    let along = Frame::around(Vec3::new(5.0, 0.0, 0.0), Vec3::Y).unwrap();
    let rod = Area::whole(Surface::Cylinder { frame: along, radius: 2.0 });
    let found = surfaces(&ring, &rod, EXACT).unwrap();
    assert!(found.unclear.is_empty(), "{:?}", found.unclear);
    let circles: Vec<f64> = found
        .touches
        .iter()
        .filter_map(|touch| match touch {
            Touch::Curve { segment, .. } => Some(segment.length()),
            _ => None,
        })
        .collect();
    assert!((circles.iter().sum::<f64>() - 2.0 * TAU).abs() < 1e-5, "{circles:?}");
    let area = found.touches.iter().find(|touch| matches!(touch, Touch::Area { .. }));
    assert!(area.is_none(), "they share no area: {area:?}");
    // A point of both is 2 mm away from the straight axis and from the round one: beside y = 0 that means x = 5 - y²/20,
    // a closed curve through the highest and the lowest point of the circle
    let on_curve = |t: f64| {
        let (sin, cos) = t.sin_cos();
        Vec3::new(5.0 - 2.0 * sin * sin, 40f64.sqrt() * sin, 2.0 * cos * (1.0 + sin * sin).sqrt())
    };
    let steps = 20_000;
    let part = |i: usize| on_curve(TAU * i as f64 / steps as f64);
    let long: f64 = (0..steps).map(|i| (part(i + 1) - part(i)).length()).sum();
    let sum: f64 = found.lines.iter().map(|line| line.segment.length()).sum();
    assert!((sum - long).abs() < 1e-4, "{sum} mm of {long}");
    for line in &found.lines {
        for i in 0..=50 {
            let p = at_share(&line.segment, i as f64 / 50.0);
            assert!(
                (p.x - 5.0 + p.y * p.y / 20.0).abs() < 1e-5 && ((p.x - 5.0).hypot(p.z) - 2.0).abs() < 2e-6,
                "{p:?}"
            );
        }
    }
}
