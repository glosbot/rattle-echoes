// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that are pushed, turned, carried along a path or skinned, and pipes.

use super::Make;
use super::dice::Dice;
use crate::make::{arc, back, line, outline, polygon, v};
use body::{Body, Shapes};
use feature::{Axis, Extrude, Loft, PathCorners, Pipe, PipeSection, Revolve, Section, Sweep};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

pub fn all() -> Vec<(&'static str, Make)> {
    vec![
        ("extrude", extrude),
        ("revolve", revolve),
        ("sweep", sweep),
        ("pipe", pipe_open),
        ("pipe_closed", pipe_closed),
        ("loft", loft),
        ("loft_closed", loft_closed),
    ]
}

fn spline(spline: std::result::Result<Spline, &'static str>) -> Result<Segment> {
    let spline = spline.map_err(Error::refused)?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

/// One closed border around the origin, counter-clockwise, about `size` wide on each side.
fn shape(dice: &mut Dice, size: f64) -> Result<Border> {
    Ok(match dice.whole(5) {
        0 => {
            let count = 3 + dice.whole(6);
            let corners: Vec<[f64; 2]> = (0..count)
                .map(|i| {
                    let at = TAU * (f64::from(i) + dice.real(-0.2, 0.2)) / f64::from(count);
                    let far = size * dice.real(0.6, 1.0);
                    [(far * at.cos() * 10.0).round() / 10.0, (far * at.sin() * 10.0).round() / 10.0]
                })
                .collect();
            polygon(&corners)
        }
        1 => outline(vec![arc(0.0, 0.0, size, 0.0, TAU)]),
        2 => {
            let major = size;
            let minor = dice.real(0.4, 0.9) * size;
            let curve = Curve::Ellipse { frame: Frame::WORLD, major, minor };
            vec![(0, Segment { curve, start: 0.0, end: TAU })]
        }
        3 => {
            // A half round with straight sides
            let half = arc(0.0, 0.0, size, 0.0, PI);
            let low = -dice.real(0.3, 1.0) * size;
            let corners = [v(-size, 0.0, 0.0), v(-size, low, 0.0), v(size, low, 0.0), v(size, 0.0, 0.0)];
            let mut pieces = vec![half];
            pieces.extend(corners.windows(2).map(|pair| line(pair[0], pair[1])));
            outline(pieces)
        }
        _ => {
            let count = 6 + dice.whole(4);
            let points: Vec<Vec3> = (0..count)
                .map(|i| {
                    let (sin, cos) = (TAU * f64::from(i) / f64::from(count)).sin_cos();
                    v(cos, sin, 0.0) * (size * dice.real(0.8, 1.0))
                })
                .collect();
            outline(vec![spline(Spline::through_closed(&points))?])
        }
    })
}

/// A border, sometimes with a round hole.
fn holed(dice: &mut Dice, size: f64) -> Result<Vec<Border>> {
    let mut borders = vec![shape(dice, size)?];
    if dice.whole(3) == 0 {
        let hole = outline(vec![arc(0.0, 0.0, size * dice.real(0.1, 0.25), 0.0, TAU)]);
        borders.push(back(&hole));
    }
    Ok(borders)
}

pub fn extrude(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let size = dice.size(3.0, 70.0);
    let borders = holed(dice, size)?;
    let height = dice.size(2.0, 100.0);
    let lean = if dice.whole(4) == 0 { dice.real(-0.15, 0.15) } else { 0.0 };
    let step =
        Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: height, taper: [0.0, lean], solid: true };
    feature::extrude(shapes, &step)
}

/// An outline beside the y axis, turned around it, wholly or in part.
pub fn revolve(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let size = dice.size(2.0, 30.0);
    let borders = holed(dice, size)?;
    // The outline stands a distance beside the axis; its plane is moved, not the outline
    let distance = size + dice.size(0.5, 40.0);
    let place = Frame { origin: v(distance, 0.0, 0.0), ..Frame::WORLD };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let end = if dice.coin() { TAU } else { dice.real(0.3, 6.0) };
    let step = Revolve { place, borders: &borders, axis, start: 0.0, end, solid: true };
    feature::revolve(shapes, &step)
}

/// The plane across the x axis, through the origin.
const ACROSS: Frame = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };

/// An outline carried along a line, a bend and a line, or along a spline.
fn sweep(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let size = dice.size(2.0, 15.0);
    let borders = holed(dice, size)?;
    let long = dice.size(5.0, 80.0);
    let path = if dice.coin() {
        let radius = size * dice.real(1.5, 5.0);
        let turn = dice.real(0.3, 2.5);
        let frame = Frame { origin: v(long, radius, 0.0), ..Frame::WORLD };
        let bend = Segment { curve: Curve::Circle { frame, radius }, start: -FRAC_PI_2, end: turn - FRAC_PI_2 };
        let from = bend.end_point();
        let (sin, cos) = turn.sin_cos();
        let after = line(from, from + v(cos, sin, 0.0) * dice.size(3.0, 60.0));
        vec![line(Vec3::ZERO, v(long, 0.0, 0.0)), bend, after]
    } else {
        let step = size * 4.0;
        let points: Vec<Vec3> = (0..4)
            .map(|i| {
                let beside = if i == 0 { 0.0 } else { step * 0.5 };
                v(step * f64::from(i), dice.real(-beside, beside), dice.real(-beside, beside))
            })
            .collect();
        vec![spline(Spline::through(&points, Some(Vec3::X), None))?]
    };
    let twist = if dice.whole(4) == 0 { dice.real(-1.5, 1.5) } else { 0.0 };
    let scale = if dice.whole(4) == 0 { dice.real(0.5, 1.5) } else { 1.0 };
    let step =
        Sweep { place: ACROSS, borders: &borders, path: &path, keeps_direction: false, twist, scale, solid: true };
    feature::sweep(shapes, &step)
}

fn piped(dice: &mut Dice, shapes: &mut Shapes, path: Segment) -> Result<Body> {
    let section = [PipeSection::Round, PipeSection::Round, PipeSection::Square, PipeSection::Triangle];
    let size = dice.size(2.0, 10.0);
    let wall = (dice.whole(3) == 0).then(|| (size * 0.15 * 100.0).round() / 100.0);
    let step = Pipe {
        path: &[path],
        section: section[dice.whole(4) as usize],
        size,
        wall,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    feature::pipe(shapes, &step)
}

/// Points once around, at random distances and heights.
fn ring(dice: &mut Dice, count: u32) -> Vec<Vec3> {
    let radius = dice.size(20.0, 100.0);
    let flat = dice.coin();
    (0..count)
        .map(|i| {
            let (sin, cos) = (TAU * f64::from(i) / f64::from(count)).sin_cos();
            let out = v(cos, sin, 0.0) * (radius * dice.real(0.75, 1.0));
            out + v(0.0, 0.0, if flat { 0.0 } else { radius * dice.real(-0.2, 0.2) })
        })
        .collect()
}

fn pipe_open(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let count = 4 + dice.whole(5);
    let mut points = ring(dice, count + 2);
    points.truncate(count as usize);
    let path = spline(Spline::through(&points, None, None))?;
    piped(dice, shapes, path)
}

fn pipe_closed(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let count = 5 + dice.whole(5);
    let points = ring(dice, count);
    let path = spline(Spline::through_closed(&points))?;
    piped(dice, shapes, path)
}

fn loft(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let count = 2 + dice.whole(2);
    let mut height = 0.0;
    let mut sections = Vec::new();
    for _ in 0..count {
        let size = dice.size(3.0, 50.0);
        let origin = v(dice.size(-10.0, 10.0), dice.size(-10.0, 10.0), height);
        sections.push((Frame { origin, ..Frame::WORLD }, [shape(dice, size)?]));
        height += dice.size(8.0, 60.0);
    }
    lofted(shapes, &sections, false)
}

/// Sections of one kind around the z axis.
fn loft_closed(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let count = 3 + dice.whole(4);
    let radius = dice.size(30.0, 90.0);
    let kind = dice.whole(3);
    let mut sections = Vec::new();
    for i in 0..count {
        let (sin, cos) = (TAU * f64::from(i) / f64::from(count)).sin_cos();
        let out = v(cos, sin, 0.0);
        let size = dice.size(3.0, 14.0);
        let frame = Frame { origin: out * radius, x: out, y: Vec3::Z, z: out.cross(Vec3::Z) };
        let border = match kind {
            0 => outline(vec![arc(0.0, 0.0, size, 0.0, TAU)]),
            1 => {
                let curve = Curve::Ellipse { frame: Frame::WORLD, major: size, minor: size * 0.6 };
                vec![(0, Segment { curve, start: 0.0, end: TAU })]
            }
            _ => polygon(&[[-size, -size], [size, -size], [size, size], [-size, size]]),
        };
        sections.push((frame, [border]));
    }
    lofted(shapes, &sections, true)
}

fn lofted(shapes: &mut Shapes, sections: &[(Frame, [Border; 1])], closed: bool) -> Result<Body> {
    let sections: Vec<Section> = sections.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed, solid: true };
    feature::loft(shapes, &step)
}
