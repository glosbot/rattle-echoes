// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines and circles of a view, and dimensions that measure themselves.

use super::arrow::{angle_of, point2, turn};
use super::{Label, Style, TINY, angle_between, diameter, linear, radius};
use crate::ink::Ink;
use geom::{Curve, Segment};
use num::{Error, Result, Vec2};
use std::f64::consts::TAU;

/// A piece of a circle on the paper, counter-clockwise from `from` over `sweep`.
pub(super) struct Round {
    pub(super) centre: Vec2,
    pub(super) radius: f64,
    pub(super) from: f64,
    pub(super) sweep: f64,
}

impl Round {
    pub(super) fn is_full(&self) -> bool {
        self.sweep >= TAU - 1e-6
    }

    /// Whether the piece holds the place at this angle.
    pub(super) fn holds(&self, angle: f64) -> bool {
        self.is_full() || turn(angle - self.from) <= self.sweep + 1e-9
    }
}

/// The circle of a curve in the plane of the drawing. An argument for other curves.
pub(super) fn round_of(piece: &Segment) -> Result<Round> {
    let Curve::Circle { frame, radius } = &piece.curve else {
        return Err(Error::argument("this dimension needs a circle or a piece of one"));
    };
    if frame.z.z.abs() < 1.0 - 1e-9 || !(*radius > TINY) {
        return Err(Error::argument("the circle of a dimension lies in the plane of the drawing"));
    }
    let centre = point2(frame.origin);
    let turns = piece.end - piece.start;
    let ccw = frame.z.z * turns > 0.0;
    let first = point2(piece.curve.point(if ccw { piece.start } else { piece.end }));
    Ok(Round { centre, radius: *radius, from: angle_of(first - centre), sweep: turns.abs().min(TAU) })
}

/// The two ends of a straight line. An argument for other curves.
pub(super) fn straight_of(piece: &Segment) -> Result<[Vec2; 2]> {
    if !matches!(piece.curve, Curve::Line { .. }) {
        return Err(Error::argument("this dimension needs a straight line"));
    }
    Ok([piece.start, piece.end].map(|t| point2(piece.curve.point(t))))
}

/// The dimension that fits the chosen curves of a view: the length of one line, the diameter of a whole circle, the
/// radius of a piece of one, the distance of two parallel lines or the angle of two others. `through` is where the
/// dimension goes. Other choices are `missing`.
pub fn measured(curves: &[&Segment], through: Vec2, label: &Label, style: &Style) -> Result<Ink> {
    match curves {
        [one] => match &one.curve {
            Curve::Line { .. } => {
                let [a, b] = straight_of(one)?;
                linear(a, b, super::Direction::Aligned, through, label, style)
            }
            Curve::Circle { .. } => {
                if round_of(one)?.is_full() {
                    diameter(one, through, label, style)
                } else {
                    radius(one, through, label, style)
                }
            }
            _ => Err(Error::missing("a dimension of a curve that is no line or circle", "drawing")),
        },
        [one, two] => {
            let [a, b] = straight_of(one)?;
            let [c, d] = straight_of(two)?;
            let (Some(u), Some(v)) = ((b - a).unit(), (d - c).unit()) else {
                return Err(Error::argument("a line of a dimension has no length"));
            };
            if u.cross(v).abs() >= 1e-9 {
                return angle_between(one, two, through, label, style);
            }
            // Across the lines, between the places nearest to the point
            let on = |start: Vec2| start + u * (through - start).dot(u);
            let across = Vec2::new(-u.y, u.x);
            let direction = super::Direction::Angle(angle_of(across));
            linear(on(a), on(c), direction, through, label, style)
        }
        _ => Err(Error::missing("a dimension of this many curves", "drawing")),
    }
}
