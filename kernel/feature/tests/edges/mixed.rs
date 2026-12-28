// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outer and inner edges that go on into each other, rounded in one step. Each part ends at the third face as if the
//! other one were not there: what the inner parts add is joined, then what the outer parts take away is cut. So the
//! volume of both together is the sum of the two. All numbers are worked out by hand.

use crate::parts::*;
use crate::rounds::{corner, takes};
use body::Shapes;
use feature::{Loft, Section, loft};
use geom::{Curve, Frame, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// What a step added, or took away when it is negative.
#[track_caller]
fn adds(before: &Part, after: &Part, wanted: f64) {
    let got = after.volume() - before.volume();
    assert!((got - wanted).abs() <= 2e-5 * wanted.abs() + 5e-5, "adds {got}, by hand {wanted}");
}

/// The integral from a to b, with few steps for a smooth function.
fn few(a: f64, b: f64, steps: u32, height: impl Fn(f64) -> f64) -> f64 {
    let step = (b - a) / f64::from(steps);
    let part = |i: u32| {
        let from = a + step * f64::from(i);
        (height(from) + 4.0 * height(from + step / 2.0) + height(from + step)) * step / 6.0
    };
    (0..steps).map(part).sum()
}

/// The radius with which the rim of the plate is rounded first.
const RIM: f64 = 3.0;

/// A plate whose upper edge at x = 0 is rounded, and a block from the height `low` to 16 joined to it that hangs over
/// that edge. Both stand in the frame `place`.
fn hanging_block(place: Frame, low: f64) -> Part {
    let mut shapes = Shapes::default();
    let outline = polygon(&[(-20.0, -15.0), (0.0, -15.0), (0.0, 15.0), (-20.0, 15.0)]);
    let body = placed(&mut shapes, place, &[outline], 0.0, 10.0);
    let mut plate = Part::new(shapes, body);
    let rim = plate.edges(|p| {
        let p = place.local(p);
        (p.z - 10.0).abs() < 1e-6 && p.x.abs() < 1e-6
    });
    let mut plate = plate.round(rim, RIM);
    let block = polygon(&[(-20.0, -8.0), (10.0, -8.0), (10.0, 0.0), (-20.0, 0.0)]);
    let block = placed(&mut plate.shapes, place, &[block], low, 16.0);
    let joined = body::join(&plate.shapes, &[&plate.body, &block]).expect("one body");
    Part::new(plate.shapes.clone(), joined)
}

/// The three edges of the foot in the plane y = 0 (a line of 17, a quarter circle of radius 3, a line of 3), and the
/// outer one below the block, 10 long.
fn foot_and_edge(part: &Part, place: Frame) -> [Vec<u32>; 2] {
    let foot = part.edges(|p| {
        let p = place.local(p);
        p.y.abs() < 1e-6 && p.x < 1e-6 && p.x > -19.9 && p.z > 4.0 + 1e-6 && p.z < 10.0 + 1e-6
    });
    let edge = part.edges(|p| {
        let p = place.local(p);
        p.y.abs() < 1e-6 && p.x > 1e-6 && (p.z - 4.0).abs() < 1e-6
    });
    assert_eq!((foot.len(), edge.len()), (3, 1));
    [foot, edge]
}

/// What the hollow rounding adds along the foot. Along the two lines it is the corner times 17 + 3. Around the rim it
/// is the corner times a quarter turn of its centre of area, which stands `middle` outside of the edge.
fn at_the_foot(radius: f64) -> f64 {
    let middle = radius * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
    20.0 * corner(radius) + FRAC_PI_2 * (RIM + middle) * corner(radius)
}

/// How many faces of each kind came: planes, cylinders, spheres, tori.
fn more(before: &Part, after: &Part) -> [i64; 4] {
    let (old, new) = (before.round_faces(), after.round_faces());
    std::array::from_fn(|kind| new[kind] as i64 - old[kind] as i64)
}

fn foot_of_a_block(place: Frame) {
    for radius in [0.5, 1.5] {
        let mut part = hanging_block(place, 4.0);
        let [foot, edge] = foot_and_edge(&part, place);
        let (added, taken) = (at_the_foot(radius), 10.0 * corner(radius));

        let inner = part.round(foot.clone(), radius);
        adds(&part, &inner, added);
        // Two cylinders along the lines and a torus around the rim. Their end at the height 4 lies in the underside and
        // is one face with it.
        assert_eq!(more(&part, &inner), [0, 2, 0, 1], "{radius}");

        let outer = part.round(edge.clone(), radius);
        adds(&part, &outer, -taken);
        assert_eq!(more(&part, &outer), [0, 1, 0, 0], "{radius}");

        let both = part.round([foot, edge].concat(), radius);
        adds(&part, &both, added - taken);
        // The three cylinders and the torus. Two flat pieces are new. The end of the inner rounding at the height 4 is
        // cut off from the underside, which now stops at y = -radius. And where the block is gone below y = 0, the side
        // of the inner rounding that lay against it is bare: it looks the other way than the side of the block.
        assert_eq!(more(&part, &both), [2, 3, 0, 1], "{radius}");
    }
}

#[test]
fn foot_of_a_tilted_block_over_a_rounded_rim_and_its_lower_edge() {
    let place = Frame::new(v(100.0, -50.0, 20.0), v(1.0, 2.0, 3.0), v(1.0, 1.0, -1.0)).expect("a frame");
    foot_of_a_block(place);
}

/// The result of such a step is a body like any other: it takes a further rounding, here of the upright edge at x = 10,
/// y = -8, which is 12 long.
#[test]
fn a_step_after_the_outer_and_inner_parts() {
    let mut part = hanging_block(Frame::WORLD, 4.0);
    let [foot, edge] = foot_and_edge(&part, Frame::WORLD);
    let mut both = part.round([foot, edge].concat(), 1.5);
    let upright = both.edges(|p| (p - v(10.0, -8.0, 10.0)).length() < 1e-6);
    assert_eq!(upright.len(), 1);
    let done = both.round(upright, 1.0);
    takes(&both, &done, 12.0 * corner(1.0));
    assert_eq!(more(&both, &done), [0, 1, 0, 0]);
}

// A ring that hangs over the rounded rim of a disc. The disc has the radius 20 and the height 10 around the z axis, the
// ring the radii 6 and 4 around the upright line at x = 17, from z = 4 to z = 14.

/// The area that a circle of radius `a` around 0 and one of radius `b` around (17, 0) have in common.
fn lens(a: f64, b: f64) -> f64 {
    let apart = 17.0f64;
    let angle = |a: f64, b: f64| ((apart * apart + a * a - b * b) / (2.0 * apart * a)).acos();
    let kite = (-apart + a + b) * (apart + a - b) * (apart - a + b) * (apart + a + b);
    a * a * angle(a, b) + b * b * angle(b, a) - 0.5 * kite.sqrt()
}

/// Where a circle around the axis of the disc with the radius `rho` crosses a circle of radius `wide` around (17, 0):
/// the angle around the axis of the ring, and the angle around the axis of the disc.
fn around_ring(rho: f64, wide: f64) -> f64 {
    ((rho * rho - 289.0 - wide * wide) / (34.0 * wide)).clamp(-1.0, 1.0).acos()
}

fn around_disc(rho: f64, wide: f64) -> f64 {
    ((rho * rho + 289.0 - wide * wide) / (34.0 * rho)).clamp(-1.0, 1.0).acos()
}

/// What the hollow rounding with this radius adds at the foot of the outer wall of the ring, by the theorem of Gauss: a
/// third of the sum of x · n over the ball's band, the piece of the ring's wall and the piece of the disc's skin. x is
/// counted from (17, 0, 4), so that the two ends, in the planes y = 0 and z = 4, give nothing. The half y > 0 is
/// summed.
///
/// The centre of the ball is 6 + r away from the axis of the ring and r away from the disc. It runs over the flat top,
/// around the rim and down the side, and the edge runs beside it with the radius 0.
fn at_the_ring(radius: f64) -> f64 {
    let wide = 6.0 + radius;
    let origin = v(17.0, 0.0, 4.0);
    // For each of the three pieces and t from 0 to 1: the angle around the ring's axis and the height, of the centre of
    // the ball and of the edge.
    let flat = move |t: f64| {
        let (centre, edge) = (around_ring(17.0, wide), around_ring(17.0, 6.0));
        [PI + t * (centre - PI), 10.0 + radius, PI + t * (edge - PI), 10.0]
    };
    let rim = move |t: f64| {
        let (sin, cos) = (t * FRAC_PI_2).sin_cos();
        let centre = around_ring(17.0 + (RIM + radius) * sin, wide);
        [centre, 7.0 + (RIM + radius) * cos, around_ring(17.0 + RIM * sin, 6.0), 7.0 + RIM * cos]
    };
    let side = move |t: f64| [around_ring(20.0 + radius, wide), 7.0 - 3.0 * t, around_ring(20.0, 6.0), 7.0 - 3.0 * t];
    let pieces: [&dyn Fn(f64) -> [f64; 4]; 3] = [&flat, &rim, &side];

    // The wall: x · n is -6 there. Its area in the angle and the height lies between the edge and the touch curve.
    let steps = 20000;
    let along = |piece: &&dyn Fn(f64) -> [f64; 4], from: usize| -> Vec<[f64; 2]> {
        (0..=steps).map(|i| piece(f64::from(i) / f64::from(steps))).map(|p| [p[from], p[from + 1]]).collect()
    };
    let mut ring: Vec<[f64; 2]> = pieces.iter().flat_map(|piece| along(piece, 2)).collect();
    let back: Vec<[f64; 2]> = pieces.iter().flat_map(|piece| along(piece, 0)).collect();
    ring.extend(back.into_iter().rev());
    let cross = |i: usize| {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        p[0] * q[1] - q[0] * p[1]
    };
    let wall = -6.0 * 6.0 * ((0..ring.len()).map(cross).sum::<f64>() / 2.0).abs();

    // The flat top: x · n is -6, and its area is what two circles have in common with the disc of radius 17.
    let top = -6.0 * (lens(17.0, wide) - lens(17.0, 6.0)) / 2.0;
    // The torus of the rim, summed around the z axis in closed form. Its tube has the angle `turn` from upright.
    let torus = few(0.0, FRAC_PI_2, 400, |turn| {
        let (sin, cos) = turn.sin_cos();
        let (rho, high) = (17.0 + RIM * sin, 7.0 + RIM * cos);
        let [from, to] = [around_disc(rho, 6.0), around_disc(17.0 + (RIM + radius) * sin, wide)];
        -((sin * rho + cos * (high - 4.0)) * (to - from) - sin * 17.0 * (to.sin() - from.sin())) * RIM * rho
    });
    // The side of the disc, from z = 4 to 7.
    let [from, to] = [around_disc(20.0, 6.0), around_disc(20.0 + radius, wide)];
    let upright = -3.0 * 20.0 * (20.0 * (to - from) - 17.0 * (to.sin() - from.sin()));

    // The band: the arcs of the ball from where it touches the wall to where it touches the disc.
    let band: f64 = pieces
        .iter()
        .enumerate()
        .map(|(number, piece)| {
            let point = |t: f64, u: f64| {
                let [angle, high, ..] = piece(t);
                let centre = v(17.0 + wide * angle.cos(), wide * angle.sin(), high);
                let on_wall = v(17.0 + 6.0 * angle.cos(), 6.0 * angle.sin(), high);
                let azimuth = centre.y.atan2(centre.x);
                let (sin, cos) = azimuth.sin_cos();
                let on_disc = match number {
                    0 => v(centre.x, centre.y, 10.0),
                    1 => {
                        let middle = v(17.0 * cos, 17.0 * sin, 7.0);
                        middle + (centre - middle) * (RIM / (RIM + radius))
                    }
                    _ => v(20.0 * cos, 20.0 * sin, high),
                };
                let [to_wall, to_disc] = [on_wall, on_disc].map(|p| (p - centre).unit().expect("a radius away"));
                let width = to_wall.dot(to_disc).clamp(-1.0, 1.0).acos();
                let way =
                    to_wall * (((1.0 - u) * width).sin() / width.sin()) + to_disc * ((u * width).sin() / width.sin());
                (way, centre + way * radius)
            };
            const STEP: f64 = 1e-6;
            few(0.0, 1.0, 48, |t| {
                few(0.0, 1.0, 24, |u| {
                    let [t0, t1] = [(t - STEP).max(0.0), (t + STEP).min(1.0)];
                    let [u0, u1] = [(u - STEP).max(0.0), (u + STEP).min(1.0)];
                    let along = (point(t1, u).1 - point(t0, u).1) * (1.0 / (t1 - t0));
                    let across = (point(t, u1).1 - point(t, u0).1) * (1.0 / (u1 - u0));
                    let (way, p) = point(t, u);
                    let mut normal = across.cross(along);
                    // Out of what was added is into the ball.
                    if normal.dot(way) > 0.0 {
                        normal = -normal;
                    }
                    (p - origin).dot(normal)
                })
            })
        })
        .sum();
    2.0 * (wall + top + torus + upright + band) / 3.0
}

/// What the rounding takes away at the outer edge between the ring's wall and its underside at z = 4: the corner turned
/// around the axis of the ring, as far as it lies outside of the disc. At the distance `far` from that axis the angle
/// outside of the disc is 2 acos((111 - far²) / (34 far)).
fn below_the_ring(radius: f64) -> f64 {
    sum(0.0, FRAC_PI_2, |turn| {
        let far = 6.0 - radius + radius * turn.sin();
        let arc = 2.0 * far * ((400.0 - 289.0 - far * far) / (34.0 * far)).acos();
        radius * (1.0 - turn.cos()) * arc * radius * turn.cos()
    })
}

/// By hand: with radius 1 the foot adds 4.841547 mm³ and the edge loses 2.887181 mm³. What the foot adds was checked against columns over the disc, which give the same to 5e-4 of it.
#[test]
fn a_ring_that_hangs_over_the_rim_of_a_disc() {
    let mut disc = Part::prism(&[circle(0.0, 0.0, 20.0)], 0.0, 10.0);
    let rim = disc.edges(|p| p.z == 10.0);
    let mut disc = disc.round(rim, RIM);
    let outlines = [circle(17.0, 0.0, 6.0), hole(circle(17.0, 0.0, 4.0))];
    let ring = prism(&mut disc.shapes, &outlines, 4.0, 14.0);
    let joined = body::join(&disc.shapes, &[&disc.body, &ring]).expect("one body");
    let mut part = Part::new(disc.shapes.clone(), joined);
    let outer_wall = |p: Vec3| ((p.x - 17.0).hypot(p.y) - 6.0).abs() < 1e-3;
    let foot = part.edges(|p| outer_wall(p) && p.x.hypot(p.y) < 20.0 + 1e-6 && p.z > 4.0 + 1e-6 && p.z < 11.0);
    let edge = part.edges(|p| outer_wall(p) && (p.z - 4.0).abs() < 1e-6);
    assert!(!foot.is_empty());
    assert_eq!(edge.len(), 1);
    let faces = part.topology.faces.len();
    for radius in [0.5, 1.0] {
        let (added, taken) = (at_the_ring(radius), below_the_ring(radius));
        let inner = part.round(foot.clone(), radius);
        adds(&part, &inner, added);
        assert_eq!(inner.topology.faces.len(), faces + foot.len());
        let mut edges = [foot.clone(), edge.clone()].concat();
        for _ in 0..2 {
            // A band along each edge, two pieces of the ring's wall and underside, and two sides that are bare now
            let both = part.round(edges.clone(), radius);
            adds(&part, &both, added - taken);
            assert_eq!(both.topology.faces.len(), faces + foot.len() + 5);
            edges.reverse();
        }
    }
}

// A pin that a slanted plane cuts off, and a block around a part of it. The ellipse on the pin is an outer edge outside
// of the block. Inside of it, it is an inner edge between the slanted plane and the hollow wall of the block, which
// goes on the pin's cylinder.

const PIN: f64 = 3.0;
/// The angle by which the plane rises along x.
const SLOPE: f64 = 0.5;
/// The block reaches around the pin from the first angle to the second. Its sides are planes through the axis.
const SPAN: [f64; 2] = [-0.9, 1.1];

fn around(angle: f64) -> Vec3 {
    v(angle.cos(), angle.sin(), 0.0)
}

fn pin_in_a_block() -> Part {
    let mut shapes = Shapes::default();
    let slanted = Frame::new(Vec3::ZERO, v(-SLOPE.sin(), 0.0, SLOPE.cos()), v(SLOPE.cos(), 0.0, SLOPE.sin()));
    let air = placed(&mut shapes, slanted.expect("a frame"), &[rectangle(40.0, 40.0)], 0.0, 30.0);
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, PIN)], -10.0, 5.0);
    let pin = body::cut(&shapes, &pin, &[&air]).expect("a slanted end");
    let [from, to] = SPAN;
    let middle = (from + to) / 2.0;
    let far = [around(from) * 8.0, around(middle) * 10.0, around(to) * 8.0];
    let hollow = outline(vec![
        line(around(from) * PIN, far[0]),
        line(far[0], far[1]),
        line(far[1], far[2]),
        line(far[2], around(to) * PIN),
        arc(0.0, 0.0, PIN, from, to).reversed(),
    ]);
    let block = prism(&mut shapes, &[hollow], -6.0, 4.0);
    let joined = body::join(&shapes, &[&pin, &block]).expect("one body");
    Part::new(shapes, joined)
}

/// What the ball adds (`up` is 1) above the slanted plane, or takes away (`up` is -1) below it, between two angles
/// around the pin. The centre of the ball is `PIN - radius` away from the axis and `radius` away from the plane. The
/// sum runs over columns along rays from the axis, from the circle on which the ball touches the plane to the wall.
/// Because the sides of the block are planes through the axis, the angles of the columns end exactly there.
fn inside_the_wall(radius: f64, up: f64, [from, to]: [f64; 2]) -> f64 {
    let far = PIN - radius;
    let rise = SLOPE.tan();
    // Seen along z, the places where the ball touches the plane are a circle around (shift, 0).
    let shift = up * radius * SLOPE.sin();
    // How much of the column at p the ball leaves: the lowest ball over it, or the highest one below it.
    let left = |p: Vec3, near: f64| {
        let gap = |angle: f64| {
            let centre = around(angle) * far;
            let beside = (centre - p).length();
            if beside > radius {
                return radius + beside;
            }
            up * (centre.x - p.x) * rise + radius / SLOPE.cos() - (radius * radius - beside * beside).sqrt()
        };
        let at = |i: i32| near + f64::from(i) / 100.0;
        let best = (-100..=100).min_by(|a, b| gap(at(*a)).total_cmp(&gap(at(*b)))).unwrap_or(0);
        let (mut low, mut high) = (at(best - 1), at(best + 1));
        for _ in 0..50 {
            let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
            if gap(a) < gap(b) { high = b } else { low = a }
        }
        gap((low + high) / 2.0)
    };
    few(from, to, 96, |angle| {
        let touch = shift * angle.cos() + (far * far - (shift * angle.sin()).powi(2)).sqrt();
        // The rounding is steep at the wall, so the steps are short there.
        few(0.0, FRAC_PI_2, 24, |turn| {
            let rho = PIN - (PIN - touch) * (1.0 - turn.cos());
            left(around(angle) * rho, angle) * rho * (PIN - touch) * turn.sin()
        })
    })
}

/// By hand, inside of the block the ball adds and outside of it takes away. With radius 0.4 the step takes 0.277580 mm³
/// in all, with radius 1 1.709394 mm³. Checked against the distance to the places that the centre of the ball may have.
#[test]
fn a_slanted_rim_that_goes_on_as_a_wall() {
    for radius in [0.4, 1.0] {
        let mut part = pin_in_a_block();
        let all = part.topology.edges.iter().enumerate();
        let bent = all.filter(|(_, edge)| matches!(edge.curve.curve, Curve::Ellipse { .. }));
        let edges: Vec<u32> = bent.map(|(number, _)| number as u32).collect();
        assert_eq!(edges.len(), 2);
        let added = inside_the_wall(radius, 1.0, SPAN);
        let taken = inside_the_wall(radius, -1.0, [SPAN[1], SPAN[0] + TAU]);
        let done = part.round(edges, radius);
        adds(&part, &done, added - taken);
        // A band along each of the two parts.
        let bands = done
            .topology
            .faces
            .iter()
            .filter(|face| matches!(done.shapes.surfaces[face.surface as usize], Surface::Spline(_)));
        assert_eq!(bands.count(), 2);
    }
}

// What stays refused.

#[track_caller]
fn is_missing(part: &mut Part, edges: Vec<u32>, radius: f64, why: &str) {
    let error = part.try_round(edges, radius).err().expect("no ball ends there");
    assert_eq!(error.fault, Fault::Missing, "{error}");
    assert!(error.to_string().contains(why), "{error}");
}

/// A slab whose upper face is flat for y < 0 and twists for y > 0: there it is z = x y / 10. Along y = 0 the two meet
/// at an angle that opens upwards for x > 0, an inner edge, and downwards for x < 0, an outer one. At x = 0 they go on
/// into each other.
///
/// Edges that are straight lines go the way of the tools, which refuses a face that turns along the edge before it
/// looks at the corner. The pin with a slanted end beside the slab sends the whole step to the rolling ball.
#[test]
fn faces_that_go_on_into_each_other_at_one_place_are_missing() {
    let mut shapes = Shapes::default();
    let section = |x: f64| -> Border { polygon(&[(-5.0, -8.0), (5.0, -8.0), (5.0, x / 2.0), (0.0, 0.0), (-5.0, 0.0)]) };
    let mut half = |from: f64, to: f64| {
        let place = |x: f64| Frame::new(v(x, 0.0, 0.0), Vec3::X, Vec3::Y).expect("a frame");
        let borders = [[section(from)], [section(to)]];
        let sections =
            [Section { place: place(from), borders: &borders[0] }, Section { place: place(to), borders: &borders[1] }];
        let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
        loft(&mut shapes, &step).expect("a slab")
    };
    let halves = [half(-10.0, 0.0), half(0.0, 10.0)];
    let slanted = Frame::new(Vec3::ZERO, v(-SLOPE.sin(), 0.0, SLOPE.cos()), v(SLOPE.cos(), 0.0, SLOPE.sin()));
    let air = placed(&mut shapes, slanted.expect("a frame"), &[rectangle(40.0, 80.0)], 0.0, 30.0);
    let pin = prism(&mut shapes, &[circle(0.0, 30.0, PIN)], -10.0, 5.0);
    let pin = body::cut(&shapes, &pin, &[&air]).expect("a slanted end");
    let joined = body::join(&shapes, &[&halves[0], &halves[1], &pin]).expect("a body");
    let mut part = Part::new(shapes, joined);
    let mut edges = part.edges(|p| p.y.abs() < 1e-6 && p.z.abs() < 1e-6 && p.x.abs() > 1.0);
    assert_eq!(edges.len(), 2);
    let all = part.topology.edges.iter().enumerate();
    let bent = all.filter(|(_, edge)| matches!(edge.curve.curve, Curve::Ellipse { .. }));
    edges.extend(bent.map(|(number, _)| number as u32));
    assert_eq!(edges.len(), 3);
    is_missing(&mut part, edges, 0.5, "infinitely narrow");
}
