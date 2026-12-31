// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The checks on the faces and edges of a body.

use super::width::{Rim, near_pairs, one_corner, own_nearness, width};
use super::{FaceWidth, Flaw, Limits, Weak};
use crate::Subject;
use crate::wall::angle;
use geom::{Curve, Surface};
use num::{Result, Vec3};
use std::f64::consts::PI;

/// Places along an edge at which its gap and its angle are read.
const PLACES: usize = 9;
/// Above this dot product of two normals two faces run beside each other: 0.1 degrees.
const BESIDE: f64 = 0.999_998;
/// So many places of a face are looked at, at most, for another face that lies on it.
const SPOTS: f64 = 400.0;
/// Places along a knot line of a spline surface.
const ALONG: usize = 17;
/// The step beside a knot at which the two sides are read, as a part of the range of the knots.
const BESIDE_KNOT: f64 = 1e-9;

impl Subject<'_> {
    /// All edges of the loops of a face, for widths and distances.
    pub(crate) fn rims(&self, face: u32) -> Result<Vec<Rim<'_>>> {
        let ground_face = self.topology.faces.get(face as usize);
        let ground_face = ground_face.ok_or_else(|| num::Error::argument("the body has no such face"))?;
        let mut rims = Vec::new();
        for own in &ground_face.loops {
            for &(number, _) in &own.edges {
                let edge = &self.topology.edges[number as usize];
                rims.push(Rim {
                    edge: number,
                    curve: &edge.curve,
                    length: edge.length,
                    corners: edge.corners,
                    outer: own.outer,
                });
            }
        }
        Ok(rims)
    }

    /// The width of a face, see the module [`crate::weak_spots`]. An `Argument` for a face that is not there.
    pub fn face_width(&self, face: u32) -> Result<FaceWidth> {
        let rims = self.rims(face)?;
        Ok(width(self.topology.faces[face as usize].area, &rims))
    }

    pub(crate) fn weak_faces(&self, limits: &Limits, weak: &mut Vec<Weak>) -> Result<()> {
        self.weak_edges(limits, weak)?;
        self.weak_widths(limits, weak)?;
        self.weak_kinks(limits, weak)?;
        self.weak_together(limits, weak)
    }

    fn weak_edges(&self, limits: &Limits, weak: &mut Vec<Weak>) -> Result<()> {
        for (number, edge) in (0..).zip(&self.topology.edges) {
            let at = |part: f64| edge.curve.start + (edge.curve.end - edge.curve.start) * part;
            let middle = edge.curve.curve.point(at(0.5));
            let mut add = |flaw, value, limit, point| {
                let mut one = Weak::at(flaw, value, limit, point);
                one.faces = edge.faces.clone();
                one.edges = vec![number];
                weak.push(one);
            };
            if edge.length < limits.shortest {
                add(Flaw::ShortEdge, edge.length, limits.shortest, middle);
            }
            if let Some([a, b]) = edge.corners {
                for (corner, end) in [(a, edge.curve.start_point()), (b, edge.curve.end_point())] {
                    let far = (self.topology.corners[corner as usize] - end).length();
                    if far > limits.gap {
                        add(Flaw::CornerGap, far, limits.gap, end);
                    }
                }
            }
            let (mut gap, mut gap_at, mut fold, mut fold_at) = (0.0, middle, 0.0, middle);
            for i in 0..PLACES {
                let t = at((i as f64 + 0.5) / PLACES as f64);
                let point = edge.curve.curve.point(t);
                let (far, kink) = if edge.faces.len() == 2 {
                    // At a tip a face has no direction: the next place tells.
                    let Ok(border) = self.border(number, t) else { continue };
                    (border.gap, border.kink)
                } else {
                    let ground = self.ground(edge.faces[0])?;
                    let foot = ground.nearest(point);
                    ((ground.surface.point(foot.u, foot.v) - point).length(), 0.0)
                };
                if far > gap {
                    (gap, gap_at) = (far, point);
                }
                if kink > fold {
                    (fold, fold_at) = (kink, point);
                }
            }
            if gap > limits.gap {
                add(Flaw::Gap, gap, limits.gap, gap_at);
            }
            if fold > PI - limits.knife {
                add(Flaw::Knife, PI - fold, limits.knife, fold_at);
            }
            let kink = curve_kink(&edge.curve);
            if let Some((bend, place)) = kink.filter(|k| k.0 > limits.kink) {
                add(Flaw::Kink, bend, limits.kink, place);
            }
            if let Some((far, place)) = own_nearness(&edge.curve, limits.near) {
                add(Flaw::NearItself, far, limits.near, place);
            }
        }
        Ok(())
    }

    fn weak_widths(&self, limits: &Limits, weak: &mut Vec<Weak>) -> Result<()> {
        let short: Vec<[u32; 2]> = self
            .topology
            .edges
            .iter()
            .filter(|edge| edge.length < limits.near)
            .filter_map(|edge| edge.corners)
            .collect();
        let corner = one_corner(self.topology.corners.len(), &short);
        for (number, face) in (0..).zip(&self.topology.faces) {
            let rims = self.rims(number)?;
            let size = width(face.area, &rims);
            let mut add = |flaw, value, limit, edges: Vec<u32>, point| {
                let mut one = Weak::at(flaw, value, limit, point);
                one.faces = vec![number];
                one.edges = edges;
                weak.push(one);
            };
            let point = self.on_face(number).unwrap_or(face.centre);
            if size.width < limits.narrowest {
                add(Flaw::NarrowFace, size.width, limits.narrowest, Vec::new(), point);
            }
            if size.slender > limits.slender {
                add(Flaw::Sliver, size.slender, limits.slender, Vec::new(), point);
            }
            // A face that is narrow all over says so already.
            if size.width >= limits.narrowest {
                for (a, b, far, place) in near_pairs(&rims, &corner, limits.near) {
                    add(Flaw::NearItself, far, limits.near, vec![a, b], place);
                }
            }
        }
        Ok(())
    }

    /// A point on a face: that of its middle triangle, laid onto the surface.
    pub(crate) fn on_face(&self, face: u32) -> Option<Vec3> {
        let own = &self.topology.faces.get(face as usize)?.triangles;
        let triangle = self.body.mesh.triangles[*own.get(own.len() / 2)? as usize];
        let [a, b, c] = triangle.map(|i| self.body.mesh.points[i as usize]);
        let ground = &self.grounds[face as usize];
        let foot = ground.place((a + b + c) / 3.0);
        Some(ground.surface.point(foot.u, foot.v))
    }

    /// Kinks inside the spline surfaces of the faces, along knots that are there as often as the degree.
    fn weak_kinks(&self, limits: &Limits, weak: &mut Vec<Weak>) -> Result<()> {
        for (number, face) in (0..).zip(&self.topology.faces) {
            let Some(Surface::Spline(spline)) = self.shapes.surfaces.get(face.surface as usize) else { continue };
            let kinks = surface_kinks(spline, |p| self.holds_place(number, p))?;
            for (bend, place) in kinks.into_iter().filter(|k| k.0 > limits.kink) {
                let mut one = Weak::at(Flaw::Kink, bend, limits.kink, place);
                one.faces = vec![number];
                weak.push(one);
            }
        }
        Ok(())
    }

    /// Faces that lie on each other: places on one face that another face comes nearer to than the limit, running the
    /// same way or against it. Faces that share an edge count only where they face against each other, away from that
    /// edge.
    fn weak_together(&self, limits: &Limits, weak: &mut Vec<Weak>) -> Result<()> {
        if self.topology.faces.len() < 2 {
            return Ok(());
        }
        let mut shared: std::collections::BTreeMap<[u32; 2], Vec<u32>> = Default::default();
        for (number, edge) in (0..).zip(&self.topology.edges) {
            if let [a, b] = edge.faces[..] {
                shared.entry([a.min(b), a.max(b)]).or_default().push(number);
            }
        }
        // For each pair of faces the place where they were seen nearest, then searched for around it.
        let mut seen: std::collections::BTreeMap<[u32; 2], (f64, u32, Vec3, f64)> = Default::default();
        for (number, face) in (0..).zip(&self.topology.faces) {
            let spacing = (face.area / SPOTS).sqrt().max(limits.coincide);
            for spot in self.spots(spacing, Some(&[number]))? {
                let near = self.boxes.near(spot.point, spacing + limits.coincide + FACETS);
                let mut others: Vec<u32> = near.iter().map(|&t| self.owner[t as usize]).collect();
                others.sort_unstable();
                others.dedup();
                for other in others.into_iter().filter(|&other| other != number) {
                    let pair = [number.min(other), number.max(other)];
                    let Some((far, there, along)) = self.over_to(spot.point, spot.normal, other) else { continue };
                    let shared_away = shared.contains_key(&pair) && along > 0.0;
                    if along.abs() < 0.9 || shared_away || !self.holds_place(other, there)? {
                        continue;
                    }
                    if seen.get(&pair).is_none_or(|best| far < best.0) {
                        seen.insert(pair, (far, number, spot.point, spacing));
                    }
                }
            }
        }
        for (pair, (_, from, start, spacing)) in seen {
            let other = if pair[0] == from { pair[1] } else { pair[0] };
            let edges = shared.get(&pair).map_or(&[][..], Vec::as_slice);
            // Places near the shared edge do not count: there neighbours touch by right.
            let clear = |p: Vec3| {
                edges.iter().all(|&edge| {
                    let curve = &self.topology.edges[edge as usize].curve;
                    (curve.curve.point(curve.nearest(p)) - p).length() > 2.0 * limits.coincide
                })
            };
            let Some((far, place)) = self.closest(from, other, start, spacing, &clear)? else { continue };
            if far <= limits.coincide {
                let mut one = Weak::at(Flaw::FacesTogether, far, limits.coincide, place);
                one.faces = pair.to_vec();
                weak.push(one);
            }
        }
        Ok(())
    }

    /// From a point to the surface of a face: the distance, the place there, and the dot product of the two normals.
    fn over_to(&self, p: Vec3, normal: Vec3, face: u32) -> Option<(f64, Vec3, f64)> {
        let ground = &self.grounds[face as usize];
        let foot = ground.nearest(p);
        let point = ground.surface.point(foot.u, foot.v);
        let out = ground.out(foot.u, foot.v)?;
        Some(((point - p).length(), point, out.dot(normal)))
    }

    /// The place of face `from`, near `start`, that is closest to face `to` where both run beside each other: a search
    /// with steps along the surface that halve when no neighbour is better. `None` where no such place lies on both.
    fn closest(
        &self,
        from: u32,
        to: u32,
        start: Vec3,
        step: f64,
        clear: &dyn Fn(Vec3) -> bool,
    ) -> Result<Option<(f64, Vec3)>> {
        let ground = &self.grounds[from as usize];
        let at = |p: Vec3| -> Result<Option<(f64, Vec3, f64)>> {
            let foot = ground.nearest(p);
            let point = ground.surface.point(foot.u, foot.v);
            let Some(normal) = ground.out(foot.u, foot.v) else { return Ok(None) };
            let Some((far, there, along)) = self.over_to(point, normal, to) else { return Ok(None) };
            if !clear(point) || !self.holds_place(from, point)? || !self.holds_place(to, there)? {
                return Ok(None);
            }
            Ok(Some((far, point, along.abs())))
        };
        let Some((mut far, mut place, mut along)) = at(start)? else { return Ok(None) };
        let mut step = step;
        for _ in 0..200 {
            if step < 1e-4 {
                break;
            }
            let foot = ground.nearest(place);
            let Some(normal) = ground.out(foot.u, foot.v) else { break };
            let Some(one) = normal.cross(if normal.x.abs() < 0.9 { Vec3::X } else { Vec3::Y }).unit() else { break };
            let two = normal.cross(one);
            let mut better = None;
            for way in [one, -one, two, -two, one + two, -one - two, one - two, two - one] {
                if let Some(next) = at(place + way * step)?
                    && next.0 < better.map_or(far, |b: (f64, Vec3, f64)| b.0) - 1e-12
                {
                    better = Some(next);
                }
            }
            match better {
                Some(next) => (far, place, along) = next,
                None => step /= 2.0,
            }
        }
        Ok((along >= BESIDE).then_some((far, place)))
    }
}

/// The facets lie this close to their surface, in millimetres.
const FACETS: f64 = 0.003;

/// The places between the first and last knot where a spline of this degree is only joined, without a common direction.
pub(crate) fn joints(knots: &[f64], degree: usize) -> (Vec<f64>, [f64; 2]) {
    let last = knots.len().saturating_sub(degree + 1);
    let range = [knots.get(degree).copied().unwrap_or(0.0), knots.get(last).copied().unwrap_or(0.0)];
    let mut found = Vec::new();
    let mut times = 0;
    for (i, &knot) in knots.iter().enumerate() {
        times = if i > 0 && knot == knots[i - 1] { times + 1 } else { 1 };
        if times == degree && knot > range[0] && knot < range[1] {
            found.push(knot);
        }
    }
    (found, range)
}

/// The largest kink inside a piece of a spline curve, and where.
pub(crate) fn curve_kink(segment: &geom::Segment) -> Option<(f64, Vec3)> {
    let Curve::Spline(spline) = &segment.curve else { return None };
    let (found, range) = joints(&spline.knots, spline.degree);
    let step = BESIDE_KNOT * (range[1] - range[0]);
    let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
    let inside = found.into_iter().filter(|&t| t > low + step && t < high - step);
    let kinks = inside.filter_map(|t| {
        let (a, b) = (segment.curve.tangent(t - step)?, segment.curve.tangent(t + step)?);
        Some((angle(a, b), segment.curve.point(t)))
    });
    kinks.max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The largest kink along each knot line of a surface, at places that `is_on` takes.
pub(crate) fn surface_kinks(
    spline: &geom::SplineSurface,
    is_on: impl Fn(Vec3) -> Result<bool>,
) -> Result<Vec<(f64, Vec3)>> {
    let surface = |u: f64, v: f64| spline.point_and_normal(u, v);
    let (knots_u, range_u) = joints(&spline.knots_u, spline.degree_u);
    let (knots_v, range_v) = joints(&spline.knots_v, spline.degree_v);
    let mut found = Vec::new();
    for (lines, across, along, is_u) in [(knots_u, range_u, range_v, true), (knots_v, range_v, range_u, false)] {
        let step = BESIDE_KNOT * (across[1] - across[0]);
        for knot in lines {
            let mut worst: Option<(f64, Vec3)> = None;
            for i in 0..ALONG {
                let other = along[0] + (along[1] - along[0]) * (i as f64 + 0.5) / ALONG as f64;
                let at = |t: f64| if is_u { surface(t, other) } else { surface(other, t) };
                let ((p, a), (_, b)) = (at(knot - step), at(knot + step));
                let (Some(a), Some(b)) = (a, b) else { continue };
                let bend = angle(a, b);
                if worst.is_none_or(|w| bend > w.0) && is_on(p)? {
                    worst = Some((bend, p));
                }
            }
            found.extend(worst);
        }
    }
    Ok(found)
}
