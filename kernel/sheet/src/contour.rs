// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A sheet along an open line: every straight piece becomes a panel, every corner and every arc a bend.

use crate::flange::{Chain, Extent, Leg, Position};
use crate::flat::{NEAR, down, piece_in_reach, polygon};
use crate::part::Sheet;
use crate::rule::{Rule, to_corner};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2};
use std::f64::consts::PI;

/// The line of a contour flange, and how the sheet lies along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour<'a> {
    /// Lines and arcs in the plane z = 0, one after the other and open. An arc touches its neighbours and lies between two
    /// lines, or at an end; where two lines meet in a corner, the sheet gets a bend.
    pub line: &'a [Segment],
    /// Whether the sheet lies to the left of the way along the line; otherwise to the right.
    pub left: bool,
    /// From where to where the sheet reaches along the normal of the plane, in millimetres.
    pub reach: [f64; 2],
    /// The inner radius at the corners of the line; the one of the rule when there is none.
    pub radius: Option<f64>,
}

/// A straight piece or a bend, in the order of the line.
#[derive(Clone, Copy, Debug)]
enum Step {
    Straight(f64),
    Bend { angle: f64, radius: f64 },
}

/// How exactly an arc has to touch its neighbour, in radians.
const TOUCHES: f64 = 1e-6;

impl Sheet {
    /// A sheet along a line in the plane z = 0 of `place`: a contour flange. The line is its underside, the panel of the
    /// first straight piece stands still. In the flat pattern x runs along the unrolled line from the start of that piece.
    ///
    /// Refused: a line that is closed, has a gap or a curve other than lines and arcs, an arc that does not touch its
    /// neighbours or is too tight for the thickness, a straight piece shorter than its bends need, a sheet that runs into
    /// itself in the flat pattern. Missing: two arcs without a straight piece between them.
    pub fn contour(rule: &Rule, place: &Frame, contour: &Contour) -> Result<Sheet> {
        rule.check()?;
        let [low, high] = contour.reach;
        if !(high - low > NEAR && (high - low).is_finite()) {
            return Err(Error::refused("a contour flange needs a width"));
        }
        let (steps, start, way) = steps(rule, contour)?;
        let straight = |step: &Step| matches!(step, Step::Straight(_));
        let Some(first) = steps.iter().position(straight) else {
            return Err(Error::refused("a contour flange needs a straight piece"));
        };
        // Its x runs along the first straight piece, its z to the side of the sheet
        let side = if contour.left { 1.0 } else { -1.0 };
        let (x, across) = (place.vector(crate::flat::up(way)), place.vector(crate::flat::up(crate::flat::left(way))));
        let frame = Frame { origin: place.point(crate::flat::up(start)), x, y: place.z * -side, z: across * side };
        let y = if contour.left { [-high, -low] } else { [low, high] };
        let Step::Straight(length) = steps[first] else { return Err(Error::broken("a straight piece is none")) };
        let corners = [(0.0, y[0]), (length, y[0]), (length, y[1]), (0.0, y[1])].map(|(x, y)| Vec2::new(x, y));
        let mut sheet = Sheet::flat(rule, &frame, &[polygon(&corners)?])?;
        let mut behind = legs(&steps[first + 1..])?;
        let mut before: Vec<Step> = steps[..first].to_vec();
        before.reverse();
        let before = legs(&before)?;
        for (legs, x) in [(&mut behind, length), (&mut before.clone(), 0.0)] {
            if legs.is_empty() {
                continue;
            }
            let edge = sheet.edge_at(Vec2::new(x, (y[0] + y[1]) / 2.0))?;
            let chain = Chain {
                legs: std::mem::take(legs),
                position: Position::Adjacent,
                extent: Extent::Full,
                relief: None,
                lean: [0.0; 2],
            };
            sheet = sheet.chain(&edge, &chain)?;
        }
        Ok(sheet)
    }
}

/// The bends of the steps, each with the straight piece behind it.
fn legs(steps: &[Step]) -> Result<Vec<Leg>> {
    let mut legs: Vec<Leg> = Vec::new();
    for step in steps {
        match *step {
            Step::Bend { angle, radius } => {
                if legs.last().is_some_and(|leg| leg.length == 0.0) {
                    return Err(Error::missing("a contour flange with two arcs side by side", "sheet"));
                }
                legs.push(Leg { angle, radius, length: 0.0 });
            }
            Step::Straight(length) => {
                let leg = legs.last_mut().ok_or_else(|| Error::broken("two straight pieces side by side"))?;
                leg.length = length;
            }
        }
    }
    Ok(legs)
}

/// The steps along the line, and where the first straight one begins and leads to.
fn steps(rule: &Rule, contour: &Contour) -> Result<(Vec<Step>, Vec2, Vec2)> {
    let (t, side) = (rule.thickness, if contour.left { 1.0 } else { -1.0 });
    let radius = contour.radius.unwrap_or(rule.radius);
    let line = contour.line;
    if line.is_empty() {
        return Err(Error::refused("a contour flange needs a line"));
    }
    if line.windows(2).any(|pair| (pair[0].end_point() - pair[1].start_point()).length() > NEAR) {
        return Err(Error::refused("the line of a contour flange has a gap"));
    }
    if (line[line.len() - 1].end_point() - line[0].start_point()).length() < NEAR {
        return Err(Error::refused("the line of a contour flange is closed; a sheet has to have two ends"));
    }
    // Lengths of the straight pieces, less what their corners take on both sides
    let mut steps: Vec<Step> = Vec::new();
    let mut begin: Option<(Vec2, Vec2)> = None;
    let mut last: Option<(Vec2, bool)> = None;
    for piece in line {
        piece_in_reach(piece)?;
        let (from, to) = (piece.start_point(), piece.end_point());
        if [from, to].iter().any(|p| !(p.z.abs() < 1e-6 && p.is_finite())) {
            return Err(Error::refused("the line of a contour flange has to lie in the plane z = 0"));
        }
        let sign = if piece.end < piece.start { -1.0 } else { 1.0 };
        let way = |t: f64| piece.curve.tangent(t).map(|way| down(way) * sign);
        let (Some(in_way), Some(out_way)) = (way(piece.start), way(piece.end)) else {
            return Err(Error::refused("a piece of the line has no direction"));
        };
        let turn = |a: Vec2, b: Vec2| a.cross(b).atan2(a.dot(b));
        let corner = last.map_or(0.0, |(before, _)| turn(before, in_way));
        match &piece.curve {
            Curve::Line { .. } => {
                let mut length = (to - from).length();
                let mut start = down(from);
                if corner.abs() > TOUCHES {
                    let Some((_, true)) = last else {
                        return Err(Error::refused("an arc of the line does not touch the line behind it"));
                    };
                    let angle = corner * side;
                    let back = to_corner(angle, if angle > 0.0 { radius + t } else { radius })?;
                    if let Some(Step::Straight(before)) = steps.last_mut() {
                        *before -= back;
                    }
                    length -= back;
                    start = start + in_way * back;
                    steps.push(Step::Bend { angle, radius });
                    steps.push(Step::Straight(length));
                } else if let Some(Step::Straight(before)) = steps.last_mut() {
                    *before += length;
                } else {
                    steps.push(Step::Straight(length));
                }
                begin.get_or_insert((start, in_way));
                last = Some((out_way, true));
            }
            Curve::Circle { frame, radius } => {
                if last.is_some() && corner.abs() > TOUCHES {
                    return Err(Error::refused("an arc of the line does not touch the line before it"));
                }
                let angle = (piece.end - piece.start) * frame.z.z.signum() * side;
                let inner = if angle > 0.0 { radius - t } else { *radius };
                if inner < -NEAR {
                    return Err(Error::refused(format!(
                        "an arc with a radius of {radius} mm on the outer side of a sheet of {t} mm"
                    )));
                }
                steps.push(Step::Bend { angle, radius: inner.max(0.0) });
                last = Some((out_way, false));
            }
            _ => return Err(Error::refused("a contour flange follows lines and arcs only")),
        }
    }
    for step in &steps {
        match step {
            Step::Straight(length) if *length <= NEAR => {
                return Err(Error::refused(format!(
                    "a straight piece of the line is {:.4} mm too short for its bends",
                    -length
                )));
            }
            Step::Bend { angle, .. } if angle.abs() >= 2.0 * PI => {
                return Err(Error::refused("an arc of the line goes round more than once"));
            }
            _ => {}
        }
    }
    let (start, way) = begin.ok_or_else(|| Error::refused("a contour flange needs a straight piece"))?;
    Ok((steps, start, way))
}
