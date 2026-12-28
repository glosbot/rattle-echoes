// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One picture for each way to turn an outline around an axis: `cargo run --release -p show --example revolve FOLDER`.

use body::{Body, Shapes, join, topology};
use feature::{
    Axis, End, Revolve, RevolveTo, TurnUntil, cone, cuboid, revolve, revolve_aslant, revolve_face, revolve_thin,
    revolve_thin_to, revolve_to,
};
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use show::Show;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// The outlines stand upright in the plane of x and z and turn around z.
const UPRIGHT: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };
const UP: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
/// Three quarters of a turn: one looks into the body.
const OPEN: [f64; 2] = [0.0, 0.75 * TAU];

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let curve = Curve::Line { origin: a, direction: (b - a).unit().expect("two points") };
    Segment { curve, start: 0.0, end: (b - a).length() }
}

fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

fn oval(centre: Vec3, [major, minor]: [f64; 2], start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Ellipse { frame: Frame { origin: centre, ..Frame::WORLD }, major, minor }, start, end }
}

/// A Bezier curve.
fn bow(points: &[Vec3]) -> Segment {
    let degree = points.len() - 1;
    let knots = [vec![0.0; degree + 1], vec![1.0; degree + 1]].concat();
    let spline = Spline { degree, knots, points: points.to_vec(), weights: Vec::new() };
    Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 }
}

fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

/// An outline turned around z, at a place on the x axis.
fn turned(shapes: &mut Shapes, x: f64, outline: Vec<Segment>, ends: [f64; 2], solid: bool) -> Result<Body, num::Error> {
    let place = Frame { origin: Vec3::X * x, ..UPRIGHT };
    let axis = Axis { origin: place.origin, ..UP };
    revolve(shapes, &Revolve { place, borders: &[border(outline)], axis, start: ends[0], end: ends[1], solid })
}

fn free_curves(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let flat = vec![oval(at(0.0, 14.0), [22.0, 14.0], -FRAC_PI_2, FRAC_PI_2), line(at(0.0, 28.0), at(0.0, 0.0))];
    let drop = vec![
        bow(&[at(0.0, 0.0), at(18.0, 0.0), at(18.0, 14.0), at(5.0, 24.0), at(0.0, 44.0)]),
        line(at(0.0, 44.0), at(0.0, 0.0)),
    ];
    let bodies = [
        turned(&mut shapes, -30.0, flat, OPEN, true)?,
        turned(&mut shapes, 22.0, drop.clone(), [0.0, TAU], true)?,
        turned(&mut shapes, 60.0, drop, OPEN, true)?,
    ];
    let word = "outline with ellipses or splines that reaches the axis";
    show.from(Vec3::new(0.5, -1.2, 0.6)).add("revolve", word, &shapes, &bodies.each_ref())?;
    Ok(())
}

fn lemon_and_apple(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let (radius, beside): (f64, f64) = (20.0, 9.0);
    let half = (beside / radius).acos();
    let tip = radius * half.sin();
    let round = |side: f64, half: f64| {
        vec![arc(at(side * beside, tip), radius, -half, half), line(at(0.0, 2.0 * tip), at(0.0, 0.0))]
    };
    let wide = std::f64::consts::PI - half;
    let bodies = [
        turned(&mut shapes, -34.0, round(-1.0, half), [0.0, TAU], true)?,
        turned(&mut shapes, -6.0, round(-1.0, half), OPEN, true)?,
        turned(&mut shapes, 42.0, round(1.0, wide), OPEN, true)?,
    ];
    let word = "arc whose centre lies across the axis (lemon, apple)";
    show.from(Vec3::new(0.5, -1.2, 0.8)).add("revolve", word, &shapes, &bodies.each_ref())?;
    Ok(())
}

fn surfaces(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let bowl = || {
        vec![line(at(0.0, 0.0), at(10.0, 0.0)), bow(&[at(10.0, 0.0), at(24.0, 4.0), at(14.0, 22.0), at(26.0, 34.0)])]
    };
    let bodies = [
        turned(&mut shapes, -30.0, bowl(), [0.0, TAU], false)?,
        turned(&mut shapes, 30.0, bowl(), [0.0, 0.6 * TAU], false)?,
    ];
    show.from(Vec3::new(0.3, -1.2, 0.9)).add(
        "revolve",
        "open outline, gives a surface",
        &shapes,
        &bodies.each_ref(),
    )?;
    Ok(())
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Vec<Segment> {
    let corners = [at(x[0], y[0]), at(x[1], y[0]), at(x[1], y[1]), at(x[0], y[1])];
    (0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect()
}

/// A pin, and a bar that turns until it meets the pin; both apart and in place.
fn up_to_a_face(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for x in [-45.0, 45.0] {
        let centre = Vec3::new(x, 0.0, 0.0) + Vec3::new(-1.0, 1.0, 0.0) * 20.0;
        let end = |z: f64| End { centre: centre + Vec3::Z * z, radius: 13.0 };
        let pin = cone(&mut shapes, end(-12.0), end(12.0))?;
        let parts = topology(&shapes, &pin)?;
        let round = |f: &body::Face| !matches!(shapes.surfaces[f.surface as usize], geom::Surface::Plane { .. });
        let face = parts.faces.iter().position(round).ok_or("a round face")? as u32;
        let place = Frame { origin: Vec3::X * x, ..UPRIGHT };
        let step = RevolveTo {
            place,
            borders: &[border(rectangle([20.0, 34.0], [-6.0, 6.0]))],
            axis: Axis { origin: place.origin, ..UP },
            start: TurnUntil::Angle(0.0),
            end: TurnUntil::Face { body: &pin, topology: &parts, face },
            ahead: false,
            solid: true,
        };
        bodies.push(revolve_to(&mut shapes, &step)?);
        if x > 0.0 {
            bodies.push(pin);
        }
    }
    show.from(Vec3::new(-0.6, -0.5, 1.2)).add(
        "revolve",
        "up to a face",
        &shapes,
        &bodies.iter().collect::<Vec<_>>(),
    )?;
    Ok(())
}

/// Between a slanted plane and a ball, away from the outline itself.
fn between_limits(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::new(-27.0, 0.0, 0.0), 14.0)?;
    let lean = Frame::around(Vec3::new(12.0, 8.0, 0.0), Vec3::new(-1.0, 0.2, 0.5)).ok_or("a plane")?;
    let step = RevolveTo {
        place: UPRIGHT,
        borders: &[border(rectangle([20.0, 34.0], [-6.0, 6.0]))],
        axis: UP,
        start: TurnUntil::Plane(&lean),
        end: TurnUntil::Body(&ball),
        ahead: true,
        solid: true,
    };
    let bow = revolve_to(&mut shapes, &step)?;
    show.from(Vec3::new(-0.4, 0.8, 1.0)).add("revolve", "from one limit until another", &shapes, &[&bow, &ball])?;
    Ok(())
}

/// A bar around z that turns between two limits.
fn bar(shapes: &mut Shapes, x: f64, start: TurnUntil, end: TurnUntil) -> Result<Body, num::Error> {
    let place = Frame { origin: Vec3::X * x, ..UPRIGHT };
    let borders = [border(rectangle([20.0, 34.0], [-6.0, 6.0]))];
    let axis = Axis { origin: place.origin, ..UP };
    revolve_to(shapes, &RevolveTo { place, borders: &borders, axis, start, end, ahead: false, solid: true })
}

/// Up to a slanted plane, and up to a corner of a small block.
fn up_to_a_plane_or_a_point(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let lean = Frame::around(Vec3::new(-57.0, 0.0, 0.0), Vec3::new(-1.0, 0.2, 0.9)).ok_or("a plane")?;
    let place = Frame { origin: Vec3::new(18.0, 12.0, 0.0), ..Frame::WORLD };
    let block = cuboid(&mut shapes, &place, Vec3::new(8.0, 8.0, 8.0))?;
    let corner = Vec3::new(22.0, 16.0, 4.0);
    let bodies = [
        bar(&mut shapes, -45.0, TurnUntil::Angle(0.0), TurnUntil::Plane(&lean))?,
        bar(&mut shapes, 45.0, TurnUntil::Angle(0.0), TurnUntil::Point(corner))?,
        block,
    ];
    let word = "up to a plane or a point";
    show.from(Vec3::new(-0.6, 0.5, 1.2)).add("revolve", word, &shapes, &bodies.each_ref())?;
    Ok(())
}

fn up_to_a_body(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let place = Frame::new(Vec3::new(-22.0, 20.0, 0.0), Vec3::new(0.8, 0.6, 0.0), Vec3::new(0.0, 0.0, 1.0));
    let block = cuboid(&mut shapes, &place.ok_or("a frame")?, Vec3::new(18.0, 24.0, 30.0))?;
    let turned = bar(&mut shapes, 0.0, TurnUntil::Angle(0.0), TurnUntil::Body(&block))?;
    show.from(Vec3::new(0.3, 0.8, 1.2)).add("revolve", "up to a body", &shapes, &[&turned, &block])?;
    Ok(())
}

/// Forwards to a ball and backwards to a block.
fn to_both_sides(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let ball = feature::sphere(&mut shapes, Vec3::new(-20.0, 20.0, 0.0), 14.0)?;
    let place = Frame { origin: Vec3::new(-4.0, -27.0, 0.0), ..Frame::WORLD };
    let block = cuboid(&mut shapes, &place, Vec3::new(10.0, 24.0, 24.0))?;
    let turned = bar(&mut shapes, 0.0, TurnUntil::Body(&block), TurnUntil::Body(&ball))?;
    let word = "to both sides, each up to its own limit";
    show.from(Vec3::new(0.8, -0.1, 1.2)).add("revolve", word, &shapes, &[&turned, &ball, &block])?;
    Ok(())
}

/// A gutter without ends up to a pin.
fn surface_up_to_a_limit(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let end = |z: f64| End { centre: Vec3::new(-22.0, 20.0, z), radius: 14.0 };
    let pin = cone(&mut shapes, end(-14.0), end(14.0))?;
    let gutter = [border(vec![
        line(at(19.0, 8.0), at(19.0, 0.0)),
        arc(at(27.0, 0.0), 8.0, 0.5 * TAU, TAU),
        line(at(35.0, 0.0), at(35.0, 8.0)),
    ])];
    let (start, end) = (TurnUntil::Angle(0.0), TurnUntil::Body(&pin));
    let step = RevolveTo { place: UPRIGHT, borders: &gutter, axis: UP, start, end, ahead: false, solid: false };
    let turned = revolve_to(&mut shapes, &step)?;
    show.from(Vec3::new(0.5, -0.6, 1.0)).add("revolve", "surface body up to a limit", &shapes, &[&turned, &pin])?;
    Ok(())
}

/// A thin angle section that bends until it meets a pin.
fn wall_up_to_a_limit(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let end = |z: f64| End { centre: Vec3::new(-22.0, 20.0, z), radius: 14.0 };
    let pin = cone(&mut shapes, end(-14.0), end(14.0))?;
    let outline = [border(vec![line(at(20.0, 8.0), at(20.0, -8.0)), line(at(20.0, -8.0), at(34.0, -8.0))])];
    let (start, end) = (TurnUntil::Angle(0.0), TurnUntil::Body(&pin));
    let step = RevolveTo { place: UPRIGHT, borders: &outline, axis: UP, start, end, ahead: false, solid: true };
    let turned = revolve_thin_to(&mut shapes, &step, [2.0, 0.0])?;
    show.from(Vec3::new(0.5, -0.6, 1.0)).add("revolve", "thin walls up to a limit", &shapes, &[&turned, &pin])?;
    Ok(())
}

/// The plain turns: all the way round, a part of it, with a hole, and an outline on the other side of the axis.
fn plain_turns(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let pulley = || {
        let points =
            [at(6.0, 0.0), at(26.0, 0.0), at(26.0, 4.0), at(16.0, 10.0), at(26.0, 16.0), at(26.0, 20.0), at(6.0, 20.0)];
        (0..7).map(|i| line(points[i], points[(i + 1) % 7])).collect::<Vec<_>>()
    };
    let whole = turned(&mut shapes, 0.0, pulley(), [0.0, TAU], true)?;
    show.from(Vec3::new(0.5, -1.2, 0.8)).add("revolve", "full turn", &shapes, &[&whole])?;
    let parts =
        [turned(&mut shapes, -32.0, pulley(), OPEN, true)?, turned(&mut shapes, 32.0, pulley(), [-0.6, 1.4], true)?];
    show.add("revolve", "part of a turn, one or two sides", &shapes, &parts.each_ref())?;
    // The border of a hole runs clockwise.
    let hole = arc(at(26.0, 10.0), 6.0, 0.0, TAU).reversed();
    let borders = [border(rectangle([16.0, 36.0], [0.0, 20.0])), border(vec![hole])];
    let step = Revolve { place: UPRIGHT, borders: &borders, axis: UP, start: OPEN[0], end: OPEN[1], solid: true };
    let pipe = revolve(&mut shapes, &step)?;
    show.add("revolve", "outline with a hole", &shapes, &[&pipe])?;
    let wedge = |side: f64| {
        let points = [at(side * 10.0, 0.0), at(side * 30.0, 0.0), at(side * 10.0, 24.0)];
        let order = if side > 0.0 { [0, 1, 2] } else { [0, 2, 1] };
        (0..3).map(|i| line(points[order[i]], points[order[(i + 1) % 3]])).collect::<Vec<_>>()
    };
    let both = [
        turned(&mut shapes, 0.0, wedge(1.0), [0.0, 0.8], true)?,
        turned(&mut shapes, 0.0, wedge(-1.0), [0.0, 0.8], true)?,
    ];
    show.add("revolve", "outline on the other side of the axis", &shapes, &both.each_ref())?;
    Ok(())
}

/// A face of a box that opens like a lid, alone and joined.
fn lid(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for (x, joined) in [(-30.0, false), (30.0, true)] {
        let block = cuboid(&mut shapes, &Frame { origin: Vec3::X * x, ..Frame::WORLD }, Vec3::new(40.0, 26.0, 12.0))?;
        let parts = topology(&shapes, &block)?;
        let face = parts.faces.iter().position(|f| f.centre.z > 5.9).ok_or("an upper face")? as u32;
        let back = |e: &body::Edge| {
            let middle = e.curve.curve.point((e.curve.start + e.curve.end) / 2.0);
            (middle - Vec3::new(x, 13.0, 6.0)).length() < 1e-6
        };
        let edge = parts.edges.iter().position(back).ok_or("an edge behind")? as u32;
        let lifted = revolve_face(&mut shapes, &parts, face, edge, [0.0, 1.2])?;
        if joined {
            bodies.push(join(&shapes, &[&block, &lifted])?);
        } else {
            bodies.extend([block, lifted]);
        }
    }
    let word = "a flat face by less than a full turn, around one of its edges";
    show.from(Vec3::new(0.7, -1.2, 0.6)).add("revolve", word, &shapes, &bodies.iter().collect::<Vec<_>>())?;
    Ok(())
}

fn thin_walls(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let glass = vec![
        line(at(0.0, 0.0), at(16.0, 0.0)),
        line(at(16.0, 0.0), at(3.0, 5.0)),
        line(at(3.0, 5.0), at(3.0, 22.0)),
        line(at(3.0, 22.0), at(18.0, 34.0)),
        line(at(18.0, 34.0), at(18.0, 52.0)),
    ];
    let hose = vec![arc(at(24.0, 14.0), 10.0, 0.0, TAU)];
    let mut bodies = Vec::new();
    for (x, outline, end) in [(-46.0, glass, 0.75 * TAU), (22.0, hose, 0.7 * TAU)] {
        let place = Frame { origin: Vec3::X * x, ..UPRIGHT };
        let axis = Axis { origin: place.origin, ..UP };
        let step = Revolve { place, borders: &[border(outline)], axis, start: 0.0, end, solid: true };
        bodies.push(revolve_thin(&mut shapes, &step, [1.5, 0.0])?);
    }
    show.from(Vec3::new(0.6, -1.2, 0.7)).add("revolve", "thin walls", &shapes, &bodies.iter().collect::<Vec<_>>())?;
    Ok(())
}

/// A square in a plane that leans away from the axis.
fn aslant(show: &mut Show) -> Outcome {
    let mut shapes = Shapes::default();
    let (sin, cos) = 0.7f64.sin_cos();
    let place = Frame {
        origin: Vec3::new(30.0, 0.0, 0.0),
        x: Vec3::X,
        y: Vec3::new(0.0, sin, cos),
        z: Vec3::new(0.0, -cos, sin),
    };
    let borders = [border(rectangle([-9.0, 9.0], [-12.0, 12.0]))];
    let step = Revolve { place, borders: &borders, axis: UP, start: 0.0, end: 0.6 * TAU, solid: true };
    let body = revolve_aslant(&mut shapes, &step)?;
    let word = "outline whose plane does not hold the axis";
    show.from(Vec3::new(0.8, -1.0, 0.8)).add("revolve", word, &shapes, &[&body])?;
    Ok(())
}

fn main() -> Outcome {
    let mut show = Show::new()?;
    plain_turns(&mut show)?;
    free_curves(&mut show)?;
    lemon_and_apple(&mut show)?;
    surfaces(&mut show)?;
    up_to_a_face(&mut show)?;
    up_to_a_plane_or_a_point(&mut show)?;
    up_to_a_body(&mut show)?;
    to_both_sides(&mut show)?;
    between_limits(&mut show)?;
    surface_up_to_a_limit(&mut show)?;
    lid(&mut show)?;
    thin_walls(&mut show)?;
    wall_up_to_a_limit(&mut show)?;
    aslant(&mut show)?;
    Ok(())
}
