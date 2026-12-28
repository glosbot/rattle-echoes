// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The map on which a patch or a cloud of points is laid out: a plane, or the parameters of a surface near it.

use super::plate::{Grid, Sheet};
use crate::{Derivatives, Frame, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// A place on the map is given in millimetres, nearly: the parameters of the surface, stretched.
#[derive(Clone, Debug)]
pub(super) struct Base {
    surface: Surface,
    stretch: [f64; 2],
    /// The angle in the middle of what is laid out, for surfaces that go around.
    middle: [Option<f64>; 2],
}

impl Base {
    pub fn plane(frame: Frame) -> Base {
        Base { surface: Surface::Plane { frame }, stretch: [1.0; 2], middle: [None; 2] }
    }

    /// The map of a surface, for points near it.
    pub fn of(surface: &Surface, points: &[Vec3]) -> Result<Base> {
        let middle = points.iter().fold(Vec3::ZERO, |sum, &p| sum + p) / points.len() as f64;
        // The point nearest to the middle, so that an axis or a centre is not asked
        let away = |p: &Vec3| (*p - middle).length();
        let centre = points.iter().copied().min_by(|a, b| away(a).total_cmp(&away(b)));
        let foot = surface.nearest(centre.ok_or_else(|| Error::refused("there are no points"))?);
        let d = surface.derivatives(foot.u, foot.v);
        let stretch = [d.u.length(), d.v.length()];
        if !stretch.iter().all(|s| *s > 1e-9 && s.is_finite()) {
            return Err(Error::refused("the base surface has no direction in the middle of the points"));
        }
        let around = |axis: usize| {
            let turns = points.iter().map(|&p| surface.nearest(p)).map(|foot| if axis == 0 { foot.u } else { foot.v });
            Some(opposite(turns.collect()))
        };
        let middle = match surface {
            Surface::Plane { .. } | Surface::Spline(_) => [None; 2],
            Surface::Torus { .. } => [around(0), around(1)],
            _ => [around(0), None],
        };
        Ok(Base { surface: surface.clone(), stretch, middle })
    }

    /// Where a point lies on the map.
    pub fn place(&self, p: Vec3) -> [f64; 2] {
        let foot = self.surface.nearest(p);
        let near =
            |t: f64, middle: Option<f64>| middle.map_or(t, |m| m + (t - m + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0);
        [near(foot.u, self.middle[0]) * self.stretch[0], near(foot.v, self.middle[1]) * self.stretch[1]]
    }

    /// The surface at a place of the map, with the derivatives by the units of the map.
    pub fn derivatives(&self, at: [f64; 2]) -> Derivatives {
        let [a, b] = self.stretch;
        let d = self.surface.derivatives(at[0] / a, at[1] / b);
        Derivatives {
            point: d.point,
            u: d.u / a,
            v: d.v / b,
            uu: d.uu / (a * a),
            uv: d.uv / (a * b),
            vv: d.vv / (b * b),
        }
    }

    pub fn is_plane(&self) -> bool {
        matches!(self.surface, Surface::Plane { .. })
    }

    /// The surface itself as a sheet.
    pub fn sheet(&self, grid: &Grid) -> Result<Sheet> {
        let [a, b] = self.stretch;
        grid.near(&|u, v| self.surface.point(u / a, v / b))
    }
}

/// The angle that lies opposite to the middle of the widest gap between angles.
fn opposite(mut turns: Vec<f64>) -> f64 {
    turns.iter_mut().for_each(|t| *t = t.rem_euclid(TAU));
    turns.sort_by(f64::total_cmp);
    let mut widest = (0.0, 0.0);
    for (i, &t) in turns.iter().enumerate() {
        let next = turns.get(i + 1).copied().unwrap_or(turns[0] + TAU);
        if next - t > widest.0 {
            widest = (next - t, (t + next) / 2.0);
        }
    }
    widest.1 - TAU / 2.0
}

/// The box around places of the map, wider by a part of its longer side.
pub(super) fn range(places: &[[f64; 2]], margin: f64) -> Result<[(f64, f64); 2]> {
    let mut range = [(f64::INFINITY, f64::NEG_INFINITY); 2];
    for place in places {
        for (own, t) in range.iter_mut().zip(place) {
            *own = (own.0.min(*t), own.1.max(*t));
        }
    }
    let long = range.iter().map(|(low, high)| high - low).fold(0.0, f64::max);
    let narrow = range.iter().any(|(low, high)| high - low <= 1e-6 * long);
    if narrow || !long.is_finite() || long <= super::TOUCH {
        return Err(Error::refused(
            "the points or borders lie on a line when they are seen from the base; give another base",
        ));
    }
    Ok(range.map(|(low, high)| (low - margin * long, high + margin * long)))
}
