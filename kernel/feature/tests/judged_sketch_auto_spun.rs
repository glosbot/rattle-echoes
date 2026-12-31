// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The largest outline of turned bodies against OpenCascade, OpenSCAD and formulas: the cases of
//! `kernel/cases/judged/sketch-auto_spun.txt`. Our side takes the outline of the body and turns it back into a body.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, join, topology};
use feature::{
    Axis, End, Extrude, Loft, Revolve, Section, cone, cuboid, extrude, loft, revolve, sphere, spun_profile, torus,
};
use geom::{Curve, Frame, Segment, Spline};
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;
use std::sync::Arc;

fn point(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn pin(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// The box from its lowest corner, as the case gives it.
fn block(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (low, size) = (point(case.three("low")), point(case.three("size")));
    cuboid(shapes, &Frame { origin: low + size * 0.5, ..Frame::WORLD }, size)
}

fn straight(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let direction = way.unit().expect("two places");
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
}

fn sides(corners: &[Vec3]) -> Border {
    let pairs = corners.iter().zip(corners.iter().cycle().skip(1));
    (0..).zip(pairs.map(|(a, b)| straight(*a, *b))).collect()
}

/// The cubic spline of the case, whose control points are two numbers each.
fn spline(case: &Case) -> Segment {
    let points = case.rows("points").iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
    let spline = Spline { degree: 3, knots: case.list("knots"), points, weights: Vec::new() };
    let (start, end) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start, end }
}

/// A prism whose farthest edge lies at the distance `d` in a plane beside the axis, at the angle `alpha` to it.
fn slant_edge(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (d, high) = (case.number("d"), case.number("high"));
    let (width, deep) = (case.number("width"), case.number("deep"));
    let lean = case.number("alpha").to_radians().tan();
    let section = [sides(&[Vec3::new(d, 0.0, 0.0), Vec3::new(d - width, deep, 0.0), Vec3::new(d - width, -deep, 0.0)])];
    let level = |z: f64| Frame { origin: Vec3::new(0.0, z * lean, z), ..Frame::WORLD };
    let sections = [-high, high].map(|z| Section { place: level(z), borders: &section });
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })
}

fn wall(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let borders = [vec![(0, spline(case))]];
    let step = Extrude {
        place: Frame::WORLD,
        borders: &borders,
        start: 0.0,
        end: case.number("high"),
        taper: [0.0; 2],
        solid: true,
    };
    extrude(shapes, &step)
}

/// The plane through the z axis in which the turned outlines of a case are drawn.
fn upright(origin: Vec3) -> Frame {
    Frame { origin, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

fn vase(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let wall = spline(case);
    let (from, to) = (wall.start_point(), wall.end_point());
    let top = Vec3::new(0.0, to.y, 0.0);
    let pieces = [straight(Vec3::ZERO, from), wall, straight(to, top), straight(top, Vec3::ZERO)];
    let borders = [(0..).zip(pieces).collect()];
    let origin = Vec3::X * case.number("aside");
    let axis = Axis { origin, direction: Vec3::Z };
    let step = Revolve { place: upright(origin), borders: &borders, axis, start: 0.0, end: TAU, solid: true };
    revolve(shapes, &step)
}

fn flat_sheet(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let (inner, outer, high) = (case.number("inner"), case.number("outer"), case.number("high"));
    let borders = [vec![(0, straight(Vec3::new(inner, high, 0.0), Vec3::new(outer, high, 0.0)))]];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let step = Revolve { place: upright(Vec3::ZERO), borders: &borders, axis, start: 0.0, end: TAU, solid: false };
    revolve(shapes, &step)
}

/// The body that the case turns.
fn subject(case: &Case, shapes: &mut Shapes) -> Result<Body> {
    let z = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    match case.name.as_str() {
        "block_beside" | "block_around" | "block_across" | "far_away" | "axis_without_direction" | "limit_zero" => {
            block(case, shapes)
        }
        "slant_edge" => slant_edge(case, shapes),
        "cube_tip" => {
            let size = Vec3::new(1.0, 1.0, 1.0) * case.number("s");
            cuboid(shapes, &Frame { origin: size * 0.5, ..Frame::WORLD }, size)
        }
        "slant_pin" | "skew_pin" => {
            pin(shapes, point(case.three("start")), point(case.three("end")), case.number("radius"))
        }
        "stepped_gap" => {
            let mut body = block(case, shapes)?;
            for disc in case.rows("discs") {
                let [low, high, x, r] = [disc[0], disc[1], disc[2], disc[3]];
                let part = pin(shapes, Vec3::new(x, 0.0, low), Vec3::new(x, 0.0, high), r)?;
                body = join(shapes, &[&body, &part])?;
            }
            Ok(body)
        }
        "ball_beside" => sphere(shapes, point(case.three("at")), case.number("radius")),
        "ring_around" => torus(shapes, &z, case.number("major"), case.number("minor")),
        "ring_across" => {
            let axis = Axis { origin: Vec3::ZERO, direction: point(case.three("ring_axis")) };
            torus(shapes, &axis, case.number("major"), case.number("minor"))
        }
        "cone_beside" => {
            let foot = Vec3::X * case.number("at");
            let top = End { centre: foot + Vec3::Z * case.number("high"), radius: case.number("top") };
            cone(shapes, End { centre: foot, radius: case.number("bottom") }, top)
        }
        "spline_wall" => wall(case, shapes),
        "spline_turned" => vase(case, shapes),
        "tiny_on_huge" => {
            let plate = block(case, shapes)?;
            let foot = point(case.three("peg"));
            let peg = pin(shapes, foot, foot + Vec3::Z * case.number("peg_high"), case.number("peg_r"))?;
            join(shapes, &[&plate, &peg])
        }
        "holes_do_not_count" => {
            let (outer, inner, high) = (case.number("outer"), case.number("inner"), case.number("high"));
            let bar = pin(shapes, Vec3::ZERO, Vec3::Z * high, outer)?;
            let bore = pin(shapes, Vec3::Z * -1.0, Vec3::Z * (high + 1.0), inner)?;
            let middle = Vec3::Z * (high / 2.0);
            let across =
                pin(shapes, middle - Vec3::X * (2.0 * outer), middle + Vec3::X * (2.0 * outer), case.number("cross"))?;
            cut(shapes, &bar, &[&bore, &across])
        }
        "flat_sheet" => flat_sheet(case, shapes),
        name => panic!("an unknown case: {name}"),
    }
}

/// The outlines turned back into a body around the axis that they were taken from.
fn turned(shapes: &mut Shapes, outlines: &[Vec<Segment>], axis: &Axis) -> Result<Body> {
    let along = axis.direction.unit().expect("an outline has an axis");
    let aside = if along.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let y = along.cross(aside).unit().expect("square to the axis");
    let place = Frame { origin: axis.origin, x: along, y, z: along.cross(y) };
    let mut bodies = Vec::new();
    for outline in outlines {
        let (from, to) = (outline[0].start_point(), outline[outline.len() - 1].end_point());
        let back = Segment { curve: Curve::Line { origin: to, direction: -Vec3::X }, start: 0.0, end: to.x - from.x };
        // Counter-clockwise: the way along the axis comes back
        let pieces = outline.iter().cloned().chain([back]).rev().map(|piece| piece.reversed());
        let borders = [(0..).zip(pieces).collect()];
        let turn = Axis { origin: axis.origin, direction: along };
        let step = Revolve { place, borders: &borders, axis: turn, start: 0.0, end: TAU, solid: true };
        bodies.push(revolve(shapes, &step)?);
    }
    let mut whole = bodies.remove(0);
    for body in &bodies {
        whole = join(shapes, &[&whole, body])?;
    }
    Ok(whole)
}

fn outline(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = subject(case, &mut shapes)?;
    let axis = Axis { origin: point(case.three("origin")), direction: point(case.three("direction")) };
    let faces = topology(&shapes, &body)?;
    let found = spun_profile(&shapes, &body, &faces, &axis, case.number("limit"))?;
    let body = turned(&mut shapes, &found, &axis)?;
    ours::body(&shapes, &body)
}

#[test]
fn spun_profiles() {
    compare("sketch-auto_spun", outline);
}
