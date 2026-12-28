// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pipe.

mod bicycle;
mod chair;
mod running;
mod sign;
mod tank;

use crate::Example;
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    solid::{PathCorners, Pipe, PipeSection},
};
use std::f64::consts::PI;

pub(super) const ABOUT: &str = "Carries a round, square or triangular section, full or hollow, along lines and curves \
                                and makes a tube or a bar of it.";

pub(super) const EXAMPLES: &[Example] = &[bicycle::EXAMPLE, tank::EXAMPLE, chair::EXAMPLE, sign::EXAMPLE];

const VARIANT: &str = "round, square and triangular section, hollow or full, along edges and curves with corners";

/// A full pipe with mitred corners. The designs name only what is different from it.
fn plain(path: &[Segment], section: PipeSection, size: f64) -> Pipe<'_> {
    Pipe { path, section, size, wall: None, corners: PathCorners::Cut, part: 1.0 }
}

/// The area of a section, full or with a wall. The inside of a triangle is smaller by 2·√3 walls, not by 2.
fn section_area(section: PipeSection, size: f64, wall: Option<f64>) -> f64 {
    let full = |size: f64| match section {
        PipeSection::Round => PI * size * size / 4.0,
        PipeSection::Square => size * size,
        PipeSection::Triangle => 3f64.sqrt() / 4.0 * size * size,
    };
    let less = |wall: f64| match section {
        PipeSection::Triangle => 2.0 * 3f64.sqrt() * wall,
        _ => 2.0 * wall,
    };
    full(size) - wall.map_or(0.0, |wall| full(size - less(wall)))
}

/// The length of all pieces of a path.
fn length(path: &[Segment]) -> f64 {
    path.iter().map(Segment::length).sum()
}

/// A path through these points whose corners are rounded with this radius. A radius of 0 leaves them sharp.
fn bent(points: &[Vec3], radius: f64) -> Result<Vec<Segment>> {
    let way = |from: Vec3, to: Vec3| (to - from).unit().ok_or_else(|| Error::argument("two points at one place"));
    let mut path = Vec::new();
    let mut from = points[0];
    for i in 1..points.len() - 1 {
        let (corner, a, b) = (points[i], way(points[i - 1], points[i])?, way(points[i], points[i + 1])?);
        let turn = a.dot(b).clamp(-1.0, 1.0).acos();
        if radius <= 0.0 || turn < 1e-6 {
            path.push(crate::draw::line(from, corner)?);
            from = corner;
            continue;
        }
        let tangent = radius * (turn / 2.0).tan();
        let (start, end) = (corner - a * tangent, corner + b * tangent);
        if (start - from).dot(a) > 1e-6 {
            path.push(crate::draw::line(from, start)?);
        }
        let inward = (b - a * a.dot(b)).unit().ok_or_else(|| Error::argument("a path that turns back"))?;
        let frame = Frame::new(start + inward * radius, a.cross(b), -inward)
            .ok_or_else(|| Error::broken("a bend without a plane"))?;
        path.push(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: turn });
        from = end;
    }
    let last = points[points.len() - 1];
    if (last - from).length() > 1e-6 {
        path.push(crate::draw::line(from, last)?);
    }
    Ok(path)
}
