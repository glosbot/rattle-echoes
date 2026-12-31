// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::inward::tip;
use super::missing;
use super::path::Path;
use super::round::divided;
use super::site::Site;
use super::smooth::Profile;
use num::{Error, Result, Vec2};

/// The part of a ball's outline that a rounding follows, in the cross-section.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ball {
    pub centre: Vec2,
    pub radius: f64,
}

/// An edge with the cross-section of its bevel or rounding.
#[derive(Clone)]
pub(crate) struct Cut {
    pub site: Site,
    /// How far it reaches on each face, straight from the edge.
    pub reach: [f64; 2],
    /// Where it ends there, in the cross-section.
    pub contact: [Vec2; 2],
    /// Between the first and the second contact: nothing for a bevel, the points on the arc of a rounding.
    pub between: Vec<Vec2>,
    pub ball: Option<Ball>,
    /// The cross-section of a rounding that has the bend of its neighbours and ends where the ball touches them.
    pub smooth: Option<Profile>,
    pub surface: u32,
}

impl Cut {
    /// Points around the cross-section of a tool, which goes this far beyond both faces.
    pub fn section(&self, beyond: f64) -> Result<[Vec2; 4]> {
        let outer = crossing(&self.site, [beyond; 2])?;
        Ok([self.site.at, self.contact[0], self.contact[1], outer])
    }

    /// The ends of the cross-section: on the first face and on the second, but not beyond the axis of an arc. There,
    /// with a bevel larger than the radius, the bevels on both sides of the arc meet each other in a sharp mitre. This is
    /// chosen; not compared with Fusion. A rounding ends at its tip on the axis (`inward`).
    pub fn line(&self) -> [Vec2; 2] {
        let [p, q] = self.contact;
        if let (Path::Circle(_), Some(ball)) = (self.site.path, self.ball) {
            return self.contact.map(|q| if q.x < 0.0 { tip(ball, q) } else { q });
        }
        let on_axis = |from: Vec2, to: Vec2| Vec2::new(0.0, from.y + (to.y - from.y) * from.x / (from.x - to.x));
        match self.site.path {
            Path::Circle(_) if p.x < 0.0 => [on_axis(p, q), q],
            Path::Circle(_) if q.x < 0.0 => [p, on_axis(p, q)],
            _ => [p, q],
        }
    }

    /// The points of a rounding between its contacts, in so many equal steps.
    pub fn divided(&self, steps: usize) -> Vec<Vec2> {
        match (self.smooth, self.ball) {
            (Some(profile), _) => profile.divided(steps),
            (None, Some(ball)) => divided(ball, self.contact, steps),
            _ => Vec::new(),
        }
    }

    pub fn too_large(&self) -> Error {
        too_large(&self.site, self.reach)
    }
}

pub(crate) fn too_large(site: &Site, reach: [f64; 2]) -> Error {
    Error::refused(format!(
        "a bevel or rounding that takes {:.4} and {:.4} mm of the faces beside edge {} is larger than one of them",
        reach[0], reach[1], site.edge
    ))
}

/// Where both faces cross in the cross-section when they are moved outwards.
pub(crate) fn crossing(site: &Site, shift: [f64; 2]) -> Result<Vec2> {
    let step = both(site.out, shift);
    let step = step.ok_or_else(|| missing("a bevel or rounding at an edge that is almost smooth or almost a knife"))?;
    Ok(site.at + step)
}

/// The step that goes this far along both directions of length 1. `None` if they are almost the same or opposite.
pub(crate) fn both([a, b]: [Vec2; 2], shift: [f64; 2]) -> Option<Vec2> {
    let turn = a.cross(b);
    if turn.abs() < 1e-5 {
        return None;
    }
    Some(Vec2::new(shift[0] * b.y - shift[1] * a.y, shift[1] * a.x - shift[0] * b.x) * (1.0 / turn))
}
