// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines on a plane.
//!
//! | Step | Its sides |
//! | --- | --- |
//! | `rectangle` | 1 along the first axis, then counter-clockwise 2, 3, 4; `corner 1` lies between 4 and 1 |
//! | `circle` | 1 |
//! | `outline` | the side from the corner with the key 3 to the next one is 3; its rounding is `corner 3` |

use super::places::{plane_of, plane_settings, with_all};
use crate::{Column, Drawn, Kind, Operation, Setting, Work};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{PI, TAU};

type Sides = Vec<(String, Segment)>;

pub(super) fn all() -> Vec<Operation> {
    let named = |operation: Operation| {
        let operation = operation.with(Setting::new("name", "Name of the sketch", Kind::New));
        with_all(operation, plane_settings())
            .with(Setting::new("holes", "Sketches on the same plane that are cut out", Kind::Sketches).or(""))
    };
    let centre = |operation: Operation| {
        operation.with(Setting::length("x", "Centre along the first axis", 0.0)).with(Setting::length(
            "y",
            "Centre along the second axis",
            0.0,
        ))
    };
    vec![
        centre(named(Operation::new("rectangle", "A rectangle, with round corners or without.", rectangle)))
            .with(Setting::new("width", "Along the first axis", Kind::Length))
            .with(Setting::new("depth", "Along the second axis", Kind::Length))
            .with(Setting::length("corners", "Radius of the corners", 0.0).from(0.0)),
        centre(named(Operation::new("circle", "A circle.", circle))).with(Setting::new(
            "diameter",
            "Diameter",
            Kind::Length,
        )),
        named(Operation::new("outline", "Straight sides from corner to corner, each corner sharp or round.", outline))
            .with(Setting::new(
                "corners",
                "Corners, in their order",
                Kind::Table(vec![Column::length("x"), Column::length("y"), Column::length("radius").or("0")]),
            )),
    ]
}

fn rectangle(work: &mut Work) -> Result<()> {
    let (width, depth) = (work.number("width")?, work.number("depth")?);
    if !(width > 0.0 && depth > 0.0) {
        return Err(Error::refused(format!("a rectangle of {width} x {depth} mm has no area")));
    }
    let (x, y, radius) = (work.number("x")?, work.number("y")?, work.number("corners")?);
    let corner = |key, a: f64, b: f64| (key, Vec2::new(x + a * width / 2.0, y + b * depth / 2.0), radius);
    let corners = [corner(1, -1.0, -1.0), corner(2, 1.0, -1.0), corner(3, 1.0, 1.0), corner(4, -1.0, 1.0)];
    finish(work, sides(&corners)?)
}

fn circle(work: &mut Work) -> Result<()> {
    let radius = work.number("diameter")? / 2.0;
    if radius <= 0.0 {
        return Err(Error::refused("a circle needs a diameter above 0"));
    }
    let origin = Vec3::new(work.number("x")?, work.number("y")?, 0.0);
    let curve = Curve::Circle { frame: Frame { origin, ..Frame::WORLD }, radius };
    finish(work, vec![("1".into(), Segment { curve, start: 0.0, end: TAU })])
}

fn outline(work: &mut Work) -> Result<()> {
    let rows = work.rows("corners")?;
    let mut corners: Vec<(u32, Vec2, f64)> =
        rows.iter().map(|(key, row)| (*key, Vec2::new(row[0], row[1]), row[2])).collect();
    if corners.len() < 3 {
        return Err(Error::refused("an outline needs three corners"));
    }
    let twice: f64 = around(&corners).map(|(a, b)| a.1.cross(b.1)).sum();
    if twice == 0.0 {
        return Err(Error::refused("the outline has no area"));
    }
    if twice < 0.0 {
        // The other way around: a side is called after the corner that it begins at in the table
        corners.reverse();
        let first = corners[0].0;
        let count = corners.len();
        for i in 0..count {
            corners[i].0 = if i + 1 < count { corners[i + 1].0 } else { first };
        }
        let keys: Vec<u32> = corners.iter().map(|corner| corner.0).collect();
        let round: Vec<u32> = (0..count).map(|i| keys[(i + count - 1) % count]).collect();
        return finish(work, named_sides(&corners, &round)?);
    }
    finish(work, sides(&corners)?)
}

fn around(corners: &[(u32, Vec2, f64)]) -> impl Iterator<Item = (&(u32, Vec2, f64), &(u32, Vec2, f64))> {
    corners.iter().zip(corners.iter().cycle().skip(1))
}

fn sides(corners: &[(u32, Vec2, f64)]) -> Result<Sides> {
    let round: Vec<u32> = corners.iter().map(|corner| corner.0).collect();
    named_sides(corners, &round)
}

/// Sides from corner to corner, counter-clockwise. `round` has the names for the arcs in the corners.
fn named_sides(corners: &[(u32, Vec2, f64)], round: &[u32]) -> Result<Sides> {
    let count = corners.len();
    // How far the rounding of a corner reaches along both its sides, and its arc
    let mut reach = vec![0.0; count];
    let mut arcs: Vec<Option<Segment>> = vec![None; count];
    for i in 0..count {
        let (_, corner, radius) = corners[i];
        let (before, after) = (corners[(i + count - 1) % count].1, corners[(i + 1) % count].1);
        let wrong = || Error::refused(format!("the corners {} and the next one lie at one place", corners[i].0));
        let (come, go) = ((corner - before).unit().ok_or_else(wrong)?, (after - corner).unit().ok_or_else(wrong)?);
        if radius < 0.0 {
            return Err(Error::refused(format!("the corner {} has a radius below 0", round[i])));
        }
        let turn = come.cross(go).atan2(come.dot(go));
        if radius == 0.0 || turn.abs() < 1e-9 {
            continue;
        }
        if PI - turn.abs() < 1e-6 {
            return Err(Error::refused(format!("the outline turns back on itself at the corner {}", round[i])));
        }
        reach[i] = radius * (turn.abs() / 2.0).tan();
        let side = turn.signum();
        let left = Vec2::new(-go.y, go.x) * side;
        let centre = corner + go * reach[i] + left * radius;
        let from = Vec2::new(come.y, -come.x) * side;
        let start = from.y.atan2(from.x);
        let frame = Frame { origin: Vec3::new(centre.x, centre.y, 0.0), ..Frame::WORLD };
        arcs[i] = Some(Segment { curve: Curve::Circle { frame, radius }, start, end: start + turn });
    }
    let mut all = Vec::new();
    for i in 0..count {
        let (key, corner, _) = corners[i];
        if let Some(arc) = arcs[i].take() {
            all.push((format!("corner {}", round[i]), arc));
        }
        let next = (i + 1) % count;
        let way = corners[next].1 - corner;
        let length = way.length();
        let left = length - reach[i] - reach[next];
        if left < -1e-9 {
            return Err(Error::refused(format!("the roundings at both ends of the side {key} do not fit on it")));
        }
        if left > 1e-9 {
            let start = corner + way * (reach[i] / length);
            let direction = way * (1.0 / length);
            let curve = Curve::Line {
                origin: Vec3::new(start.x, start.y, 0.0),
                direction: Vec3::new(direction.x, direction.y, 0.0),
            };
            all.push((key.to_string(), Segment { curve, start: 0.0, end: left }));
        }
    }
    Ok(all)
}

/// Puts the outline on its plane, takes the holes out and gives it back.
fn finish(work: &mut Work, outer: Sides) -> Result<()> {
    let place = plane_of(work)?;
    let mut borders = vec![outer];
    for (name, hole) in work.sketches("holes")? {
        let apart = (hole.place.origin - place.origin).dot(place.z).abs();
        if apart > 1e-6 || hole.place.z.dot(place.z) < 1.0 - 1e-12 {
            return Err(Error::refused(format!("the sketch {name} lies on another plane")));
        }
        let [outer] = &hole.borders[..] else {
            return Err(Error::refused(format!("the sketch {name} has holes itself")));
        };
        // Its plane can have other axes: the sides go over to ours
        let into = |v: Vec3| Vec3::new(v.dot(place.x), v.dot(place.y), 0.0);
        let (x, y) = (into(hole.place.x), into(hole.place.y));
        let origin = into(hole.place.origin - place.origin);
        let matrix = num::Matrix { x, y, z: Vec3::Z, origin };
        let turned = |segment: &Segment| {
            let frame = |frame: &Frame| Frame {
                origin: matrix.point(frame.origin),
                x: matrix.vector(frame.x),
                y: matrix.vector(frame.y),
                z: matrix.vector(frame.z),
            };
            let curve = match &segment.curve {
                Curve::Line { origin, direction } => {
                    Curve::Line { origin: matrix.point(*origin), direction: matrix.vector(*direction) }
                }
                Curve::Circle { frame: own, radius } => Curve::Circle { frame: frame(own), radius: *radius },
                Curve::Ellipse { frame: own, major, minor } => {
                    Curve::Ellipse { frame: frame(own), major: *major, minor: *minor }
                }
                Curve::Spline(_) => return Err(Error::missing("a hole with a spline in an outline", "history")),
            };
            Ok(Segment { curve, ..*segment })
        };
        let side = |(side, segment): &(String, Segment)| Ok((format!("{name} {side}"), turned(segment)?.reversed()));
        borders.push(outer.iter().rev().map(side).collect::<Result<_>>()?);
    }
    let name = work.text("name")?.to_string();
    work.draw(&name, Drawn { place, borders })
}
