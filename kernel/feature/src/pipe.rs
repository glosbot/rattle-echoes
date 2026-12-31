// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Pipes: a round, square or triangular section, full or hollow, carried along lines and curves.

use crate::outline::SAME;
use crate::skin::motion::chain;
use crate::sweep::{PathCorners, Sweep, Ways, sweep_by};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;
use std::f64::consts::TAU;

/// The shape of the section of a pipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipeSection {
    /// A circle; the size is its diameter.
    Round,
    /// A square; the size is its side.
    Square,
    /// An equilateral triangle; the size is its side.
    Triangle,
}

/// A pipe along a path.
///
/// The section stands at the start of the path, across it, with its middle (of a triangle: the centre of its three
/// corners) on the path. Its axes there: x is `Z × t`, where t is the direction of the path and Z the z axis of the
/// component, or the x axis of the component when t runs along Z; y is `t × x`. On a level path x is level too and y
/// points up. A square has its sides along x and y, a triangle one corner towards y. From there the section turns with
/// the path as in `sweep`, without any turn around it that the path does not ask for.
///
/// Fusion 360 calls the three shapes circular, square and triangular and names one value, the section size. Its pages do
/// not say what that measures for the triangle; here it is the side, as for the square.
#[derive(Clone, Debug, PartialEq)]
pub struct Pipe<'a> {
    /// Pieces of curves in walking order, in the coordinates of the component.
    pub path: &'a [Segment],
    /// The shape of the section.
    pub section: PipeSection,
    /// The diameter of a round section, the side of a square or triangular one, in millimetres.
    pub size: f64,
    /// A hollow pipe with walls of this thickness, in millimetres. None for a full one.
    pub wall: Option<f64>,
    /// What happens where the path has a corner: cut or rounded.
    pub corners: PathCorners,
    /// The share of the length of the path, from its start, along which the pipe goes: above 0 and at most 1.
    pub part: f64,
}

/// The pipe, closed with flat rings at its ends; a path that leads back to its start gives a ring without ends.
///
/// Refused: a size or a wall that is not above 0, a wall that fills the pipe, an empty path, a path that bends more
/// tightly than the section is wide, a corner between pieces too short for it, and a pipe that would run through or
/// touch itself at another place of its path. What `sweep` misses is missing here too.
pub fn pipe(shapes: &mut Shapes, step: &Pipe) -> Result<Body> {
    if !(step.size > SAME && step.size.is_finite()) {
        return Err(Error::refused(format!("a pipe needs a size above 0, not {} mm", step.size)));
    }
    crate::checks::sized("a pipe", &[step.size])?;
    if !(step.part > 0.0 && step.part <= 1.0) {
        return Err(Error::refused("the part of the path of a pipe is a share above 0 and at most 1"));
    }
    if step.corners == PathCorners::Carried {
        return Err(Error::refused("the section of a pipe turns in every corner: corners are cut or rounded"));
    }
    let borders = borders(step)?;
    let path = chain(step.path, "the path")?;
    let place = start_place(&path[0])?;
    let sweep =
        Sweep { place, borders: &borders, path: &path, keeps_direction: false, twist: 0.0, scale: 1.0, solid: true };
    let ways = Ways { corners: step.corners, ahead: step.part, ..Ways::default() };
    sweep_by(shapes, &sweep, &ways)
}

/// The plane across the start of the path, with the axes that `Pipe` describes.
fn start_place(first: &Segment) -> Result<Frame> {
    let tangent = first.curve.tangent(first.start);
    let way = tangent.and_then(|way| if first.end < first.start { -way } else { way }.unit());
    let way = way.ok_or_else(|| Error::refused("the path has no direction at its start"))?;
    let level = Vec3::Z.cross(way);
    let x = if level.length() > 1e-6 { level } else { Vec3::X };
    Frame::new(first.start_point(), way, x).ok_or_else(|| Error::broken("a start of a pipe without a plane"))
}

/// The section as outlines in its plane: the outer one, and the hole of a hollow pipe.
fn borders(step: &Pipe) -> Result<Vec<Border>> {
    let size = step.size;
    // The distance from the middle to a side
    let inner = match step.section {
        PipeSection::Round | PipeSection::Square => size / 2.0,
        PipeSection::Triangle => size / (2.0 * 3f64.sqrt()),
    };
    let mut result = vec![ring(step.section, size, 0, false)];
    if let Some(wall) = step.wall {
        if !(wall > SAME && wall.is_finite()) {
            return Err(Error::refused(format!("the wall of a pipe needs a thickness above 0, not {wall} mm")));
        }
        let left = inner - wall;
        if left <= SAME {
            return Err(Error::refused(format!("a wall of {wall} mm fills a pipe whose inside is {inner} mm wide")));
        }
        result.push(ring(step.section, size * (left / inner), result[0].len() as u32, true));
    }
    Ok(result)
}

/// One outline of a section of this size. A hole runs the other way round.
fn ring(section: PipeSection, size: f64, number: u32, hole: bool) -> Border {
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let corners = match section {
        PipeSection::Round => {
            let circle = Curve::Circle { frame: Frame::WORLD, radius: size / 2.0 };
            let (start, end) = if hole { (TAU, 0.0) } else { (0.0, TAU) };
            return vec![(number, Segment { curve: circle, start, end })];
        }
        PipeSection::Square => {
            let h = size / 2.0;
            vec![v(-h, -h), v(h, -h), v(h, h), v(-h, h)]
        }
        PipeSection::Triangle => {
            let (h, low) = (size / 2.0, size / (2.0 * 3f64.sqrt()));
            vec![v(-h, -low), v(h, -low), v(0.0, 2.0 * low)]
        }
    };
    let count = corners.len();
    let order: Vec<usize> = if hole { (0..count).rev().collect() } else { (0..count).collect() };
    let side = |k: usize| {
        let (a, b) = (corners[order[k]], corners[order[(k + 1) % count]]);
        let length = (b - a).length();
        let line = Curve::Line { origin: a, direction: (b - a) / length };
        (number + k as u32, Segment { curve: line, start: 0.0, end: length })
    };
    (0..count).map(side).collect()
}
