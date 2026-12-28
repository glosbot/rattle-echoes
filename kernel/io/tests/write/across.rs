// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with a face across the place where its surface or its curve begins, each the smallest that is known to show
//! what goes wrong there.

use crate::bodies::v;
use body::{Body, Shapes, cut, join};
use feature::thread::{self, Finish, Side, Thread, Tip};
use feature::{Axis, End, Extrude, Loft, PathCorners, Pipe, PipeSection, Radius, Rounding, Section, Sweep};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

fn whole(curve: Curve) -> Border {
    vec![(0, Segment { curve, start: 0.0, end: TAU })]
}

fn ellipse(major: f64, minor: f64) -> Curve {
    Curve::Ellipse { frame: Frame::WORLD, major, minor }
}

fn back(border: &Border) -> Border {
    border
        .iter()
        .rev()
        .map(|(name, piece)| (*name, Segment { start: piece.end, end: piece.start, ..piece.clone() }))
        .collect()
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn polygon(corners: &[Vec3]) -> Border {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).enumerate().map(|(i, (a, b))| (i as u32, line(*a, *b))).collect()
}

fn pushed(shapes: &mut Shapes, borders: &[Border], start: f64, end: f64) -> Body {
    let step = Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true };
    feature::extrude(shapes, &step).unwrap()
}

/// Without everything in the box from `low` to `high`.
fn without(shapes: &mut Shapes, body: &Body, low: Vec3, high: Vec3) -> Body {
    let middle = Frame { origin: (low + high) / 2.0, ..Frame::WORLD };
    let lid = feature::cuboid(shapes, &middle, high - low).unwrap();
    cut(shapes, body, &[&lid]).unwrap()
}

/// What lies between a part of an ellipse and its chord.
pub fn bow(shapes: &mut Shapes, from: f64, to: f64) -> Body {
    let arc = Segment { curve: ellipse(20.0, 15.0), start: from, end: to };
    let chord = line(arc.end_point(), arc.start_point());
    pushed(shapes, &[vec![(0, arc), (1, chord)]], 0.0, 2.0)
}

/// A disk with the rim of an ellipse or of a closed spline, without a part of it.
pub fn disk(shapes: &mut Shapes, is_spline: bool, low: Vec3, high: Vec3) -> Body {
    let points: Vec<Vec3> =
        (0..8).map(|i| f64::from(i) * FRAC_PI_4).map(|at| v(20.0 * at.cos(), 15.0 * at.sin(), 0.0)).collect();
    let rim = if is_spline {
        let spline = Spline::through_closed(&points).unwrap();
        let (start, end) = spline.domain();
        vec![(0, Segment { curve: Curve::Spline(spline.into()), start, end })]
    } else {
        whole(ellipse(20.0, 15.0))
    };
    let disk = pushed(shapes, &[rim], 0.0, 2.0);
    without(shapes, &disk, low, high)
}

/// An oval band with notches of legs that lean outwards.
pub fn band(shapes: &mut Shapes, legs: usize) -> Body {
    let hole = back(&whole(ellipse(205.8, 154.1)));
    let band = pushed(shapes, &[whole(ellipse(221.8, 170.1)), hole], 170.0, 186.0);
    let leg = |shapes: &mut Shapes, x: f64, y: f64| {
        let z = v(-59.0 * x, -59.0 * y, 520.0).unit().unwrap();
        let place = Frame::new(v(171.0 * x, 134.0 * y, 0.0), z, v(-y, x, 0.0)).unwrap();
        let foot = [whole(ellipse(30.0, 17.0))];
        feature::extrude(
            shapes,
            &Extrude { place, borders: &foot, start: 0.0, end: 530.0, taper: [0.0; 2], solid: true },
        )
        .unwrap()
    };
    let ways = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let legs: Vec<Body> = ways[..legs].iter().map(|&(x, y)| leg(shapes, x, y)).collect();
    cut(shapes, &band, &legs.iter().collect::<Vec<_>>()).unwrap()
}

/// Six squares across a circle in the plane of x and z, each turned a little more: the last one leads to the first one
/// turned by a quarter.
pub fn turning_loft(shapes: &mut Shapes) -> Body {
    let square: Vec<Vec3> = (0..4).map(|i| f64::from(i) * FRAC_PI_2).map(|a| v(a.cos(), a.sin(), 0.0) * 5.66).collect();
    let borders = [polygon(&square)];
    let sections: Vec<Section> = (0..6)
        .map(|i| {
            let (sin, cos) = (TAU * f64::from(i) / 6.0).sin_cos();
            let (out, way) = (v(cos, 0.0, sin), v(-sin, 0.0, cos));
            let place = Frame::new(out * 17.0, way, out).unwrap();
            let (sin, cos) = (f64::from(i) * PI / 12.0).sin_cos();
            let place = Frame { x: place.x * cos + place.y * sin, y: place.y * cos - place.x * sin, ..place };
            Section { place, borders: &borders }
        })
        .collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: true, solid: true };
    feature::loft(shapes, &step).unwrap()
}

/// Two circles around the origin, the outline of a tube.
fn ring(outer: f64, inner: f64) -> [Border; 2] {
    let circle = |radius: f64| whole(Curve::Circle { frame: Frame::WORLD, radius });
    [circle(outer), back(&circle(inner))]
}

/// A tube that goes up and then along x around a corner, cut open along its way where its circles begin.
pub fn open_tube(shapes: &mut Shapes) -> Body {
    let borders = ring(12.0, 10.5);
    let corner = v(0.0, 0.0, 24.0);
    let end = corner + Vec3::X * 34.0;
    let path = [line(Vec3::ZERO, corner), line(corner, end)];
    let ends = [Frame::WORLD, Frame { origin: end, x: -Vec3::Z, y: Vec3::Y, z: Vec3::X }];
    let sections = ends.map(|place| Section { place, borders: &borders });
    let step = Loft { sections: &sections, rails: &[], centre_line: Some(&path), closed: false, solid: true };
    let tube = feature::loft(shapes, &step).unwrap();
    without(shapes, &tube, v(-90.0, -90.0, -90.0), v(90.0, 0.0, 90.0))
}

/// A tube that grows along a bend, cut in half along its way where its circles begin.
pub fn half_horn(shapes: &mut Shapes) -> Body {
    let points = [[0.0, 0.0], [2.0, 12.0], [9.0, 22.0], [20.0, 28.0]].map(|[x, z]| v(x, 0.0, z));
    let way = Spline::through(&points, None, None).unwrap();
    let (start, end) = way.domain();
    let [_, along, _] = way.derivatives(start);
    let step = Sweep {
        place: Frame::new(points[0], along.unit().unwrap(), Vec3::Y).unwrap(),
        borders: &ring(3.0, 2.4),
        path: &[Segment { curve: Curve::Spline(way.into()), start, end }],
        keeps_direction: false,
        twist: 0.0,
        scale: 2.0,
        solid: true,
    };
    let horn = feature::sweep(shapes, &step).unwrap();
    without(shapes, &horn, v(-90.0, -90.0, -90.0), v(90.0, 0.0, 90.0))
}

/// A square of 10 mm carried around a circle with a quarter turn on its way.
pub fn turning_ring(shapes: &mut Shapes) -> Body {
    let square = polygon(&[v(-5.0, -5.0, 0.0), v(5.0, -5.0, 0.0), v(5.0, 5.0, 0.0), v(-5.0, 5.0, 0.0)]);
    let step = Sweep {
        place: Frame { origin: v(27.0, 0.0, 0.0), x: Vec3::X, y: -Vec3::Z, z: Vec3::Y },
        borders: &[square],
        path: &[Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 27.0 }, start: 0.0, end: TAU }],
        keeps_direction: false,
        twist: FRAC_PI_2,
        scale: 1.0,
        solid: true,
    };
    feature::sweep(shapes, &step).unwrap()
}

fn wire(shapes: &mut Shapes, way: Spline, size: f64) -> Body {
    let (start, end) = way.domain();
    let path = [Segment { curve: Curve::Spline(way.into()), start, end }];
    let section = PipeSection::Round;
    let step = Pipe { path: &path, section, size, wall: None, corners: PathCorners::Cut, part: 1.0 };
    feature::pipe(shapes, &step).unwrap()
}

/// A wire along a closed spline that has a corner where it begins, as a wing has at its rear edge.
pub fn wing_wire(shapes: &mut Shapes) -> Body {
    let points = [[90.0, 0.0], [40.0, 14.0], [-50.0, 18.0], [-90.0, 0.0], [-50.0, -8.0], [40.0, -3.0], [90.0, 0.0]];
    let points = points.map(|[x, y]| v(x, y, 0.0)).to_vec();
    let knots = [vec![0.0; 4], vec![0.25, 0.5, 0.75], vec![1.0; 4]].concat();
    wire(shapes, Spline { degree: 3, knots, points, weights: Vec::new() }, 1.5)
}

/// A ball with a groove along a closed curve on it.
pub fn grooved_ball(shapes: &mut Shapes) -> Body {
    let ball = feature::sphere(shapes, Vec3::ZERO, 20.0).unwrap();
    let points: Vec<Vec3> = (0..48)
        .map(|i| TAU * f64::from(i) / 48.0)
        .map(|at| (at, 0.35 * (3.0 * at).sin()))
        .map(|(at, up)| v(up.cos() * at.cos(), up.cos() * at.sin(), up.sin()) * 20.0)
        .collect();
    let wire = wire(shapes, Spline::through_closed(&points).unwrap(), 1.5);
    cut(shapes, &ball, &[&wire]).unwrap()
}

/// The front half of an oval dish with a round floor and a round rim.
pub fn half_dish(shapes: &mut Shapes) -> Body {
    let oval = [whole(ellipse(54.0, 36.0))];
    let block = pushed(shapes, &[whole(ellipse(70.0, 52.0))], -30.0, 0.0);
    let pocket = pushed(shapes, &oval, -25.0, 5.0);
    let dish = cut(shapes, &block, &[&pocket]).unwrap();
    let topology = body::topology(shapes, &dish).unwrap();
    let edge = |z: f64| {
        let is_it = |edge: &body::Edge| {
            let p = edge.curve.start_point();
            (p.z - z).abs() < 1e-6 && p.x.hypot(p.y) < 54.5
        };
        topology.edges.iter().position(is_it).unwrap() as u32
    };
    let round =
        |z: f64, radius: f64| Rounding { edges: vec![edge(z)], radius: Radius::Constant(radius), smooth: false };
    let dish = feature::fillet(shapes, &dish, &topology, &[round(-25.0, 12.0), round(0.0, 2.0)], true).unwrap();
    without(shapes, &dish, v(-90.0, -90.0, -90.0), v(90.0, 0.0, 90.0))
}

/// A thread cut into a pin whose free end is where the thread begins.
pub fn threaded_pin(shapes: &mut Shapes) -> Body {
    let axis = Frame { origin: Vec3::ZERO, x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z };
    let thread = Thread::new(axis, thread::find("M12").unwrap(), Side::Outside, 23.4).unwrap();
    let radius = thread.shape.major / 2.0;
    let end = |z: f64| End { centre: v(0.0, 0.0, z), radius };
    let pin = feature::cone(shapes, end(-26.4), end(0.0)).unwrap();
    thread::cut(shapes, &pin, &thread).unwrap()
}

/// A thread that gets shallower and ends.
pub fn fading_thread(shapes: &mut Shapes) -> Body {
    let size = thread::find("M12").unwrap();
    let mut thread = Thread::new(Frame::WORLD, size, Side::Outside, 12.0).unwrap();
    (thread.shape.at_major, thread.shape.at_minor) = (Tip::Flat, Tip::Flat);
    thread.air = 0.15;
    thread.finish = [Finish::Through, Finish::RunOut(3.5)];
    let end = |z: f64| End { centre: v(0.0, 0.0, z), radius: 6.0 };
    let pin = feature::cone(shapes, end(0.0), end(16.0)).unwrap();
    thread::cut(shapes, &pin, &thread).unwrap()
}

/// A ring with a hub and rods that end in the middle of its tube.
pub fn wheel(shapes: &mut Shapes, rods: u32) -> Body {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let ring = feature::torus(shapes, &axis, 34.0, 5.0).unwrap();
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    let hub = |shapes: &mut Shapes, radius: f64, z: f64| {
        feature::cone(shapes, end(v(0.0, 0.0, -z), radius), end(v(0.0, 0.0, z), radius)).unwrap()
    };
    let (hub, bore) = (hub(shapes, 9.0, 10.0), hub(shapes, 5.0, 12.0));
    let mut parts = vec![ring, cut(shapes, &hub, &[&bore]).unwrap()];
    for i in 0..rods {
        let way = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y][i as usize];
        parts.push(feature::cone(shapes, end(way * 7.0, 3.0), end(way * 34.0, 3.0)).unwrap());
    }
    join(shapes, &parts.iter().collect::<Vec<_>>()).unwrap()
}

/// A ring with a claw as thick as its tube, which begins inside of it.
pub fn claw(shapes: &mut Shapes) -> Body {
    let axis = Axis { origin: v(100.0, 0.0, 0.0), direction: Vec3::Z };
    let ring = feature::torus(shapes, &axis, 13.6, 3.0).unwrap();
    let (foot, tip) = (v(109.6, 9.6, 0.0), v(131.0, 31.0, 26.0));
    let claw = feature::cone(shapes, End { centre: foot, radius: 3.0 }, End { centre: tip, radius: 2.6 }).unwrap();
    join(shapes, &[&ring, &claw]).unwrap()
}

/// A turned head with a neck of 2 mm and a slit whose one wall touches the neck: there a circle and two halves of a
/// hyperbola leave one corner in the same direction. With rounding errors as they are at `place`.
pub fn slit_head(shapes: &mut Shapes, place: Vec3) -> Body {
    let end = |radius: f64, z: f64| End { centre: place + v(0.0, 0.0, z), radius };
    let below = feature::cone(shapes, end(6.0, 51.0), end(2.0, 55.0)).unwrap();
    let above = feature::cone(shapes, end(2.0, 55.0), end(3.0, 58.0)).unwrap();
    let head = join(shapes, &[&below, &above]).unwrap();
    without(shapes, &head, place + v(-10.0, 2.0, 43.0), place + v(10.0, 4.5, 60.0))
}

/// A cable around an axis: tubes with a ball as thick as they are in every bend of one degree.
pub fn cable(shapes: &mut Shapes, first: u32, count: u32) -> Body {
    const RADIUS: f64 = 0.565;
    let at = |i: u32| f64::from(first + i).to_radians();
    let point = |i: u32| v(33.1 * at(i).cos(), 33.1 * at(i).sin(), -2.0);
    let tube = |shapes: &mut Shapes, i: u32| {
        let [from, to] = [i, i + 1].map(|i| End { centre: point(i), radius: RADIUS });
        feature::cone(shapes, from, to).unwrap()
    };
    let mut cable = tube(shapes, 0);
    for i in 1..count {
        let ball = feature::sphere(shapes, point(i), RADIUS).unwrap();
        cable = join(shapes, &[&cable, &ball]).unwrap();
        let next = tube(shapes, i);
        cable = join(shapes, &[&cable, &next]).unwrap();
    }
    cable
}

/// Two curves beside a closed spline, 20 mm outside and inside.
pub fn outlines() -> [Segment; 2] {
    let points = [(-165, 0), (-115, -85), (0, -70), (110, -90), (170, 0), (115, 85), (20, 60), (-30, 55), (-115, 85)]
        .map(|(x, y)| v(f64::from(x), f64::from(y), 0.0));
    let middle = Spline::through_with(&points, true, &[None; 9]).unwrap();
    let (start, end) = middle.domain();
    let middle = Segment { curve: Curve::Spline(middle.into()), start, end };
    // It turns to the left, so the left side is inside
    [20.0, -20.0].map(|distance| middle.offset(Vec3::Z, distance, 1e-7).unwrap())
}

/// The strip between the two.
pub fn strip(shapes: &mut Shapes) -> Body {
    let [outer, inner] = outlines().map(|outline| vec![(0, outline)]);
    pushed(shapes, &[outer, back(&inner)], 0.0, 4.0)
}

/// The same without everything right of the middle: no edge is a whole line of its surface.
pub fn half_strip(shapes: &mut Shapes) -> Body {
    let strip = strip(shapes);
    without(shapes, &strip, v(12.0, -200.0, -5.0), v(300.0, 200.0, 10.0))
}

/// A thick rod with a thin one through it, whose axes do not meet.
pub fn crossed_rods(shapes: &mut Shapes) -> Body {
    let mut rod = |from: Vec3, to: Vec3, radius: f64| {
        feature::cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
    };
    let [thick, thin] =
        [rod(v(-30.0, 0.0, 0.0), v(30.0, 0.0, 0.0), 10.0), rod(v(0.0, 2.0, -20.0), v(4.0, 2.0, 20.0), 3.0)];
    join(shapes, &[&thick, &thin]).unwrap()
}

type Make = fn(&mut Shapes) -> Body;

/// Each kind with its name.
pub fn all() -> Vec<(&'static str, Make)> {
    const FAR: f64 = 90.0;
    vec![
        ("bow across the start", |shapes| bow(shapes, -1.0, 1.0)),
        ("bow beside the start", |shapes| bow(shapes, 1.0, 3.0)),
        ("bow from the start", |shapes| bow(shapes, 0.0, 2.0)),
        ("disk with start", |shapes| disk(shapes, false, v(-FAR, -FAR, -FAR), v(0.0, FAR, FAR))),
        ("disk without start", |shapes| disk(shapes, false, v(0.0, -FAR, -FAR), v(FAR, FAR, FAR))),
        ("disk with a bay", |shapes| disk(shapes, false, v(-FAR, -5.0, -FAR), v(-9.0, 5.0, FAR))),
        ("spline disk with start", |shapes| disk(shapes, true, v(-FAR, -FAR, -FAR), v(0.0, FAR, FAR))),
        ("spline disk without start", |shapes| disk(shapes, true, v(0.0, -FAR, -FAR), v(FAR, FAR, FAR))),
        ("band 1", |shapes| band(shapes, 1)),
        ("band 4", |shapes| band(shapes, 4)),
        ("turning loft", turning_loft),
        ("open tube", open_tube),
        ("half horn", half_horn),
        ("turning ring", turning_ring),
        ("wing wire", wing_wire),
        ("grooved ball", grooved_ball),
        ("half dish", half_dish),
        ("threaded pin", threaded_pin),
        ("fading thread", fading_thread),
        ("wheel with 1 rod", |shapes| wheel(shapes, 1)),
        ("wheel with 4 rods", |shapes| wheel(shapes, 4)),
        ("claw", claw),
        ("cable", |shapes| cable(shapes, 150, 12)),
        ("strip", strip),
        ("half strip", half_strip),
        ("crossed rods", crossed_rods),
        ("slit head", |shapes| slit_head(shapes, Vec3::ZERO)),
        ("slit head far out", |shapes| slit_head(shapes, v(-62.5, -87.5, 0.0))),
    ]
}
