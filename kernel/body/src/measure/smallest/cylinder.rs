// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest cylinder around bodies, over all directions of its axis.

use super::ball::mixed;
use super::cloud::{Cloud, Proof, across, spread, turned};
use super::flat::{Circle, circle};
use super::support::Reach;
use geom::Frame;
use num::{Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// So many candidate axes are refined.
const STARTS: usize = 12;
/// At most so many rounds of adding exact places.
const ROUNDS: usize = 30;
/// The rounds end after so many that have gained nothing.
const IDLE: usize = 6;
/// So many places all around are added in each round.
const AROUND: usize = 24;
/// At most so many places are added to make one circle exact.
const FARTHEST: usize = 40;

/// What a smallest cylinder is smallest in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeastRound {
    /// The volume.
    Volume,
    /// The radius: the thinnest bar from which the bodies can be turned.
    Radius,
}

/// A cylinder around bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    /// The middle of the cylinder, its axis as z.
    pub frame: Frame,
    /// In mm. It holds the exact bodies.
    pub radius: f64,
    /// Along the axis, in mm.
    pub height: f64,
    /// In mm³.
    pub volume: f64,
    /// No cylinder around the bodies has a smaller volume (or radius, by `LeastRound`). For the volume that of their
    /// convex hull, for the radius half the least width of the hull when that is small enough to be worked out, else 0.
    pub least: f64,
    /// `Proven` when the cylinder meets `least` to 1e-6, otherwise `Searched`.
    pub proof: Proof,
}

#[derive(Clone, Copy)]
struct Found {
    axis: Vec3,
    cost: f64,
    circle: Circle,
    low: f64,
    high: f64,
}

/// The smallest cylinder around the points with this axis.
fn along(points: &[Vec3], axis: Vec3, least: LeastRound) -> Found {
    let (u, v) = across(axis);
    let flat: Vec<Vec2> = points.iter().map(|&p| Vec2::new(u.dot(p), v.dot(p))).collect();
    let round = circle(&flat);
    let (low, high) = points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &p| {
        let at = axis.dot(p);
        (low.min(at), high.max(at))
    });
    let r = round.radius;
    let cost = match least {
        // Without height the radius still counts.
        LeastRound::Volume => r * r * ((high - low) + 1e-10 * r),
        // Of equally thin ones the shortest.
        LeastRound::Radius => r + 1e-6 * (high - low),
    };
    Found { axis, cost, circle: round, low, high }
}

/// Turns the axis by ever smaller steps, from `step` in radians on, into the eight directions around it.
fn refine(points: &[Vec3], mut best: Found, least: LeastRound, mut step: f64) -> Found {
    let mut phase = 0.0f64;
    for _ in 0..600 {
        if step < 1e-9 {
            break;
        }
        let (u, v) = across(best.axis);
        let mut better = false;
        // The eight ways turn on from step to step, so that a narrow valley is not missed for good.
        phase += 0.3;
        for k in 0..8 {
            let (sin, cos) = (phase + f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
            let found = along(points, turned(best.axis, u * cos + v * sin, step), least);
            if found.cost < best.cost * (1.0 - 1e-13) {
                best = found;
                better = true;
            }
        }
        if !better {
            step *= 0.4;
        }
    }
    best
}

/// The least width of the convex hull between two parallel planes, when it has few enough faces and edges.
fn least_width(cloud: &Cloud) -> f64 {
    if cloud.edges.len() > 600 || cloud.normals.is_empty() {
        return 0.0;
    }
    let width = |n: Vec3| {
        let (low, high) = cloud
            .points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &p| (low.min(n.dot(p)), high.max(n.dot(p))));
        high - low
    };
    // A least width lies flush with a face, or with two edges at once.
    let mut least = cloud.normals.iter().map(|n| width(n.0)).fold(f64::INFINITY, f64::min);
    for (i, a) in cloud.edges.iter().enumerate() {
        for b in &cloud.edges[i + 1..] {
            let normal = a.cross(*b);
            if let Some(n) = normal.unit().filter(|_| normal.length() > 1e-9) {
                least = least.min(width(n));
            }
        }
    }
    least
}

impl Reach<'_> {
    /// The smallest circle around the exact bodies seen along the axis of `found`, by adding the farthest places until
    /// none sticks out: a point of the axis, the radius and the places that were added.
    fn exact_circle(&self, points: &[Vec3], found: Found) -> Result<(Vec3, f64, Vec<Vec3>)> {
        let (u, v) = across(found.axis);
        let mut flat: Vec<Vec2> = mixed(points).iter().map(|&p| Vec2::new(u.dot(p), v.dot(p))).collect();
        let mut added = Vec::new();
        let mut best: Option<(Vec3, f64)> = None;
        for _ in 0..FARTHEST {
            let round = circle(&flat);
            let through = u * round.centre.x + v * round.centre.y;
            let far = self.farthest_from_line(through, found.axis)?;
            let radius = far.distance.max(round.radius);
            if best.is_none_or(|b| radius < b.1) {
                best = Some((through, radius));
            }
            if far.distance <= round.radius + 1e-7 + 1e-9 * self.size {
                break;
            }
            flat.insert(0, Vec2::new(u.dot(far.place), v.dot(far.place)));
            added.push(far.place);
        }
        let (through, radius) = best.ok_or_else(|| num::Error::broken("no circle was found"))?;
        Ok((through, radius, added))
    }

    /// The cylinder with the axis of `found` around the exact bodies: its cost, itself and the places that bound it.
    fn exact_cylinder(&self, points: &[Vec3], found: Found, least: LeastRound) -> Result<(f64, Cylinder, Vec<Vec3>)> {
        let axis = found.axis;
        let (through, radius, mut places) = self.exact_circle(points, found)?;
        let (low, high) = (self.reach(-axis)?, self.reach(axis)?);
        let (bottom, top) = (-low.distance, high.distance);
        places.extend([low.place, high.place]);
        let height = (top - bottom).max(0.0);
        let origin = through + axis * ((top + bottom) / 2.0);
        let frame = Frame::around(origin, axis).ok_or_else(|| num::Error::broken("an axis without length"))?;
        let volume = std::f64::consts::PI * radius * radius * height;
        let cost = match least {
            LeastRound::Volume => radius * radius * height,
            LeastRound::Radius => radius + 1e-6 * height,
        };
        Ok((cost, Cylinder { frame, radius, height, volume, least: 0.0, proof: Proof::Searched }, places))
    }

    /// The cylinder with the least volume, or the least radius, that holds the exact bodies, over all directions of
    /// its axis: candidates from the faces, edges, hull and a grid over the half sphere, each best one turned by ever
    /// smaller steps, then checked against the exact bodies. Searched, not proven, unless `proof` says so.
    pub fn smallest_cylinder(&self, least: LeastRound) -> Result<Cylinder> {
        let mut cloud = Cloud::new(self)?;
        let points = mixed(&cloud.points);
        let mut ways = cloud.ways(&self.hints(24), 150);
        ways.extend(cloud.edges.iter().take(150).copied());
        ways.extend(spread(300, true));
        let mut found: Vec<Found> = ways.into_iter().map(|axis| along(&points, axis, least)).collect();
        found.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let mut picked: Vec<Found> = Vec::new();
        for one in found {
            if picked.iter().all(|p| p.axis.cross(one.axis).length() > 0.1) {
                picked.push(one);
                if picked.len() == STARTS {
                    break;
                }
            }
        }
        let mut starts: Vec<Found> = picked.into_iter().map(|s| refine(&points, s, least, 0.05)).collect();
        starts.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let mut best: Option<(f64, Cylinder)> = None;
        let mut keep = |cost: f64, one: Cylinder| {
            let gained = best.is_none_or(|b| cost < b.0 * (1.0 - 1e-8));
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, one));
            }
            gained
        };
        // The axes that the faces and edges name are often the answer to the last digit, which a search only comes near.
        let near = starts[0].cost * 1.001;
        for axis in self.hints(12) {
            let one = along(&points, axis, least);
            if one.cost <= near {
                let (cost, cylinder, _) = self.exact_cylinder(&cloud.points, one, least)?;
                keep(cost, cylinder);
            }
        }
        let mut idle = 0;
        for round in 0..ROUNDS {
            let found = starts[0];
            let (cost, cylinder, mut far) = self.exact_cylinder(&cloud.points, found, least)?;
            let gained = keep(cost, cylinder);
            let fits = cylinder.radius <= found.circle.radius + 1e-9 * self.size
                && cylinder.height <= found.high - found.low + 1e-9 * self.size;
            idle = if gained { 0 } else { idle + 1 };
            if !fits {
                // A round body touches its cylinder all around, so places from every side are needed. Other ones in
                // each round.
                let (u, v) = across(found.axis);
                for k in 0..AROUND {
                    let (sin, cos) = (TAU * (k as f64 + 0.382 * round as f64) / AROUND as f64).sin_cos();
                    far.push(self.reach(u * cos + v * sin)?.place);
                }
            }
            if fits || idle == IDLE || !cloud.add(&far, 1e-9 * self.size)? {
                break;
            }
            let points = mixed(&cloud.points);
            starts.truncate(3);
            starts = starts.iter().map(|s| refine(&points, along(&points, s.axis, least), least, 0.005)).collect();
            starts.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        }
        let (_, mut best) = best.ok_or_else(|| num::Error::broken("no cylinder was found"))?;
        let (value, bound) = match least {
            LeastRound::Volume => (best.volume, cloud.volume),
            LeastRound::Radius => (best.radius, least_width(&cloud) / 2.0),
        };
        best.least = bound;
        if value <= bound * (1.0 + 1e-6) {
            best.proof = Proof::Proven;
        }
        Ok(best)
    }
}
