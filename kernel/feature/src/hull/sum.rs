// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Convex bodies as what a plane can rest on, and the sum of two of them.
//!
//! A plane that touches the sum of two convex bodies touches both of them, so the sum is the hull of the sums of what one
//! rests on with what the other rests on (Schneider, "Convex Bodies: The Brunn-Minkowski Theory", 1.7.5).

use super::carrier::{Carrier, Shape};
use super::envelope::Envelope;
use super::read::Read;
use super::solve::solve;
use super::{Hulled, of_points, points, read, solid};
use body::{Body, Shapes, Topology};
use geom::Surface;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// How far a body may reach over the plane that touches it, in millimetres, and still count as convex.
const FLAT: f64 = 1e-6;
/// More sums of two places than this take too long.
const MOST: usize = 200_000;

/// A convex body: what it rests on.
pub(crate) struct Convex {
    carriers: Vec<Carrier>,
}

/// What a solid rests on when it is convex; `None` when it is not.
///
/// Missing: a solid that is its own hull but for a free surface.
pub(crate) fn convex(shapes: &Shapes, body: &Body, faces: &Topology) -> Result<Option<Convex>> {
    if body.mesh.triangles.is_empty() {
        return Err(Error::refused("a Minkowski sum with an empty body"));
    }
    let read = read(shapes, &[Hulled::Body(body)])?;
    if let Some((p, what)) = read.free.first() {
        let what = format!("a Minkowski sum of a body with {what}, at {:.3} {:.3} {:.3},", p.x, p.y, p.z);
        return Err(crate::checks::missing(&what));
    }
    let is_corner = |carrier: &Carrier| matches!(carrier.shape, Shape::Point(_));
    let (envelope, origin) = if read.carriers.iter().all(is_corner) {
        let places: Vec<Vec3> = read.carriers.iter().map(Carrier::centre).collect();
        let Some(corners) = points::real_corners(&places)? else { return Ok(None) };
        let carriers: Vec<Carrier> = corners.points.iter().map(|p| Carrier::new(Shape::Point(*p))).collect();
        (Envelope { live: (0..carriers.len()).collect(), carriers }, Vec3::ZERO)
    } else {
        // Only what the body has counts, so that a whole circle does not stick out of its half
        match solve(&read) {
            Ok(solved) => {
                let live: Vec<usize> = solved.used.iter().copied().collect();
                (Envelope { live, carriers: solved.envelope.carriers }, solved.origin)
            }
            // A body whose hull is not known does not count as convex
            Err(_) => return Ok(None),
        }
    };
    if !holds(shapes, body, faces, &envelope, origin)? {
        return Ok(None);
    }
    let mut carriers: Vec<Carrier> = envelope.live.iter().map(|i| envelope.carriers[*i].clone()).collect();
    carriers.iter_mut().for_each(|carrier| carrier.shift(origin));
    Ok(Some(Convex { carriers }))
}

/// Whether the plane that touches the body at each corner of its mesh is a plane of its hull.
fn holds(shapes: &Shapes, body: &Body, faces: &Topology, envelope: &Envelope, origin: Vec3) -> Result<bool> {
    for face in &faces.faces {
        let surface = shapes.surfaces.get(face.surface as usize);
        let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
        let corners: BTreeSet<u32> = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]).collect();
        let mut most = None;
        for corner in corners {
            let p = body.mesh.points[corner as usize];
            let foot = surface.nearest(p);
            let is_tip = matches!(surface, Surface::Cone { frame, .. } if {
                let local = frame.local(p);
                local.x.hypot(local.y) < FLAT
            });
            let Some(normal) = surface.normal(foot.u, foot.v).filter(|_| !is_tip) else { continue };
            let normal = if face.reversed { -normal } else { normal };
            let reach = match (surface, most) {
                (Surface::Plane { .. }, Some(reach)) => reach,
                _ => envelope.winner(normal)?.1,
            };
            most = Some(reach);
            if reach - (p - origin).dot(normal) > FLAT {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

impl Convex {
    /// The centre and the radius, when it is a whole ball.
    pub fn ball(&self) -> Option<(Vec3, f64)> {
        match &self.carriers[..] {
            [Carrier { shape: Shape::Ball { centre, radius }, limited: false, .. }] => Some((*centre, *radius)),
            _ => None,
        }
    }
}

/// The sum of two convex bodies.
pub(crate) fn sum(shapes: &mut Shapes, a: &Convex, b: &Convex) -> Result<Body> {
    if a.carriers.len().saturating_mul(b.carriers.len()) > MOST {
        return Err(Error::limit("a Minkowski sum of two bodies with more than 200,000 pairs of corners"));
    }
    let mut all = Read::default();
    for one in &a.carriers {
        for two in &b.carriers {
            let sums = one.plus(two).ok_or_else(|| {
                let [p, q] = [one, two].map(Carrier::centre);
                let what = "a Minkowski sum of two circles around different axes, or of an ellipse with a round body,";
                let place = format!("{:.3} {:.3} {:.3} and {:.3} {:.3} {:.3}", p.x, p.y, p.z, q.x, q.y, q.z);
                crate::checks::missing(&format!("{what} around {place},"))
            })?;
            all.vague.extend(sums.iter().map(|_| None));
            all.carriers.extend(sums);
        }
    }
    if all.carriers.iter().all(|carrier| matches!(carrier.shape, Shape::Point(_))) {
        let places: Vec<Vec3> = all.carriers.iter().map(Carrier::centre).collect();
        return of_points(shapes, &places);
    }
    let solved = solve(&all)?;
    solid(shapes, &solved)
}
