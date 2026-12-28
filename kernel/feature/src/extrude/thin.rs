// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas along an outline: a wall that stands beside it, on one side or on both.

use super::lean::moved_out;
use crate::outline::{Outline, SAME, closed, joined};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};
use sketch::Border;

/// How thick a wall along an outline is, in millimetres. `inwards` counts to the left of the way along it, which is
/// into the area for the borders of an area, and `outwards` to the right. Corners stay sharp on both sides. An open
/// outline ends straight across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thin {
    /// 0 or more.
    pub inwards: f64,
    /// 0 or more; at least one of the two is above 0.
    pub outwards: f64,
}

/// An area along an outline, and for each of its pieces on which side it stands: 1 outwards, -1 inwards, 0 across the
/// end of an open outline.
pub(crate) struct Band {
    pub borders: Vec<Border>,
    pub faces: Vec<f64>,
}

/// The areas of the walls along the borders of an area, or along open outlines: one for each of them.
pub(crate) fn bands(borders: &[Border], thin: Thin, is_area: bool) -> Result<Vec<Band>> {
    let Thin { inwards, outwards } = thin;
    let fits = |by: f64| by == 0.0 || (by > SAME && by.is_finite());
    if !(fits(inwards) && fits(outwards) && inwards + outwards > 0.0) {
        return Err(Error::refused(format!("a wall cannot be {inwards} mm thick inwards and {outwards} mm outwards")));
    }
    if is_area {
        let borders = closed(borders)?;
        return borders.iter().map(|border| around(border, thin)).collect();
    }
    joined(borders)?
        .iter()
        .map(|border| if is_closed(border) { around(border, thin) } else { beside(border, thin) })
        .collect()
}

fn is_closed(border: &Border) -> bool {
    match (border.first(), border.last()) {
        (Some((_, first)), Some((_, last))) => (first.start_point() - last.end_point()).length() <= SAME,
        _ => false,
    }
}

fn reversed(border: &Border) -> Border {
    border.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect()
}

/// The numbers that the pieces of the outline have in the drawing, in place of their places in the outline.
fn named(borders: Vec<Border>, own: &Border) -> Vec<Border> {
    let name = |(place, piece): (u32, Segment)| (own[place as usize].0, piece);
    borders.into_iter().map(|border| border.into_iter().map(name).collect()).collect()
}

fn around(border: &Border, thin: Thin) -> Result<Band> {
    // Which way it runs shows from the area to its left
    let runs_left = area2d::area_of(&corners(border)?) > 0.0;
    let (own, inwards, outwards) = if runs_left {
        (border.clone(), thin.inwards, thin.outwards)
    } else {
        (reversed(border), thin.outwards, thin.inwards)
    };
    let sides = |by: f64| -> Result<Vec<Border>> {
        if by == 0.0 {
            return Ok(vec![own.clone()]);
        }
        let outline = Outline::new(std::slice::from_ref(&own), &Frame::WORLD)?;
        Ok(named(moved_out(&outline, &|_| by)?, &own))
    };
    let (outer, inner) = (sides(outwards)?, sides(-inwards)?);
    if inner.is_empty() {
        return Err(Error::refused(format!("a wall of {inwards} mm leaves no room inside of its outline")));
    }
    let faces = [(&outer, 1.0), (&inner, -1.0)];
    let turn = if runs_left { 1.0 } else { -1.0 };
    let faces = faces.iter().flat_map(|(borders, side)| borders.iter().flatten().map(move |_| side * turn)).collect();
    let borders = outer.into_iter().chain(inner.iter().map(reversed)).collect();
    Ok(Band { borders, faces })
}

fn corners(border: &Border) -> Result<Vec<num::Vec2>> {
    let mut points = Vec::new();
    for (_, piece) in border {
        let stops = piece.facets(geom::DISTANCE, &[])?;
        points.extend(stops[..stops.len() - 1].iter().map(|t| super::side::flat(piece.curve.point(*t))));
    }
    Ok(points)
}

fn beside(border: &Border, thin: Thin) -> Result<Band> {
    let side = |by: f64| -> Result<Border> {
        if by == 0.0 {
            return Ok(border.clone());
        }
        let outline = Outline::wall(std::slice::from_ref(border), &Frame::WORLD)?;
        let mut found = named(moved_out(&outline, &|_| by)?, border);
        match (found.pop(), found.is_empty()) {
            (Some(one), true) => Ok(one),
            _ => Err(Error::refused("nothing is left of an open outline on one side of its wall")),
        }
    };
    let (right, left) = (side(thin.outwards)?, reversed(&side(-thin.inwards)?));
    let ends = |border: &Border| -> Result<[Vec3; 2]> {
        match (border.first(), border.last()) {
            (Some((_, first)), Some((_, last))) => Ok([first.start_point(), last.end_point()]),
            _ => Err(Error::broken("a side of a wall without curves")),
        }
    };
    let ([start, end], [back, front]) = (ends(&right)?, ends(&left)?);
    let across = |a: Vec3, b: Vec3| -> Result<(u32, Segment)> {
        let direction = (b - a).unit().ok_or_else(|| Error::broken("a wall without thickness"))?;
        // Belongs to no curve of the drawing
        Ok((u32::MAX, Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }))
    };
    let mut faces = vec![1.0; right.len()];
    faces.push(0.0);
    faces.extend(left.iter().map(|_| -1.0));
    faces.push(0.0);
    let mut whole = right;
    whole.push(across(end, back)?);
    whole.extend(left);
    whole.push(across(front, start)?);
    Ok(Band { borders: vec![whole], faces })
}
