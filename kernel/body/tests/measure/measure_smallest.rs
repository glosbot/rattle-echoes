// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest box in any direction, and the box along any three axes, against formulas and brute force.

use body::measure::{Least, Patch, Proof, Reach, TurnedBox, box_along, smallest_box};
use body::{Body, Shapes, topology};
use feature::{Axis, End, Extrude, cone, cuboid, extrude, moved, pyramid, sphere, torus, turn};
use geom::{Curve, Frame, Segment};
use num::{Error, Fault, Matrix, Vec3};
use std::f64::consts::{PI, SQRT_2, TAU};

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A turn that is no special one, and a shift.
pub fn askew(shift: Vec3) -> Matrix {
    let one = turn(&Axis { origin: Vec3::ZERO, direction: v(1.0, 2.0, -0.5).unit().unwrap() }, 0.7).unwrap();
    let two = turn(&Axis { origin: Vec3::ZERO, direction: v(-0.3, 0.1, 1.0).unit().unwrap() }, 1.9).unwrap();
    one.then(&two).then(&Matrix { origin: shift, ..Matrix::IDENTITY })
}

pub fn block(shapes: &mut Shapes, at: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: at, ..Frame::WORLD }, size).unwrap()
}

pub fn bar(shapes: &mut Shapes, r: f64, h: f64) -> Body {
    let end = |z: f64| End { centre: v(0.0, 0.0, z), radius: r };
    cone(shapes, end(-h / 2.0), end(h / 2.0)).unwrap()
}

/// Thousands of places on the exact surfaces of the bodies, placed.
pub fn surface_points(shapes: &Shapes, placed: &[(&Body, Matrix)]) -> Vec<Vec3> {
    let mut points = Vec::new();
    let mut state = 12345u64;
    let mut random = move || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    for &(body, place) in placed {
        let parts = topology(shapes, body).unwrap();
        for face in 0..parts.faces.len() {
            let patch = Patch::new(shapes, &body.mesh, &parts, face).unwrap();
            let [u, v] = patch.range().unwrap();
            let mut found = 0;
            for _ in 0..4000 {
                let (a, b) = (u.0 + (u.1 - u.0) * random(), v.0 + (v.1 - v.0) * random());
                if let Some(p) = patch.point(a, b).filter(|_| patch.has(a, b)) {
                    points.push(place.point(p));
                    found += 1;
                    if found == 300 {
                        break;
                    }
                }
            }
        }
    }
    assert!(points.len() >= 300, "{}", points.len());
    points
}

pub fn alone<'a>(bodies: &[&'a Body]) -> Vec<(&'a Body, Matrix)> {
    bodies.iter().map(|&b| (b, Matrix::IDENTITY)).collect()
}

/// The box with the least volume, checked to hold the exact bodies.
fn held(shapes: &Shapes, placed: &[(&Body, Matrix)]) -> TurnedBox {
    let reach = Reach::placed(shapes, placed).unwrap();
    let found = reach.smallest_box(Least::Volume).unwrap();
    let size = found.size;
    for p in surface_points(shapes, placed) {
        assert!(found.holds(p, 1e-7 * size.x + 1e-9), "{p:?} lies outside of {found:?}");
    }
    let Frame { x, y, z, .. } = found.frame;
    assert!((x.cross(y) - z).length() < 1e-12 && x.dot(y).abs() < 1e-12 && (x.length() - 1.0).abs() < 1e-12);
    assert!(size.x >= size.y && size.y >= size.z && size.z >= 0.0);
    assert!((found.volume - size.x * size.y * size.z).abs() <= 1e-12 * found.volume);
    assert!(found.least <= found.volume * (1.0 + 1e-9), "{found:?}");
    found
}

fn has_size(found: &TurnedBox, mut expected: [f64; 3], tolerance: f64) {
    expected.sort_by(|a, b| b.total_cmp(a));
    let size = [found.size.x, found.size.y, found.size.z];
    for i in 0..3 {
        assert!((size[i] - expected[i]).abs() <= tolerance, "size {size:?}, expected {expected:?}");
    }
}

#[test]
fn a_box_turned_any_way_gives_itself_back() {
    for (size, shift) in [
        (v(30.0, 20.0, 5.0), v(3.0, -4.0, 7.0)),
        (v(100.0, 0.01, 0.01), Vec3::ZERO),
        (v(0.02, 0.01, 0.005), v(1.0, 2.0, 3.0)),
        (v(2000.0, 1000.0, 1.0), v(-1e5, 5e4, 1e5)),
    ] {
        let mut shapes = Shapes::default();
        let body = block(&mut shapes, Vec3::ZERO, size);
        let found = held(&shapes, &[(&body, askew(shift))]);
        let scale = size.x.max(1.0);
        has_size(&found, [size.x, size.y, size.z], 1e-8 * scale + 1e-10 * shift.length());
        assert!((found.frame.origin - shift).length() < 1e-7 * scale);
        assert_eq!(found.proof, Proof::Proven);
    }
}

#[test]
fn a_regular_tetrahedron_lies_in_a_cube() {
    // Its edges are the diagonals of the faces of the cube of side a / sqrt 2.
    for a in [10.0, 0.05, 700.0] {
        let mut shapes = Shapes::default();
        let body = pyramid(&mut shapes, &Frame::WORLD, 3, [a / 3.0f64.sqrt(), 0.0], a * (2.0f64 / 3.0).sqrt()).unwrap();
        let found = held(&shapes, &[(&body, askew(v(5.0, 6.0, 7.0)))]);
        let side = a / SQRT_2;
        has_size(&found, [side; 3], 1e-6 * a);
        assert_eq!(found.proof, Proof::EveryEdge);
    }
}

#[test]
fn an_octahedron_lies_in_a_cube_with_its_corners_on_the_faces() {
    // The largest regular octahedron in a unit cube has the edge 3 sqrt 2 / 4 (as for Prince Rupert's cube), so the
    // smallest cube around one of edge a has the side 2 sqrt 2 a / 3, its corners at 1/4 of the sides.
    let a = 12.0;
    let mut shapes = Shapes::default();
    let half = a / SQRT_2;
    let top = pyramid(&mut shapes, &Frame::WORLD, 4, [half, 0.0], half).unwrap();
    let down = Frame { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, ..Frame::WORLD };
    let bottom = pyramid(&mut shapes, &down, 4, [half, 0.0], half).unwrap();
    let found = held(&shapes, &[(&top, askew(Vec3::ZERO)), (&bottom, askew(Vec3::ZERO))]);
    has_size(&found, [2.0 * SQRT_2 * a / 3.0; 3], 1e-6 * a);
}

#[test]
fn round_bodies_keep_their_own_boxes() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(1.0, 2.0, 3.0), 7.0).unwrap();
    has_size(&held(&shapes, &alone(&[&ball])), [14.0; 3], 1e-9);
    let (r, h) = (4.0, 30.0);
    let rod = bar(&mut shapes, r, h);
    for place in [Matrix::IDENTITY, askew(v(20.0, -7.0, 3.0)), askew(v(1e5, 1e5, -1e5))] {
        let found = held(&shapes, &[(&rod, place)]);
        has_size(&found, [2.0 * r, 2.0 * r, h], 1e-6);
    }
    let (major, minor) = (20.0, 3.0);
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, major, minor).unwrap();
    let found = held(&shapes, &[(&ring, askew(v(4.0, 4.0, 4.0)))]);
    has_size(&found, [2.0 * (major + minor), 2.0 * (major + minor), 2.0 * minor], 1e-5);
}

#[test]
fn a_capsule_of_three_bodies() {
    let (r, l) = (3.0, 20.0);
    let mut shapes = Shapes::default();
    let parts = [
        bar(&mut shapes, r, l),
        sphere(&mut shapes, v(0.0, 0.0, l / 2.0), r).unwrap(),
        sphere(&mut shapes, v(0.0, 0.0, -l / 2.0), r).unwrap(),
    ];
    let place = askew(v(1.0, 1.0, 1.0));
    let placed: Vec<(&Body, Matrix)> = parts.iter().map(|b| (b, place)).collect();
    let found = held(&shapes, &placed);
    has_size(&found, [l + 2.0 * r, 2.0 * r, 2.0 * r], 1e-6);
}

#[test]
fn prisms_rest_flush_with_a_side() {
    // The smallest rectangle around a regular pentagon of circumradius R is 2 R sin 72 by R (1 + cos 36), around a
    // hexagon 2 R by sqrt 3 R.
    let (r, h) = (10.0, 40.0);
    let five = (2.0 * r * (0.4 * PI).sin(), r * (1.0 + (0.2 * PI).cos()));
    let six = (2.0 * r, 3.0f64.sqrt() * r);
    for (sides, (width, height)) in [(5, five), (6, six)] {
        let mut shapes = Shapes::default();
        let body = pyramid(&mut shapes, &Frame::WORLD, sides, [r, r], h).unwrap();
        let found = held(&shapes, &[(&body, askew(Vec3::ZERO))]);
        assert!((found.volume - width * height * h).abs() < 1e-7 * found.volume, "{sides}: {found:?}");
    }
}

#[test]
fn a_cone_is_not_larger_than_its_upright_box() {
    let (r, h) = (6.0, 10.0);
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let body = cone(&mut shapes, end(0.0, r), end(h, 0.0)).unwrap();
    let found = held(&shapes, &[(&body, askew(Vec3::ZERO))]);
    assert!(found.volume <= 4.0 * r * r * h * (1.0 + 1e-9), "{found:?}");
}

/// Small blocks at places chosen by a fixed generator: a group with a hull in general position.
fn scattered(shapes: &mut Shapes, seed: u64, count: usize) -> Vec<Body> {
    let mut state = seed;
    let mut random = move || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    (0..count)
        .map(|_| {
            let at = v(40.0 * random(), 25.0 * random(), 15.0 * random());
            block(shapes, at, v(1.0, 1.0, 1.0))
        })
        .collect()
}

#[test]
fn no_rotation_of_a_fine_grid_is_better() {
    for seed in [1, 2, 3] {
        let mut shapes = Shapes::default();
        let bodies = scattered(&mut shapes, seed, 6);
        let placed = alone(&bodies.iter().collect::<Vec<_>>());
        let found = held(&shapes, &placed);
        let points: Vec<Vec3> = bodies.iter().flat_map(|b| b.mesh.points.iter().copied()).collect();
        let mut best = f64::INFINITY;
        // Every third axis direction of a grid of 2 degrees, and every turn about it in steps of 2 degrees.
        let steps = 45;
        for i in 0..steps {
            let up = (i as f64 + 0.5) / steps as f64 * PI / 2.0;
            for j in 0..4 * steps {
                let around = TAU * j as f64 / (4 * steps) as f64;
                let n = v(up.sin() * around.cos(), up.sin() * around.sin(), up.cos());
                let u = v(-around.sin(), around.cos(), 0.0);
                let w = n.cross(u);
                for k in 0..steps {
                    let (s, c) = (k as f64 / steps as f64 * PI / 2.0).sin_cos();
                    let axes = [n, u * c + w * s, w * c - u * s];
                    let volume: f64 = axes
                        .iter()
                        .map(|&a| {
                            let (low, high) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &p| {
                                (l.min(a.dot(p)), h.max(a.dot(p)))
                            });
                            high - low
                        })
                        .product();
                    best = best.min(volume);
                }
            }
        }
        assert!(found.volume <= best * (1.0 + 1e-9), "{} against {best}", found.volume);
        // The grid comes near: a sign that both look at the same thing.
        assert!(found.volume > 0.9 * best, "{} against {best}", found.volume);
    }
}

#[test]
fn the_least_area_is_not_the_least_volume() {
    let mut shapes = Shapes::default();
    let body =
        pyramid(&mut shapes, &Frame::WORLD, 3, [10.0 / 3.0f64.sqrt(), 0.0], 10.0 * (2.0f64 / 3.0).sqrt()).unwrap();
    let reach = Reach::new(&shapes, &[&body]).unwrap();
    let by_volume = reach.smallest_box(Least::Volume).unwrap();
    let by_area = reach.smallest_box(Least::Area).unwrap();
    assert!(by_area.area <= by_volume.area * (1.0 + 1e-9));
    assert!(by_volume.volume <= by_area.volume * (1.0 + 1e-9));
}

#[test]
fn a_surface_body_and_a_flat_one() {
    // A tube without ends, 5 mm wide and 12 mm long.
    let mut shapes = Shapes::default();
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 2.5 };
    let border = vec![(0, Segment { curve: circle, start: 0.0, end: TAU })];
    let step =
        Extrude { place: Frame::WORLD, borders: &[border], start: 0.0, end: 12.0, taper: [0.0; 2], solid: false };
    let tube = extrude(&mut shapes, &step).unwrap();
    assert!(!tube.solid);
    let found = held(&shapes, &[(&tube, askew(Vec3::ZERO))]);
    has_size(&found, [12.0, 5.0, 5.0], 1e-6);
}

#[test]
fn a_box_along_any_axes_is_exact() {
    let mut shapes = Shapes::default();
    let rod = bar(&mut shapes, 4.0, 30.0);
    let axis = v(1.0, 1.0, 1.0).unit().unwrap();
    let frame = Frame::new(v(1.0, 2.0, 3.0), axis, Vec3::X).unwrap();
    let found = box_along(&shapes, &[&rod], &frame).unwrap();
    // The cylinder along a slanted direction d: |d . axis| h / 2 + r sqrt(1 - (d . axis)^2).
    for (i, d) in [frame.x, frame.y, frame.z].into_iter().enumerate() {
        let half = d.z.abs() * 15.0 + 4.0 * (1.0 - d.z * d.z).sqrt();
        let from = d.dot(frame.origin);
        let pick = |p: Vec3| [p.x, p.y, p.z][i];
        assert!((pick(found.min) - (-half - from)).abs() < 2e-6, "{i}: {found:?}");
        assert!((pick(found.max) - (half - from)).abs() < 2e-6, "{i}: {found:?}");
    }
    let copy = moved(&mut shapes, &rod, &askew(v(3.0, 0.0, 0.0))).unwrap();
    let a = box_along(&shapes, &[&copy], &Frame::WORLD).unwrap();
    let reach = Reach::placed(&shapes, &[(&rod, askew(v(3.0, 0.0, 0.0)))]).unwrap();
    let b = reach.box_along(&Frame::WORLD).unwrap();
    assert!((a.min - b.min).length() < 1e-9 && (a.max - b.max).length() < 1e-9);
}

#[test]
fn wrong_input_is_refused() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, v(1.0, 2.0, 3.0));
    let fault = |r: Result<_, Error>| r.map(|_: ()| ()).unwrap_err().fault;
    let empty = Body { mesh: Default::default(), solid: true };
    assert_eq!(fault(smallest_box(&shapes, &[&empty], Least::Volume).map(|_| ())), Fault::Refused);
    assert_eq!(fault(smallest_box(&shapes, &[], Least::Volume).map(|_| ())), Fault::Refused);
    let mut frame = Frame::WORLD;
    frame.x.x = f64::NAN;
    assert_eq!(fault(box_along(&shapes, &[&body], &frame).map(|_| ())), Fault::Argument);
    let stretched = Matrix { x: v(2.0, 0.0, 0.0), ..Matrix::IDENTITY };
    assert_eq!(fault(Reach::placed(&shapes, &[(&body, stretched)]).map(|_| ())), Fault::Refused);
    let lost = Matrix { origin: v(f64::INFINITY, 0.0, 0.0), ..Matrix::IDENTITY };
    assert_eq!(fault(Reach::placed(&shapes, &[(&body, lost)]).map(|_| ())), Fault::Argument);
    let reach = Reach::new(&shapes, &[&body]).unwrap();
    assert_eq!(fault(reach.reach(Vec3::ZERO).map(|_| ())), Fault::Argument);
    assert_eq!(fault(reach.farthest(v(f64::NAN, 0.0, 0.0)).map(|_| ())), Fault::Argument);
}
