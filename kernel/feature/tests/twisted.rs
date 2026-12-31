// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Twisted extrusion: volumes by formula, every triangle against the motion itself, ridges, and what is refused.

use body::{Body, Shapes, measure, topology};
use feature::{Twisted, twisted};
use geom::{Curve, DISTANCE, Frame, Segment};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn polygon(points: &[[f64; 2]]) -> Border {
    let at = |p: [f64; 2]| Vec3::new(p[0], p[1], 0.0);
    let next = points.iter().cycle().skip(1);
    let line = |(&a, &b): (&[f64; 2], &[f64; 2])| {
        let way = at(b) - at(a);
        let curve = Curve::Line { origin: at(a), direction: way * (1.0 / way.length()) };
        (0, Segment { curve, start: 0.0, end: way.length() })
    };
    points.iter().zip(next).map(line).collect()
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU })]
}

fn square(side: f64) -> Border {
    let s = side / 2.0;
    polygon(&[[-s, -s], [s, -s], [s, s], [-s, s]])
}

fn step(borders: &[Border], height: f64, twist: f64, scale: [f64; 2]) -> Twisted<'_> {
    Twisted { place: Frame::WORLD, borders, height, twist, scale, steps: None }
}

fn made(shapes: &mut Shapes, step: &Twisted) -> Body {
    twisted(shapes, step).expect("a body")
}

fn volume(shapes: &Shapes, body: &Body) -> f64 {
    measure(shapes, body).expect("measures").volume
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-5 * want, "{got} instead of {want}");
}

/// The mean of a(t) b(t) over the height.
fn mean([a, b]: [f64; 2]) -> f64 {
    1.0 + (a - 1.0 + b - 1.0) / 2.0 + (a - 1.0) * (b - 1.0) / 3.0
}

#[test]
fn volume_does_not_change_with_twist() {
    let outline = [square(10.0)];
    for twist in [0.0, 1.0, -4.0, 12.6] {
        for scale in [[1.0, 1.0], [0.5, 0.5], [1.5, 0.25]] {
            let mut shapes = Shapes::default();
            let body = made(&mut shapes, &step(&outline, 20.0, twist, scale));
            close(volume(&shapes, &body), 100.0 * 20.0 * mean(scale));
        }
    }
}

#[test]
fn tips_and_ridges_by_formula() {
    let outlines = [square(10.0), circle(2.0, 1.0, 4.0)];
    let areas = [100.0, 16.0 * PI];
    for (outline, area) in outlines.into_iter().zip(areas) {
        let outline = [outline];
        for twist in [0.0, FRAC_PI_2, -2.5] {
            for (scale, share) in [([0.0, 0.0], 1.0 / 3.0), ([0.0, 1.0], 0.5), ([1.0, 0.0], 0.5)] {
                let mut shapes = Shapes::default();
                let body = made(&mut shapes, &step(&outline, 15.0, twist, scale));
                close(volume(&shapes, &body), area * 15.0 * share);
            }
        }
    }
}

/// The distance of the middle of every triangle of a wall from the surface that the motion makes, found by undoing the
/// motion at its height: the point must then lie on the outline.
fn farthest(body: &Body, corners: &[[f64; 2]], height: f64, twist: f64, scale: [f64; 2]) -> f64 {
    let mut worst: f64 = 0.0;
    for t in &body.mesh.triangles {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        if (a.z - b.z).abs() < 1e-9 && (a.z - c.z).abs() < 1e-9 {
            continue;
        }
        for p in [(a + b + c) * (1.0 / 3.0), (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5] {
            let share = p.z / height;
            let (sin, cos) = (twist * share).sin_cos();
            let [sx, sy] = scale.map(|s| 1.0 + (s - 1.0) * share);
            // The distance in the plane of the level, measured back in millimetres of that level
            let mut near = f64::INFINITY;
            for (i, q) in corners.iter().enumerate() {
                let r = corners[(i + 1) % corners.len()];
                let at = |q: [f64; 2]| ((q[0] * cos - q[1] * sin) * sx, (q[0] * sin + q[1] * cos) * sy);
                let ((x0, y0), (x1, y1)) = (at(*q), at(r));
                let (dx, dy) = (x1 - x0, y1 - y0);
                let along = (((p.x - x0) * dx + (p.y - y0) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                near = near.min((p.x - x0 - along * dx).hypot(p.y - y0 - along * dy));
            }
            worst = worst.max(near);
        }
    }
    worst
}

#[test]
fn triangles_lie_on_the_motion() {
    let corners = [[3.0, 1.0], [15.0, 4.0], [6.0, 12.0]];
    let outline = [polygon(&corners)];
    for (twist, scale) in [(3.0, [1.0, 1.0]), (-7.0, [0.4, 0.4]), (1.5, [1.6, 0.7])] {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, &step(&outline, 30.0, twist, scale));
        // Across the level the true distance is at least the true one in space: the walls are steep
        let far = farthest(&body, &corners, 30.0, twist, scale);
        assert!(far <= 2.0 * DISTANCE, "a triangle {far} mm beside its wall for twist {twist}");
    }
}

#[test]
fn round_walls_stay_round() {
    let outline = [circle(0.0, 0.0, 8.0), circle(0.0, 0.0, 5.0)];
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, &step(&outline, 20.0, 5.0, [1.0, 1.0]));
    let parts = topology(&shapes, &body).expect("topology");
    assert_eq!(parts.faces.len(), 4);
    let round =
        parts.faces.iter().filter(|f| matches!(shapes.surfaces[f.surface as usize], geom::Surface::Cylinder { .. }));
    assert_eq!(round.count(), 2);
    close(volume(&shapes, &body), PI * (64.0 - 25.0) * 20.0);
}

#[test]
fn in_another_place() {
    let outline = [square(4.0)];
    let place = Frame::new(Vec3::new(1000.0, -500.0, 20.0), Vec3::X, Vec3::Y).expect("a frame");
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, &Twisted { place, ..step(&outline, 10.0, 2.0, [1.0, 1.0]) });
    let size = measure(&shapes, &body).expect("measures");
    close(size.volume, 160.0);
    assert!((size.centre - Vec3::new(1005.0, -500.0, 20.0)).length() < 1e-4, "{:?}", size.centre);
}

fn refused(step: &Twisted) {
    let error = twisted(&mut Shapes::default(), step).expect_err("refused");
    assert!(matches!(error.fault, Fault::Refused | Fault::Argument), "{error}");
}

#[test]
fn nonsense_is_refused() {
    let one = [square(10.0)];
    let good = step(&one, 10.0, 0.5, [1.0, 1.0]);
    refused(&Twisted { height: 0.0, ..good.clone() });
    refused(&Twisted { height: -3.0, ..good.clone() });
    refused(&Twisted { twist: f64::NAN, ..good.clone() });
    refused(&Twisted { scale: [-1.0, 1.0], ..good.clone() });
    refused(&Twisted { scale: [1e-6, 1e-6], ..good.clone() });
    refused(&Twisted { steps: Some(0), ..good.clone() });
    refused(&Twisted { borders: &[], ..good.clone() });
    let bowtie = [polygon(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]])];
    refused(&Twisted { borders: &bowtie, ..good.clone() });
    let crossing = [square(10.0), circle(5.0, 0.0, 2.0)];
    refused(&Twisted { borders: &crossing, ..good.clone() });
    let touching = [square(10.0), circle(3.0, 0.0, 2.0)];
    refused(&Twisted { borders: &touching, ..good.clone() });
    let over = Twisted { twist: 1e4, ..good.clone() };
    assert_eq!(twisted(&mut Shapes::default(), &over).expect_err("a limit").fault, Fault::Limit);
}

#[test]
fn points_and_ridges_that_would_pinch_are_refused() {
    let ring = [square(10.0), square(4.0)];
    refused(&step(&ring, 10.0, 0.0, [0.0, 0.0]));
    refused(&step(&ring, 10.0, 0.0, [0.0, 1.0]));
    // A U: each line along y crosses it twice, so four walls would meet in the ridge
    let u = [polygon(&[
        [0.0, 0.0],
        [10.0, 0.0],
        [10.0, 10.0],
        [7.0, 10.0],
        [7.0, 3.0],
        [3.0, 3.0],
        [3.0, 10.0],
        [0.0, 10.0],
    ])];
    refused(&step(&u, 10.0, 0.0, [0.0, 1.0]));
    // Across x each line crosses the U once, so that ridge is sound
    let mut shapes = Shapes::default();
    let body = made(&mut shapes, &step(&u, 10.0, 0.0, [1.0, 0.0]));
    close(volume(&shapes, &body), 72.0 * 10.0 / 2.0);
    let two = [square(2.0), polygon(&[[5.0, 0.0], [7.0, 0.0], [7.0, 2.0]])];
    refused(&step(&two, 10.0, 0.0, [0.0, 1.0]));
}

#[test]
fn layers() {
    let outline = [square(20.0)];
    let mut shapes = Shapes::default();
    // Without a twist the layers are the same body as the smooth one
    let body = made(&mut shapes, &Twisted { steps: Some(5), ..step(&outline, 10.0, 0.0, [0.5, 0.5]) });
    close(volume(&shapes, &body), 400.0 * 10.0 * mean([0.5, 0.5]));
    assert_eq!(topology(&shapes, &body).expect("topology").faces.len(), 6);
    // With a twist each side of a layer is two flat triangles: 3 layers of 4 sides and 2 ends
    let body = made(&mut shapes, &Twisted { steps: Some(3), ..step(&outline, 30.0, 1.2, [1.0, 1.0]) });
    assert_eq!(topology(&shapes, &body).expect("topology").faces.len(), 26);
    // The shorter diagonals lie outside of the twisted walls, so there is more than the smooth body holds
    assert!(volume(&shapes, &body) > 12_000.0);
}

#[test]
fn layers_that_cross_are_refused() {
    let thin = [polygon(&[[10.0, 0.0], [30.0, 0.0], [30.0, 1.0], [10.0, 1.0]]), circle(-20.0, 0.0, 3.0)];
    refused(&Twisted { steps: Some(1), ..step(&thin, 2.0, 3.1, [1.0, 1.0]) });
}
