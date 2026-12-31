// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies with every kind of surface, with holes near seams and poles.

use body::{Body, Shapes, cut, join, topology};
use feature::{
    Axis, End, Extrude, Loft, PathCorners, Pipe, PipeSection, Radius, Revolve, Rounding, Section, cone, cuboid,
    extrude, fillet, loft, pipe, revolve, sphere, torus,
};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn pin(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

pub fn block(shapes: &mut Shapes, middle: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: middle, ..Frame::WORLD }, size).unwrap()
}

/// A bar along z between a closed spline and its copy.
pub fn bar(shapes: &mut Shapes, places: &[Vec3], height: f64) -> Body {
    let outline = Spline::through_closed(places).unwrap();
    let (start, end) = outline.domain();
    let spline = Segment { curve: Curve::Spline(Arc::new(outline)), start, end };
    let borders = [vec![(0, spline)]];
    extrude(
        shapes,
        &Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: height, taper: [0.0; 2], solid: true },
    )
    .unwrap()
}

/// A straight piece from (r, z) to (r, z) of an outline.
fn line(from: [f64; 2], to: [f64; 2]) -> Segment {
    let [from, to] = [from, to].map(|[r, z]| v(r, z, 0.0));
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: [f64; 2], radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: v(centre[0], centre[1], 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

/// A piece of a parabola from the axis, where it is level, to (r, z), or back from there.
fn parabola(from: f64, [r, z]: [f64; 2], back: bool) -> Segment {
    let mut points = vec![v(0.0, from, 0.0), v(r / 2.0, from, 0.0), v(r, z, 0.0)];
    if back {
        points.reverse();
    }
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let spline = Spline { degree: 2, knots, points, weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

/// A piece of the axis from z to z.
fn axis(from: f64, to: f64) -> Segment {
    line([0.0, from], [0.0, to])
}

/// The outline of a lemon of 8 mm radius between two directions of its arc, as far as that reaches.
fn lemon(from: f64, to: f64) -> Vec<Segment> {
    let (across, radius) = (12.0f64, 20.0f64);
    let tip = (across / radius).acos();
    let (from, to) = (from.max(-tip), to.min(tip));
    let place = |angle: f64| [(radius * angle.cos() - across).max(0.0), radius * angle.sin()];
    let (low, high) = (place(from), place(to));
    let mut pieces = vec![arc([-across, 0.0], radius, from, to)];
    if to < tip {
        pieces.push(line(high, [0.0, high[1]]));
    }
    pieces.push(axis(high[1], low[1]));
    if from > -tip {
        pieces.push(line([0.0, low[1]], low));
    }
    pieces
}

/// An outline turned around z.
fn turned(shapes: &mut Shapes, pieces: Vec<Segment>) -> Body {
    turned_by(shapes, pieces, TAU)
}

fn turned_by(shapes: &mut Shapes, pieces: Vec<Segment>, angle: f64) -> Body {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let borders = [(0..).zip(pieces).collect()];
    revolve(shapes, &Revolve { place, borders: &borders, axis, start: 0.0, end: angle, solid: true }).unwrap()
}

type Named = (&'static str, Shapes, Body);

fn named(name: &'static str, make: impl FnOnce(&mut Shapes) -> Body) -> Named {
    let mut shapes = Shapes::default();
    let body = make(&mut shapes);
    (name, shapes, body)
}

pub fn all() -> Vec<Named> {
    vec![
        named("box", |s| block(s, v(0.0, 0.0, 0.0), v(20.0, 10.0, 4.0))),
        named("plate", |s| {
            let plate = block(s, Vec3::ZERO, v(40.0, 30.0, 10.0));
            let pins = [(3.0, 2.0, 5.0), (-15.0, 10.0, 2.0), (13.0, 2.0, 4.0)]
                .map(|(x, y, r)| pin(s, v(x, y, -6.0), v(x, y, 6.0), r));
            cut(s, &plate, &[&pins[0], &pins[1], &pins[2]]).unwrap()
        }),
        named("ball", |s| sphere(s, v(1.0, 2.0, 3.0), 8.0).unwrap()),
        named("ring", |s| {
            let axis = Axis { origin: v(0.0, 0.0, 1.0), direction: v(1.0, 2.0, 3.0) };
            torus(s, &axis, 20.0, 4.0).unwrap()
        }),
        named("cone", |s| {
            let ends = [(0.0, 10.0), (10.0, 0.0)].map(|(z, radius)| End { centre: v(0.0, 0.0, z), radius });
            cone(s, ends[0], ends[1]).unwrap()
        }),
        named("stub", |s| {
            let ends = [(0.0, 10.0), (12.0, 3.0)].map(|(z, radius)| End { centre: v(0.0, 0.0, z), radius });
            cone(s, ends[0], ends[1]).unwrap()
        }),
        // A bore through the pole and one beside it, one over the seam
        named("fat_ring", |s| torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 14.0, 9.0).unwrap()),
        named("ball_bores", |s| {
            let ball = sphere(s, Vec3::ZERO, 10.0).unwrap();
            let one = pin(s, v(0.0, 0.0, 3.0), v(0.0, 0.0, 12.0), 2.0);
            let two = pin(s, v(-3.0, 0.5, -12.0), v(-3.0, 0.5, -4.0), 2.9);
            let three = pin(s, v(-12.0, 0.0, 0.0), v(-5.0, 0.0, 0.0), 3.0);
            cut(s, &ball, &[&one, &two, &three]).unwrap()
        }),
        named("ring_bores", |s| {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let ring = torus(s, &axis, 20.0, 5.0).unwrap();
            let one = pin(s, v(-20.0, 0.0, -9.0), v(-20.0, 0.0, 9.0), 2.0);
            let two = pin(s, v(10.0, 0.0, 0.5), v(30.0, 0.0, 0.5), 2.0);
            cut(s, &ring, &[&one, &two]).unwrap()
        }),
        named("cone_bores", |s| {
            let ends = [(0.0, 10.0), (20.0, 0.0)].map(|(z, radius)| End { centre: v(0.0, 0.0, z), radius });
            let body = cone(s, ends[0], ends[1]).unwrap();
            let one = pin(s, v(-12.0, 0.0, 8.0), v(12.0, 0.0, 8.0), 2.0);
            cut(s, &body, &[&one]).unwrap()
        }),
        named("tee", |s| {
            let one = pin(s, v(-15.0, 0.0, 0.0), v(15.0, 0.0, 0.0), 6.0);
            let two = pin(s, v(0.0, 0.0, 0.0), v(0.0, 3.0, 14.0), 4.0);
            join(s, &[&one, &two]).unwrap()
        }),
        named("rounded", |s| {
            let body = block(s, Vec3::ZERO, v(20.0, 14.0, 8.0));
            let faces = topology(s, &body).unwrap();
            let edges: Vec<u32> = (0..faces.edges.len() as u32).collect();
            let rounding = Rounding { edges, radius: Radius::Constant(2.0), smooth: false };
            fillet(s, &body, &faces, &[rounding], true).unwrap()
        }),
        named("bar", |s| {
            let places =
                [v(10.0, 0.0, 0.0), v(3.0, 3.0, 0.0), v(0.0, 12.0, 0.0), v(-6.0, 2.0, 0.0), v(-2.0, -8.0, 0.0)];
            let bar = bar(s, &places, 20.0);
            let balls = [4.0, 16.0].map(|z| sphere(s, v(3.0, 3.0, z), 4.0).unwrap());
            cut(s, &bar, &[&balls[0], &balls[1]]).unwrap()
        }),
        // A wall of 0.2 mm, thinner than the coarse triangles lie from it
        named("tube", |s| {
            let outside = pin(s, Vec3::ZERO, v(0.0, 0.0, 9.0), 10.0);
            let inside = pin(s, v(0.0, 0.0, -1.0), v(0.0, 0.0, 10.0), 9.8);
            let hole = pin(s, v(5.0, 0.0, 4.0), v(15.0, 0.0, 4.0), 1.0);
            cut(s, &outside, &[&inside, &hole]).unwrap()
        }),
        named("tiny_on_huge", |s| {
            let plate = block(s, Vec3::ZERO, v(300.0, 200.0, 20.0));
            let one = pin(s, v(0.0, 0.0, -11.0), v(0.0, 0.0, 11.0), 0.2);
            let two = pin(s, v(149.5, 0.0, -11.0), v(149.5, 0.0, 11.0), 0.3);
            cut(s, &plate, &[&one, &two]).unwrap()
        }),
        named("half_ball", |s| {
            let ball = sphere(s, Vec3::ZERO, 10.0).unwrap();
            let half = block(s, v(0.0, 0.0, -15.0), v(30.0, 30.0, 30.0));
            let side = block(s, v(17.0, 0.0, 0.0), v(30.0, 30.0, 30.0));
            cut(s, &ball, &[&half, &side]).unwrap()
        }),
        // A spoke that runs into a ring
        named("wheel", |s| {
            let ring = torus(s, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 50.0, 7.0).unwrap();
            let spoke = pin(s, v(8.0, 0.0, 0.0), v(50.0, 0.0, 0.0), 4.0);
            join(s, &[&ring, &spoke]).unwrap()
        }),
        named("dish", |s| {
            let outline = vec![
                line([4.0, 0.0], [44.0, 0.0]),
                line([44.0, 0.0], [44.0, 5.0]),
                arc([38.0, 5.0], 6.0, 0.0, FRAC_PI_2),
                line([38.0, 11.0], [34.0, 11.0]),
                arc([34.0, 33.0], 22.0, 3.0 * FRAC_PI_2, PI),
                line([12.0, 33.0], [4.0, 33.0]),
                line([4.0, 33.0], [4.0, 0.0]),
            ];
            turned(s, outline)
        }),
        named("lamp", |s| {
            let outline = vec![
                line([4.0, 0.0], [44.0, 0.0]),
                line([44.0, 0.0], [44.0, 7.0]),
                line([44.0, 7.0], [40.0, 11.0]),
                line([40.0, 11.0], [34.0, 11.0]),
                arc([34.0, 33.0], 22.0, 3.0 * FRAC_PI_2, PI),
                line([12.0, 33.0], [12.0, 36.0]),
                arc([12.0, 50.0], 14.0, -FRAC_PI_2, FRAC_PI_2),
                line([12.0, 64.0], [12.0, 70.0]),
                line([12.0, 70.0], [17.0, 70.0]),
                line([17.0, 70.0], [17.0, 82.0]),
                line([17.0, 82.0], [4.0, 82.0]),
                line([4.0, 82.0], [4.0, 0.0]),
            ];
            turned(s, outline)
        }),
        // Three quarters of a mirror: two open free surfaces that shrink to a point on the axis
        named("mirror", |s| {
            let outline = vec![
                parabola(0.0, [30.0, 15.0], false),
                line([30.0, 15.0], [30.0, 18.0]),
                parabola(3.0, [30.0, 18.0], true),
                line([0.0, 3.0], [0.0, 0.0]),
            ];
            turned_by(s, outline, 0.75 * TAU)
        }),
        // A wall of 0.4 mm at one end, beside faces that are long and narrow
        named("post", |s| {
            let post = block(s, Vec3::ZERO, v(8.0, 8.0, 100.0));
            let bore = pin(s, v(0.0, 0.0, 45.0), v(0.0, 0.0, 55.0), 3.6);
            cut(s, &post, &[&bore]).unwrap()
        }),
        // A thin round wire along a piece of an ellipse
        named("wire", |s| {
            let curve = Curve::ellipse_through(Vec3::ZERO, v(115.0, 0.0, 0.0), v(0.0, 70.0, 0.0)).unwrap();
            let path = [Segment { curve, start: 4.0, end: TAU }];
            let (section, corners) = (PipeSection::Round, PathCorners::Cut);
            pipe(s, &Pipe { path: &path, section, size: 0.9, wall: None, corners, part: 1.0 }).unwrap()
        }),
        // Arcs whose centre lies across the axis: a lemon, one with an end cut off, a barrel, and an apple
        named("lemon", |s| turned(s, lemon(-PI, PI))),
        named("lemon_end", |s| turned(s, lemon(-PI, 0.4))),
        named("lemon_slice", |s| turned_by(s, lemon(-PI, PI), 1.0)),
        named("barrel", |s| turned(s, lemon(-0.5, 0.4))),
        // A free surface that comes to a point like a flat cone, over three quarters of a turn
        named("pointed", |s| {
            let points = vec![v(20.0, 2.0, 0.0), v(8.0, 12.0, 0.0), v(0.0, 9.0, 0.0)];
            let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
            let spline = Spline { degree: 2, knots, points, weights: Vec::new() };
            let top = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 };
            let pieces = vec![line([0.0, 0.0], [20.0, 0.0]), line([20.0, 0.0], [20.0, 2.0]), top, axis(9.0, 0.0)];
            turned_by(s, pieces, 4.5)
        }),
        // One free surface around the whole body, from tip to tip
        named("bulb", |s| {
            let points = [[0.0, -14.0], [5.0, -14.0], [9.0, -4.0], [6.0, 8.0], [3.0, 20.0], [0.0, 20.0]];
            let points = points.map(|[r, z]| v(r, z, 0.0)).to_vec();
            let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
            let spline = Spline { degree: 3, knots, points, weights: Vec::new() };
            let outline = Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 3.0 };
            turned(s, vec![outline, axis(20.0, -14.0)])
        }),
        // Half of a groove: its tube is cut twice in whole circles, which touch the bore in one corner
        named("groove", |s| {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::X };
            let shaft = pin(s, v(-10.0, 0.0, 0.0), v(4.0, 0.0, 0.0), 14.0);
            let ring = torus(s, &axis, 15.5, 1.5).unwrap();
            let outer = pin(s, v(-10.0, 0.0, 0.0), v(4.0, 0.0, 0.0), 20.0);
            let head = cut(s, &outer, &[&shaft]).unwrap();
            let head = cut(s, &head, &[&ring]).unwrap();
            let half = block(s, v(0.0, -25.0, 0.0), v(60.0, 50.0, 60.0));
            cut(s, &head, &[&half]).unwrap()
        }),
        // A ruled surface like a piece of a cone, whose tip lies on its border
        named("roof", |s| {
            let points = vec![v(3.0, 3.5, 0.0), v(0.0, 6.3, 0.0), v(-3.0, 3.5, 0.0)];
            let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
            let arch = Curve::Spline(Arc::new(Spline { degree: 2, knots, points, weights: Vec::new() }));
            let arch = Segment { curve: arch, start: 0.0, end: 1.0 };
            let outline = [vec![(0, line([-3.0, 3.5], [3.0, 3.5])), (1, arch)]];
            let end = Frame { origin: v(0.0, 4.25, 11.5), ..Frame::WORLD };
            let sections = [Section { place: Frame::WORLD, borders: &outline }, Section { place: end, borders: &[] }];
            loft(s, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true }).unwrap()
        }),
        named("barrel_bores", |s| {
            let barrel = turned(s, lemon(-0.5, 0.4));
            let bore = pin(s, v(-20.0, 0.0, 1.0), v(20.0, 0.0, 1.0), 2.0);
            cut(s, &barrel, &[&bore]).unwrap()
        }),
        named("apple", |s| {
            let half = (-0.3f64).acos();
            turned(s, vec![arc([3.0, 0.0], 10.0, -half, half), axis(10.0 * half.sin(), -10.0 * half.sin())])
        }),
    ]
}
