// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outline of turned bodies against formulas.

use body::{Body, Shapes, cut, join, measure, topology};
use feature::{
    Axis, End, Loft, Revolve, Section, cone, cuboid, loft, moved, revolve, sphere, spun_profile, torus, turn,
};
use geom::{Curve, Frame, Segment, Spline};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};

const Z: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn outline(shapes: &Shapes, body: &Body, axis: &Axis) -> Result<Vec<Vec<Segment>>> {
    spun_profile(shapes, body, &topology(shapes, body)?, axis, 1e-6)
}

/// Outlines have to begin and end on the axis and to hang together.
fn hang_together(outlines: &[Vec<Segment>]) {
    for outline in outlines {
        let (from, to) = (outline[0].start_point(), outline[outline.len() - 1].end_point());
        assert!(from.y.abs() < 1e-9 && to.y.abs() < 1e-9, "{from:?} {to:?}");
        for pair in outline.windows(2) {
            let gap = (pair[0].end_point() - pair[1].start_point()).length();
            assert!(gap < 1e-5, "a gap of {gap} at {:?}", pair[1].start_point());
        }
    }
}

/// The outlines turned back into bodies, and their volume.
fn turned(outlines: &[Vec<Segment>]) -> f64 {
    hang_together(outlines);
    let mut shapes = Shapes::default();
    let mut volume = 0.0;
    for outline in outlines {
        let (from, to) = (outline[0].start_point(), outline[outline.len() - 1].end_point());
        let axis = Curve::Line { origin: to, direction: -Vec3::X };
        let mut border: Vec<(u32, Segment)> = (0..).zip(outline.iter().cloned()).collect();
        border.push((99, Segment { curve: axis, start: 0.0, end: to.x - from.x }));
        // Counter-clockwise: the way along the axis comes back
        let border: Vec<(u32, Segment)> = border.into_iter().rev().map(|(n, piece)| (n, piece.reversed())).collect();
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::X };
        let step = Revolve { place: Frame::WORLD, borders: &[border], axis, start: 0.0, end: TAU, solid: true };
        let body = revolve(&mut shapes, &step).unwrap();
        volume += measure(&shapes, &body).unwrap().volume;
    }
    volume
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 2e-6 * b.abs().max(1.0), "{a} instead of {b}");
}

/// Compares outlines with the mesh of the body, which lies within 0.002 mm of it: at every height the outline goes round
/// the mesh, and it does so closely. No piece may be shorter than `least`.
fn tight(body: &Body, axis: &Axis, outlines: &[Vec<Segment>], least: f64) {
    const ROOM: f64 = 0.004;
    hang_together(outlines);
    let along = axis.direction.unit().unwrap();
    let place = |p: Vec3| {
        let way = p - axis.origin;
        at(way.dot(along), (way - along * way.dot(along)).length(), 0.0)
    };
    let mesh = &body.mesh;
    let places: Vec<Vec3> = mesh.points.iter().map(|&p| place(p)).collect();
    let farthest = |height: f64| {
        let mut far: f64 = 0.0;
        for t in &mesh.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (p, q) = (mesh.points[a as usize], mesh.points[b as usize]);
                let (from, to) = (places[a as usize].x - height, places[b as usize].x - height);
                if from * to <= 0.0 && from != to {
                    far = far.max(place(p + (q - p) * (from / (from - to))).y);
                }
            }
        }
        far
    };
    for piece in outlines.iter().flatten() {
        assert!(piece.length() >= least, "a sliver of {} mm at {:?}", piece.length(), piece.start_point());
        let (from, to) = (piece.start_point(), piece.end_point());
        // So little height shows nothing in a mesh
        if (to.x - from.x).abs() < 0.005 {
            continue;
        }
        for i in 1..8 {
            let t = piece.start + (piece.end - piece.start) * f64::from(i) / 8.0;
            let [p, by, _] = piece.curve.derivatives(t);
            // Near a flat end a little of height is much of width
            let room = ROOM * (1.0 + (by.y / by.x).abs());
            let far = farthest(p.x);
            assert!(p.y >= far - 1e-6 - ROOM, "{p:?} is short of {far}");
            // The mesh may end before the body does
            let far = far.max(farthest(p.x - ROOM)).max(farthest(p.x + ROOM));
            assert!(p.y <= far + room, "{p:?} is beyond {far}");
        }
    }
}

/// Numbers between -1 and 1, always the same ones.
struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / f64::from(1_u32 << 30) - 1.0
    }

    fn way(&mut self) -> Vec3 {
        at(self.next(), self.next(), self.next() + 0.01).unit().unwrap()
    }
}

/// A block between two corners.
fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Body {
    let size = high - low;
    let body = cuboid(shapes, &Frame::WORLD, size).unwrap();
    let corner = body.mesh.points.iter().fold(at(1e9, 1e9, 1e9), |a, b| at(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)));
    moved(shapes, &body, &num::Matrix { origin: low - corner, ..num::Matrix::IDENTITY }).unwrap()
}

fn pin(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

#[test]
fn a_block_around_its_middle_axis() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, at(-20.0, -15.0, 3.0), at(20.0, 15.0, 13.0));
    let found = outline(&shapes, &body, &Z).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].len(), 3);
    near(turned(&found), PI * 625.0 * 10.0);
}

#[test]
fn a_cube_on_its_tip_gives_a_hyperbola() {
    // On its tip: six edges meet the axis, the other six turn into one hyperbola that is nearest halfway up
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, at(0.0, 0.0, 0.0), at(10.0, 10.0, 10.0));
    let axis = Axis { origin: Vec3::ZERO, direction: at(1.0, 1.0, 1.0).unit().unwrap() };
    let found = outline(&shapes, &cube, &axis).unwrap();
    assert_eq!(found.len(), 1);
    near(turned(&found), PI * 1000.0 / 3.0_f64.sqrt());
    // Up along an edge, along a hyperbola, and down
    assert_eq!(found[0].len(), 3, "{:?}", found[0]);
    let middle = found[0][1].curve.point((found[0][1].start + found[0][1].end) / 2.0);
    let right = at(10.0 / 3.0_f64.sqrt() * 1.5, 10.0 / 2.0_f64.sqrt(), 0.0);
    assert!((middle - right).length() < 1e-9, "{middle:?}");
}

#[test]
fn round_bodies_beside_the_axis() {
    let mut shapes = Shapes::default();
    // A ball beside the axis: a round bar with half a ball's section on it. Pappus for the outer half of the disc
    let (d, r) = (12.0, 5.0);
    let ball = sphere(&mut shapes, at(d, 0.0, 7.0), r).unwrap();
    let found = outline(&shapes, &ball, &Z).unwrap();
    let half = PI * r * r / 2.0;
    let volume = PI * d * d * 2.0 * r + TAU * half * (d + 4.0 * r / (3.0 * PI));
    // Between the axis and the middle of the ball stands a full cylinder, beyond it the half disc
    near(turned(&found), volume);
    assert!(found[0].iter().any(|piece| matches!(piece.curve, Curve::Circle { .. })));

    let bar = pin(&mut shapes, at(3.0, 4.0, 0.0), at(3.0, 4.0, 10.0), 2.0);
    near(turned(&outline(&shapes, &bar, &Z).unwrap()), PI * 49.0 * 10.0);

    let ring = torus(&mut shapes, &Z, 20.0, 5.0).unwrap();
    let half = PI * 25.0 / 2.0;
    near(turned(&outline(&shapes, &ring, &Z).unwrap()), PI * 400.0 * 10.0 + TAU * half * (20.0 + 20.0 / (3.0 * PI)));
}

#[test]
fn round_bodies_around_the_axis() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, at(0.0, 0.0, 4.0), 5.0).unwrap();
    let found = outline(&shapes, &ball, &Z).unwrap();
    assert_eq!(found[0].len(), 1);
    near(turned(&found), 4.0 / 3.0 * PI * 125.0);
    // Without its top half it is the lower one, whatever stands inside
    let knife = block(&mut shapes, at(-9.0, -9.0, 4.0), at(9.0, 9.0, 20.0));
    let cup = cut(&shapes, &ball, &[&knife]).unwrap();
    near(turned(&outline(&shapes, &cup, &Z).unwrap()), 2.0 / 3.0 * PI * 125.0);
}

#[test]
fn a_pin_at_a_slant() {
    let mut shapes = Shapes::default();
    // Its middle line meets the axis at 30 degrees. The surface of the pin is farthest where the level through it, an
    // ellipse, is longest: in the plane of both axes. So the outline is that of the rectangle in that plane, turned.
    let way = at(0.5, 0.0, 0.75_f64.sqrt());
    let body = pin(&mut shapes, Vec3::ZERO, way * 30.0, 2.0);
    let found = outline(&shapes, &body, &Z).unwrap();
    let highest = found[0].iter().map(|piece| piece.end_point().y).fold(0.0, f64::max);
    assert!((highest - (15.0 + 2.0 * 0.75_f64.sqrt())).abs() < 1e-9, "{highest}");
    // A step, the wall, an end that lies on a ball around the origin, a step
    assert_eq!(found[0].len(), 4, "{:?}", found[0]);
    tight(&body, &Z, &found, 0.01);
    // Beside the axis nothing has a name: compare with a fine search on the exact pin
    let from = at(6.0, 3.0, -4.0);
    let body = pin(&mut shapes, from, from + way * 30.0, 2.0);
    let found = outline(&shapes, &body, &Z).unwrap();
    let side = Vec3::Y;
    let up = way.cross(side);
    for piece in found.iter().flatten() {
        for i in 1..20 {
            let p = piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 20.0);
            if matches!(piece.curve, Curve::Line { direction, .. } if direction.x.abs() < 1e-9) {
                continue;
            }
            let mut best: f64 = 0.0;
            for k in 0..20_000 {
                let angle = TAU * f64::from(k) / 20_000.0;
                let foot = from + side * (2.0 * angle.cos()) + up * (2.0 * angle.sin());
                let s = (p.x - foot.z) / way.z;
                let q = if (0.0..=30.0).contains(&s) {
                    foot + way * s
                } else {
                    continue;
                };
                best = best.max(q.x.hypot(q.y));
            }
            // The end faces: a level cuts them in a chord whose ends lie on their circles
            assert!(p.y >= best - 1e-6, "{p:?} below {best}");
            if s_inside(p.x, from.z, way.z) {
                assert!(p.y <= best + 1e-4, "{p:?} above {best}");
            }
        }
    }
}

/// Levels that meet the wall of the pin all around, and none of its ends.
fn s_inside(height: f64, from: f64, rise: f64) -> bool {
    height > from + 1.5 && height < from + 30.0 * rise - 1.5
}

#[test]
fn parts_with_a_gap_between_them_and_steps() {
    let mut shapes = Shapes::default();
    let low = pin(&mut shapes, Vec3::ZERO, Vec3::Z * 5.0, 10.0);
    let step = pin(&mut shapes, Vec3::Z * 3.0, Vec3::Z * 9.0, 4.0);
    let body = join(&shapes, &[&low, &step]).unwrap();
    let found = outline(&shapes, &body, &Z).unwrap();
    assert_eq!(found[0].len(), 5);
    near(turned(&found), PI * (500.0 + 64.0));
    // The same twice, turned upside down and far behind
    let up = turn(&Axis { origin: Vec3::Z * 20.0, direction: Vec3::X }, PI).unwrap();
    let other = moved(&mut shapes, &body, &up).unwrap();
    let mut both = body.clone();
    let count = both.mesh.points.len() as u32;
    both.mesh.points.extend(&other.mesh.points);
    both.mesh.triangles.extend(other.mesh.triangles.iter().map(|t| t.map(|p| p + count)));
    both.mesh.surfaces.extend(&other.mesh.surfaces);
    let found = outline(&shapes, &both, &Z).unwrap();
    assert_eq!(found.len(), 2);
    near(turned(&found), 2.0 * PI * (500.0 + 64.0));
}

#[test]
fn a_ring_across_the_axis() {
    // A ring whose own axis stands square to this one and meets it: a level at height h goes out to where the ring is
    // widest, in the plane of the ring: R + r at h = 0 as a circle of that radius, seen as sqrt((R + r)² - h²)
    let mut shapes = Shapes::default();
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::X }, 20.0, 5.0).unwrap();
    let found = outline(&shapes, &ring, &Z).unwrap();
    near(turned(&found), 4.0 / 3.0 * PI * 25.0_f64.powi(3));
}

/// An egg-shaped outline of one spline, with its centre in the middle.
fn egg(wide: f64, high: f64) -> Vec<(u32, Segment)> {
    let points: Vec<Vec3> = (0..12)
        .map(|i| {
            let turn = TAU * f64::from(i) / 12.0;
            at(wide * turn.cos() * (1.0 + 0.2 * turn.sin()), high * turn.sin(), 0.0)
        })
        .collect();
    let spline = Spline::fitted(&points, true, [None; 2]).unwrap();
    let (start, end) = spline.domain();
    vec![(0, Segment { curve: Curve::Spline(std::sync::Arc::new(spline)), start, end })]
}

/// A loft from one egg to another, along z.
fn horn(shapes: &mut Shapes, aside: Vec3) -> Body {
    let place = |by: f64| Frame { origin: aside * by + Vec3::Z * (30.0 * by), ..Frame::WORLD };
    let borders = [vec![egg(9.0, 6.0)], vec![egg(4.0, 7.0)], vec![egg(8.0, 5.0)]];
    let sections: Vec<Section> =
        (0..).zip(&borders).map(|(i, borders)| Section { place: place(f64::from(i) / 2.0), borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    loft(shapes, &step).unwrap()
}

#[test]
fn bodies_of_splines() {
    let mut shapes = Shapes::default();
    let bodies = [horn(&mut shapes, at(6.0, 3.0, 0.0)), horn(&mut shapes, at(5.0, 0.0, 0.0)), {
        let borders = [egg(3.0, 5.0)];
        let axis = Axis { origin: Vec3::X * 12.0, direction: Vec3::Y };
        let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
        revolve(&mut shapes, &step).unwrap()
    }];
    let slant = at(0.3, -0.2, 1.0);
    let axes = [
        (Vec3::ZERO, Vec3::Z),
        (at(-14.0, 0.0, 2.0), Vec3::Z),
        (at(2.0, 9.0, -3.0), slant),
        (at(5.0, 1.0, 9.0), Vec3::X),
    ];
    for (i, body) in bodies.iter().enumerate() {
        for (k, (origin, direction)) in axes.into_iter().enumerate() {
            let axis = Axis { origin, direction };
            let found = outline(&shapes, body, &axis).unwrap_or_else(|error| panic!("{i} {k}: {error:?}"));
            tight(body, &axis, &found, 0.003);
        }
    }
}

#[test]
fn far_away_and_tiny() {
    // The same pin, 100 m from the origin, and a thousand times smaller and larger
    let volume = |size: f64, away: Vec3| {
        let mut shapes = Shapes::default();
        let from = away + at(6.0, 3.0, -4.0) * size;
        let body = pin(&mut shapes, from, from + at(9.0, 4.0, 20.0) * size, 2.0 * size);
        let axis = Axis { origin: away, direction: at(0.1, 0.0, 1.0) };
        turned(&outline(&shapes, &body, &axis).unwrap()) / size.powi(3)
    };
    let ordinary = volume(1.0, Vec3::ZERO);
    near(volume(1.0, at(1e5, -1e5, 1e5)), ordinary);
    near(volume(30.0, Vec3::ZERO), ordinary);
    // Within 0.000001 mm of 0.1 mm
    let tiny = volume(0.05, Vec3::ZERO);
    assert!((tiny / ordinary - 1.0).abs() < 1e-4, "{tiny} instead of {ordinary}");
}

#[test]
fn surface_bodies() {
    let mut shapes = Shapes::default();
    // A tube wall alone has a height at every distance, and its outline goes out and back
    let line = |from: Vec3, to: Vec3| {
        let way = to - from;
        vec![(
            0,
            Segment {
                curve: Curve::Line { origin: from, direction: way.unit().unwrap() },
                start: 0.0,
                end: way.length(),
            },
        )]
    };
    let mut wall = |from: Vec3, to: Vec3| {
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
        let borders = [line(from, to)];
        let step = Revolve { place: Frame::WORLD, borders: &borders, axis, start: 0.0, end: TAU, solid: false };
        revolve(&mut shapes, &step).unwrap()
    };
    let tube = wall(at(5.0, 0.0, 0.0), at(5.0, 8.0, 0.0));
    let disc = wall(at(2.0, 3.0, 0.0), at(5.0, 3.0, 0.0));
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    near(turned(&outline(&shapes, &tube, &axis).unwrap()), PI * 200.0);
    assert_eq!(outline(&shapes, &disc, &axis).unwrap_err().fault, Fault::Refused);
}

#[test]
fn what_is_refused() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, at(-5.0, -5.0, 0.0), at(5.0, 5.0, 5.0));
    let faces = topology(&shapes, &body).unwrap();
    let fault = |axis: &Axis, limit: f64| spun_profile(&shapes, &body, &faces, axis, limit).unwrap_err().fault;
    assert_eq!(fault(&Axis { origin: Vec3::ZERO, direction: Vec3::ZERO }, 1e-6), Fault::Argument);
    assert_eq!(fault(&Z, 0.0), Fault::Argument);
    assert_eq!(fault(&Z, f64::NAN), Fault::Argument);
    let empty = Body { mesh: body::Mesh::default(), solid: true };
    let none = topology(&shapes, &empty).unwrap();
    assert_eq!(spun_profile(&shapes, &empty, &none, &Z, 1e-6).unwrap_err().fault, Fault::Refused);
}

#[test]
fn bodies_at_any_slant() {
    let mut numbers = Numbers(7);
    for round in 0..40 {
        let mut shapes = Shapes::default();
        let place = |numbers: &mut Numbers, size: f64| at(numbers.next(), numbers.next(), numbers.next()) * size;
        let (from, way) = (place(&mut numbers, 20.0), numbers.way());
        let long = 12.0 + 8.0 * numbers.next();
        let radius = 3.0 + 2.0 * numbers.next();
        let body = match round % 5 {
            0 => pin(&mut shapes, from, from + way * long, radius),
            1 => {
                let end = End { centre: from + way * long, radius: 0.6 * radius };
                cone(&mut shapes, End { centre: from, radius }, end).unwrap()
            }
            2 => torus(&mut shapes, &Axis { origin: from, direction: way }, 9.0, radius).unwrap(),
            3 => {
                let block = block(&mut shapes, from, from + at(long, 7.0, 11.0));
                let pin = pin(&mut shapes, from + at(3.0, 3.0, 5.0), from + at(3.0, 3.0, 5.0) + way * 25.0, 2.0);
                join(&shapes, &[&block, &pin]).unwrap()
            }
            _ => {
                let ball = sphere(&mut shapes, from, 6.0).unwrap();
                let pin = pin(&mut shapes, from, from + way * 20.0, 2.0);
                join(&shapes, &[&ball, &pin]).unwrap()
            }
        };
        let axis = Axis { origin: place(&mut numbers, 8.0), direction: numbers.way() };
        let found = outline(&shapes, &body, &axis).unwrap_or_else(|error| panic!("{round}: {error:?}"));
        // Where the farthest line on a wall comes to its end circle right beside the lowest place of that, the short arc
        // between them is real: 0.0034 mm in round 21
        tight(&body, &axis, &found, 0.003);
    }
}

/// A pin that points away from the axis ends in a circle, and a block across it leaves two arcs of that, each the same on
/// both sides of its lowest or highest place. The way up such an arc is the way down again.
#[test]
fn arcs_that_turn_in_their_middle() {
    for radius in [6.0, 6.5, 7.0, 7.25, 8.0] {
        for half in [2.0, 3.0, 4.5, 5.0] {
            for far in [16.0, 97.3, 185.0723] {
                let mut shapes = Shapes::default();
                let one = pin(&mut shapes, at(far - 16.0, 0.0, 0.0), at(far, 0.0, 0.0), radius);
                let other = block(&mut shapes, at(far - 3.0, -11.0, -half), at(far + 2.0, 11.0, half));
                let body = join(&shapes, &[&one, &other]).unwrap();
                let found = outline(&shapes, &body, &Z).unwrap();
                tight(&body, &Z, &found, 1e-3);
                // At the height of the arcs its ends are farthest, not its middle
                let highest = found.iter().flatten().map(|piece| piece.end_point().x).fold(0.0, f64::max);
                near(highest, radius);
            }
        }
    }
}
