// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Shapes of straight lines.

use super::{add, left, level, long, on_circle};
use crate::plane::given;
use crate::{CurveKind, Drawing};
use num::{Error, Result, Vec3};
use std::f64::consts::{PI, TAU};

/// Draws a line. The places can lie off the plane of the sketch.
pub fn line(drawing: &mut Drawing, start: Vec3, end: Vec3) -> Result<u32> {
    given(start)?;
    given(end)?;
    long((end - start).length(), "a line has a length")?;
    let (start, end) = (drawing.point(start), drawing.point(end));
    Ok(add(drawing, CurveKind::Line { start, end }))
}

/// Draws a line from its middle and its end. It starts as far on the other side of the middle.
pub fn line_by_middle(drawing: &mut Drawing, middle: Vec3, end: Vec3) -> Result<u32> {
    line(drawing, middle * 2.0 - end, end)
}

/// Draws straight lines from place to place, and back to the first one when `closed`. The last place of a closed one is
/// not the first again.
///
/// Refused: fewer than two places, or three when closed, and neighbours in one place.
pub fn outline(drawing: &mut Drawing, places: &[Vec3], closed: bool) -> Result<Vec<u32>> {
    let least = if closed { 3 } else { 2 };
    if places.len() < least {
        return Err(Error::refused(format!("an outline of {} places needs {least}", places.len())));
    }
    places.iter().try_for_each(|&p| given(p))?;
    let lines = if closed { places.len() } else { places.len() - 1 };
    for i in 0..lines {
        long((places[(i + 1) % places.len()] - places[i]).length(), "an outline has a side")?;
    }
    let points: Vec<u32> = places.iter().map(|&place| drawing.point(place)).collect();
    let side = |i: usize| CurveKind::Line { start: points[i], end: points[(i + 1) % points.len()] };
    Ok((0..lines).map(|i| add(drawing, side(i))).collect())
}

/// Draws a rectangle along the axes of the sketch between two opposite corners: four lines that begin in the first corner
/// and go along x.
pub fn rectangle(drawing: &mut Drawing, corner: Vec3, opposite: Vec3) -> Result<[u32; 4]> {
    level(&[corner, opposite])?;
    let (a, b) = (Vec3 { x: opposite.x, ..corner }, Vec3 { y: opposite.y, ..corner });
    four(drawing, [corner, a, Vec3 { z: corner.z, ..opposite }, b])
}

/// Draws a rectangle in any direction. The first side goes from `corner` to `next`; the opposite one goes through
/// `across`, which can lie anywhere on it or on its continuation.
pub fn rectangle_turned(drawing: &mut Drawing, corner: Vec3, next: Vec3, across: Vec3) -> Result<[u32; 4]> {
    level(&[corner, next, across])?;
    let side = next - corner;
    long(side.length(), "a rectangle has a side")?;
    let out = left(side) / side.length();
    let up = out * (across - corner).dot(out);
    four(drawing, [corner, next, next + up, corner + up])
}

/// Draws a rectangle along the axes of the sketch around its middle.
pub fn rectangle_about(drawing: &mut Drawing, middle: Vec3, corner: Vec3) -> Result<[u32; 4]> {
    level(&[middle, corner])?;
    rectangle(drawing, corner, Vec3 { z: corner.z, ..middle * 2.0 - corner })
}

fn four(drawing: &mut Drawing, corners: [Vec3; 4]) -> Result<[u32; 4]> {
    let lines = outline(drawing, &corners, true)?;
    Ok([lines[0], lines[1], lines[2], lines[3]])
}

/// How large a regular polygon is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// Its corners lie on a circle with this radius.
    Inside(f64),
    /// Its sides touch a circle with this radius in their middles.
    Around(f64),
}

/// Draws a regular polygon with `count` sides, counter-clockwise. `angle` leads from the centre to its first corner, or to
/// the middle of its first side when it lies around the circle.
pub fn polygon(drawing: &mut Drawing, centre: Vec3, count: u32, size: Size, angle: f64) -> Result<Vec<u32>> {
    level(&[centre])?;
    enough(count)?;
    let half = PI / count as f64;
    let (radius, first) = match size {
        Size::Inside(radius) => (radius, angle),
        Size::Around(radius) => (radius / half.cos(), angle - half),
    };
    long(radius, "a polygon has a radius")?;
    if !angle.is_finite() {
        return Err(Error::refused("the angle of a polygon is not a number"));
    }
    let corner = |i: u32| on_circle(centre, radius, first + TAU * i as f64 / count as f64);
    outline(drawing, &(0..count).map(corner).collect::<Vec<_>>(), true)
}

/// Draws a regular polygon with `count` sides, the first of them from `start` to `end`. It lies to the left of it.
pub fn polygon_on_side(drawing: &mut Drawing, start: Vec3, end: Vec3, count: u32) -> Result<Vec<u32>> {
    level(&[start, end])?;
    enough(count)?;
    let side = end - start;
    long(side.length(), "a polygon has a side")?;
    let centre = (start + end) / 2.0 + left(side) / (2.0 * (PI / count as f64).tan());
    let out = start - centre;
    let corner = |i: u32| match i {
        0 => start,
        1 => end,
        _ => {
            let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
            centre + out * cos + left(out) * sin
        }
    };
    outline(drawing, &(0..count).map(corner).collect::<Vec<_>>(), true)
}

/// More sides than anybody draws. Beyond it a wrong number would fill the memory.
const MOST: u32 = 100_000;

fn enough(count: u32) -> Result<()> {
    match count {
        3..=MOST => Ok(()),
        _ => Err(Error::refused(format!("a polygon cannot have {count} sides"))),
    }
}
