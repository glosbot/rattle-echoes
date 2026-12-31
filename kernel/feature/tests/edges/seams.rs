// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings along edges that are neither lines nor circles, compared with sums over many places of the ball.

use crate::parts::*;
use body::exact::{self, Loop, Side};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment, SplineSurface, Surface};
use num::{Fault, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};
use std::ops::Mul;

/// The integral from a to b, with few steps for a smooth function.
fn few(a: f64, b: f64, steps: u32, height: impl Fn(f64) -> f64) -> f64 {
    let step = (b - a) / f64::from(steps);
    let part = |i: u32| {
        let from = a + step * f64::from(i);
        (height(from) + 4.0 * height(from + step / 2.0) + height(from + step)) * step / 6.0
    };
    (0..steps).map(part).sum()
}

fn around(angle: f64) -> Vec3 {
    v(angle.cos(), angle.sin(), 0.0)
}

fn flat(p: Vec3) -> Vec3 {
    v(p.x, p.y, 0.0)
}

/// How high above (or below) a floor the ball leaves something, in the column at p. The centre stands on a circle; the
/// function gives it for an angle, and `near` is an angle close to the ball that comes nearest.
fn left(p: Vec3, near: f64, radius: f64, height: impl Fn(f64) -> (Vec3, f64)) -> f64 {
    let gap = |angle: f64| {
        let (centre, high) = height(angle);
        let beside = (flat(centre) - flat(p)).length();
        if beside > radius { radius + beside } else { high - (radius * radius - beside * beside).sqrt() }
    };
    let ((mut low, mut high), steps) = ((near - 1.0, near + 1.0), 400);
    let at = |i: i32| near + f64::from(i) / f64::from(steps);
    if let Some(best) = (-steps..=steps).min_by(|a, b| gap(at(*a)).total_cmp(&gap(at(*b)))) {
        (low, high) = (at(best - 1), at(best + 1));
    }
    for _ in 0..50 {
        let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
        if gap(a) < gap(b) { high = b } else { low = a }
    }
    gap((low + high) / 2.0)
}

/// The volume between a round wall with this radius around `middle` and the places on the floor where the ball touches.
/// Both are given for the angle around the wall.
fn between(
    from: f64,
    to: f64,
    wall: impl Fn(f64) -> Vec3,
    floor: impl Fn(f64) -> Vec3,
    high: impl Fn(Vec3, f64) -> f64,
) -> f64 {
    let at = |angle: f64, part: f64| wall(angle) + (floor(angle) - wall(angle)) * part;
    few(from, to, 48, |angle| {
        // The rounding is steep at the wall, so the steps are short there.
        few(0.0, PI / 2.0, 24, |turn| {
            let part = 1.0 - turn.cos();
            let across = floor(angle) - wall(angle);
            let along = (at(angle + 1e-5, part) - at(angle - 1e-5, part)) * 0.5e5;
            high(at(angle, part), angle) * across.cross(along).z.abs() * turn.sin()
        })
    })
}

fn kinds(part: &Part) -> [usize; 3] {
    let count = |kind: fn(&Surface) -> bool| {
        part.topology.faces.iter().filter(|face| kind(&part.shapes.surfaces[face.surface as usize])).count()
    };
    [
        count(|surface| matches!(surface, Surface::Plane { .. })),
        count(|surface| matches!(surface, Surface::Cylinder { .. })),
        count(|surface| matches!(surface, Surface::Spline(_))),
    ]
}

#[track_caller]
fn adds(before: &Part, after: &Part, wanted: f64) {
    let got = after.volume() - before.volume();
    assert!((got - wanted).abs() <= 2e-5 * wanted.abs() + 5e-5, "adds {got}, by hand {wanted}");
}

const SLOPE: f64 = 0.5;
const PIN: f64 = 3.0;

fn slanted() -> Frame {
    rising(SLOPE)
}

fn rising(slope: f64) -> Frame {
    Frame::new(Vec3::ZERO, v(-slope.sin(), 0.0, slope.cos()), v(slope.cos(), 0.0, slope.sin())).expect("a frame")
}

/// A pin that stands on a slanted floor, or one that is cut off by a slanted plane.
fn pin(stands: bool) -> Part {
    pin_beside(stands, &[rectangle(40.0, 40.0)])
}

fn pin_beside(stands: bool, floor: &[Border]) -> Part {
    let mut shapes = Shapes::default();
    let body = if stands {
        let floor = placed(&mut shapes, slanted(), floor, -8.0, 0.0);
        let pin = prism(&mut shapes, &[circle(0.0, 0.0, PIN)], -4.0, 12.0);
        body::join(&shapes, &[&floor, &pin])
    } else {
        let air = placed(&mut shapes, slanted(), &[rectangle(40.0, 40.0)], 0.0, 30.0);
        let pin = prism(&mut shapes, &[circle(0.0, 0.0, PIN)], -10.0, 5.0);
        body::cut(&shapes, &pin, &[&air])
    };
    Part::new(shapes, body.expect("a body"))
}

/// What the ball adds at the foot of the pin (side 1), or takes away at its end (side -1).
fn slanted_by_hand(radius: f64, side: f64) -> f64 {
    rising_by_hand(SLOPE, [0.0, TAU], radius, side)
}

/// The same for a part of the way around the pin, on a floor that rises by this angle.
fn rising_by_hand(slope: f64, [from, to]: [f64; 2], radius: f64, side: f64) -> f64 {
    let normal = rising(slope).z;
    let floor = |p: Vec3| p.x * slope.tan();
    let centre = |angle: f64| around(angle).mul(PIN + side * radius);
    let touch = |angle: f64| centre(angle) - flat(normal) * (side * radius);
    let high = |p: Vec3, near: f64| {
        left(p, near, radius, |angle| {
            let centre = centre(angle);
            (centre, side * (floor(centre) - floor(p)) + radius / normal.z)
        })
    };
    between(from, to, |angle| around(angle) * PIN, touch, high)
}

fn ellipses(part: &Part) -> Vec<u32> {
    let all = part.topology.edges.iter().enumerate();
    let bent = all.filter(|(_, edge)| matches!(edge.curve.curve, Curve::Ellipse { .. }));
    bent.map(|(number, _)| number as u32).collect()
}

/// A pin on a slanted floor with a slight bend through its middle: the floor rises by this angle less on the far half,
/// and by this angle more on the near one.
fn pin_on_a_bend(falls: f64) -> Part {
    let mut shapes = Shapes::default();
    let [near, far] = [SLOPE + falls, SLOPE - falls].map(|slope| 20.0 * slope.tan());
    let across = Frame::new(Vec3::ZERO, v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)).expect("a frame");
    let floor = polygon(&[(-20.0, -18.0), (20.0, -18.0), (20.0, far), (0.0, 0.0), (-20.0, -near)]);
    let floor = placed(&mut shapes, across, &[floor], -20.0, 20.0);
    let pin = prism(&mut shapes, &[circle(0.0, 0.0, PIN)], -4.0, 12.0);
    let body = body::join(&shapes, &[&floor, &pin]).expect("a body");
    Part::new(shapes, body)
}

#[test]
fn a_pin_on_a_floor_with_a_slight_bend() {
    for falls in [1.5e-6, -1.5e-6] {
        let mut part = pin_on_a_bend(falls);
        let edges = ellipses(&part);
        assert_eq!(edges.len(), 2);
        let round = part.round(edges, 1.0);
        let far = rising_by_hand(SLOPE - falls, [-PI / 2.0, PI / 2.0], 1.0, 1.0);
        let near = rising_by_hand(SLOPE + falls, [PI / 2.0, 1.5 * PI], 1.0, 1.0);
        adds(&part, &round, far + near);
        assert_eq!(kinds(&round), [8, 1, 2]);
        // Together with the two smooth edges of the floor, which meet the others
        let all = part.edges(|p| p.z.abs() < 2.0 && p.x.abs() < 10.0 && p.y.abs() < 15.0);
        assert_eq!(all.len(), 4);
        assert_eq!(part.round(all, 1.0).volume(), round.volume());
    }
    // The ball would jump 0.014 mm
    for falls in [0.4f64.to_radians(), -0.4f64.to_radians()] {
        let mut part = pin_on_a_bend(falls);
        let edges = ellipses(&part);
        let error = part.try_round(edges, 1.0).err().expect("not written yet");
        assert_eq!(error.fault, Fault::Missing, "{error}");
    }
}

/// The edge goes on around the pin into the other half, which is not named: the rounding ends flat between them. Both
/// halves by themselves add what they add together.
#[test]
fn a_rounding_without_a_face_across_its_end() {
    let part = pin_on_a_bend(1.5e-6);
    let whole =
        rising_by_hand(SLOPE, [-PI / 2.0, PI / 2.0], 1.0, 1.0) + rising_by_hand(SLOPE, [PI / 2.0, 1.5 * PI], 1.0, 1.0);
    let mut sum = 0.0;
    for edge in ellipses(&part) {
        let mut part = pin_on_a_bend(1.5e-6);
        let round = part.round(vec![edge], 1.0);
        sum += round.volume() - part.volume();
    }
    assert!((sum - whole).abs() < 1e-3 * whole, "{sum} and by hand {whole}");
}

#[test]
fn a_pin_on_a_slanted_floor() {
    for radius in [0.2, 1.0, 3.0] {
        let mut part = pin(true);
        let edges = ellipses(&part);
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        adds(&part, &done, slanted_by_hand(radius, 1.0));
        assert_eq!(kinds(&done), [7, 1, 1]);
    }
}

#[test]
fn a_hole_beside_a_pin() {
    // It begins 1.1 mm beside the pin
    let mut part = pin_beside(true, &[rectangle(40.0, 40.0), hole(circle(0.0, 4.5, 0.4))]);
    let edges = ellipses(&part);
    let done = part.round(edges.clone(), 0.5);
    adds(&part, &done, slanted_by_hand(0.5, 1.0));
    assert_eq!(kinds(&done), [7, 2, 1]);
    // The rounding of a larger ball would lie over the hole
    let error = part.try_round(edges, 3.0).err().expect("no rounding over a hole");
    assert_eq!(error.fault, Fault::Missing, "{error}");
}

#[test]
fn a_pin_with_a_slanted_end() {
    for radius in [0.2, 1.0] {
        let mut part = pin(false);
        let edges = ellipses(&part);
        assert_eq!(edges.len(), 1);
        let done = part.round(edges, radius);
        adds(&part, &done, -slanted_by_hand(radius, -1.0));
        assert_eq!(kinds(&done), [2, 1, 1]);
    }
}

/// What a ball takes away from the five edges of a blade: summed over sections beside each other. Every one is the space
/// between a floor, two walls and a slanted roof. In it the ball leaves everything up to a certain distance from wall and
/// roof, and the corner between them rounded by the circle that the ball has in this section.
fn blade_by_hand(wide: f64, radius: f64) -> f64 {
    let angle = PI / 2.0 - SLOPE;
    let corner = (angle / 2.0).tan().recip() - (PI - angle) / 2.0;
    let wall = |y: f64| (PIN * PIN - y * y).sqrt();
    // The centre of the ball that touches the side of the blade
    let y = wide / 2.0 - radius;
    let centre = ((PIN - radius).powi(2) - y * y).sqrt();
    let section = |depth: f64| {
        let circle = (radius * radius - (radius - depth).powi(2)).max(0.0).sqrt();
        let x = wall(wide / 2.0 - depth);
        // From the roof, and from the wall
        let (a, b) = (radius - circle, x - centre - circle);
        let (roof, high) = (2.0 * x / SLOPE.cos(), 10.0 + x * SLOPE.tan());
        // Both strips reach the corner, and at the other end of the roof its strip stops at a wall that leans
        let (from, up) = ((b + a * angle.cos()) / angle.sin(), (a + b * angle.cos()) / angle.sin());
        let twice = (from * a + up * b + a * a * (PI - angle).tan().recip()) / 2.0;
        a * roof + b * high - twice + corner * circle * circle
    };
    2.0 * few(0.0, 1.0, 200, |t| section(radius * t * t) * 2.0 * radius * t) + 2.0 * y * corner * radius * radius
}

/// A blade cut out of a pin with a slanted end. Three edges meet at both ends of its narrow edge.
#[test]
fn edges_that_leave_nothing_of_the_one_between_them() {
    const WIDE: f64 = 0.4;
    let Part { mut shapes, body, .. } = pin(false);
    let beside = [1.0, -1.0].map(|side| {
        let place = Frame { origin: v(0.0, side * (10.0 + WIDE / 2.0), 0.0), ..Frame::WORLD };
        placed(&mut shapes, place, &[rectangle(20.0, 20.0)], -20.0, 20.0)
    });
    let blade = body::cut(&shapes, &body, &[&beside[0], &beside[1]]).expect("a body");
    let mut part = Part::new(shapes, blade);
    // The narrow edge, the upright ones at its ends, and the long ones across the end of the blade
    let edges = part.edges(|p| p.z > -9.0 && p.x > -1.0);
    assert_eq!(edges.len(), 5);
    let error = part.try_round(edges.clone(), 0.3).err().expect("nothing is left of the narrow edge");
    assert_eq!((error.fault, part.chosen(&edges, 0.3)), (Fault::Refused, 1), "{error}");
    // With room on it, it is rounded together with the others, and a part of a ball lies in each of the two corners
    let done = part.round(edges.clone(), 0.05);
    assert_eq!(done.topology.faces.len(), part.topology.faces.len() + 7);
    adds(&part, &done, -blade_by_hand(WIDE, 0.05));
    let done = part.round(edges, 0.15);
    adds(&part, &done, -blade_by_hand(WIDE, 0.15));
}

/// A pin on a round plate with this radius. Its axis stands `beside` the middle of the plate, and its wall is a spline
/// surface.
fn stepped(plate: f64, beside: f64) -> Part {
    let circle = |x: f64, radius: f64, z: f64| {
        let frame = Frame { origin: v(x, 0.0, z), ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }
    };
    let foot = circle(beside, PIN, 0.0).to_spline();
    let (start, end) = foot.domain();
    let foot = Segment { curve: Curve::Spline(foot.into()), start, end };
    let curves = [circle(0.0, plate, -4.0), circle(0.0, plate, 0.0), foot, circle(beside, PIN, 9.0)];
    let mut whole = exact::Body { solid: true, ..exact::Body::default() };
    for curve in curves {
        let corner = whole.corners.len() as u32;
        whole.corners.push(curve.start_point());
        whole.edges.push(exact::Edge { curve, start: corner, end: corner });
    }
    let plane = |z: f64| Surface::Plane { frame: Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD } };
    let side = Surface::Cylinder { frame: Frame::WORLD, radius: plate };
    let axis = Frame { origin: v(beside, 0.0, 0.0), ..Frame::WORLD };
    let upright = Segment {
        curve: Curve::Line { origin: v(beside + PIN, 0.0, -1.0), direction: v(0.0, 0.0, 1.0) },
        start: 0.0,
        end: 11.0,
    };
    let wall = Surface::Spline(SplineSurface::revolved(&upright.to_spline(), &axis, 0.0, TAU).into());
    let border = |(edge, forward): &(u32, bool)| Loop::Edges(vec![Side { edge: *edge, forward: *forward }]);
    let faces: [(Surface, bool, &[(u32, bool)]); 5] = [
        (plane(-4.0), true, &[(0, false)]),
        (side, false, &[(0, true), (1, false)]),
        (plane(0.0), false, &[(1, true), (2, false)]),
        (wall, false, &[(2, true), (3, false)]),
        (plane(9.0), false, &[(3, true)]),
    ];
    for (surface, flipped, loops) in faces {
        let loops = loops.iter().map(border).collect();
        whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped, loops });
    }
    let mut shapes = Shapes::default();
    let body: Body = body::faces::body(&mut shapes, &whole).expect("a body");
    Part::new(shapes, body)
}

fn foot(plate: f64, beside: f64) -> (Part, Vec<u32>) {
    let part = stepped(plate, beside);
    let foot = part.edges(|p| p.z == 0.0 && ((p.x - beside).hypot(p.y) - PIN).abs() < 1e-6);
    assert_eq!(foot.len(), 1);
    (part, foot)
}

/// Around an axis the rounding is a part of a torus, and its volume is known.
#[test]
fn an_edge_that_is_a_circle_as_a_spline() {
    for radius in [0.1, 1.5, 4.5] {
        let (mut part, foot) = foot(8.0, 0.0);
        let done = part.round(foot, radius);
        // The square beside the edge without a quarter of the ball's circle, each turned around the axis
        let far = PIN + radius;
        let square = PI * (far * far - PIN * PIN) * radius;
        let quarter = PI * radius * radius / 4.0;
        let middle = far - 4.0 * radius / (3.0 * PI);
        adds(&part, &done, square - TAU * middle * quarter);
        assert_eq!(kinds(&done), [3, 1, 2]);
    }
}

/// Where the pin stands close to the rim of the plate, the ball touches the rim and no longer the top of the plate.
#[test]
fn a_ball_that_rolls_around_a_rim() {
    const PLATE: f64 = 6.0;
    const BESIDE: f64 = 1.2;
    for radius in [2.0, 2.5] {
        let centre = |angle: f64| v(BESIDE, 0.0, 0.0) + around(angle) * (PIN + radius);
        let height = |angle: f64| {
            let over = (centre(angle).length() - PLATE).max(0.0);
            (radius * radius - over * over).sqrt()
        };
        let touch = |angle: f64| centre(angle) * (PLATE / centre(angle).length()).min(1.0);
        let wall = |angle: f64| v(BESIDE, 0.0, 0.0) + around(angle) * PIN;
        let high = |p: Vec3, near: f64| left(p, near, radius, |angle| (centre(angle), height(angle)));
        // From this angle on the ball stands on the top of the plate.
        let far = PIN + radius;
        let turn = ((PLATE * PLATE - BESIDE * BESIDE - far * far) / (2.0 * BESIDE * far)).acos();
        let by_hand = between(-turn, turn, wall, touch, high) + between(turn, TAU - turn, wall, touch, high);
        let (mut part, foot) = foot(PLATE, BESIDE);
        let done = part.round(foot, radius);
        adds(&part, &done, by_hand);
        assert_eq!(kinds(&done), [3, 1, 3]);
    }
    // Here the ball would fall over the rim.
    let (mut part, foot) = foot(PLATE, BESIDE);
    assert!(part.try_round(foot, 5.0).is_err());
}

/// A round bar lies across the end of a round post, sunk into it a little. Beside the bar the ball climbs from the wall
/// of the post around the rim to the top, and while it does so it rolls a little back along the rim.
#[test]
fn a_ball_that_turns_back_on_a_rim() {
    const POST: f64 = 1.2;
    const BAR: f64 = 0.8;
    /// How far the axis of the bar lies below the end of the post.
    const DEEP: f64 = 0.4;
    const RADIUS: f64 = 0.6;
    let mut shapes = Shapes::default();
    let post = prism(&mut shapes, &[circle(0.0, 0.0, POST)], -6.0, 0.0);
    let across = Frame::new(v(0.0, 0.0, -DEEP), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0)).expect("a frame");
    let bar = placed(&mut shapes, across, &[circle(0.0, 0.0, BAR)], -5.0, 5.0);
    let mut part = Part::new(shapes.clone(), body::join(&shapes, &[&post, &bar]).expect("a body"));
    let bar_wall = |p: Vec3| (p.y.hypot(p.z + DEEP) - BAR).abs() < 1e-5;
    let post_wall = |p: Vec3| p.z.abs() < 1e-9 || (p.x.hypot(p.y) - POST).abs() < 1e-5;
    let seam = part.edges(|p| bar_wall(p) && post_wall(p) && p.x.abs() < 2.0);
    let old = part.shapes.surfaces.len();
    let done = part.round(seam, RADIUS);

    // Where the middle of the ball is, for its height: over the wall, over the rim, and over the top
    let centre = |z: f64, x: f64, y: f64| {
        let far = POST + if z > 0.0 { (RADIUS * RADIUS - z * z).max(0.0).sqrt() } else { RADIUS };
        let beside = ((BAR + RADIUS).powi(2) - (z + DEEP).powi(2)).max(0.0).sqrt();
        let along = if z == RADIUS {
            x.abs().min((far * far - beside * beside).sqrt())
        } else {
            (far * far - beside * beside).sqrt()
        };
        v(along.copysign(x), beside.copysign(y), z)
    };
    let new =
        done.body.mesh.triangles.iter().zip(&done.body.mesh.surfaces).filter(|(_, surface)| **surface as usize >= old);
    let mut count = 0;
    for p in new.flat_map(|(triangle, _)| triangle.map(|corner| done.body.mesh.points[corner as usize])) {
        count += 1;
        let away = |step: i32| {
            let z = -DEEP - BAR - RADIUS + f64::from(step) * (DEEP + BAR + 2.0 * RADIUS) / 20000.0;
            (centre(z.min(RADIUS), p.x, p.y) - p).length()
        };
        let nearest = (0..=20000).map(away).fold(f64::INFINITY, f64::min);
        assert!((nearest - RADIUS).abs() < 1e-4, "{p:?} is {nearest} mm away from the middle of the ball");
    }
    assert!(count > 1000);
    // Beside the bar the ball leaves 2 cylinders at the top and 2 faces at the wall. At the rim it leaves 4, each in two
    // parts.
    let left: Vec<_> =
        done.topology.faces.iter().map(|face| face.surface as usize).filter(|surface| *surface >= old).collect();
    let straight =
        left.iter().filter(|surface| matches!(done.shapes.surfaces[**surface], Surface::Cylinder { .. })).count();
    assert_eq!((left.len(), straight), (12, 2));
}
