// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Walls: faces beside a straight edge that have the same cross-section everywhere along it, flat or bent.

use super::cut::both;
use super::missing;
use super::site::Site;
use body::{Shapes, Topology};
use geom::{DISTANCE, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};

/// Does the surface look the same everywhere along a direction of length 1?
pub(crate) fn runs_along(surface: &Surface, way: Vec3) -> bool {
    const NEAR: f64 = 1e-9;
    match surface {
        Surface::Plane { frame } => frame.z.dot(way).abs() < NEAR,
        Surface::Cylinder { frame, .. } => frame.z.cross(way).length() < NEAR,
        Surface::Spline(net) => drawn_out(net, way),
        Surface::Cone { .. } | Surface::Sphere { .. } | Surface::Torus { .. } => false,
    }
}

/// Is it one curve moved along the direction? Then the control points of each row differ in this direction only, and
/// their weights have the same ratios in all rows.
fn drawn_out(net: &SplineSurface, way: Vec3) -> bool {
    const NEAR: f64 = 1e-8;
    let (rows, count) = (net.count_u(), net.count_v());
    let weight = |i: usize, j: usize| net.weights.get(i * count + j).copied().unwrap_or(1.0);
    let ratios = |i: usize, j: usize| {
        let (one, other) = (weight(i, j) * weight(0, 0), weight(i, 0) * weight(0, j));
        (one - other).abs() <= 1e-12 * one.abs()
    };
    let level = |a: usize, b: usize| (net.points[b] - net.points[a]).cross(way).length() < NEAR;
    let all = |test: &dyn Fn(usize, usize) -> bool| (0..rows).all(|i| (0..count).all(|j| test(i, j)));
    all(&ratios) && (all(&|i, j| level(i * count, i * count + j)) || all(&|i, j| level(j, i * count + j)))
}

/// A wall as a ball sees it that grows in the edge.
struct Wall<'a> {
    surface: &'a Surface,
    reversed: bool,
    /// Where the ball was nearest the last time. A spline can come near to it at several places.
    foot: Option<(f64, f64)>,
}

impl Wall<'_> {
    /// How far a point stands outside of the wall, and the way out where it is nearest.
    fn look(&mut self, p: Vec3) -> Option<(f64, Vec3)> {
        let foot = match (self.surface, self.foot) {
            (Surface::Spline(net), Some((u, v))) => net.nearest_from(p, u, v),
            _ => self.surface.nearest(p),
        };
        self.foot = Some((foot.u, foot.v));
        let normal = self.surface.normal(foot.u, foot.v)?;
        Some(if self.reversed { (-foot.distance, -normal) } else { (foot.distance, normal) })
    }
}

/// The centre of the ball that touches the walls on both sides of an edge, and the two places in the cross-section
/// where it does. `way` is the radius, below 0 for a ball in the air.
pub(crate) fn touch(shapes: &Shapes, topology: &Topology, site: &Site, way: f64) -> Result<(Vec2, [Vec2; 2])> {
    // The ball grows out of the edge in steps, so that it stays in this corner.
    const STEPS: u32 = 32;
    const NEAR: f64 = 1e-11;
    let refused = || {
        let radius = way.abs();
        // Beside a spline surface there may be a place that these steps do not find
        if [0, 1].iter().any(|side| matches!(site.surface(shapes, topology, *side), Surface::Spline(_))) {
            let edge = site.edge;
            return Error::limit(format!(
                "no place was found for a ball with a radius of {radius} mm on a spline surface beside edge {edge}"
            ));
        }
        Error::refused(format!("no ball with a radius of {radius} mm touches both faces beside edge {}", site.edge))
    };
    let height = (site.ends[0] + site.ends[1]) / 2.0;
    let mut walls = [0, 1].map(|side| Wall {
        surface: site.surface(shapes, topology, side),
        reversed: topology.faces[site.faces[side] as usize].reversed,
        foot: None,
    });
    let mut look = |centre: Vec2| -> Result<([f64; 2], [Vec2; 2])> {
        let mut found = ([0.0; 2], [Vec2::ZERO; 2]);
        for side in 0..2 {
            let seen = walls[side].look(site.path.point(height, centre));
            let (off, out) = seen.ok_or_else(|| Error::broken("a face has no direction"))?;
            (found.0[side], found.1[side]) = (off, site.path.across(height, out));
        }
        Ok(found)
    };
    let mut centre = site.at;
    let (mut off, mut out) = look(centre)?;
    for step in 1..=STEPS {
        let depth = way * f64::from(step) / f64::from(STEPS);
        let mut tries = 0;
        while off.iter().any(|off| (off + depth).abs() > NEAR) {
            if tries == 20 {
                return Err(refused());
            }
            centre = centre + both(out, off.map(|off| -depth - off)).ok_or_else(refused)?;
            (off, out) = look(centre)?;
            tries += 1;
        }
    }
    // To the last digits: circles that touch with an error of 1e-12 mm cross 2e-6 mm beside the contact, and there the
    // next rounding would not go on.
    for _ in 0..2 {
        centre = centre + both(out, off.map(|off| -way - off)).ok_or_else(refused)?;
        (off, out) = look(centre)?;
    }
    let contact = out.map(|out| centre + out * way);
    if (0..2).any(|side| out[side].dot(site.out[side]) <= 0.0) {
        return Err(missing("a rounding that reaches a quarter turn around a face beside it"));
    }
    Ok((centre, contact))
}

/// The places of a rounding that stand clear of the facets of a bent wall beside it. The ball touches the exact wall,
/// and where that bends around the ball its facets cut off the places next to the contact. `line` are the places of the
/// facets behind the edge, and `other` is the contact on the other side.
pub(crate) fn clear(places: Vec<Vec2>, edge: Vec2, line: &[Vec2], other: Vec2) -> Vec<Vec2> {
    const CLEAR: f64 = DISTANCE / 20.0;
    let far = line[line.len() - 1] - edge;
    let turn = far.cross(other - edge).signum();
    let stands_clear = |q: &Vec2| {
        let ends = || std::iter::once(&edge).chain(line).zip(line);
        let beside = ends().find(|(_, end)| far.dot(**end - *q) >= 0.0).or_else(|| ends().last());
        beside.and_then(|(a, b)| Some((*b - *a).unit()?.cross(*q - *a) * turn > CLEAR)).unwrap_or(true)
    };
    places.into_iter().filter(stands_clear).collect()
}
