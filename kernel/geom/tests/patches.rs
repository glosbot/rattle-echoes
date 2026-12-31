// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces from curves and points, longer ones and those at a distance, against formulas.

use geom::patches::{
    Blend, Border, Going, Pairing, as_spline, bend, bezier, bezier_pieces, coons, extended, facing, joined,
    moved_along, offset, ruled, ruled_to_point, whole,
};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    Segment { curve: Curve::Line { origin: a, direction: (b - a).unit().unwrap() }, start: 0.0, end: (b - a).length() }
}

fn arc(origin: Vec3, z: Vec3, x: Vec3, radius: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame::new(origin, z, x).unwrap(), radius }, start: 0.0, end }
}

fn curve(points: &[Vec3]) -> Segment {
    let p = points.len() - 1;
    let knots = [vec![0.0; p + 1], vec![1.0; p + 1]].concat();
    whole(Spline { degree: p, knots, points: points.to_vec(), weights: Vec::new() })
}

fn close(a: Vec3, b: Vec3, by: f64) {
    assert!((a - b).length() <= by, "{a:?} and {b:?} are {:.3e} apart", (a - b).length());
}

fn grid() -> impl Iterator<Item = (f64, f64)> {
    (0..=10).flat_map(|i| (0..=10).map(move |j| (f64::from(i) / 10.0, f64::from(j) / 10.0)))
}

fn wave() -> SplineSurface {
    let points: Vec<Vec3> = (0..5)
        .flat_map(|i| (0..4).map(move |j| (f64::from(i), f64::from(j))))
        .map(|(i, j)| v(10.0 * i, 12.0 * j, 3.0 * (i * 1.3).sin() + 2.0 * (j * 1.1 + i * 0.4).cos()))
        .collect();
    SplineSurface {
        degree_u: 3,
        degree_v: 3,
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        points,
        weights: Vec::new(),
    }
}

#[test]
fn lines_between_two_curves() {
    // Two circles: a cylinder and a cone, exactly
    let low = arc(Vec3::ZERO, Vec3::Z, Vec3::X, 5.0, TAU);
    for (radius, height) in [(5.0, 8.0), (2.0, 4.0)] {
        let high = arc(v(0.0, 0.0, height), Vec3::Z, Vec3::X, radius, TAU);
        let wall = ruled(&low, &high, Pairing::Parameter).unwrap();
        for (a, b) in grid() {
            let p = wall.point(a, b);
            assert!((p.x.hypot(p.y) - (5.0 + (radius - 5.0) * p.z / height)).abs() < 1e-13, "{p:?}");
        }
        let slant = f64::hypot(5.0 - radius, height);
        let area = Surface::Spline(Arc::new(wall)).area((0.0, 1.0), (0.0, 1.0));
        assert!((area - PI * (5.0 + radius) * slant).abs() < 1e-7, "{area}");
    }
    // Between a line and a line across it: z = xy
    let (one, two) = (line(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)), line(v(0.0, 1.0, 0.0), v(1.0, 1.0, 1.0)));
    let saddle = ruled(&one, &two, Pairing::Parameter).unwrap();
    for (a, b) in grid() {
        close(saddle.point(a, b), v(a, b, a * b), 1e-15);
    }
    assert_eq!(facing(&one, &two), two);
    assert_eq!(facing(&one, &two.reversed()), two);
    assert_eq!(ruled(&one, &one, Pairing::Parameter).unwrap_err().fault, Fault::Refused);
    let tip = ruled_to_point(&low, v(1.0, 0.0, 6.0)).unwrap();
    for (a, b) in grid() {
        let p = tip.point(a, b);
        let (x, r) = (p.x - p.z / 6.0, 5.0 * (1.0 - p.z / 6.0));
        assert!((x.hypot(p.y) - r).abs() < 1e-14);
    }
}

#[test]
fn lines_at_even_lengths() {
    // Degree 2 with uneven speed along a straight line: x = t², so the share of the length is not t
    let uneven = curve(&[v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0)]);
    let even = line(v(0.0, 5.0, 0.0), v(10.0, 5.0, 0.0));
    let sheet = ruled(&uneven, &even, Pairing::Length(1e-6)).unwrap();
    for (a, b) in grid() {
        close(sheet.point(a, b), v(10.0 * a, 5.0 * b, 0.0), 1e-6);
    }
    let bent = ruled(&arc(Vec3::ZERO, Vec3::Z, Vec3::X, 7.0, 2.0).reversed(), &even, Pairing::Length(1e-7)).unwrap();
    for (a, _) in grid() {
        close(bent.point(a, 0.0), v(7.0 * (2.0 * (1.0 - a)).cos(), 7.0 * (2.0 * (1.0 - a)).sin(), 0.0), 1e-7);
    }
    // A corner stays a corner
    let corner = whole(Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 0.9, 1.0, 1.0],
        points: vec![v(0.0, 0.0, 0.0), v(4.0, 0.0, 0.0), v(4.0, 6.0, 0.0)],
        weights: Vec::new(),
    });
    let high = line(v(0.0, 0.0, 5.0), v(9.0, 0.0, 5.0));
    let sheet = ruled(&corner, &high, Pairing::Length(1e-6)).unwrap();
    close(sheet.point(0.4, 0.0), v(4.0, 0.0, 0.0), 1e-12);
    close(sheet.point(0.7, 0.0), v(4.0, 3.0, 0.0), 1e-6);
    assert!(ruled(&corner, &high, Pairing::Length(0.0)).is_err());
}

#[test]
fn patches_of_a_border() {
    // The borders of z = x² - y² + 3xy: the even blend of its borders is z itself, because no part has both x² and y²
    let z = |x: f64, y: f64| x * x - y * y + 3.0 * x * y;
    let along_x = |y: f64| curve(&[v(0.0, y, z(0.0, y)), v(0.5, y, z(0.0, y) + 1.5 * y), v(1.0, y, z(1.0, y))]);
    let along_y = |x: f64| curve(&[v(x, 0.0, z(x, 0.0)), v(x, 0.5, z(x, 0.0) + 1.5 * x), v(x, 1.0, z(x, 1.0))]);
    let sides = [along_x(0.0), along_y(1.0), along_x(1.0).reversed(), along_y(0.0)];
    let patch = coons(&sides, Blend::Even).unwrap();
    assert_eq!((patch.degree_u, patch.degree_v), (2, 2));
    for (a, b) in grid() {
        close(patch.point(a, b), v(a, b, z(a, b)), 1e-15);
    }
    let smooth = coons(&sides, Blend::Smooth).unwrap();
    let mean = coons(&sides, Blend::Mean).unwrap();
    let blend = |t: f64| t * t * (3.0 - 2.0 * t);
    for (a, b) in grid() {
        let (s, t) = (blend(a), blend(b));
        let corners = z(1.0, 0.0) * s * (1.0 - t) + z(0.0, 1.0) * (1.0 - s) * t + z(1.0, 1.0) * s * t;
        let both = z(a, 0.0) * (1.0 - t) + z(a, 1.0) * t + z(0.0, b) * (1.0 - s) + z(1.0, b) * s;
        assert!((smooth.point(a, b).z - (both - corners)).abs() < 1e-14);
        for patch in [&smooth, &mean] {
            close(patch.point(a, 0.0), v(a, 0.0, z(a, 0.0)), 1e-15);
            close(patch.point(1.0, b), v(1.0, b, z(1.0, b)), 1e-15);
        }
    }
    // The directions of the four curves do not matter
    let turned = [sides[0].reversed(), sides[1].clone(), sides[2].reversed(), sides[3].reversed()];
    let other = coons(&turned, Blend::Even).unwrap();
    assert!(
        (other.point(0.3, 0.6).z - z(0.3, 0.6)).abs() < 1e-14 || (other.point(0.7, 0.6).z - z(0.3, 0.6)).abs() < 1e-14
    );
}

#[test]
fn patches_with_arcs_keep_their_borders() {
    // Four quarter arcs that stand on a square
    let c = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0), v(0.0, 10.0, 0.0)];
    let over = |a: Vec3, b: Vec3, high: f64| {
        let half = (b - a) * 0.5;
        let radius = (half.dot(half) + high * high) / (2.0 * high);
        let centre = a + half + Vec3::Z * (high - radius);
        let normal = half.cross(Vec3::Z);
        let angle = 2.0 * (half.length() / radius).asin();
        arc(centre, -normal, a - centre, radius, angle)
    };
    let sides: Vec<Segment> = (0..4).map(|i| over(c[i], c[(i + 1) % 4], 1.0 + i as f64)).collect();
    for sides in [&sides[..], &[sides[0].clone(), sides[1].clone(), line(c[2], c[0])]] {
        for (i, side) in sides.iter().enumerate() {
            close(side.start_point(), c[i], 1e-12);
        }
        for blend in [Blend::Even, Blend::Smooth, Blend::Mean] {
            let patch = coons(sides, blend).unwrap();
            for k in 0..=20 {
                let t = f64::from(k) / 20.0;
                let places = [(t, 0.0), (1.0, t), (t, 1.0), (0.0, t)];
                for (i, (a, b)) in places.into_iter().enumerate() {
                    // With three curves the third runs along the last border, and the one before is a point
                    let i = if sides.len() == 3 && i == 3 { 2 } else { i };
                    if sides.len() == 3 && b == 1.0 {
                        close(patch.point(a, b), c[2], 1e-12);
                        continue;
                    }
                    let p = patch.point(a, b);
                    close(sides[i].curve.point(sides[i].nearest(p)), p, 1e-12);
                }
            }
        }
    }
    // Weights that differ at both ends of a curve: one degree more, the same curve
    let mut uneven = sides[0].to_spline();
    for (i, w) in uneven.weights.iter_mut().enumerate() {
        *w *= 1.0 + i as f64;
    }
    let patch =
        coons(&[whole(uneven.clone()), line(c[1], c[2]), line(c[2], c[3]), line(c[3], c[0])], Blend::Even).unwrap();
    let (first, last) = uneven.domain();
    for k in 0..=20 {
        let t = f64::from(k) / 20.0;
        close(patch.point(t, 0.0), uneven.point(first + (last - first) * t), 1e-13);
        close(patch.point(1.0, t), c[1] + (c[2] - c[1]) * t, 1e-13);
    }
    // Two curves: a lens
    let lens = coons(&[over(c[0], c[2], 2.0), line(c[0], c[2])], Blend::Even).unwrap();
    close(lens.point(0.0, 0.4), c[0], 1e-14);
    close(lens.point(1.0, 0.4), c[2], 1e-13);
}

#[test]
fn borders_that_are_refused() {
    let c = [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0), v(0.0, 10.0, 0.0)];
    let square: Vec<Segment> = (0..4).map(|i| line(c[i], c[(i + 1) % 4])).collect();
    let says = |sides: &[Segment], word: &str| {
        let error = coons(sides, Blend::Even).unwrap_err();
        assert!(error.fault == Fault::Refused && error.text.contains(word), "{}", error.text);
    };
    says(&square[..3], "open");
    says(&square[..1], "two curves");
    let away = [square[0].clone(), square[1].clone(), square[2].clone(), line(c[3], v(0.0, 0.01, 0.0))];
    says(&away, "0.01");
    says(&[&square[..], &square[..1]].concat(), "four");
    let point = curve(&[c[0], c[0]]);
    says(&[square[0].clone(), square[1].clone(), line(c[2], c[0]), point], "no length");
}

#[test]
fn a_curve_moved_along_a_curve() {
    let (one, two) =
        (arc(v(-3.0, 0.0, 0.0), Vec3::Z, Vec3::X, 3.0, 2.0), arc(v(0.0, 0.0, 4.0), Vec3::Y, -Vec3::Z, 4.0, 1.0));
    let sheet = moved_along(&one, &two).unwrap();
    let (a, b) = (one.to_spline(), two.to_spline());
    for (x, y) in grid() {
        close(sheet.point(2.0 * x, y), a.point(2.0 * x) + b.point(y), 1e-14);
    }
    assert!(moved_along(&one, &line(v(1.0, 0.0, 0.0), v(2.0, 0.0, 0.0))).is_err());
}

#[test]
fn bezier_patches() {
    let wave = wave();
    let (pieces, count_v) = bezier_pieces(&wave).unwrap();
    assert_eq!((pieces.len(), count_v), (2, 1));
    for (a, b) in grid() {
        let piece = &pieces[usize::from(a > 0.5)];
        close(piece.point(a, b), wave.point(a, b), 1e-13);
    }
    let points: Vec<Vec3> = pieces[0].points.clone();
    let own = bezier(&points, 4, &[]).unwrap();
    close(own.point(0.5, 0.3), wave.point(0.25, 0.3), 1e-13);
    let whole = joined(&pieces, 1).unwrap();
    assert_eq!(whole.knots_u, [0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0]);
    for (a, b) in grid() {
        close(whole.point(a, b), wave.point(a, b), 1e-13);
    }
    // Four pieces of a ring, two rows of two, with weights and of different degrees
    let ring = Surface::Torus { frame: Frame::WORLD, major: 10.0, minor: 3.0 };
    let part = |u: f64, v: f64| as_spline(&ring, (u, u + 1.0), (v, v + 1.0)).unwrap();
    let four = [part(0.0, 0.0), part(0.0, 1.0).raised(3, 4), part(1.0, 0.0), part(1.0, 1.0)];
    let one = joined(&four, 2).unwrap();
    for (a, b) in grid() {
        assert!(ring.nearest(one.point(a, b)).distance.abs() < 1e-13);
    }
    close(one.point(1.0, 1.0), ring.point(2.0, 2.0), 1e-13);
    assert!(joined(&[part(0.0, 0.0), part(0.0, 1.5)], 2).unwrap_err().text.contains("apart"));
    assert!(bezier(&points, 5, &[]).is_err());
    assert!(bezier(&points, 4, &[-1.0; 16]).is_err());
}

#[test]
fn round_surfaces_as_splines() {
    let frame = Frame::new(v(3.0, -2.0, 7.0), v(1.0, 2.0, 2.0), Vec3::X).unwrap();
    let all = [
        (Surface::Plane { frame }, (-1.0, 4.0), (2.0, 5.0)),
        (Surface::Cylinder { frame, radius: 5.0 }, (0.4, 6.0), (-3.0, 8.0)),
        (Surface::Cone { frame, radius: 4.0, half_angle: 0.3 }, (-2.0, 0.1), (-3.0, 8.0)),
        (Surface::Cone { frame, radius: 4.0, half_angle: -0.3 }, (0.0, TAU), (0.0, 4.0 / 0.3f64.tan())),
        (Surface::Sphere { frame, radius: 5.0 }, (0.0, TAU), (-FRAC_PI_2, FRAC_PI_2)),
        (Surface::Torus { frame, major: 9.0, minor: 2.0 }, (1.0, 4.5), (-1.0, 5.0)),
    ];
    for (surface, u, v) in all {
        let spline = as_spline(&surface, u, v).unwrap();
        assert_eq!((spline.domain_u(), spline.domain_v()), (u, v));
        for (a, b) in grid() {
            let (a, b) = (u.0 + (u.1 - u.0) * a, v.0 + (v.1 - v.0) * b);
            let p = spline.point(a, b);
            assert!(surface.nearest(p).distance.abs() < 2e-14 * 30.0, "{surface:?} {}", surface.nearest(p).distance);
        }
        for (a, b) in [(u.0, v.0), (u.1, v.0), (u.0, v.1), (u.1, v.1)] {
            close(spline.point(a, b), surface.point(a, b), 1e-13);
        }
        let middle = spline.point((u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0);
        let foot = surface.nearest(middle);
        let own = spline.normal((u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0).unwrap();
        close(own, surface.normal(foot.u, foot.v).unwrap(), 1e-13);
        let area = Surface::Spline(Arc::new(spline)).area(u, v);
        assert!((area - surface.area(u, v)).abs() < 1e-8 * area, "{area}");
    }
    let ball = Surface::Sphere { frame, radius: 5.0 };
    assert!(as_spline(&ball, (0.0, 1.0), (0.0, 2.0)).is_err());
    assert!(as_spline(&ball, (0.0, 7.0), (0.0, 1.0)).is_err());
    assert!(as_spline(&ball, (1.0, 1.0), (0.0, 1.0)).is_err());
}

#[test]
fn how_a_surface_bends() {
    let frame = Frame::new(v(3.0, -2.0, 7.0), v(1.0, 2.0, 2.0), Vec3::X).unwrap();
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
    let pin = bend(&Surface::Cylinder { frame, radius: 4.0 }, 0.7, 3.0).unwrap();
    near(pin.least, -0.25);
    near(pin.most, 0.0);
    close(pin.ways[1] * pin.ways[1].dot(frame.z), frame.z, 1e-12);
    near(pin.along(pin.ways[0] + pin.ways[1]).unwrap(), -0.125);
    for v in [0.3, FRAC_PI_2, -FRAC_PI_2] {
        let ball = bend(&Surface::Sphere { frame, radius: 4.0 }, 0.7, v).unwrap();
        near(ball.mean(), -0.25);
        near(ball.gauss(), 0.0625);
        assert!(ball.is_round());
    }
    // A ring: -1/r and -cos v / (R + r cos v)
    let ring = bend(&Surface::Torus { frame, major: 10.0, minor: 2.0 }, 1.0, 2.5).unwrap();
    near(ring.least, -0.5);
    near(ring.most, -(2.5f64.cos()) / (10.0 + 2.0 * 2.5f64.cos()));
    // A cone: 0 along its lines, -cos / radius across them
    let cone = bend(&Surface::Cone { frame, radius: 5.0, half_angle: 0.4 }, 1.0, 2.0).unwrap();
    near(cone.least, -(0.4f64.cos()) / (5.0 + 2.0 * 0.4f64.tan()));
    // z = xy in the middle: ±1 along the diagonals; elsewhere by the formula of Monge
    let points = [v(-1.0, -1.0, 1.0), v(-1.0, 1.0, -1.0), v(1.0, -1.0, -1.0), v(1.0, 1.0, 1.0)];
    let saddle = Surface::Spline(Arc::new(bezier(&points, 2, &[]).unwrap()));
    let middle = bend(&saddle, 0.5, 0.5).unwrap();
    near(middle.least, -1.0);
    near(middle.most, 1.0);
    near(middle.ways[1].dot(v(1.0, 1.0, 0.0)).abs(), 2f64.sqrt());
    let (x, y) = (0.6, -0.4);
    let there = bend(&saddle, 0.8, 0.3).unwrap();
    let w: f64 = 1.0 + x * x + y * y;
    near(there.gauss(), -1.0 / (w * w));
    near(there.mean(), -x * y / w.powf(1.5));
    let tip = Surface::Cone { frame, radius: 0.0, half_angle: 0.4 };
    assert_eq!(bend(&tip, 0.0, 0.0).unwrap_err().fault, Fault::Refused);
}

#[test]
fn longer_surfaces() {
    let wave = wave();
    let old = |longer: &SplineSurface| {
        for (a, b) in grid() {
            close(longer.point(a, b), wave.point(a, b), 1e-12);
        }
    };
    for border in [Border::LowU, Border::HighU, Border::LowV, Border::HighV] {
        for going in [Going::Straight, Going::Bent, Going::Same] {
            let longer = extended(&wave, border, 5.0, going).unwrap();
            longer.check().unwrap();
            old(&longer);
            let ((u0, u1), (v0, v1)) = (longer.domain_u(), longer.domain_v());
            let mut least = f64::INFINITY;
            for k in 0..=200 {
                let t = f64::from(k) / 200.0;
                let long = match border {
                    Border::LowU => longer.line_at_v(t).length(u0, 0.0),
                    Border::HighU => longer.line_at_v(t).length(1.0, u1),
                    Border::LowV => longer.line_at_u(t).length(v0, 0.0),
                    Border::HighV => longer.line_at_u(t).length(1.0, v1),
                };
                least = least.min(long);
            }
            assert!((least - 5.0).abs() < 1e-3, "{border:?} {going:?} {least}");
            // Behind the border the derivatives go on: all of them, two or one
            let (at, step) = match border {
                Border::LowU => ((0.0, 0.4), (-1e-9, 0.0)),
                Border::HighU => ((1.0, 0.4), (1e-9, 0.0)),
                Border::LowV => ((0.4, 0.0), (0.0, -1e-9)),
                Border::HighV => ((0.4, 1.0), (0.0, 1e-9)),
            };
            let (a, b) = (wave.derivatives(at.0, at.1), longer.derivatives(at.0 + step.0, at.1 + step.1));
            close(a.u, b.u, 1e-5);
            close(a.v, b.v, 1e-5);
            if going != Going::Straight {
                close(a.uu, b.uu, 1e-4);
                close(a.vv, b.vv, 1e-4);
            }
        }
    }
    // A quarter of a cylinder goes on straight as its tangent plane, and by itself as the cylinder
    let pin = Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 };
    let quarter = as_spline(&pin, (0.0, FRAC_PI_2), (0.0, 5.0)).unwrap();
    let straight = extended(&quarter, Border::LowU, 4.0, Going::Straight).unwrap();
    let end = straight.point(straight.domain_u().0, 2.0);
    close(end, v(10.0, -4.0, 2.0), 1e-9);
    let round = extended(&quarter, Border::LowU, 4.0, Going::Same).unwrap();
    let end = round.point(round.domain_u().0, 2.0);
    close(end, v(10.0 * 0.4f64.cos(), -10.0 * 0.4f64.sin(), 2.0), 1e-9);
    let high = extended(&quarter, Border::HighV, 4.0, Going::Bent).unwrap();
    close(high.point(0.0, high.domain_v().1), v(10.0, 0.0, 9.0), 1e-9);
    // Refused: a closed one, a tip, a length that is none
    let tube = as_spline(&pin, (0.0, TAU), (0.0, 5.0)).unwrap();
    assert!(extended(&tube, Border::HighU, 1.0, Going::Straight).unwrap_err().text.contains("closed"));
    assert!(extended(&quarter, Border::HighU, 0.0, Going::Straight).is_err());
    assert!(extended(&quarter, Border::HighU, f64::NAN, Going::Straight).is_err());
}

#[test]
fn surfaces_at_a_distance() {
    let frame = Frame::new(v(3.0, -2.0, 7.0), v(1.0, 2.0, 2.0), Vec3::X).unwrap();
    let round = [
        Surface::Plane { frame },
        Surface::Cylinder { frame, radius: 5.0 },
        Surface::Cone { frame, radius: 4.0, half_angle: 0.3 },
        Surface::Sphere { frame, radius: 5.0 },
        Surface::Torus { frame, major: 9.0, minor: 2.0 },
    ];
    for surface in round {
        for by in [1.5, -1.5] {
            let other = offset(&surface, by, 1e-6).unwrap();
            assert_eq!(other.gap, 0.0);
            for (a, b) in grid() {
                let there = surface.point(a, b) + surface.normal(a, b).unwrap() * by;
                close(other.surface.point(a, b), there, 1e-13);
            }
        }
    }
    assert!(offset(&Surface::Sphere { frame, radius: 5.0 }, -5.0, 1e-6).is_err());
    let wave = Surface::Spline(Arc::new(wave()));
    for (by, within) in [(1.0, 1e-3), (-1.0, 1e-5)] {
        let other = offset(&wave, by, within).unwrap();
        assert!(other.gap <= within);
        for k in 0..400 {
            let (a, b) = ((0.5 + f64::from(k) * 0.754877666) % 1.0, (0.5 + f64::from(k) * 0.569840291) % 1.0);
            close(other.surface.point(a, b), wave.point(a, b) + wave.normal(a, b).unwrap() * by, within);
        }
    }
    // A cylinder of radius 10 as a spline: towards the axis it vanishes, and before that it stays a cylinder
    let pin = as_spline(&Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 }, (0.0, 3.0), (0.0, 5.0)).unwrap();
    let pin = Surface::Spline(Arc::new(pin));
    let inner = offset(&pin, -9.0, 1e-6).unwrap();
    for (a, b) in grid() {
        let p = inner.surface.point(3.0 * a, 5.0 * b);
        assert!((p.x.hypot(p.y) - 1.0).abs() < 1e-6);
    }
    assert!(offset(&pin, -10.5, 1e-6).unwrap_err().text.contains("folds"));
    // A roof has a kink
    let roof = SplineSurface {
        degree_u: 1,
        degree_v: 1,
        knots_u: vec![0.0, 0.0, 1.0, 2.0, 2.0],
        knots_v: vec![0.0, 0.0, 1.0, 1.0],
        points: vec![v(0., 0., 0.), v(0., 9., 0.), v(5., 0., 3.), v(5., 9., 3.), v(10., 0., 0.), v(10., 9., 0.)],
        weights: Vec::new(),
    };
    assert!(offset(&Surface::Spline(Arc::new(roof)), 1.0, 1e-6).unwrap_err().text.contains("kink"));
}

/// A fitted curve can have pieces 1e-11 of its length long, each end with all the knots that a kink has. In a surface beside
/// a curve without them they go, and the curve stays.
#[test]
fn a_curve_with_hair_short_pieces_becomes_a_border() {
    let bow = |t: f64| Vec3::new(10.0 * t, 0.0, 3.0 * t * (1.0 - t));
    let hair = 1e-11;
    let stops = [0.0, hair, 0.5, 0.5 + hair, 1.0 - hair, 1.0];
    // Pieces of degree 3 through the parabola, each with its own four points
    let slope = |t: f64| Vec3::new(10.0, 0.0, 3.0 - 6.0 * t);
    let (mut knots, mut points) = (vec![0.0], vec![bow(0.0)]);
    for ends in stops.windows(2) {
        let third = (ends[1] - ends[0]) / 3.0;
        points.extend([bow(ends[0]) + slope(ends[0]) * third, bow(ends[1]) - slope(ends[1]) * third, bow(ends[1])]);
        knots.extend([ends[0]; 3]);
    }
    knots.extend([1.0; 4]);
    let curve = Spline { degree: 3, knots, points, weights: Vec::new() };
    let one = Segment { curve: Curve::Spline(curve.into()), start: 0.0, end: 1.0 };
    let two = Segment { curve: Curve::Line { origin: Vec3::Y * 5.0, direction: Vec3::X }, start: 0.0, end: 10.0 };
    for (near, far) in [(&one, &two), (&two, &one)] {
        let made = ruled(near, far, Pairing::Parameter).expect("a ruled surface");
        for i in 0..=100 {
            let t = f64::from(i) / 100.0;
            let v = if std::ptr::eq(near, &one) { 0.0 } else { 1.0 };
            assert!((made.point(t, v) - bow(t)).length() < 1e-9, "{t}: {:?}", made.point(t, v));
        }
    }
}
