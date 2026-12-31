// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How thick a wall is, and how wide a gap.

use crate::{Map, Reading, Spot, Subject, Toward};
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// How a thickness is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walls {
    /// Straight back from the skin, to where a ray comes out on the other side. Quick, but too large where the two sides
    /// are not parallel.
    Ray,
    /// The diameter of the largest ball that touches the place from within and fits between the walls. It never says more
    /// than the ray. In a sharp edge it is 0.
    Ball,
}

/// The wall behind a place of the skin, or the gap before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// In millimetres: the way of the ray or the diameter of the ball.
    pub thickness: f64,
    /// The place from which it was measured.
    pub spot: Spot,
    /// The point on the other side.
    pub other: Vec3,
    /// The number of the face there; one of them at an edge.
    pub face: u32,
    /// How much the two sides look away from each other, in radians: π for parallel sides. For a ball it is the angle
    /// between the two places seen from its centre, and π/2 beside an edge of a cube: that is no wall but a corner.
    pub turn: f64,
}

/// What is thinner than this cannot be told from the error of the facets, in millimetres.
const LEAST: f64 = 1e-5;
/// A ball fits when nothing comes nearer to its centre than this part of its radius.
const FITS: f64 = 1e-10;
/// So many balls are tried at the most; from five to ten are usual.
const BALLS: usize = 200;

impl Subject<'_> {
    /// How thick the wall behind a place of the skin is. `None` for a ball without a size, as on an edge that is not
    /// rounded. Refused for a surface body, which has no inside.
    pub fn wall(&self, spot: &Spot, by: Walls) -> Result<Option<Wall>> {
        if !self.body.solid {
            return Err(Error::refused("a surface body has no walls"));
        }
        self.across(spot, by, -spot.normal)
    }

    /// How wide the gap before a place of the skin is, as in a slot or a hole. `None` when nothing stands opposite.
    pub fn gap(&self, spot: &Spot, by: Walls) -> Result<Option<Wall>> {
        self.across(spot, by, spot.normal)
    }

    fn across(&self, spot: &Spot, by: Walls, way: Vec3) -> Result<Option<Wall>> {
        let ahead = self.first_behind(spot.point, way, LEAST)?;
        match by {
            Walls::Ray => Ok(ahead.map(|(thickness, there)| Wall {
                thickness,
                spot: *spot,
                other: there.point,
                face: there.face,
                turn: angle(spot.normal, there.normal),
            })),
            Walls::Ball => self.ball(spot, way, ahead),
        }
    }

    /// The largest ball that touches a place and has nothing of the body in it. It begins too large and shrinks until the
    /// nearest place of the skin is no nearer than the place itself, after Ma, Bae and Choi (2012). `ahead` is where the
    /// ray along `way` meets the skin.
    fn ball(&self, spot: &Spot, way: Vec3, ahead: Option<(f64, Spot)>) -> Result<Option<Wall>> {
        let mut radius = 0.5 * ahead.map_or(4.0 * self.size(), |(length, _)| length);
        // The surface itself may bend into the ball.
        if let Some(bend) = self.bend(spot)? {
            let hollow = if way.dot(spot.normal) < 0.0 { bend.most } else { -bend.least };
            if hollow * radius > 1.0 {
                radius = 1.0 / hollow;
            }
        }
        let wall = |radius: f64, centre: Vec3, other: Vec3, face: u32| {
            let turn = angle(spot.point - centre, other - centre);
            Some(Wall { thickness: 2.0 * radius, spot: *spot, other, face, turn })
        };
        let mut other: Option<(Vec3, u32)> = None;
        for _ in 0..BALLS {
            let centre = spot.point + way * radius;
            let near = self.nearest(centre)?;
            if near.distance >= radius * (1.0 - FITS) - 1e-9 {
                let is_apart = |point: Vec3| (point - spot.point).length() > 1e-3 * radius;
                // A ball that rests on the place where the ray comes out touches there, whatever else it touches: around
                // the axis of a rod every place is as near as the one opposite.
                if let Some((length, there)) = ahead
                    && (length - 2.0 * radius).abs() <= 1e-7 * radius
                {
                    return Ok(wall(radius, centre, there.point, there.face));
                }
                if is_apart(near.point) {
                    return Ok(wall(radius, centre, near.point, near.face));
                }
                // Only its own place is that near now: what made the ball shrink rests on it too. That place was found
                // from a larger ball, so it is looked for again from this centre.
                if let Some((point, face)) = other {
                    let ground = self.ground(face)?;
                    let foot = ground.nearest(centre);
                    let again = ground.surface.point(foot.u, foot.v);
                    let is_that =
                        (again - centre).length() <= radius * (1.0 + 1e-6) && self.holds_place(face, again)?;
                    return Ok(wall(radius, centre, if is_that && is_apart(again) { again } else { point }, face));
                }
                // As large as the surface bends, and nothing else near: the two places are one.
                return Ok(if ahead.is_none() { None } else { wall(radius, centre, spot.point, spot.face) });
            }
            let to = near.point - spot.point;
            let along = to.dot(way);
            let next = to.dot(to) / (2.0 * along);
            if !(next > 0.5 * LEAST) || !(next < radius) {
                // Only the last digits of a place beside the first one are left, or an edge without a size.
                if next >= radius && near.distance > radius * (1.0 - 1e-6) {
                    return Ok(wall(radius, centre, near.point, near.face));
                }
                return Ok(None);
            }
            radius = next;
            other = Some((near.point, near.face));
        }
        Err(Error::limit("the ball between two walls does not come to rest"))
    }

    /// The thinnest walls of a body, the thinnest first: `count` places at the most, no two closer than `apart`.
    ///
    /// They are looked for in places `spacing` millimetres apart, and from the best of these the search goes on to the
    /// thinnest place near it, to about a millionth of a millimetre. What is smaller than `spacing` can be missed.
    ///
    /// Places whose two sides look away from each other by less than `turn` are left out: every edge of a cube is thin, at
    /// π/2, and nobody calls that a wall. A blade with an angle a at its edge has walls of π - a. [`Subject::TURN`] is
    /// 135 degrees.
    pub fn thinnest(&self, by: Walls, spacing: f64, turn: f64, count: usize, apart: f64) -> Result<Vec<Wall>> {
        self.narrowest(spacing, turn, count, apart, |spot| self.wall(spot, by))
    }

    /// The narrowest gaps of a body, in the same way.
    pub fn narrowest_gaps(&self, by: Walls, spacing: f64, turn: f64, count: usize, apart: f64) -> Result<Vec<Wall>> {
        self.narrowest(spacing, turn, count, apart, |spot| self.gap(spot, by))
    }

    /// From this angle on two sides make a wall, unless one asks for another: 135 degrees.
    pub const TURN: f64 = 0.75 * PI;

    fn narrowest(
        &self,
        spacing: f64,
        turn: f64,
        count: usize,
        apart: f64,
        wall: impl Fn(&Spot) -> Result<Option<Wall>>,
    ) -> Result<Vec<Wall>> {
        // The angle between two directions is rounded.
        let wide = |spot: &Spot| Ok::<_, Error>(wall(spot)?.filter(|wall| wall.turn >= turn - 1e-9));
        let map = self.map(spacing, None, |spot| Ok(wide(spot)?.map(|wall| wall.thickness)))?;
        // Both sides of a wall are in the map, and places beside each other lead to the same one: so more than asked for.
        let starts = map.smallest(4 * count + 4, 0.5 * apart.max(spacing));
        let mut best = Map::default();
        for start in starts {
            let found =
                self.climb(&start.spot, spacing, Toward::Least, |spot| Ok(wide(spot)?.map(|wall| wall.thickness)))?;
            best.readings.extend(found.filter(|found| found.value.is_finite()));
        }
        let mut chosen: Vec<Wall> = Vec::new();
        for Reading { spot, .. } in best.smallest(best.readings.len(), 0.0) {
            let Some(own) = wide(&spot)? else { continue };
            let is_new = |other: &Wall| {
                (other.spot.point - own.spot.point).length() >= apart
                    && (other.other - own.spot.point).length() >= apart
            };
            if chosen.len() < count && chosen.iter().all(is_new) {
                chosen.push(own);
            }
        }
        Ok(chosen)
    }
}

/// The angle between two directions, from 0 to π.
pub(crate) fn angle(a: Vec3, b: Vec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b))
}
