// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Four roundings of `fillet`: `cargo run --release -p show --example roundings FOLDER`. Where it helps, the body
//! before the step stands on the left.

use body::{Body, Shapes, Topology};
use feature::{Extrude, Radius, Rounding, extrude, fillet};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(number, piece)| (number as u32, piece)).collect()
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two places");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn arc(middle: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    let frame = Frame { origin: middle, ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start, end }
}

fn polygon(corners: &[Vec3]) -> Border {
    border((0..corners.len()).map(|i| line(corners[i], corners[(i + 1) % corners.len()])).collect())
}

/// A rectangle around `middle`, with round corners if `radius` is not 0.
fn plate(middle: Vec3, wide: f64, deep: f64, radius: f64) -> Border {
    let signs = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    if radius == 0.0 {
        return polygon(&signs.map(|(x, y)| middle + v(x * wide / 2.0, y * deep / 2.0, 0.0)));
    }
    let arcs: Vec<Segment> = signs
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let centre = middle + v(x * (wide / 2.0 - radius), y * (deep / 2.0 - radius), 0.0);
            let from = i as f64 * FRAC_PI_2;
            arc(centre, radius, from, from + FRAC_PI_2)
        })
        .collect();
    let mut pieces = Vec::new();
    for (i, piece) in arcs.iter().enumerate() {
        pieces.push(piece.clone());
        pieces.push(line(piece.end_point(), arcs[(i + 1) % 4].start_point()));
    }
    border(pieces)
}

fn prism(shapes: &mut Shapes, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0, 0.0], solid: true })
}

/// The edges whose middle this function chooses.
fn edges(topology: &Topology, choose: impl Fn(Vec3) -> bool) -> Vec<u32> {
    let middle = |curve: &Segment| curve.curve.point((curve.start + curve.end) / 2.0);
    let all = topology.edges.iter().enumerate();
    all.filter(|(_, edge)| choose(middle(&edge.curve))).map(|(number, _)| number as u32).collect()
}

/// Rounds the chosen edges, each group with its radius.
fn round(shapes: &mut Shapes, body: &Body, groups: &[(&dyn Fn(Vec3) -> bool, Radius)]) -> Result<Body> {
    let topology = body::topology(shapes, body)?;
    let roundings: Vec<Rounding> = groups
        .iter()
        .map(|(choose, radius)| Rounding { edges: edges(&topology, choose), radius: radius.clone(), smooth: false })
        .collect();
    fillet(shapes, body, &topology, &roundings, true)
}

/// A plate with a rounded upper edge, and a block that hangs over that edge. The foot of the block is an inner edge as
/// far as the block's underside, and from there on the edge below the block is an outer one.
fn hanging_block(shapes: &mut Shapes, x: f64, rounded: bool) -> Result<Body> {
    let corners = [(-12.0, 0.0), (0.0, 0.0), (0.0, 16.0), (-12.0, 16.0)];
    let body = prism(shapes, &[polygon(&corners.map(|(a, y)| v(x + a, y, 0.0)))], 0.0, 10.0)?;
    let body = round(shapes, &body, &[(&|p| p.x == x && p.z == 10.0, Radius::Constant(3.0))])?;
    let corners = [(-12.0, 8.0), (10.0, 8.0), (10.0, 16.0), (-12.0, 16.0)];
    let block = prism(shapes, &[polygon(&corners.map(|(a, y)| v(x + a, y, 0.0)))], 4.0, 16.0)?;
    let body = body::join(shapes, &[&body, &block])?;
    let foot = |p: Vec3| (p.y - 8.0).abs() < 1e-9 && p.x < x + 1e-9 && p.x > x - 11.9 && p.z < 10.0 + 1e-9;
    let below = |p: Vec3| (p.y - 8.0).abs() < 1e-9 && p.x > x && p.z == 4.0;
    let both = |p: Vec3| p.z >= 4.0 && (foot(p) || below(p));
    if rounded { round(shapes, &body, &[(&both, Radius::Constant(2.0))]) } else { Ok(body) }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;

    let mut shapes = Shapes::default();
    let before = hanging_block(&mut shapes, -14.0, false)?;
    let after = hanging_block(&mut shapes, 14.0, true)?;
    show.from(v(0.55, -1.0, -0.4)).add(
        "fillet",
        "chain that is outer in one part and inner in another",
        &shapes,
        &[&before, &after],
    )?;

    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for (x, radius) in [(-24.0, 0.0), (0.0, 3.0), (24.0, 6.0)] {
        let block = prism(&mut shapes, &[plate(v(x, 0.0, 0.0), 20.0, 30.0, 3.0)], 0.0, 10.0)?;
        bodies.push(if radius == 0.0 {
            block
        } else {
            round(&mut shapes, &block, &[(&|p| p.z == 10.0, Radius::Constant(radius))])?
        });
    }
    show.from(v(0.4, -1.0, 1.0)).add(
        "fillet",
        "radius larger than that of the corner around which it runs",
        &shapes,
        &bodies.iter().collect::<Vec<&Body>>(),
    )?;

    let mut shapes = Shapes::default();
    let mut bodies = Vec::new();
    for (x, upright, [side, front]) in [(-24.0, 2.0, [2.0, 2.0]), (0.0, 6.0, [2.0, 2.0]), (24.0, 6.0, [1.0, 4.0])] {
        let block = prism(&mut shapes, &[plate(v(x, 0.0, 0.0), 20.0, 20.0, 0.0)], 0.0, 12.0)?;
        let corner = v(x + 10.0, -10.0, 12.0);
        let up = |p: Vec3| p.x == corner.x && p.y == corner.y;
        let right = |p: Vec3| p.z == corner.z && p.x == corner.x;
        let near = |p: Vec3| p.z == corner.z && p.y == corner.y;
        let groups: [(&dyn Fn(Vec3) -> bool, Radius); 3] =
            [(&up, Radius::Constant(upright)), (&right, Radius::Constant(side)), (&near, Radius::Constant(front))];
        bodies.push(round(&mut shapes, &block, &groups)?);
    }
    show.from(v(0.8, -1.0, 0.9)).add(
        "fillet",
        "corner of three with different radii",
        &shapes,
        &bodies.iter().collect::<Vec<&Body>>(),
    )?;

    // Two ends along one edge, and several places around the rim of a disc and the foot of a pin
    let mut shapes = Shapes::default();
    let block = prism(&mut shapes, &[plate(v(-30.0, 0.0, 0.0), 30.0, 20.0, 0.0)], 0.0, 12.0)?;
    let edge: (&dyn Fn(Vec3) -> bool, Radius) =
        (&|p| p.z == 12.0 && p.y == -10.0, Radius::Along(vec![(0.0, 1.0), (1.0, 5.5)]));
    let block = round(&mut shapes, &block, &[edge])?;
    let waves = vec![(0.0, 1.0), (0.25, 4.0), (0.5, 1.0), (0.75, 4.0), (1.0, 1.0)];
    let ring = |x: f64, radius: f64| border(vec![arc(v(x, 0.0, 0.0), radius, 0.0, TAU)]);
    let disc = prism(&mut shapes, &[ring(4.0, 12.0)], 0.0, 10.0)?;
    let disc = round(&mut shapes, &disc, &[(&|p| p.z == 10.0, Radius::Along(waves.clone()))])?;
    let foot = prism(&mut shapes, &[ring(32.0, 12.0)], 0.0, 4.0)?;
    let pin = prism(&mut shapes, &[ring(32.0, 5.0)], 4.0, 16.0)?;
    let pin = body::join(&shapes, &[&foot, &pin])?;
    let around = |p: Vec3| p.z == 4.0 && (p.x - 32.0).hypot(p.y) < 5.5;
    let pin = round(&mut shapes, &pin, &[(&around, Radius::Along(waves))])?;
    show.from(v(0.25, -1.0, 0.8)).add(
        "fillet",
        "radius that changes along the edge: two ends, several places",
        &shapes,
        &[&block, &disc, &pin],
    )?;
    Ok(())
}
