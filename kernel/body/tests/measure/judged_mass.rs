// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Volume, area, length, centre, moments, main axes and radii of gyration against the two judges.

use crate::judged::{self, Case, Ours};
use body::measure::{Mass, warranted, warranted_curves};
use body::{Body, Shapes, common, cut, topology};
use feature::{Axis, End, Extrude, Radius, Revolve, Rounding};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn at(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// A frame whose x leans away from X by an angle in degrees, around an axis of the coordinates.
fn turned(origin: Vec3, degrees: f64, around: Vec3) -> Frame {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn = |v: Vec3| v * cos + around.cross(v) * sin + around * (around.dot(v) * (1.0 - cos));
    Frame { origin, x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z) }
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    feature::cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

fn numbers(mass: &Mass, more: &[(&str, f64)]) -> Ours {
    let own = mass.inertia;
    let main = mass.main_axes().map(|axis| axis.moment.value).to_vec();
    let gyration = mass.gyration().map_or(Vec::new(), |found| found.map(|radius| radius.value).to_vec());
    let mut ours = Ours::numbers(more);
    ours.values.extend([
        ("centre".to_string(), vec![mass.centre.x, mass.centre.y, mass.centre.z]),
        ("main".to_string(), main),
        ("gyration".to_string(), gyration),
        ("inertia".to_string(), vec![own.xx, own.yy, own.zz, own.xy, own.yz, own.zx]),
    ]);
    ours
}

/// A block that begins in the origin of its frame: that of `cuboid` lies in the middle.
fn block(shapes: &mut Shapes, place: &Frame, size: [f64; 3]) -> Result<Body> {
    let origin = place.origin + (place.x * size[0] + place.y * size[1] + place.z * size[2]) * 0.5;
    feature::cuboid(shapes, &Frame { origin, ..*place }, at(size))
}

/// The block with a round hole and a hollow, moved.
fn pot(shapes: &mut Shapes, case: &Case, by: Vec3) -> Result<Body> {
    let (size, hole) = (case.three("size"), case.two("hole"));
    let block = block(shapes, &Frame { origin: by, ..Frame::WORLD }, size)?;
    let foot = by + Vec3::new(hole[0], hole[1], -1.0);
    let drill = rod(shapes, foot, foot + Vec3::Z * (size[2] + 2.0), case.number("r"))?;
    let ball = feature::sphere(shapes, by + at(case.three("hollow")), case.number("ball"))?;
    cut(shapes, &block, &[&drill, &ball])
}

fn build(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let number = |name: &str| case.number(name);
    match case.name.as_str() {
        "block" | "sheet_metal" | "cube" => {
            let place = turned(at(case.three("at")), number("angle"), Vec3::Z);
            block(shapes, &place, case.three("size"))
        }
        "no_density" | "negative_density" => block(shapes, &Frame::WORLD, case.three("size")),
        "cone" => {
            let ends = [(0.0, number("r")), (number("h"), 0.0)];
            let [low, high] = ends.map(|(z, radius)| End { centre: Vec3::Z * z, radius });
            feature::cone(shapes, low, high)
        }
        "ring" => {
            let axis = Axis { origin: at(case.three("at")), direction: at(case.three("up")) };
            feature::torus(shapes, &axis, number("ring"), number("tube"))
        }
        "pot" => pot(shapes, case, Vec3::ZERO),
        "far_away" => pot(shapes, case, at(case.three("by"))),
        "crossing_rods" => {
            let long = number("long");
            let one = rod(shapes, Vec3::Z * -long, Vec3::Z * long, number("r"))?;
            let other = rod(shapes, Vec3::X * -long, Vec3::X * long, number("other"))?;
            common(shapes, &[&one, &other])
        }
        "drilled_ball" => {
            let (r, beside) = (number("r"), Vec3::X * number("beside"));
            let ball = feature::sphere(shapes, Vec3::ZERO, r)?;
            let drill = rod(shapes, beside - Vec3::Z * (2.0 * r), beside + Vec3::Z * (2.0 * r), number("hole"))?;
            cut(shapes, &ball, &[&drill])
        }
        "rounded_block" => {
            let block = block(shapes, &Frame::WORLD, case.three("size"))?;
            let parts = topology(shapes, &block)?;
            let edges = (0..parts.edges.len() as u32).collect();
            let rounding = Rounding { edges, radius: Radius::Constant(number("r")), smooth: false };
            feature::fillet(shapes, &block, &parts, &[rounding], true)
        }
        "elliptical_rod" => {
            let curve = Curve::Ellipse { frame: Frame::WORLD, major: number("a"), minor: number("b") };
            let borders = [vec![(0, Segment { curve, start: 0.0, end: TAU })]];
            let step = Extrude {
                place: Frame::WORLD,
                borders: &borders,
                start: 0.0,
                end: number("h"),
                taper: [0.0, 0.0],
                solid: true,
            };
            feature::extrude(shapes, &step)
        }
        "slanted_rod" => {
            let h = number("h");
            let place = turned(Vec3::Z * (h - 10.0), number("angle"), Vec3::Y);
            let origin = place.origin - (place.x + place.y) * 30.0;
            let block = block(shapes, &Frame { origin, ..place }, case.three("size"))?;
            let round = rod(shapes, Vec3::ZERO, Vec3::Z * h, number("r"))?;
            cut(shapes, &round, &[&block])
        }
        "half_pipe" => {
            let (r, h) = (number("r"), number("h"));
            let line = Segment { curve: Curve::Line { origin: Vec3::X * r, direction: Vec3::Y }, start: 0.0, end: h };
            let step = Revolve {
                place: Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y },
                borders: &[vec![(0, line)]],
                axis: Axis { origin: Vec3::ZERO, direction: Vec3::Z },
                start: 0.0,
                end: PI,
                solid: false,
            };
            feature::revolve(shapes, &step)
        }
        name => panic!("the case {name} is not known here"),
    }
}

fn group(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let foot = at(case.three("at"));
    let bodies = [
        block(&mut shapes, &Frame::WORLD, case.three("size"))?,
        rod(&mut shapes, foot, foot + Vec3::Z * case.number("h"), case.number("r"))?,
        feature::sphere(&mut shapes, at(case.three("top")), case.number("ball"))?,
    ];
    let mut parts = Vec::new();
    for (body, density) in bodies.iter().zip(case.three("densities")) {
        let solid = warranted(&shapes, body)?.solid.expect("it is a solid");
        parts.push(solid.with_density(density)?);
    }
    let whole = Mass::together(&parts)?;
    Ok(numbers(&whole, &[("mass", whole.amount.value)]))
}

fn wire(case: &Case) -> Result<Ours> {
    let (long, radius) = (case.number("long"), case.number("r"));
    let line = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: long };
    let frame = Frame { origin: Vec3::new(long, radius, 0.0), ..Frame::WORLD };
    let arc = Segment { curve: Curve::Circle { frame, radius }, start: -FRAC_PI_2, end: 0.0 };
    let whole = warranted_curves(&[line, arc])?;
    Ok(numbers(&whole, &[("length", whole.amount.value)]))
}

#[test]
fn mass() {
    judged::compare("measure_mass", |case| {
        match case.name.as_str() {
            "group" => return group(case),
            "bent_wire" => return wire(case),
            _ => {}
        }
        let mut shapes = Shapes::default();
        let body = build(&mut shapes, case)?;
        let found = warranted(&shapes, &body)?;
        let area = found.skin.amount.value;
        let Some(solid) = found.solid else { return Ok(numbers(&found.skin, &[("area", area)])) };
        let has_density =
            ["block", "sheet_metal", "cube", "no_density", "negative_density"].contains(&case.name.as_str());
        let mass = solid.with_density(if has_density { case.number("density") } else { 1.0 })?;
        Ok(numbers(&mass, &[("volume", solid.amount.value), ("mass", mass.amount.value), ("area", area)]))
    });
}
