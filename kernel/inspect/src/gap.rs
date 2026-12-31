// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far two bodies are apart everywhere.

use crate::{Map, Spot, Subject};
use body::measure::{Place, Tree, exact_place};
use num::{Error, Matrix, Result, Vec3};

/// Where a place of one body lies beside another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Away {
    /// To the nearest place of the skin, in millimetres: above 0 outside of the other body, below 0 inside of it. Beside a
    /// surface body it is never below 0.
    pub distance: f64,
    /// That nearest place, in the coordinates of the body that is asked.
    pub nearest: Vec3,
}

/// How near a place has to be to count as lying on the skin, in millimetres.
const ON: f64 = 1e-6;

impl Subject<'_> {
    /// How far a place is from this body, measured to its exact surfaces and edges.
    pub fn away(&self, p: Vec3) -> Result<Away> {
        let near = self.nearest(p)?;
        let is_inside = near.distance > ON && self.body.solid && {
            matches!(exact_place(&self.thing(), p, 0.0)?, Some(Place::Inside))
        };
        Ok(Away { distance: if is_inside { -near.distance } else { near.distance }, nearest: near.point })
    }

    /// How far this body is from another one, in places spread over all its faces: a [`Map`] whose values are those of
    /// [`Away::distance`]. `place` takes the coordinates of this body to those of the other one; it may only move and turn,
    /// else it is refused.
    ///
    /// Where the other body has more than this one, nothing here is near it: ask both ways to see all.
    pub fn away_from(&self, other: &Subject, place: &Matrix, spacing: f64) -> Result<Map> {
        stays(place)?;
        self.map(spacing, None, |spot: &Spot| Ok(Some(other.away(place.point(spot.point))?.distance)))
    }

    /// The same from a mesh, as one that was scanned: `tree` holds its triangles, which count as they are. An open mesh
    /// has no inside, so the distance from it is never below 0.
    pub fn away_from_mesh(&self, mesh: &Tree, place: &Matrix, spacing: f64) -> Result<Map> {
        stays(place)?;
        self.map(spacing, None, |spot: &Spot| {
            let p = place.point(spot.point);
            let distance = mesh.nearest(p).distance;
            let is_inside = distance > ON && mesh.place(p, ON) == Some(Place::Inside);
            Ok(Some(if is_inside { -distance } else { distance }))
        })
    }

    /// The other way round: how far points, as those of a scanned mesh, are from this body, on its exact surfaces. `place`
    /// takes them to the coordinates of the body.
    pub fn away_of(&self, points: &[Vec3], place: &Matrix) -> Result<Vec<Away>> {
        stays(place)?;
        points.iter().map(|&p| self.away(place.point(p))).collect()
    }
}

fn stays(place: &Matrix) -> Result<()> {
    if place.even_scale() == Some(1.0) {
        return Ok(());
    }
    Err(Error::refused("a distance is measured only between bodies that keep their size"))
}
