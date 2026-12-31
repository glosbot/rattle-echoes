// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rule of a sheet: what holds for all of its bends.

use num::{Error, Result};
use std::f64::consts::{PI, TAU};

/// What all parts of a sheet have in common, and what its bends are like where nobody says anything else.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// How thick the sheet is, in millimetres.
    pub thickness: f64,
    /// The radius on the inner side of a bend, in millimetres. 0 is a sharp fold.
    pub radius: f64,
    /// How long the flat strip is that becomes a bend.
    pub allowance: Allowance,
    /// The cut beside a bend that ends within an edge.
    pub relief: Relief,
    /// Between two flanges at a corner, and the width of a rip, in millimetres.
    pub gap: f64,
}

/// How the length of the flat strip of a bend is found. All of them say where the neutral layer lies, which keeps its
/// length: `width = angle * (radius + k * thickness)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Allowance {
    /// The same K factor for every bend: 0 is the inner side, 0.5 the middle of the sheet, 1 the outer side.
    K(f64),
    /// The K factor of DIN 6935 for steel: half of `0.65 + 0.5 lg(radius / thickness)`, but at most 0.5 (from a radius of
    /// five times the thickness on) and never below 0.
    Din6935,
    /// A table that was measured on the machine.
    Table(BendTable),
}

/// What the numbers of a bend table mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableKind {
    /// The K factor.
    K,
    /// The length of the flat strip itself, in millimetres.
    Allowance,
    /// How much shorter the flat sheet is than its two legs together, each measured to the sharp outer corner, in
    /// millimetres. Only for bends of less than half a turn.
    Deduction,
}

/// Measured bends. Between two radii and two angles of the table the value lies on a straight line; outside of the table
/// there is no answer.
#[derive(Clone, Debug, PartialEq)]
pub struct BendTable {
    /// What the values are.
    pub kind: TableKind,
    /// The inner radii in millimetres, rising.
    pub radii: Vec<f64>,
    /// The angles by which the sheet is bent, in radians, rising.
    pub angles: Vec<f64>,
    /// One row for each radius, with one value for each angle.
    pub values: Vec<Vec<f64>>,
}

/// The cut at the end of a bend that is shorter than the edge, so that the sheet beside it stays flat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relief {
    /// Its form.
    pub shape: ReliefShape,
    /// Along the edge, in millimetres.
    pub width: f64,
    /// How far it goes on behind the line where the bend begins, in millimetres.
    pub depth: f64,
}

/// The form of a relief cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReliefShape {
    /// A rectangle.
    Straight,
    /// With a half circle at its end.
    Round,
    /// With a point at its end, as a V.
    Pointed,
    /// No material is taken away: a slit as narrow as [`TEAR`], as when the sheet is torn there. Its width and depth do not
    /// count.
    Tear,
}

/// The width of a slit that only divides, in millimetres. A solid cannot touch itself along a face.
pub const TEAR: f64 = 0.02;

impl Rule {
    /// The usual one for a sheet of this thickness: the inner radius is the thickness, K is 0.44, reliefs are as wide as the
    /// thickness and half as deep, and gaps are as wide as the thickness.
    pub fn new(thickness: f64) -> Rule {
        let relief = Relief { shape: ReliefShape::Straight, width: thickness, depth: thickness / 2.0 };
        Rule { thickness, radius: thickness, allowance: Allowance::K(0.44), relief, gap: thickness }
    }

    /// The length of the flat strip that becomes a bend, in millimetres. The angle is the one by which the sheet turns, in
    /// radians; its sign does not matter.
    pub fn width(&self, angle: f64, radius: f64) -> Result<f64> {
        let (angle, t) = (angle.abs(), self.thickness);
        self.check()?;
        if !(angle > 1e-6 && angle < TAU && (0.0..1e6).contains(&radius)) {
            return Err(Error::refused(format!("a bend by {angle} rad with a radius of {radius} mm")));
        }
        let by_k = |k: f64| angle * (radius + k * t);
        let width = match &self.allowance {
            Allowance::K(k) => by_k(*k),
            Allowance::Din6935 => by_k(din(radius, t)),
            Allowance::Table(table) => {
                let value = table.value(radius, angle)?;
                match table.kind {
                    TableKind::K => by_k(value),
                    TableKind::Allowance => value,
                    TableKind::Deduction => 2.0 * to_corner(angle, radius + t)? - value,
                }
            }
        };
        let k = (width / angle - radius) / t;
        if !(width > 1e-4 && (-1e-9..=1.0 + 1e-9).contains(&k)) {
            return Err(Error::refused(format!(
                "a bend by {angle} rad with a radius of {radius} mm gets a flat length of {width} mm: its neutral layer lies \
                 outside of the sheet (K {k})"
            )));
        }
        Ok(width)
    }

    pub(crate) fn check(&self) -> Result<()> {
        let sizes = [self.radius, self.gap, self.relief.width, self.relief.depth];
        if !(self.thickness > 1e-3 && self.thickness < 1e6 && sizes.iter().all(|x| *x >= 0.0 && *x < 1e6)) {
            return Err(Error::refused("a sheet needs a thickness above 0.001 mm, and no other size below 0"));
        }
        if let Allowance::K(k) = self.allowance
            && !(0.0..=1.0).contains(&k)
        {
            return Err(Error::refused(format!("a K factor of {k}: it lies between 0 and 1")));
        }
        Ok(())
    }
}

/// The K factor of DIN 6935.
fn din(radius: f64, thickness: f64) -> f64 {
    let share = radius / thickness;
    if share <= 0.0 { 0.0 } else { ((0.65 + 0.5 * share.log10()) / 2.0).clamp(0.0, 0.5) }
}

/// From the line where a bend with this radius begins to the sharp corner that its two legs would have there.
pub(crate) fn to_corner(angle: f64, radius: f64) -> Result<f64> {
    if angle.abs() < PI - 1e-6 {
        Ok(radius * (angle.abs() / 2.0).tan())
    } else {
        Err(Error::refused("a bend of half a turn or more has no corner from which to measure"))
    }
}

impl BendTable {
    fn value(&self, radius: f64, angle: f64) -> Result<f64> {
        let rising = |list: &[f64]| !list.is_empty() && list.windows(2).all(|pair| pair[0] < pair[1]);
        let whole = self.values.len() == self.radii.len() && self.values.iter().all(|r| r.len() == self.angles.len());
        if !(rising(&self.radii) && rising(&self.angles) && whole) {
            return Err(Error::refused("a bend table needs rising radii and angles, and a value for each pair"));
        }
        let place = |list: &[f64], x: f64, what: &str| {
            let near = |a: f64| (a - x).abs() <= 1e-9 * a.abs().max(1.0);
            if let Some(i) = list.iter().position(|a| near(*a)) {
                return Ok((i, i, 0.0));
            }
            match list.windows(2).position(|pair| pair[0] < x && x < pair[1]) {
                Some(i) => Ok((i, i + 1, (x - list[i]) / (list[i + 1] - list[i]))),
                None => Err(Error::refused(format!("the bend table has no {what} of {x}"))),
            }
        };
        let (r0, r1, r) = place(&self.radii, radius, "radius")?;
        let (a0, a1, a) = place(&self.angles, angle, "angle")?;
        let row = |i: usize| self.values[i][a0] * (1.0 - a) + self.values[i][a1] * a;
        Ok(row(r0) * (1.0 - r) + row(r1) * r)
    }
}
