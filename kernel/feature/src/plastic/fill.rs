// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Material between a line, or a flat face, and the body behind it.

use crate::extrude::{Extrude, extrude};
use body::{Body, Shapes, cut, intersect, join, pieces};
use geom::Frame;
use num::{Error, Result, Vec3};
use sketch::Border;

/// Points of a tool closer than this to its line, in millimetres, lie on it. Where a bent body cuts it, they are a little
/// beside.
pub(super) const ON: f64 = 1e-4;

/// A tool that begins at a line and leads far into the body.
pub(super) struct Fill<'a> {
    /// What is built, for the errors: `rib`.
    pub what: &'a str,
    /// The tools, with their line longer than given so that it ends in the body.
    pub whole: Vec<Body>,
    /// The tools as long as the given line.
    pub given: Vec<Body>,
    /// Does a point lie where the tool begins?
    pub begins: &'a dyn Fn(Vec3) -> bool,
    /// Does a point lie at an end of the tool to which no material may reach, and which?
    pub open: &'a dyn Fn(Vec3) -> Option<&'static str>,
}

/// Those parts of the tool beside the body that begin at the given line. Refused where one of them does not end at the
/// body. There may be none.
pub(super) fn filled(shapes: &Shapes, body: &Body, fill: &Fill) -> Result<Vec<Body>> {
    let mut parts = Vec::new();
    for whole in &fill.whole {
        let beside = cut(shapes, whole, &[body])?;
        if beside.mesh.triangles.is_empty() {
            continue;
        }
        for piece in pieces(&beside)? {
            let mut begins = false;
            for given in &fill.given {
                begins = begins || intersect(shapes, &piece, given)?.mesh.points.iter().any(|p| (fill.begins)(*p));
            }
            if !begins {
                continue;
            }
            if let Some(end) = piece.mesh.points.iter().find_map(|p| (fill.open)(*p)) {
                return Err(Error::refused(format!("the {} does not meet the body {end}", fill.what)));
            }
            parts.push(piece);
        }
    }
    Ok(parts)
}

/// The body with parts that have to touch it. Refused without any.
pub(super) fn added(shapes: &Shapes, body: &Body, what: &str, parts: &[Body]) -> Result<Body> {
    if parts.is_empty() {
        return Err(Error::refused(format!("the {what} lies wholly inside the body")));
    }
    let mut all = vec![body];
    all.extend(parts);
    let whole = join(shapes, &all)?;
    if pieces(&whole)?.len() > pieces(body)?.len() {
        return Err(Error::refused(format!("the {what} does not touch the body")));
    }
    Ok(whole)
}

/// The body without some tools. Refused when they take nothing away, or all of it.
pub(super) fn removed(shapes: &Shapes, body: &Body, what: &str, tools: &[Body]) -> Result<Body> {
    let mut meets = false;
    for tool in tools {
        meets = meets || !intersect(shapes, body, tool)?.mesh.triangles.is_empty();
    }
    if !meets {
        return Err(Error::refused(format!("the {what} does not meet the body")));
    }
    let rest = cut(shapes, body, &tools.iter().collect::<Vec<_>>())?;
    if rest.mesh.triangles.is_empty() {
        return Err(Error::refused(format!("the {what} leaves nothing of the body")));
    }
    Ok(rest)
}

/// Flat areas raised between two heights over their plane; the sides lean by `taper` as in `Extrude`.
pub(super) fn raised(
    shapes: &mut Shapes,
    place: &Frame,
    borders: &[Border],
    [start, end]: [f64; 2],
    taper: [f64; 2],
) -> Result<Body> {
    extrude(shapes, &Extrude { place: *place, borders, start, end, taper, solid: true })
}

pub(super) fn solid(what: &str, body: &Body) -> Result<()> {
    if body.solid && !body.mesh.triangles.is_empty() {
        Ok(())
    } else {
        Err(Error::refused(format!("a {what} needs a solid")))
    }
}

/// A size that has to be larger than nothing, in millimetres.
pub(super) fn size(what: &str, value: f64) -> Result<f64> {
    if value > crate::outline::SAME && value.is_finite() {
        Ok(value)
    } else {
        Err(Error::refused(format!("{what} cannot be {value} mm")))
    }
}

/// A size that may be 0.
pub(super) fn least(what: &str, value: f64) -> Result<f64> {
    if value >= 0.0 && value.is_finite() {
        Ok(value)
    } else {
        Err(Error::refused(format!("{what} cannot be {value} mm")))
    }
}

/// An angle by which a wall leans, in radians: 0 or more, and less than a quarter turn.
pub(super) fn lean(what: &str, value: f64) -> Result<f64> {
    if (0.0..std::f64::consts::FRAC_PI_2 - 1e-6).contains(&value) {
        Ok(value)
    } else {
        Err(Error::refused(format!("{what} cannot be {} degrees", value.to_degrees())))
    }
}

/// The pieces of a body, none for an empty one, that have a point where it is asked for.
pub(super) fn pieces_at(body: &Body, is: impl Fn(Vec3) -> bool) -> Result<Vec<Body>> {
    if body.mesh.triangles.is_empty() {
        return Ok(Vec::new());
    }
    Ok(pieces(body)?.into_iter().filter(|piece| piece.mesh.points.iter().any(|p| is(*p))).collect())
}
