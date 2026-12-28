// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What the step `extrusion` makes, one picture for each variant: `cargo run --release -p show --example extrude
//! FOLDER`.

use body::{Body, Shapes, topology};
use feature::{End, Extrusion, Start, Thin, Until, cone, cuboid, extrusion, moved, sphere};
use geom::{Curve, Frame, Segment, Spline};
use num::{Matrix, Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const PLAIN: Extrusion = Extrusion {
    place: Frame::WORLD,
    areas: &[],
    direction: None,
    start: Start::At(0.0),
    ends: [None, None],
    taper: [0.0; 2],
    single: &[],
    thin: None,
    solid: true,
    closes: false,
};

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

fn bezier(points: &[Vec3]) -> Segment {
    let knots = [vec![0.0; points.len()], vec![1.0; points.len()]].concat();
    let spline = Spline { degree: points.len() - 1, knots, points: points.to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

fn numbered(pieces: Vec<Segment>) -> Border {
    (0..).zip(pieces).collect()
}

fn way(points: &[Vec3]) -> Vec<Segment> {
    points.windows(2).map(|two| line(two[0], two[1])).collect()
}

fn polygon(points: &[Vec3]) -> Border {
    numbered(way(&[points, &points[..1]].concat()))
}

fn rectangle(low: Vec3, high: Vec3) -> Border {
    polygon(&[low, v(high.x, low.y), high, v(low.x, high.y)])
}

fn aside(shapes: &mut Shapes, body: &Body, x: f64, y: f64) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: v(x, y), ..Matrix::IDENTITY })
}

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: low + size * 0.5, ..Frame::WORLD }, size)
}

fn up<'a>(height: f64) -> [Option<Until<'a>>; 2] {
    [None, Some(Until::At(height))]
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    let mut shapes = Shapes::default();
    let name = "extrude";

    // An ellipse that shrinks until its sides fold, and an outline with a spline that grows
    let round = Curve::Ellipse { frame: Frame::WORLD, major: 16.0, minor: 10.0 };
    let ellipse = [vec![numbered(vec![Segment { curve: round, start: 0.0, end: TAU }])]];
    let bent = bezier(&[v(14.0, 0.0), v(10.0, 26.0), v(-2.0, -8.0), v(-14.0, 16.0), v(-14.0, 0.0)]);
    let drop = [vec![numbered(vec![line(v(-14.0, 0.0), v(14.0, 0.0)), bent])]];
    let step = Extrusion { areas: &ellipse, ends: up(9.0), taper: [0.0, -PI / 4.0], ..PLAIN };
    let one = extrusion(&mut shapes, &step)?;
    let two = extrusion(&mut shapes, &Extrusion { areas: &drop, ends: up(9.0), taper: [0.0, 0.3], ..PLAIN })?;
    let two = aside(&mut shapes, &two, 40.0, -4.0)?;
    show.from(Vec3::new(0.3, -1.0, 1.1));
    show.add(name, "with a taper: ellipses and splines", &shapes, &[&one, &two])?;

    // Two rooms with a narrow way between them: it closes, and an arc between two sides vanishes
    let neck = [
        v(0.0, 0.0),
        v(20.0, 0.0),
        v(20.0, 7.0),
        v(30.0, 7.0),
        v(30.0, 0.0),
        v(46.0, 0.0),
        v(46.0, 20.0),
        v(30.0, 20.0),
        v(30.0, 13.0),
        v(20.0, 13.0),
        v(20.0, 20.0),
    ];
    let mut pieces = way(&neck);
    pieces.push(line(v(20.0, 20.0), v(6.0, 20.0)));
    pieces.push(arc(v(6.0, 14.0), 6.0, FRAC_PI_2, PI));
    pieces.push(line(v(0.0, 14.0), v(0.0, 0.0)));
    let rooms = [vec![numbered(pieces)]];
    let step = Extrusion { areas: &rooms, ends: up(12.0), taper: [0.0, -PI / 4.0], closes: true, ..PLAIN };
    let one = extrusion(&mut shapes, &step)?;
    // A disc without a slice, downwards so that its small end lies above: the arc grows until it meets itself
    let pie = numbered(vec![
        line(v(0.0, 0.0), v(8.0, 0.0)),
        arc(v(0.0, 0.0), 8.0, 0.0, 1.8 * PI),
        line(arc(v(0.0, 0.0), 8.0, 0.0, 1.8 * PI).end_point(), v(0.0, 0.0)),
    ]);
    let pie = [vec![pie]];
    let step = Extrusion {
        areas: &pie,
        direction: Some(-Vec3::Z),
        start: Start::At(-10.0),
        ends: up(10.0),
        taper: [0.0, PI / 5.0],
        ..PLAIN
    };
    let two = extrusion(&mut shapes, &step)?;
    let two = aside(&mut shapes, &two, 66.0, 10.0)?;
    show.from(Vec3::new(0.25, -1.0, 1.3));
    show.add(
        name,
        "with a taper: sides that vanish beside an arc or meet before the end, an arc that grows beyond a circle",
        &shapes,
        &[&one, &two],
    )?;

    // An open outline with a line, an arc and a line
    let channel = [vec![numbered(vec![
        line(v(-12.0, 16.0), v(-12.0, 0.0)),
        arc(v(0.0, 0.0), 12.0, PI, TAU),
        line(v(12.0, 0.0), v(12.0, 16.0)),
    ])]];
    let step = Extrusion { areas: &channel, ends: up(12.0), taper: [0.0, 0.45], solid: false, ..PLAIN };
    let sheet = extrusion(&mut shapes, &step)?;
    show.from(Vec3::new(0.5, 1.0, 0.9)).add(name, "open outline with a taper", &shapes, &[&sheet])?;

    // Up to a barrel, and 4 mm into it; up to a chain of steps
    let end = |x: f64, y: f64, z: f64| End { centre: Vec3::new(x, y, z), radius: 12.0 };
    let barrel = cone(&mut shapes, end(0.0, -20.0, 26.0), end(0.0, 20.0, 26.0))?;
    let parts = topology(&shapes, &barrel)?;
    let is_round = |i: &u32| {
        let number = parts.faces[*i as usize].surface;
        !matches!(shapes.surfaces[number as usize], geom::Surface::Plane { .. })
    };
    let faces: Vec<u32> = (0..parts.faces.len() as u32).filter(is_round).collect();
    let mut bodies = vec![barrel.clone()];
    for (y, beyond) in [(-15.0, 0.0), (1.0, -5.0)] {
        let areas = [vec![rectangle(v(-9.0, y), v(9.0, y + 13.0))]];
        let end = Until::Faces { body: &barrel, topology: &parts, faces: &faces, beyond };
        bodies.push(extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(end)], ..PLAIN })?);
    }
    let low = block(&mut shapes, Vec3::new(30.0, -20.0, 14.0), Vec3::new(14.0, 40.0, 14.0))?;
    let high = block(&mut shapes, Vec3::new(44.0, -20.0, 21.0), Vec3::new(14.0, 40.0, 7.0))?;
    let stairs = body::join(&mut shapes, &[&low, &high])?;
    let parts = topology(&shapes, &stairs)?;
    let below = |i: &u32| {
        let at = parts.faces[*i as usize].centre;
        at.z < 21.5 && at.x > 31.0 && at.x < 57.0 && at.y.abs() < 19.0
    };
    let faces: Vec<u32> = (0..parts.faces.len() as u32).filter(below).collect();
    let areas = [vec![rectangle(v(34.0, -16.0), v(54.0, 10.0))]];
    let end = Until::Faces { body: &stairs, topology: &parts, faces: &faces, beyond: 0.0 };
    let post = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(end)], ..PLAIN })?;
    bodies.extend([stairs, post]);
    show.from(Vec3::new(0.35, -1.0, -0.35)).add(
        name,
        "up to a curved face or a chain of faces, with a distance beyond it",
        &shapes,
        &bodies.iter().collect::<Vec<_>>(),
    )?;

    // Up to whatever comes next: a ball, and a plate behind it, which is left out of the picture
    let ball = sphere(&mut shapes, Vec3::new(-8.0, 0.0, 22.0), 9.0)?;
    let plate = block(&mut shapes, Vec3::new(-24.0, -14.0, 32.0), Vec3::new(48.0, 28.0, 4.0))?;
    let areas = [vec![rectangle(v(-12.0, -10.0), v(18.0, 4.0))]];
    let end = Until::Bodies { bodies: &[&plate, &ball], beyond: 0.0 };
    let post = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: [None, Some(end)], ..PLAIN })?;
    let alone = aside(&mut shapes, &post, 55.0, 0.0)?;
    show.from(Vec3::new(-0.9, -1.0, 1.1));
    show.add(name, "up to the next body", &shapes, &[&ball, &post, &alone])?;

    // A wall along an open outline and one around an area
    let open = [vec![numbered(vec![
        line(v(-24.0, 0.0), v(-8.0, 0.0)),
        arc(v(-8.0, 8.0), 8.0, -FRAC_PI_2, 0.0),
        line(v(0.0, 8.0), v(0.0, 20.0)),
    ])]];
    let wall = Thin { inwards: 1.5, outwards: 1.5 };
    let one = extrusion(&mut shapes, &Extrusion { areas: &open, ends: up(14.0), thin: Some(wall), ..PLAIN })?;
    let closed = [vec![rectangle(v(12.0, -2.0), v(42.0, 20.0))]];
    let wall = Thin { inwards: 0.0, outwards: 2.0 };
    let step = Extrusion { areas: &closed, ends: up(14.0), thin: Some(wall), taper: [0.0, 0.2], ..PLAIN };
    let two = extrusion(&mut shapes, &step)?;
    show.from(Vec3::new(0.4, -1.0, 1.2));
    show.add(name, "thin walls along an outline, open or closed, to one or both sides", &shapes, &[&one, &two])?;

    // Four sides, four tapers
    let areas = [vec![rectangle(v(0.0, 0.0), v(30.0, 20.0))]];
    let single = [(0, [0.0, 0.5]), (1, [0.0, 0.0]), (2, [0.0, -0.3]), (3, [0.0, -0.8])];
    let one = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: up(15.0), single: &single, ..PLAIN })?;
    show.from(Vec3::new(-0.8, -1.0, 0.8));
    show.add(name, "a different taper for single sides", &shapes, &[&one])?;

    // From a plane beside the outline, along a slope, with another taper on each side
    let ring = |x: f64, radius: f64, from: f64, to: f64| numbered(vec![arc(v(x, 0.0), radius, from, to)]);
    let disc = [vec![ring(0.0, 8.0, 0.0, TAU)]];
    let slope = Some(Vec3::new(0.5, 0.0, 1.0));
    let step = Extrusion { areas: &disc, direction: slope, ends: up(24.0), ..PLAIN };
    let one = extrusion(&mut shapes, &step)?;
    let areas = [vec![rectangle(v(30.0, -8.0), v(50.0, 8.0))]];
    let ends = [Some(Until::At(8.0)), Some(Until::At(14.0))];
    let step = Extrusion { areas: &areas, start: Start::At(8.0), ends, taper: [-0.2, -0.45], ..PLAIN };
    let two = extrusion(&mut shapes, &step)?;
    let words = "along any direction, from a plane beside the outline, one or two sides, symmetric";
    show.from(Vec3::new(0.2, -1.0, 0.35)).add(name, words, &shapes, &[&one, &two])?;

    // Three areas: two with holes that share a side, and an island in one of the holes
    let areas = [
        vec![rectangle(v(-15.0, -12.0), v(15.0, 12.0)), ring(0.0, 9.0, TAU, 0.0)],
        vec![ring(0.0, 5.0, 0.0, TAU)],
        vec![rectangle(v(15.0, -6.0), v(33.0, 6.0)), ring(24.0, 3.0, TAU, 0.0)],
    ];
    let one = extrusion(&mut shapes, &Extrusion { areas: &areas, ends: up(6.0), ..PLAIN })?;
    show.from(Vec3::new(0.4, -1.0, 1.2));
    show.add(name, "several areas with holes in one step, areas that touch", &shapes, &[&one])?;

    // An open outline as a surface up to the barrel
    let hook = [vec![numbered(vec![
        line(v(-9.0, -14.0), v(4.0, -14.0)),
        arc(v(4.0, -9.0), 5.0, -FRAC_PI_2, 0.0),
        line(v(9.0, -9.0), v(9.0, 12.0)),
    ])]];
    let end = Until::Bodies { bodies: &[&barrel], beyond: 0.0 };
    let step = Extrusion { areas: &hook, ends: [None, Some(end)], solid: false, ..PLAIN };
    let sheet = extrusion(&mut shapes, &step)?;
    let alone = aside(&mut shapes, &sheet, 34.0, 0.0)?;
    let words = "open or closed outline as a surface, up to a face or a chain of faces";
    show.from(Vec3::new(0.6, -1.0, 0.25)).add(name, words, &shapes, &[&barrel, &sheet, &alone])?;
    Ok(())
}
