// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far bodies with spline faces and spline edges reach: an extruded ellipse, an ellipsoid and a lofted horn,
//! against formulas and against dense places on their surfaces.

use super::measure_smallest::{askew, v};
use body::measure::{Least, LeastRound, Reach};
use body::{Body, Shapes, topology};
use feature::{Axis, Extrude, Loft, Revolve, Section, extrude, loft, revolve};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Matrix, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// `count` directions of length 1 spread over the sphere.
fn directions(count: usize) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let z = 1.0 - 2.0 * (i as f64 + 0.5) / count as f64;
        let (sin, cos) = (2.399_963_229_728_653 * i as f64).sin_cos();
        let out = (1.0 - z * z).sqrt();
        v(out * cos, out * sin, z)
    })
}

/// The direction in the coordinates of a body that a matrix without scale has placed.
fn own(place: &Matrix, d: Vec3) -> Vec3 {
    v(d.dot(place.x), d.dot(place.y), d.dot(place.z))
}

/// The largest difference between `reach` and the formula over many directions, among them ones close to the axes and
/// to the planes in which edges turn into each other.
fn worst(reach: &Reach, place: &Matrix, formula: impl Fn(Vec3) -> f64) -> f64 {
    let special = [Vec3::X, Vec3::Y, Vec3::Z, v(1.0, 0.0, 1e-4), v(1.0, 1.0, 0.0), v(0.0, 1.0, -1e-6)];
    let special = special.iter().flat_map(|&d| [d, -d]).map(|d| place.vector(d.unit().unwrap_or(Vec3::X)));
    directions(400)
        .chain(special)
        .map(|d| (reach.reach(d).unwrap().distance - d.dot(place.origin) - formula(own(place, d))).abs())
        .fold(0.0, f64::max)
}

fn timed<T>(name: &str, run: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let result = run();
    println!("  {name} {:?}", start.elapsed());
    result
}

fn has_spline_faces(shapes: &Shapes, body: &Body) -> bool {
    let faces = topology(shapes, body).unwrap().faces;
    faces.iter().any(|f| matches!(shapes.surfaces[f.surface as usize], Surface::Spline(_)))
}

fn ellipse(x: Vec3, major: f64, minor: f64, start: f64, end: f64) -> Segment {
    let frame = Frame::new(Vec3::ZERO, Vec3::Z, x).unwrap();
    Segment { curve: Curve::Ellipse { frame, major, minor }, start, end }
}

#[test]
fn an_extruded_ellipse() {
    let (a, b, h) = (9.0, 4.0, 15.0);
    let mut shapes = Shapes::default();
    let border = vec![(0, ellipse(Vec3::X, a, b, 0.0, TAU))];
    let step = Extrude { place: Frame::WORLD, borders: &[border], start: 0.0, end: h, taper: [0.0; 2], solid: true };
    let body = extrude(&mut shapes, &step).unwrap();
    assert!(has_spline_faces(&shapes, &body), "the wall of an ellipse is a spline surface");
    for place in [Matrix::IDENTITY, askew(v(30.0, -20.0, 10.0))] {
        let reach = Reach::placed(&shapes, &[(&body, place)]).unwrap();
        let error = worst(&reach, &place, |d| (a * d.x).hypot(b * d.y) + (h * d.z).max(0.0));
        println!("extruded ellipse: largest error {error:.1e} mm");
        assert!(error < 1e-8, "{error}");
        let found = timed("box", || reach.smallest_box(Least::Volume).unwrap());
        for (size, exact) in [(found.size.x, 2.0 * a), (found.size.y, h), (found.size.z, 2.0 * b)] {
            assert!((size - exact).abs() < 1e-6, "{found:?}");
        }
        let ball = timed("ball", || reach.smallest_ball().unwrap());
        assert!((ball.radius - a.hypot(h / 2.0)).abs() < 1e-6, "{ball:?}");
        let rod = timed("cylinder", || reach.smallest_cylinder(LeastRound::Radius).unwrap());
        // Across the ellipse the bar has the radius a; along y the cross-section is 2a by h, a little wider.
        assert!(rod.radius <= a * (1.0 + 1e-8), "{rod:?}");
    }
}

/// Half an ellipse turned about y: an ellipsoid with the radius `a` about the axis and `c` along it.
fn ellipsoid(shapes: &mut Shapes, a: f64, c: f64) -> Body {
    let curve = if c > a { ellipse(Vec3::Y, c, a, PI, TAU) } else { ellipse(Vec3::X, a, c, -FRAC_PI_2, FRAC_PI_2) };
    let axis = Segment { curve: Curve::Line { origin: v(0.0, c, 0.0), direction: -Vec3::Y }, start: 0.0, end: 2.0 * c };
    let border = vec![(0, curve), (1, axis)];
    let step = Revolve {
        place: Frame::WORLD,
        borders: &[border],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Y },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    revolve(shapes, &step).unwrap()
}

#[test]
fn an_ellipsoid() {
    for (a, c) in [(5.0, 12.0), (12.0, 5.0)] {
        let mut shapes = Shapes::default();
        let body = ellipsoid(&mut shapes, a, c);
        assert!(has_spline_faces(&shapes, &body));
        let place = askew(v(3.0, 4.0, -5.0));
        let reach = Reach::placed(&shapes, &[(&body, place)]).unwrap();
        let error = worst(&reach, &place, |d| ((a * d.x).powi(2) + (c * d.y).powi(2) + (a * d.z).powi(2)).sqrt());
        println!("ellipsoid {a} by {c}: largest error {error:.1e} mm");
        assert!(error < 1e-8, "{error}");
        let found = timed("box", || reach.smallest_box(Least::Volume).unwrap());
        assert!((found.volume - 8.0 * a * a * c).abs() < 1e-6 * found.volume, "{found:?}");
        let ball = timed("ball", || reach.smallest_ball().unwrap());
        assert!((ball.radius - a.max(c)).abs() < 1e-6, "{ball:?}");
        let rod = timed("cylinder", || reach.smallest_cylinder(LeastRound::Volume).unwrap());
        println!("  cylinder {:.9} by {:.9}", rod.radius, rod.height);
        assert!((rod.volume - 2.0 * PI * a * a * c).abs() < 1e-5 * rod.volume, "{rod:?}");
    }
}

/// A horn: circles that become smaller along a way that bends.
fn horn(shapes: &mut Shapes) -> Body {
    let stations = [(0.0, 0.0, 0.0, 10.0), (3.0, 18.0, 0.35, 7.0), (12.0, 33.0, 0.8, 4.5), (26.0, 41.0, 1.35, 2.0)];
    let borders: Vec<_> = stations
        .iter()
        .map(|&(.., radius)| {
            let curve = Curve::Circle { frame: Frame::WORLD, radius };
            [vec![(0, Segment { curve, start: 0.0, end: TAU })]]
        })
        .collect();
    let sections: Vec<Section> = stations
        .iter()
        .zip(&borders)
        .map(|(&(x, z, lean, _), border)| {
            let normal = v(f64::sin(lean), 0.0, f64::cos(lean));
            let place = Frame::new(v(x, 0.0, z), normal, Vec3::Y).unwrap();
            Section { place, borders: border }
        })
        .collect();
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true }).unwrap()
}

/// The highest place along `up` of the spline faces, by ever finer grids of their parameters: a way of its own.
fn dense(surfaces: &[(&Surface, Vec<Vec3>)], up: Vec3) -> f64 {
    let mut best = f64::NEG_INFINITY;
    for (surface, grid) in surfaces {
        let Surface::Spline(spline) = surface else { continue };
        let ((u0, u1), (v0, v1)) = (spline.domain_u(), spline.domain_v());
        let mut top = (0, f64::NEG_INFINITY);
        for (i, p) in grid.iter().enumerate() {
            if up.dot(*p) > top.1 {
                top = (i, up.dot(*p));
            }
        }
        let (mut u, mut w) = (top.0 / (GRID + 1), top.0 % (GRID + 1));
        let mut at = (u0 + (u1 - u0) * u as f64 / GRID as f64, v0 + (v1 - v0) * w as f64 / GRID as f64);
        let mut step = ((u1 - u0) / GRID as f64, (v1 - v0) / GRID as f64);
        let mut high = top.1;
        for _ in 0..6 {
            let centre = at;
            for i in 0..=20 {
                for j in 0..=20 {
                    (u, w) = (i, j);
                    let s = (centre.0 + step.0 * (u as f64 / 10.0 - 1.0)).clamp(u0, u1);
                    let t = (centre.1 + step.1 * (w as f64 / 10.0 - 1.0)).clamp(v0, v1);
                    let height = up.dot(spline.point(s, t));
                    if height > high {
                        (high, at) = (height, (s, t));
                    }
                }
            }
            step = (step.0 / 10.0, step.1 / 10.0);
        }
        best = best.max(high);
    }
    best
}

const GRID: usize = 600;

#[test]
fn a_lofted_horn() {
    let mut shapes = Shapes::default();
    let body = horn(&mut shapes);
    assert!(has_spline_faces(&shapes, &body));
    let faces = topology(&shapes, &body).unwrap().faces;
    let surfaces: Vec<(&Surface, Vec<Vec3>)> = faces
        .iter()
        .map(|f| &shapes.surfaces[f.surface as usize])
        .filter_map(|surface| {
            let Surface::Spline(spline) = surface else { return None };
            let ((u0, u1), (v0, v1)) = (spline.domain_u(), spline.domain_v());
            let grid = (0..(GRID + 1) * (GRID + 1))
                .map(|i| {
                    let (a, b) = ((i / (GRID + 1)) as f64 / GRID as f64, (i % (GRID + 1)) as f64 / GRID as f64);
                    spline.point(u0 + (u1 - u0) * a, v0 + (v1 - v0) * b)
                })
                .collect();
            Some((surface, grid))
        })
        .collect();
    let reach = Reach::new(&shapes, &[&body]).unwrap();
    let (mut below, mut above) = (0.0f64, 0.0f64);
    for d in directions(300).chain([Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z]) {
        let difference = reach.reach(d).unwrap().distance - dense(&surfaces, d);
        below = below.max(-difference);
        above = above.max(difference);
    }
    println!("horn: reach is up to {below:.1e} mm below and {above:.1e} mm above the dense places");
    assert!(below < 1e-7 && above < 1e-6, "{below} {above}");
    // The smallest ones hold the dense places.
    let found = timed("box", || reach.smallest_box(Least::Volume).unwrap());
    let ball = timed("ball", || reach.smallest_ball().unwrap());
    let rod = timed("cylinder", || reach.smallest_cylinder(LeastRound::Volume).unwrap());
    for p in surfaces.iter().flat_map(|s| &s.1) {
        assert!(found.holds(*p, 1e-6), "{p:?} outside of {found:?}");
        assert!((*p - ball.centre).length() <= ball.radius + 1e-6, "{p:?} outside of {ball:?}");
        let from = *p - rod.frame.origin;
        let along = from.dot(rod.frame.z);
        assert!(along.abs() <= rod.height / 2.0 + 1e-6 && (from - rod.frame.z * along).length() <= rod.radius + 1e-6);
    }
    let upright = reach.box_along(&Frame::WORLD).unwrap().size();
    assert!(found.volume <= upright.x * upright.y * upright.z * (1.0 + 1e-9));
}

#[test]
fn a_crest_lower_than_the_facets_are_fine() {
    // A disc about y whose top rises by less than a micrometre of 0.002 mm in a ring inside of its face: no edge
    // runs along the crest, and facets may pass it by.
    for rise in [0.0012, 0.0004, 3e-5] {
        let pole = |x: f64, y: f64| v(x, y, 0.0);
        let top = Spline {
            degree: 3,
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0, 1.0, 1.0, 1.0],
            points: vec![
                pole(20.0, 10.0),
                pole(17.0, 10.0),
                pole(14.0, 10.0 + rise),
                pole(6.0, 10.0 + 0.37 * rise),
                pole(3.0, 10.0),
                pole(0.0, 10.0),
            ],
            weights: Vec::new(),
        };
        let crest = (0..=100_000).map(|i| top.point(f64::from(i) / 100_000.0).y).fold(0.0, f64::max);
        let line = |from: Vec3, to: Vec3| {
            let direction = (to - from).unit().unwrap_or(Vec3::X);
            let end = (to - from).length();
            Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end }
        };
        let border = vec![
            (0, line(pole(0.0, 0.0), pole(20.0, 0.0))),
            (1, line(pole(20.0, 0.0), pole(20.0, 10.0))),
            (2, Segment { curve: Curve::Spline(Arc::new(top)), start: 0.0, end: 1.0 }),
            (3, line(pole(0.0, 10.0), pole(0.0, 0.0))),
        ];
        let mut shapes = Shapes::default();
        let step = Revolve {
            place: Frame::WORLD,
            borders: &[border],
            axis: Axis { origin: Vec3::ZERO, direction: Vec3::Y },
            start: 0.0,
            end: TAU,
            solid: true,
        };
        let body = revolve(&mut shapes, &step).unwrap();
        let reach = Reach::new(&shapes, &[&body]).unwrap();
        let mesh = body.mesh.points.iter().map(|p| p.y).fold(0.0, f64::max);
        let found = reach.reach(Vec3::Y).unwrap().distance;
        println!("crest {rise}: reach {:.1e} mm off, the mesh points {:.1e} mm below", found - crest, crest - mesh);
        assert!((found - crest).abs() < 1e-8, "{found} instead of {crest}");
    }
}
