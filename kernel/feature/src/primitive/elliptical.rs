// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cylinders and cones over an ellipse.

use super::{End, cone};
use crate::checks::sized;
use crate::outline::SAME;
use area2d::triangulate;
use body::{Body, Mesh, Shapes};
use geom::{Curve, DISTANCE, Frame, Segment, SplineSurface, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;
use std::sync::Arc;

/// `cone` over an ellipse: `major` points along its longer axis, and the radii of the ends lie there. `minor` is the
/// shorter radius at the bottom, or at the top when the bottom is a tip. Both ends are ellipses of one shape, and
/// straight lines join them. The side is an exact spline surface with weights, of degree 2 around the axis and 1 along
/// it, because `geom` has no elliptical one; with `minor` equal to the radius it is `cone`. With equal radii it is an
/// elliptical cylinder. Of a `major` that is not square to the axis the part square to it counts.
///
/// Refused: ends in one place, both radii 0, a radius of 1e-6 mm or less along either axis at an end that is no tip, a
/// `minor` above the longer radius, and a `major` without length or along the axis.
pub fn elliptical_cone(shapes: &mut Shapes, bottom: End, top: End, major: Vec3, minor: f64) -> Result<Body> {
    let ([a, b], radii) = ([bottom.centre, top.centre], [bottom.radius, top.radius]);
    sized("an elliptical cone", &[a.x, a.y, a.z, b.x, b.y, b.z, radii[0], radii[1], minor])?;
    sized("an elliptical cone along a direction", &[major.x, major.y, major.z])?;
    let height = (b - a).length();
    let given = if radii[0] == 0.0 { radii[1] } else { radii[0] };
    let ratio = minor / given;
    let fits = height > SAME
        && given > 0.0
        && ratio <= 1.0
        && radii.iter().all(|radius| *radius == 0.0 || *radius * ratio > SAME);
    if !fits {
        return Err(Error::refused(format!(
            "an elliptical cone {height} mm high with the longer radii {} mm and {} mm and the shorter one {minor} mm",
            radii[0], radii[1]
        )));
    }
    if ratio == 1.0 {
        return cone(shapes, bottom, top);
    }
    let place = Frame::new(a, b - a, major).ok_or_else(|| {
        Error::refused(format!("an elliptical cone whose longer axis has no direction across it: {major:?}"))
    })?;
    let level = |centre: Vec3| Frame { origin: centre, ..place };
    let ellipse = |centre: Vec3, radius: f64| Segment {
        curve: Curve::Ellipse { frame: level(centre), major: radius, minor: radius * ratio },
        start: 0.0,
        end: TAU,
    };
    let side =
        SplineSurface::through(&[ellipse(a, radii[0]).to_spline(), ellipse(b, radii[1]).to_spline()], true, None, None)
            .map_err(|why| Error::broken(format!("an elliptical cone: {why}")))?;
    let side = shapes.number(Surface::Spline(Arc::new(side)));

    let mut mesh = Mesh::default();
    let mut rings = Vec::new();
    for (part, radius) in levels(radii) {
        rings.push(ring(&mut mesh, &ellipse(a + (b - a) * part, radius))?);
    }
    for pair in rings.windows(2) {
        strip(&mut mesh, &pair[0], &pair[1], side);
    }
    for (ring, centre, up) in [(&rings[0], a, false), (&rings[rings.len() - 1], b, true)] {
        if ring.len() > 1 {
            let surface = shapes.number(Surface::Plane { frame: level(centre) });
            end(&mut mesh, &place, ring, surface, up)?;
        }
    }
    mesh.check().map_err(|why| Error::broken(format!("an elliptical cone: {why}")))?;
    Ok(Body { mesh, solid: true })
}

/// An ellipse with a longer radius below this, in millimetres, has as few points as any: 24.
const FEWEST: f64 = 0.1;

/// The heights at which the side gets points, as parts of the way up, with the longer radius there. A narrow ellipse has
/// fewer points than a wide one, by half for a quarter of the radius. One step for each quarter keeps the facets between
/// two rings close to the side; a single step from many points to few would cut through the body.
fn levels([bottom, top]: [f64; 2]) -> Vec<(f64, f64)> {
    let (wide, narrow) = (bottom.max(top), bottom.min(top));
    let least = narrow.max(FEWEST);
    let mut between = Vec::new();
    let mut radius = wide / 4.0;
    while radius > 1.5 * least {
        between.push(((radius - bottom) / (top - bottom), radius));
        radius /= 4.0;
    }
    if top > bottom {
        between.reverse();
    }
    [vec![(0.0, bottom)], between, vec![(1.0, top)]].concat()
}

/// The angles of the points on one ellipse and their numbers, the first one again at the end. A tip is one point.
type Ring = Vec<(f64, u32)>;

fn ring(mesh: &mut Mesh, ellipse: &Segment) -> Result<Ring> {
    let mut put = |t: f64| {
        mesh.points.push(ellipse.curve.point(t));
        (t, mesh.points.len() as u32 - 1)
    };
    if matches!(ellipse.curve, Curve::Ellipse { major: 0.0, .. }) {
        return Ok(vec![put(0.0)]);
    }
    let stops = ellipse.facets(DISTANCE, &[])?;
    let last = stops.len() - 1;
    let mut ring: Ring = stops[..last].iter().map(|t| put(*t)).collect();
    ring.push((stops[last], ring[0].1));
    Ok(ring)
}

/// The triangles between two rings, the first one below. The ring whose next step has its middle first takes it.
fn strip(mesh: &mut Mesh, low: &Ring, high: &Ring, surface: u32) {
    let middle = |ring: &Ring, i: usize| ring[i].0 + ring[i + 1].0;
    let (mut i, mut j) = (0, 0);
    while i + 1 < low.len() || j + 1 < high.len() {
        if j + 1 == high.len() || i + 1 < low.len() && middle(low, i) <= middle(high, j) {
            mesh.triangles.push([low[i].1, low[i + 1].1, high[j].1]);
            i += 1;
        } else {
            mesh.triangles.push([low[i].1, high[j + 1].1, high[j].1]);
            j += 1;
        }
        mesh.surfaces.push(surface);
    }
}

/// The flat face inside a ring.
fn end(mesh: &mut Mesh, place: &Frame, ring: &Ring, surface: u32, up: bool) -> Result<()> {
    let own = &ring[..ring.len() - 1];
    let flat = |(_, number): &(f64, u32)| {
        let p = place.local(mesh.points[*number as usize]);
        Vec2::new(p.x, p.y)
    };
    let points: Vec<Vec2> = own.iter().map(flat).collect();
    let filled = triangulate(&points, &[(0..points.len() as u32).collect()])
        .map_err(|e| Error::broken(format!("an elliptical cone: {e}")))?;
    if filled.fault > SAME {
        return Err(Error::broken(format!("an elliptical cone: its end crosses itself by {} mm", filled.fault)));
    }
    for t in &filled.triangles {
        let [a, b, c] = t.map(|i| own[i as usize].1);
        mesh.triangles.push(if up { [a, b, c] } else { [a, c, b] });
        mesh.surfaces.push(surface);
    }
    Ok(())
}
