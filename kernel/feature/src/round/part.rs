// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Some edges of a chain that goes on without a corner, where the ball rolls along ellipses and splines.
//!
//! There a rounding only ends where a face stands across. So the whole chain is rounded, and of that only what lies
//! between the planes square to the named edges at their ends comes into the body. Along lines and circles the tools end
//! in such a plane by themselves (`edges/corner`).

use super::missing;
use super::stitch::stitched;
use crate::chamfer::edges::{Found, Sights, Tip, chain, needed, round};
use crate::fillet::{Radius, Rounding};
use crate::primitive::cuboid;
use body::{Body, Shapes, Topology};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// The places along an edge that are looked at.
const PLACES: u32 = 24;

/// The rounded body, or None where the named edges are whole chains or need no ball that rolls.
pub(crate) fn rounded(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    tip: Tip,
) -> Result<Option<Body>> {
    let named: BTreeSet<u32> = roundings.iter().flat_map(|rounding| &rounding.edges).copied().collect();
    if named.iter().any(|edge| *edge as usize >= topology.edges.len()) {
        return Ok(None);
    }
    let mut whole = roundings.to_vec();
    let mut more = BTreeSet::new();
    for rounding in &mut whole {
        for edge in chain(shapes, topology, &rounding.edges)? {
            if !named.contains(&edge) && more.insert(edge) {
                rounding.edges.push(edge);
            }
        }
    }
    let by_tools =
        || !needed(shapes, topology, roundings) && named.iter().all(|edge| is_square(topology, *edge, &more));
    if more.is_empty() || !needed(shapes, topology, &whole) || by_tools() {
        return Ok(None);
    }
    let changing = |rounding: &&Rounding| !matches!(rounding.radius, Radius::Constant(_));
    if whole.iter().zip(roundings).any(|(a, b)| a.edges.len() > b.edges.len() && changing(&a)) {
        return Err(missing("a radius that changes along a part of a chain that goes on without a corner"));
    }
    let mut table = shapes.clone();
    let round = round(&mut table, body, topology, &whole, tip, &mut Found::default())?;
    let mut result = body.clone();
    let mut sights = Sights::new(shapes, topology);
    for rounding in roundings {
        let Radius::Constant(radius) = rounding.radius else { continue };
        for edge in &rounding.edges {
            let region = Region::new(topology, &mut sights, *edge, radius, &more, &named)?;
            for other in named.iter().chain(&more).filter(|other| *other != edge) {
                region.is_free(topology, *other)?;
            }
            let (mut sides, mut flats) = (Vec::new(), Vec::new());
            let block = region.block(&mut table, &mut sides, &mut flats)?;
            let outside = body::cut(&table, &result, &[&block])?;
            let inside = body::intersect(&table, &round, &block)?;
            result = stitched(&mut table, &outside, [&inside, &round], &sides, &flats)?;
        }
    }
    *shapes = table;
    Ok(Some(result))
}

/// Do the borders between the faces beside the edge and those that go on from them stand square to it? Then the ball comes
/// to both borders where the edge ends, and a tool with one cross-section is right up to there.
fn is_square(topology: &Topology, edge: u32, more: &BTreeSet<u32>) -> bool {
    let away = |edge: u32, corner: u32| -> Option<Vec3> {
        let known = &topology.edges[edge as usize];
        let end = known.corners?.iter().position(|own| *own == corner)?;
        known.curve.curve.tangent([known.curve.start, known.curve.end][end])
    };
    let corners = topology.edges[edge as usize].corners;
    corners.into_iter().flatten().all(|corner| {
        let here = (0..).zip(&topology.edges);
        let here = here.filter(|(_, own)| own.corners.is_some_and(|pair| pair.contains(&corner)));
        let others: Vec<u32> = here.map(|(number, _)| number).filter(|other| *other != edge).collect();
        // Where the chain does not go on, a face stands across and cuts the tool off
        !others.iter().any(|other| more.contains(other))
            || others
                .iter()
                .filter(|other| !more.contains(other))
                .all(|other| away(edge, corner).zip(away(*other, corner)).is_some_and(|(a, b)| a.dot(b).abs() < 1e-9))
    })
}

/// The space around one edge in which the rounding counts.
struct Region {
    frame: Frame,
    low: Vec3,
    high: Vec3,
    /// Planes in which the rounding ends or goes on into that of the next edge, with their normals out of the region.
    ends: Vec<Frame>,
}

impl Region {
    fn new(
        topology: &Topology,
        sights: &mut Sights,
        edge: u32,
        radius: f64,
        more: &BTreeSet<u32>,
        named: &BTreeSet<u32>,
    ) -> Result<Region> {
        let known = &topology.edges[edge as usize];
        let curve = &known.curve;
        let still = || Error::broken("an edge stands still");
        let mut places = Vec::new();
        let mut reach: f64 = 0.0;
        for k in 0..=PLACES {
            let t = curve.start + (curve.end - curve.start) * f64::from(k) / f64::from(PLACES);
            let out = sights.at(edge, t)?.out;
            // The contacts lie r tan(φ/2) beside the edge, with φ between the ways out of the body
            let cos = out[0].dot(out[1]);
            reach = reach.max(radius * ((1.0 - cos) / (1.0 + cos).max(1e-3)).sqrt());
            places.push(curve.curve.point(t));
        }
        let (first, last) = (places[0], places[places.len() - 1]);
        let along = |t: f64| curve.curve.tangent(t).map(|way| if curve.end < curve.start { -way } else { way });
        let [begin, end] = [along(curve.start).ok_or_else(still)?, along(curve.end).ok_or_else(still)?];
        let middle = (last - first).unit().or_else(|| (begin + end).unit()).unwrap_or(begin);
        // Turned a little about the way of the edge, so that no side lies in a face of the body
        let up = sights.at(edge, (curve.start + curve.end) / 2.0)?.out;
        let up = up[0] * 0.83 + up[1] * 0.31 + middle.cross(up[0]) * 0.17;
        let frame = Frame::new(first, middle, up).ok_or_else(still)?;
        // Beyond a slanted end the rounding goes on for a while
        let margin = 1.618 * (reach + radius) + 0.0137;
        let mut ends = Vec::new();
        let mut far = [margin * 2.0; 2];
        for (k, corner) in known.corners.into_iter().flatten().enumerate() {
            let goes_on = |other: &u32| {
                *other != edge
                    && topology.edges[*other as usize].corners.is_some_and(|pair| pair.contains(&corner))
                    && (more.contains(other) || named.contains(other))
            };
            if more.iter().chain(named).any(goes_on) {
                let (at, out) = if k == 0 { (first, -begin) } else { (last, end) };
                ends.push(Frame::around(at, out).ok_or_else(still)?);
                far[k] = margin;
            }
        }
        let local: Vec<Vec3> = places.iter().map(|p| frame.local(*p)).collect();
        let least = |of: fn(&Vec3) -> f64| local.iter().map(of).fold(f64::INFINITY, f64::min);
        let most = |of: fn(&Vec3) -> f64| local.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        let low = Vec3::new(least(|p| p.x) - margin, least(|p| p.y) - margin * 1.01, least(|p| p.z) - far[0]);
        let high = Vec3::new(most(|p| p.x) + margin * 1.02, most(|p| p.y) + margin * 1.03, most(|p| p.z) + far[1]);
        Ok(Region { frame, low, high, ends })
    }

    /// Refuses a region into which another edge of the chain comes.
    fn is_free(&self, topology: &Topology, other: u32) -> Result<()> {
        let curve = &topology.edges[other as usize].curve;
        for k in 0..=PLACES {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(k) / f64::from(PLACES));
            let own = self.frame.local(p);
            let inside = [own - self.low, self.high - own].iter().all(|d| d.x > 0.0 && d.y > 0.0 && d.z > 0.0);
            if inside && self.ends.iter().all(|end| (p - end.origin).dot(end.z) < -1e-6) {
                return Err(missing("a rounding of a part of a chain that comes back close to it"));
            }
        }
        Ok(())
    }

    /// Its body. The surfaces of its sides go into `sides`, those of its ends into `flats`.
    fn block(&self, shapes: &mut Shapes, sides: &mut Vec<u32>, flats: &mut Vec<u32>) -> Result<Body> {
        let size = self.high - self.low;
        let middle = (self.high + self.low) * 0.5;
        let origin = self.frame.origin + self.frame.x * middle.x + self.frame.y * middle.y + self.frame.z * middle.z;
        let mut block = cuboid(shapes, &Frame { origin, ..self.frame }, size)?;
        sides.extend(block.mesh.surfaces.iter().collect::<BTreeSet<_>>());
        let long = 4.0 * size.length();
        for end in &self.ends {
            let number = shapes.number(Surface::Plane { frame: *end });
            let place = Frame { origin: end.origin + end.z * (long / 2.0), ..*end };
            let beyond = cuboid(shapes, &place, Vec3::new(long, long, long))?;
            block = body::cut(shapes, &block, &[&beyond])?;
            sides.retain(|side| *side != number);
            flats.push(number);
        }
        Ok(block)
    }
}
