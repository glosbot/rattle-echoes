// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies without a fault, as exact faces, and how to compare with them.

use body::exact::{Edge, Face, Loop, Shell, Side};
use body::heal::{Healed, Kind, Limits, heal, look};
use body::{Body, Shapes, cut, exact, faces, join, measure, topology};
use feature::{Axis, End, Extrude, Radius, Rounding, cone, cuboid, extrude, fillet, sphere};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::Vec3;
use std::f64::consts::TAU;
use std::sync::Arc;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radii: [f64; 2]) -> Body {
    cone(shapes, End { centre: from, radius: radii[0] }, End { centre: to, radius: radii[1] }).unwrap()
}

/// The faces of a body as a STEP file gets them.
pub fn faces_of(shapes: &Shapes, body: &Body) -> exact::Body {
    let part = io::Part { name: "", body, look: None, faces: Vec::new() };
    let (mut bodies, note) = io::step::bodies(shapes, &part, &[]).unwrap();
    assert_eq!((bodies.len(), note), (1, None));
    bodies.remove(0)
}

/// 20 x 30 x 40, six faces.
pub fn block() -> exact::Body {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &Frame::WORLD, v(20.0, 30.0, 40.0)).unwrap();
    faces_of(&shapes, &body)
}

/// An angle with a hole through its foot, one through its wall, a cone in the foot and a round inner edge.
pub fn bracket() -> exact::Body {
    let mut shapes = Shapes::default();
    let s = &mut shapes;
    let foot = cuboid(s, &Frame { origin: v(30.0, 20.0, 4.0), ..Frame::WORLD }, v(60.0, 40.0, 8.0)).unwrap();
    let wall = cuboid(s, &Frame { origin: v(4.0, 20.0, 25.0), ..Frame::WORLD }, v(8.0, 40.0, 50.0)).unwrap();
    let body = join(s, &[&foot, &wall]).unwrap();
    let parts = topology(s, &body).unwrap();
    let inner = parts.edges.iter().position(|edge| {
        let p = edge.curve.curve.point((edge.curve.start + edge.curve.end) * 0.5);
        (p - v(8.0, 20.0, 8.0)).length() < 1e-6
    });
    let round = Rounding { edges: vec![inner.unwrap() as u32], radius: Radius::Constant(6.0), smooth: false };
    let body = fillet(s, &body, &parts, &[round], false).unwrap();
    let hole = rod(s, v(40.0, 20.0, -1.0), v(40.0, 20.0, 9.0), [5.0, 5.0]);
    let sink = rod(s, v(40.0, 20.0, 5.0), v(40.0, 20.0, 9.0), [5.0, 9.0]);
    let across = rod(s, v(-1.0, 20.0, 35.0), v(9.0, 20.0, 35.0), [7.0, 7.0]);
    let body = cut(s, &body, &[&hole, &sink, &across]).unwrap();
    faces_of(&shapes, &body)
}

/// A round bar with a ball at its end, a groove around it and a hole across.
pub fn pin() -> exact::Body {
    let mut shapes = Shapes::default();
    let s = &mut shapes;
    let bar = rod(s, v(0.0, 0.0, 0.0), v(0.0, 0.0, 40.0), [8.0, 8.0]);
    let ball = sphere(s, v(0.0, 0.0, 44.0), 10.0).unwrap();
    let ring = feature::torus(s, &Axis { origin: v(0.0, 0.0, 12.0), direction: Vec3::Z }, 8.0, 2.0).unwrap();
    let hole = rod(s, v(-12.0, 0.0, 25.0), v(12.0, 0.0, 25.0), [3.0, 3.0]);
    let body = join(s, &[&bar, &ball]).unwrap();
    let body = cut(s, &body, &[&ring, &hole]).unwrap();
    faces_of(&shapes, &body)
}

/// A plate whose upper side is a wave: a spline curve that is pushed along y.
pub fn wave() -> exact::Body {
    let mut shapes = Shapes::default();
    let heights = [10.0, 14.0, 6.0, 12.0, 9.0, 11.0];
    let points: Vec<Vec3> = heights.iter().enumerate().map(|(i, h)| v(50.0 - 10.0 * i as f64, *h, 0.0)).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
    let wave = Spline { degree: 3, knots, points, weights: Vec::new() };
    let wave = Segment { curve: Curve::Spline(Arc::new(wave)), start: 0.0, end: 3.0 };
    let corners = [v(0.0, 11.0, 0.0), v(0.0, 0.0, 0.0), v(50.0, 0.0, 0.0), v(50.0, 10.0, 0.0)];
    let mut border = vec![(0, wave)];
    border.extend((0..3).map(|i| (i as u32 + 1, line(corners[i], corners[i + 1]))));
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Extrude { place, borders: &[border], start: 0.0, end: 30.0, taper: [0.0; 2], solid: true };
    let body = extrude(&mut shapes, &step).unwrap();
    let hole = rod(&mut shapes, v(15.0, -15.0, -1.0), v(15.0, -15.0, 20.0), [4.0, 4.0]);
    let body = cut(&shapes, &body, &[&hole]).unwrap();
    faces_of(&shapes, &body)
}

pub fn all() -> [(&'static str, exact::Body); 4] {
    [("block", block()), ("bracket", bracket()), ("pin", pin()), ("wave", wave())]
}

/// One face on a surface with closed outlines, each a list of curves that follow each other. Nothing is shared.
pub fn sheet(surface: Surface, outlines: &[Vec<Segment>]) -> exact::Body {
    let mut body = exact::Body { shells: vec![Shell { closed: false, faces: vec![0] }], ..Default::default() };
    add_face(&mut body, surface, false, outlines);
    body
}

/// Adds a face with edges and corners of its own. Its outlines keep it on their left, seen from outside.
pub fn add_face(body: &mut exact::Body, surface: Surface, flipped: bool, outlines: &[Vec<Segment>]) {
    let mut loops = Vec::new();
    for outline in outlines {
        let first = body.corners.len() as u32;
        body.corners.extend(outline.iter().map(Segment::start_point));
        let mut sides = Vec::new();
        for (i, curve) in outline.iter().enumerate() {
            let next = first + ((i + 1) % outline.len()) as u32;
            body.edges.push(Edge { curve: curve.clone(), start: first + i as u32, end: next });
            sides.push(Side { edge: body.edges.len() as u32 - 1, forward: true });
        }
        loops.push(Loop::Edges(sides));
    }
    body.faces.push(Face { name: String::new(), color: None, surface, flipped, loops });
}

/// Straight sides from point to point and back to the first one.
pub fn polygon(points: &[Vec3]) -> Vec<Segment> {
    (0..points.len()).map(|i| line(points[i], points[(i + 1) % points.len()])).collect()
}

/// A whole circle around z, against the clock for a positive radius.
pub fn circle(centre: Vec3, radius: f64, clockwise: bool) -> Vec<Segment> {
    let curve = Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius };
    let [start, end] = if clockwise { [TAU, 0.0] } else { [0.0, TAU] };
    vec![Segment { curve, start, end }]
}

/// The body over a polygon against the clock in z = 0, up to a height. No two faces share anything.
pub fn prism(points: &[Vec3], height: f64) -> exact::Body {
    let mut body = exact::Body { solid: true, ..Default::default() };
    let up = |p: Vec3| p + v(0.0, 0.0, height);
    let below: Vec<Vec3> = points.iter().rev().copied().collect();
    let above: Vec<Vec3> = points.iter().map(|p| up(*p)).collect();
    add_face(&mut body, Surface::Plane { frame: Frame::WORLD }, true, &[polygon(&below)]);
    let top = Frame { origin: v(0.0, 0.0, height), ..Frame::WORLD };
    add_face(&mut body, Surface::Plane { frame: top }, false, &[polygon(&above)]);
    for (i, &a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let x = (b - a).unit().unwrap();
        let frame = Frame { origin: a, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        add_face(&mut body, Surface::Plane { frame }, false, &[polygon(&[a, b, up(b), up(a)])]);
    }
    body.shells = vec![Shell { closed: true, faces: (0..body.faces.len() as u32).collect() }];
    body
}

/// The number of the plane face with an outward normal.
pub fn facing(body: &exact::Body, normal: Vec3) -> usize {
    let looks = |face: &Face| match &face.surface {
        Surface::Plane { frame } => ((if face.flipped { -frame.z } else { frame.z }) - normal).length() < 1e-9,
        _ => false,
    };
    body.faces.iter().position(looks).unwrap()
}

/// Volume, area, and how many faces, edges and corners a body has.
pub fn size(exact: &exact::Body) -> ([f64; 2], [usize; 3]) {
    let mut shapes = Shapes::default();
    let body = faces::body(&mut shapes, exact).unwrap();
    let size = measure(&shapes, &body).unwrap();
    let parts = topology(&shapes, &body).unwrap();
    ([size.volume, size.area], [parts.faces.len(), parts.edges.len(), parts.corners.len()])
}

pub fn limits(reach: f64) -> Limits {
    Limits::car_industry(reach)
}

/// Repairs a body and compares it with the good one: one solid of the same size with the same faces, edges and corners,
/// with nothing left, and nothing moved farther than allowed. Gives the answer back.
pub fn back(name: &str, broken: &exact::Body, good: &exact::Body, reach: f64) -> Healed {
    back_near(name, broken, good, reach, 1e-9)
}

/// The same with a share of the size that may differ, where curves are only traced.
pub fn back_near(name: &str, broken: &exact::Body, good: &exact::Body, reach: f64, part: f64) -> Healed {
    let limits = limits(reach);
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, broken, &limits).unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(healed.left.is_empty(), "{name}: left {:?}", healed.left);
    assert_eq!(healed.parts.len(), 1, "{name}: bodies");
    let one = &healed.parts[0];
    assert!(one.faces.solid && one.body.solid, "{name} is open");
    one.body.mesh.check().unwrap();
    assert!(healed.moved() <= reach + 1e-9, "{name}: moved by {}", healed.moved());
    let ([volume, area], counts) = size(good);
    let own = measure(&shapes, &one.body).unwrap();
    assert!((own.volume - volume).abs() <= part * volume, "{name}: volume {} for {volume}", own.volume);
    assert!((own.area - area).abs() <= part * area, "{name}: area {} for {area}", own.area);
    let parts = topology(&shapes, &one.body).unwrap();
    assert_eq!([parts.faces.len(), parts.edges.len(), parts.corners.len()], counts, "{name}: faces, edges, corners");
    assert_eq!(size(&one.faces).1, counts, "{name}: the exact faces");
    let again = look(&one.faces, &limits).unwrap();
    assert!(again.is_empty(), "{name}: {again:?}");
    healed
}

/// How many faults of a kind were repaired.
pub fn count(healed: &Healed, kind: Kind) -> usize {
    healed.changes.iter().filter(|change| change.finding.kind == kind).count()
}
