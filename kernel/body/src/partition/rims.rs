// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact curves at the ends of surface bodies.
//!
//! A free border lies on one surface only, so nobody can compute it from the body: it is stored in `Shapes` with that
//! surface twice. It is an edge that the face had before, an edge of another body that stands on the face, or the curve in
//! which another face crosses it.

use super::Partition;
use crate::{Border, Shapes, topology};
use geom::{Curve, Segment, Spline};
use num::{Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// How far a point between facets may lie from the curve that it stands for: the facets are up to 0.002 mm beside their
/// surface, and the curve up to 0.001 mm beside its own points.
pub(super) const ALONG: f64 = 0.004;
/// Points this near to a line show it well enough.
const EXACT: f64 = 1e-8;

/// A curve that is asked many times whether points lie on it.
pub(super) struct Course<'a> {
    curve: &'a Segment,
    /// The pieces of a spline from knot to knot that belong to the segment, each with its box.
    pieces: Vec<Piece>,
}

struct Piece {
    spline: Spline,
    from: f64,
    to: f64,
    low: Vec3,
    high: Vec3,
}

impl<'a> Course<'a> {
    pub fn new(curve: &'a Segment) -> Course<'a> {
        let mut pieces = Vec::new();
        if let Curve::Spline(spline) = &curve.curve {
            let (degree, knots) = (spline.degree, &spline.knots);
            let (start, end) = (curve.start.min(curve.end), curve.start.max(curve.end));
            for s in degree..spline.points.len() {
                let (from, to) = (knots[s].max(start), knots[s + 1].min(end));
                if knots[s] >= knots[s + 1] || from >= to {
                    continue;
                }
                // The points that pull this piece are the corners of a hull around it
                let points = spline.points[s - degree..=s].to_vec();
                let weights =
                    if spline.weights.is_empty() { Vec::new() } else { spline.weights[s - degree..=s].to_vec() };
                let first = points[0];
                let least = |a: Vec3, b: Vec3| Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
                let low = points.iter().fold(first, |low, &p| least(low, p));
                let high = -points.iter().fold(-first, |low, &p| least(low, -p));
                let knots = knots[s - degree..=s + degree + 1].to_vec();
                pieces.push(Piece { spline: Spline { degree, knots, points, weights }, from, to, low, high });
            }
        }
        Course { curve, pieces }
    }

    /// The distance of a point where it is at most `ALONG`. A point farther away gives any larger number.
    fn off(&self, p: Vec3) -> f64 {
        if self.pieces.is_empty() {
            return (self.curve.curve.point(self.curve.nearest(p)) - p).length();
        }
        let near = |low: f64, high: f64, p: f64| p >= low - ALONG && p <= high + ALONG;
        let near = |piece: &&Piece| {
            let (low, high) = (piece.low, piece.high);
            near(low.x, high.x, p.x) && near(low.y, high.y, p.y) && near(low.z, high.z, p.z)
        };
        let distance =
            |piece: &Piece| (piece.spline.point(piece.spline.nearest_between(p, piece.from, piece.to)) - p).length();
        self.pieces.iter().filter(near).map(distance).fold(f64::INFINITY, f64::min)
    }

    /// How far the farther end of a line lies from the curve, right up to `ALONG`.
    pub fn beside(&self, ends: [Vec3; 2]) -> f64 {
        ends.into_iter().map(|p| self.off(p)).fold(0.0, f64::max)
    }
}

impl Partition {
    /// Stores the free borders of surface bodies made of the triangles `chosen`, each with the number of its surface.
    pub(super) fn store_rims(&self, shapes: &mut Shapes, chosen: &BTreeMap<u32, u32>) -> Result<()> {
        let mut sides: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
        for &t in chosen.keys() {
            let [a, b, c] = self.net.triangles[t as usize];
            [[a, b], [b, c], [c, a]]
                .iter()
                .for_each(|s| sides.entry([s[0].min(s[1]), s[0].max(s[1])]).or_default().push(t));
        }
        let mut lines: BTreeMap<u32, BTreeSet<[u32; 2]>> = BTreeMap::new();
        for (ends, triangles) in sides.iter().filter(|(_, triangles)| triangles.len() != 2) {
            triangles.iter().for_each(|t| {
                lines.entry(chosen[t]).or_default().insert(*ends);
            });
        }
        if lines.is_empty() {
            return Ok(());
        }
        let mut known: Vec<Segment> = Vec::new();
        for body in self.bodies.iter().filter(|body| !body.mesh.triangles.is_empty()) {
            known.extend(topology(shapes, body)?.edges.into_iter().map(|edge| edge.curve));
        }
        let courses: Vec<Course> = known.iter().map(Course::new).collect();
        let mut stored = Vec::new();
        for (surface, lines) in lines {
            let place = |line: [u32; 2]| line.map(|i| self.net.pool.at(i));
            let mut left: BTreeSet<[u32; 2]> = BTreeSet::new();
            let mut used: BTreeSet<usize> = BTreeSet::new();
            for &line in &lines {
                let far = courses.iter().enumerate().map(|(i, curve)| (i, curve.beside(place(line))));
                match far.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|best| best.1 <= ALONG) {
                    Some((i, off)) if off > EXACT || !matches!(known[i].curve, Curve::Line { .. }) => {
                        used.insert(i);
                    }
                    Some(_) => {}
                    None => {
                        left.insert(line);
                    }
                }
            }
            let mut curves: Vec<Segment> = used.into_iter().map(|i| known[i].clone()).collect();
            if !left.is_empty() {
                let own = chosen.iter().filter(|own| *own.1 == surface);
                let mut tags = own.flat_map(|(&t, _)| &self.net.lists[self.net.tags[t as usize] as usize]);
                let same = |s: u32| s == surface || shapes.surfaces[s as usize] == shapes.surfaces[surface as usize];
                let body = tags.find(|tag| same(tag.surface)).map_or(0, |tag| tag.thing);
                let points = left.iter().flatten().copied().collect();
                curves.extend(self.crossing(shapes, &points, (body, surface), &|t| chosen.get(&t) == Some(&surface))?);
            }
            stored.extend(curves.into_iter().map(|curve| Border { surfaces: [surface; 2], curve }));
        }
        stored.retain(|border| !shapes.borders.contains(border));
        shapes.borders.extend(stored);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// The pieces near a point give the same distance as the search over the whole curve, for all of it and for a part.
    #[test]
    fn pieces_near_a_point_tell_the_distance() {
        let points: Vec<Vec3> = (0..12)
            .map(|i| {
                let t = f64::from(i);
                Vec3::new(3.0 * t.cos(), 3.0 * t.sin(), 0.7 * t)
            })
            .collect();
        let knots = [0.0; 3].into_iter().chain((0..=9).map(f64::from)).chain([9.0; 3]).collect();
        for weights in [Vec::new(), (0..12).map(|i| 1.0 + 0.3 * f64::from(i % 3)).collect()] {
            let spline = Spline { degree: 3, knots: Vec::clone(&knots), points: points.clone(), weights };
            for (start, end) in [(0.0, 9.0), (1.3, 7.6), (7.6, 1.3)] {
                let curve = Segment { curve: Curve::Spline(Arc::new(spline.clone())), start, end };
                let course = Course::new(&curve);
                for i in 0..200 {
                    let t = 9.0 * f64::from(i) / 199.0;
                    let aside = Vec3::new(1.0, -2.0, 0.5) * (0.002 * f64::from(i % 3));
                    let p = spline.point(t) + aside;
                    let wanted = (curve.curve.point(curve.nearest(p)) - p).length();
                    let found = course.off(p);
                    if wanted <= ALONG {
                        assert!((found - wanted).abs() < 1e-9, "{found} for {wanted} at {t}");
                    } else {
                        assert!(found > ALONG, "{found} for {wanted} at {t}");
                    }
                }
            }
        }
    }
}
