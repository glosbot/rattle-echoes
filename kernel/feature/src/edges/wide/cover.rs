// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball that covers a whole face beside its edge and comes to rest on a face behind it.
//!
//! A bevel or a small step along an edge is gone when a large ball has rolled over it. The result is the same as if it had
//! never been there: so these faces are taken away first, their neighbours meet in a new edge, and that one is rounded.
//! Afterwards it is checked that the rounding took away all that the healed body has more than the old one.

use super::super::cut::both;
use super::super::path::Path;
use super::super::site::{Sight, Site};
use super::super::{SAME, missing};
use super::outline;
use crate::{Axis, Radius, Revolve, Rounding, delete_face, revolve};
use body::{Body, Shapes, Topology};
use geom::{Curve, Frame, Surface, angle_near};
use num::{Result, Vec2};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// So many faces behind each other are looked at.
const DEPTH: usize = 8;
/// What may be left over by the facets, in cubic millimetres for each millimetre of the edge.
const LEFT: f64 = 1e-6;

/// Faces that one of the balls covers.
struct Cover {
    /// The place of the edge in the step.
    site: usize,
    faces: Vec<u32>,
    /// The two faces on which the ball rests, and where they meet in the cross-section.
    rests: [u32; 2],
    meet: Vec2,
    /// Where the edges between the faces lie in the cross-section, from the rounded one on.
    places: Vec<Vec2>,
}

/// The body without the faces that the balls of a step cover, and the same step on it.
pub(in super::super) struct Healed {
    pub body: Body,
    pub topology: Topology,
    pub roundings: Vec<Rounding>,
    /// What this body has more than the old one, and whether that is material.
    wedges: Vec<(bool, Body)>,
    length: f64,
}

/// Takes away the faces that the balls of this step cover. `None` if there are none, or if they cannot be taken away.
pub(in super::super) fn covered(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    (sites, sizes): (&[Site], &[(f64, bool)]),
) -> Result<Option<Healed>> {
    let radii: Vec<f64> = sizes.iter().map(|size| size.0).collect();
    let look = Look { shapes, topology };
    let mut covers = Vec::new();
    for (number, (site, radius)) in sites.iter().zip(&radii).enumerate() {
        covers.extend((0..2).find_map(|side| {
            let taken = look.taken(sites, &radii, number, side);
            look.cover(number, site, side, *radius, taken)
        }));
    }
    let gone: BTreeSet<u32> = covers.iter().flat_map(|cover| &cover.faces).copied().collect();
    if gone.is_empty() || covers.iter().flat_map(|cover| &cover.rests).any(|face| gone.contains(face)) {
        return Ok(None);
    }
    let faces: Vec<u32> = gone.iter().copied().collect();
    let healed = delete_face(shapes, body, topology, &faces);
    let Ok(healed) = healed.or_else(|error| filled(shapes, body, topology, sites, &covers).map_err(|_| error)) else {
        return Ok(None);
    };
    let parts = body::topology(shapes, &healed)?;
    let mut roundings: Vec<Rounding> = Vec::new();
    let mut add = |edges: Vec<u32>, (radius, smooth): (f64, bool)| {
        for edge in edges {
            match roundings.iter().find(|known| known.edges[0] == edge) {
                None => {
                    roundings.push(Rounding { edges: vec![edge], radius: Radius::Constant(radius), smooth });
                }
                Some(known) if known.radius == Radius::Constant(radius) && known.smooth == smooth => {}
                Some(_) => return Err(mixed()),
            }
        }
        Ok(())
    };
    for (number, (site, size)) in sites.iter().zip(sizes).enumerate() {
        let (faces, at) = match covers.iter().find(|cover| cover.site == number) {
            Some(cover) => (cover.rests, cover.meet),
            None if site.faces.iter().any(|face| gone.contains(face)) => return Err(mixed()),
            None => (site.faces, site.at),
        };
        let edges = along(topology, &parts, site, faces, at);
        if edges.is_empty() {
            return Ok(None);
        }
        add(edges, *size)?;
    }
    // What an outer rounding takes away is gone from the healed body already, or it has to go; the other way round inside
    let kind = |outer: bool| covers.iter().all(|cover| sites[cover.site].outer == outer);
    let mut wedges = Vec::new();
    for (outer, more) in [(true, body::cut(shapes, &healed, &[body])?), (false, body::cut(shapes, body, &[&healed])?)] {
        if !more.mesh.triangles.is_empty() && !kind(!outer) {
            wedges.push((outer, more));
        }
    }
    let length = sites.iter().map(|site| topology.edges[site.edge as usize].length).sum();
    Ok(Some(Healed { body: healed, topology: parts, roundings, wedges, length }))
}

/// The body with the space filled, or hollowed, between full circles that a ball covers and the place where the faces behind
/// them meet. `delete_face` does not know a gap that runs all around a plane without another border.
fn filled(shapes: &mut Shapes, body: &Body, topology: &Topology, sites: &[Site], covers: &[Cover]) -> Result<Body> {
    let odd = || missing("a rounding that covers a whole face around an axis with an end");
    let mut rings = [Vec::new(), Vec::new()];
    let mut known: Vec<&[u32]> = Vec::new();
    for cover in covers {
        let site = &sites[cover.site];
        let Path::Circle(frame) = site.path else { return Err(odd()) };
        if site.corners.is_some() {
            return Err(odd());
        }
        if known.iter().any(|faces| faces.iter().any(|face| cover.faces.contains(face))) {
            // Another edge of the same step, whose ball covers these faces, too
            continue;
        }
        known.push(&cover.faces);
        let mut corners: Vec<(Vec2, u32)> =
            cover.places.iter().copied().zip(cover.faces.iter().chain([&cover.rests[1]]).copied()).collect();
        corners.push((cover.meet, cover.rests[0]));
        let points: Vec<Vec2> = corners.iter().map(|corner| corner.0).collect();
        let area: f64 = (0..points.len()).map(|k| points[k].cross(points[(k + 1) % points.len()])).sum();
        let mut around = points.clone();
        if area < 0.0 {
            around.reverse();
        }
        let place = Frame { origin: frame.origin, x: frame.x, y: frame.z, z: -frame.y };
        let axis = Axis { origin: frame.origin, direction: frame.z };
        let step = Revolve { place, borders: &[outline(&around)], axis, start: 0.0, end: TAU, solid: true };
        let mut ring = revolve(shapes, &step)?;
        // Its sides lie on the faces of the body and belong to them
        for (triangle, surface) in ring.mesh.triangles.iter().zip(&mut ring.mesh.surfaces) {
            let q = triangle.map(|point| site.path.place(ring.mesh.points[point as usize]).1);
            let on = |k: usize| q.iter().all(|q| near(*q, points[k], points[(k + 1) % points.len()]) < SAME);
            let side = (0..points.len()).find(|k| on(*k)).ok_or_else(odd)?;
            *surface = topology.faces[corners[side].1 as usize].surface;
        }
        rings[usize::from(!site.outer)].push(ring);
    }
    let [more, less] = rings;
    let joined = body::join(shapes, &std::iter::once(body).chain(&more).collect::<Vec<_>>())?;
    body::cut(shapes, &joined, &less.iter().collect::<Vec<_>>())
}

fn mixed() -> num::Error {
    missing("roundings of different sizes, one of which covers a face beside the other one")
}

impl Healed {
    /// Is nothing left of what the healed body has more or less than the old one?
    pub fn gone(&self, shapes: &Shapes, result: &Body) -> Result<bool> {
        for (outer, wedge) in &self.wedges {
            let left =
                if *outer { body::intersect(shapes, wedge, result)? } else { body::cut(shapes, wedge, &[result])? };
            if volume(&left) > LEFT * self.length {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn volume(body: &Body) -> f64 {
    let Some(base) = body.mesh.points.first() else { return 0.0 };
    let six = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|point| body.mesh.points[point as usize] - *base);
        a.dot(b.cross(c))
    };
    body.mesh.triangles.iter().map(six).sum::<f64>().abs() / 6.0
}

/// The edges of the healed body between two faces of the old one at a place in the cross-section, beside the old edge.
fn along(old: &Topology, parts: &Topology, site: &Site, faces: [u32; 2], at: Vec2) -> Vec<u32> {
    let mut wanted = faces.map(|face| old.faces[face as usize].surface);
    wanted.sort_unstable();
    let fits = |number: &u32| {
        let edge = &parts.edges[*number as usize];
        let mut own: Vec<u32> = edge.faces.iter().map(|face| parts.faces[*face as usize].surface).collect();
        own.sort_unstable();
        if own != wanted || place(&site.path, &edge.curve.curve).is_none_or(|q| (q - at).length() > 10.0 * SAME) {
            return false;
        }
        let ends = [edge.curve.start, edge.curve.end].map(|end| site.path.place(edge.curve.curve.point(end)).0);
        match site.path {
            Path::Line(_) => ends[0].min(ends[1]) < site.ends[1] - SAME && ends[0].max(ends[1]) > site.ends[0] + SAME,
            Path::Circle(_) => {
                let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
                let own = angle_near(site.path.place(middle).0, (site.ends[0] + site.ends[1]) / 2.0);
                site.corners.is_none() || own > site.ends[0] && own < site.ends[1]
            }
        }
    };
    (0..parts.edges.len() as u32).filter(fits).collect()
}

/// Where a curve stands in the cross-section, if it runs along the path.
fn place(path: &Path, curve: &Curve) -> Option<Vec2> {
    let runs = match (path, curve) {
        (Path::Line(frame), Curve::Line { direction, .. }) => frame.z.cross(*direction).length() < 1e-9,
        (Path::Circle(axis), Curve::Circle { frame, .. }) => {
            let off = frame.origin - axis.origin;
            frame.z.cross(axis.z).length() < 1e-9 && (off - axis.z * off.dot(axis.z)).length() < SAME
        }
        _ => false,
    };
    runs.then(|| path.place(curve.point(0.0)).1)
}

/// How far from its edge a ball touches the face on one side.
fn reach(site: &Site, side: usize, radius: f64) -> Option<f64> {
    let way = if site.outer { radius } else { -radius };
    let centre = site.at + both(site.out, [-way; 2])?;
    Some((centre + site.out[side] * way - site.at).dot(site.into[side]))
}

struct Look<'a> {
    shapes: &'a Shapes,
    topology: &'a Topology,
}

/// A way over the faces behind an edge.
#[derive(Clone)]
struct Walk {
    faces: Vec<u32>,
    /// The places of the edges between them, from the rounded one on.
    places: Vec<Vec2>,
    edge: u32,
}

impl Look<'_> {
    /// Looks behind the face on one side, if the ball covers all of it.
    /// `taken` is what another ball takes of that face from its other end.
    fn cover(&self, number: usize, site: &Site, side: usize, radius: f64, taken: f64) -> Option<Cover> {
        if !(0..2).all(|side| site.straight(self.shapes, self.topology, side)) {
            return None;
        }
        let way = if site.outer { radius } else { -radius };
        let reach = reach(site, side, radius)?;
        if self.depth(site, side) - taken > reach - SAME {
            return None;
        }
        let mut walks = vec![Walk { faces: vec![site.faces[side]], places: vec![site.at], edge: site.edge }];
        for _ in 0..DEPTH {
            let mut next = Vec::new();
            for walk in &walks {
                for walk in self.further(site, walk) {
                    if let Some(meet) = self.rests(site, side, way, &walk) {
                        let mut faces = walk.faces;
                        let last = faces.pop()?;
                        let rests = [site.faces[1 - side], last];
                        return Some(Cover { site: number, faces, rests, meet, places: walk.places });
                    }
                    next.push(walk);
                }
            }
            walks = next;
        }
        None
    }

    /// How much of the face on this side the other balls of the step take, along edges that run beside this one.
    fn taken(&self, sites: &[Site], radii: &[f64], number: usize, side: usize) -> f64 {
        let site = &sites[number];
        let beside = |(other, radius): (&Site, &f64)| {
            let own = other.faces.iter().position(|face| *face == site.faces[side])?;
            place(&site.path, &self.topology.edges[other.edge as usize].curve.curve)?;
            (other.edge != site.edge && other.outer == site.outer).then(|| reach(other, own, *radius)).flatten()
        };
        sites.iter().zip(radii).filter_map(beside).fold(0.0, f64::max)
    }

    /// How far a face goes away from its edge.
    fn depth(&self, site: &Site, side: usize) -> f64 {
        let face = &self.topology.faces[site.faces[side] as usize];
        let edges = face.loops.iter().flat_map(|border| &border.edges);
        let mut deep = 0.0;
        for (edge, _) in edges {
            const PARTS: u32 = 32;
            let curve = &self.topology.edges[*edge as usize].curve;
            for part in 0..=PARTS {
                let at = curve.start + (curve.end - curve.start) * f64::from(part) / f64::from(PARTS);
                let (_, q) = site.path.place(curve.curve.point(at));
                deep = f64::max(deep, (q - site.at).dot(site.into[side]));
            }
        }
        deep
    }

    /// The ways that go on over the last face to one more.
    fn further(&self, site: &Site, walk: &Walk) -> Vec<Walk> {
        let last = &self.topology.faces[walk.faces[walk.faces.len() - 1] as usize];
        let mut found = Vec::new();
        for (edge, _) in last.loops.iter().flat_map(|border| &border.edges) {
            let known = &self.topology.edges[*edge as usize];
            let Some(q) = place(&site.path, &known.curve.curve).filter(|_| *edge != walk.edge) else { continue };
            for face in &known.faces {
                if !walk.faces.contains(face) && !site.faces.contains(face) {
                    let mut walk = walk.clone();
                    walk.faces.push(*face);
                    walk.places.push(q);
                    walk.edge = *edge;
                    found.push(walk);
                }
            }
        }
        found
    }

    /// Does the ball rest on the last face of this way, with all before it out of its reach? Then it says where that one
    /// would meet the face on the other side.
    fn rests(&self, site: &Site, side: usize, way: f64, walk: &Walk) -> Option<Vec2> {
        let face = walk.faces[walk.faces.len() - 1];
        let curve = &self.topology.edges[walk.edge as usize].curve;
        let at = (curve.start + curve.end) / 2.0;
        let sight = Sight::new(self.shapes, self.topology, walk.edge, at).ok()?;
        let own = self.topology.edges[walk.edge as usize].faces.iter().position(|other| *other == face)?;
        let angle = site.path.place(curve.curve.point(at)).0;
        let (into, out) = (site.path.across(angle, sight.into[own]), site.path.across(angle, sight.out[own]));
        // Straight across, and the same all along: planes beside a line, planes, cylinders and cones around an axis
        let surface = &self.shapes.surfaces[self.topology.faces[face as usize].surface as usize];
        let straight = match (&site.path, surface) {
            (_, Surface::Plane { .. }) => (out.length() - 1.0).abs() < 1e-9,
            (Path::Circle(_), Surface::Cylinder { .. } | Surface::Cone { .. }) => true,
            _ => false,
        };
        let q = walk.places[walk.places.len() - 1];
        let (other_out, other_into) = (site.out[1 - side], site.into[1 - side]);
        let off = (q - site.at).dot(out);
        let meet = site.at + both([other_out, out], [0.0, off])?;
        let centre = site.at + both([other_out, out], [-way, off - way])?;
        let rests = straight
            && (centre + out * way - q).dot(into) > SAME
            && (centre + other_out * way - site.at).dot(other_into) > SAME;
        let clear = |ends: &[Vec2]| near(centre, ends[0], ends[1]) > way.abs() - SAME;
        (rests && walk.places.windows(2).all(clear)).then_some(meet)
    }
}

/// The distance of a point from a straight piece.
fn near(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let along = b - a;
    let share = ((p - a).dot(along) / along.dot(along)).clamp(0.0, 1.0);
    (a + along * share - p).length()
}
