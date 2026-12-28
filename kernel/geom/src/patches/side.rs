// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A border of a patch, and how the patch leaves the surface beside it.

use super::bend::bend;
use crate::{Segment, Surface};
use num::{Error, Result, Vec3};

/// How a patch goes over into a surface beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Smooth {
    /// With the same tangent planes along the border (G1).
    Tangent,
    /// With the same curvature across it as well (G2).
    Curved,
}

/// The surface on the other side of a border.
#[derive(Clone, Debug, PartialEq)]
pub struct Neighbour {
    /// The border has to lie on it within the largest gap that is allowed.
    pub surface: Surface,
    /// How the patch leaves it.
    pub smooth: Smooth,
    /// Roughly where the patch goes from this border: away from the neighbour. Needed only where the neighbour stands so
    /// steeply on the patch that both ways are possible, as the wall of a tube on its lid.
    pub towards: Option<Vec3>,
}

/// One curve of the border.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    /// The curve itself, in any direction.
    pub curve: Segment,
    /// What the patch meets there; without it only the curve counts (G0).
    pub beside: Option<Neighbour>,
}

impl Side {
    /// A border with nothing beside it.
    pub fn free(curve: Segment) -> Side {
        Side { curve, beside: None }
    }

    /// A border at which the patch goes over into a surface.
    pub fn beside(curve: Segment, surface: Surface, smooth: Smooth) -> Side {
        Side { curve, beside: Some(Neighbour { surface, smooth, towards: None }) }
    }
}

/// How well a patch has to fit. When a limit cannot be kept, the patch is refused, and the error says what was reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The largest distance from the borders, curves and points, in millimetres.
    pub gap: f64,
    /// The largest angle to a neighbour's tangent plane, in radians.
    pub angle: f64,
    /// The largest difference from a neighbour's curvature across the border, in 1/mm.
    pub bend: f64,
}

impl Limits {
    /// 0.00001 mm, 0.1 degrees, and a curvature of 0.01 per millimetre.
    pub const USUAL: Limits = Limits { gap: 1e-5, angle: 1.745e-3, bend: 1e-2 };
}

/// What a patch does at a place of its border.
#[derive(Clone, Copy, Debug)]
pub(super) struct Leaving {
    /// The normal of the neighbour.
    pub normal: Vec3,
    /// How the patch moves for each unit of its parameter away from the border.
    pub way: Vec3,
    /// How much `way` changes along the normal for each such unit, when the curvature counts.
    pub turn: Option<f64>,
    /// The direction in which `turn` moves the patch, so long that its part along the normal is 1.
    pub above: Vec3,
}

/// The largest speed of a patch that leaves a steep neighbour, as a part of the speed it would have in its base. With it
/// the lid of a tube is about as high as a ball.
const FASTEST: f64 = std::f64::consts::FRAC_PI_2;
/// A neighbour that stands steeper than this, as a sine, says nothing about the side on which the patch goes on.
const STEEP: f64 = 0.02;

impl Neighbour {
    /// How the patch leaves this neighbour at a point of the border. `along` is the direction of the border, `base` how the
    /// patch would move away from it without the neighbour, and `up` its normal. Where the neighbour is flat enough the
    /// patch moves straight up from its base, so that two sides fit together in their corner. Beside a wall it follows the
    /// wall, and in between it goes over from one to the other.
    pub(super) fn leaving(&self, at: Vec3, along: Vec3, base: Vec3, up: Vec3, gap: f64) -> Result<Leaving> {
        let foot = self.surface.nearest(at);
        if foot.distance.is_nan() || foot.distance.abs() > gap {
            return Err(Error::refused(format!(
                "a border lies {:.6} mm beside the surface that the patch has to meet there",
                foot.distance.abs()
            )));
        }
        let lost = || Error::refused("a surface beside the patch has no tangent plane at the border");
        let normal = self.surface.normal(foot.u, foot.v).ok_or_else(lost)?;
        let along = along.unit().ok_or_else(|| Error::refused("a border curve stands still"))?;
        let across = normal.cross(along).unit().ok_or_else(lost)?;
        // The part of the base that leads away from the border
        let own = base - along * base.dot(along);
        let ahead = own.unit().ok_or_else(|| Error::refused("a patch that does not leave its border"))?;
        let level = across.dot(ahead);
        let forward = match self.towards {
            Some(way) => across.dot(way),
            None if level.abs() > STEEP => level,
            None => {
                return Err(Error::refused(
                    "a neighbour stands upright on the patch: say on which side the patch goes on (`towards`)",
                ));
            }
        };
        let (across, level) = if forward < 0.0 { (-across, -level) } else { (across, level) };
        let lift = normal.dot(up);
        let share = ((level.min(lift.abs()) - 0.3) / 0.3).clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let steep = across * (own.length() / level.max(1.0 / FASTEST)) + along * base.dot(along);
        let (way, above) = if share > 0.0 {
            let lifted = base - up * (base.dot(normal) / lift);
            (lifted * share + steep * (1.0 - share), up * (share / lift) + normal * (1.0 - share))
        } else {
            (steep, normal)
        };
        let turn = match self.smooth {
            Smooth::Tangent => None,
            Smooth::Curved => {
                let bend = bend(&self.surface, foot.u, foot.v)?;
                Some(bend.along(way).ok_or_else(lost)? * way.dot(way))
            }
        };
        Ok(Leaving { normal, way, turn, above })
    }
}

/// How the fit of a patch was found to be.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Fit {
    pub gap: f64,
    pub angle: f64,
    pub bend: f64,
    /// Where the angle is largest.
    pub at: Option<Vec3>,
}

impl Fit {
    /// Compares a place of the patch with the border and what lies beside it. `ahead` leads away from the border.
    pub fn look(
        &mut self,
        patch: &Surface,
        (u, v): (f64, f64),
        at: Vec3,
        ahead: Vec3,
        beside: Option<&Neighbour>,
    ) -> Result<()> {
        let point = patch.point(u, v);
        self.gap = self.gap.max((point - at).length());
        let Some(neighbour) = beside else { return Ok(()) };
        let foot = neighbour.surface.nearest(at);
        let lost = || Error::refused("the patch or its neighbour has no normal at the border");
        let theirs = neighbour.surface.normal(foot.u, foot.v).ok_or_else(lost)?;
        let own = patch.normal(u, v).ok_or_else(lost)?;
        let angle = own.cross(theirs).length().atan2(own.dot(theirs).abs());
        if angle > self.angle {
            (self.angle, self.at) = (angle, Some(at));
        }
        if neighbour.smooth == Smooth::Curved {
            let sign = if own.dot(theirs) < 0.0 { -1.0 } else { 1.0 };
            let (one, two) = (bend(patch, u, v)?, bend(&neighbour.surface, foot.u, foot.v)?);
            let (Some(one), Some(two)) = (one.along(ahead), two.along(ahead)) else { return Err(lost()) };
            self.bend = self.bend.max((one * sign - two).abs());
        }
        Ok(())
    }

    pub fn keeps(&self, limits: &Limits) -> bool {
        self.gap <= limits.gap && self.angle <= limits.angle && self.bend <= limits.bend
    }

    /// The error for a patch that does not become good enough.
    pub fn refusal(&self) -> Error {
        let place = |p: Vec3| format!(" at ({:.3}, {:.3}, {:.3})", p.x, p.y, p.z);
        Error::refused(format!(
            "the patch does not fit within the limits: it stays {:.2e} mm beside the border, {:.4} degrees beside its \
             neighbours{} and {:.2e} per mm beside their curvature; where two neighbours meet in a corner, they may not fit \
             together",
            self.gap,
            self.angle.to_degrees(),
            self.at.map(place).unwrap_or_default(),
            self.bend
        ))
    }
}
