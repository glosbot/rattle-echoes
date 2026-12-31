// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a ball touches two groups of faces, and what lies between these places on the skin of the body.

use super::on_face;
use body::{Body, Shapes, Topology};
use geom::Surface;
use num::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// A ball at rest on a face of each group.
#[derive(Clone, Copy, Debug)]
pub(super) struct Contact {
    /// Where it touches the first and the second group.
    pub at: [Vec3; 2],
    /// Where the planes that touch the ball there meet, in the plane through both places and the centre.
    pub tip: Vec3,
    /// The triangle of the first group, and the place in it from which the way over the skin begins.
    from: (u32, Vec3),
    /// Square to the plane of the way.
    across: Vec3,
}

/// The skin of a body, to look along it.
pub(super) struct Skin<'a> {
    body: &'a Body,
    topology: &'a Topology,
    /// The face of each triangle.
    owner: Vec<u32>,
    /// For each side of a triangle, walked as it walks it, that triangle.
    sides: BTreeMap<(u32, u32), u32>,
}

/// The surface of a face, with its outside.
fn look(surface: &Surface, reversed: bool, p: Vec3) -> Option<(f64, Vec3)> {
    let foot = surface.nearest(p);
    let normal = surface.normal(foot.u, foot.v)?;
    Some(if reversed { (-foot.distance, -normal) } else { (foot.distance, normal) })
}

/// So often a side of a triangle is halved to find a contact in it.
const HALVES: usize = 6;

/// A part of a way at whose ends a distance has different signs. Where both ends of the way have the same sign, the middle
/// can have the other one, as on the long triangles of a flat disc whose corners all lie on its rim. `length` is that of
/// the whole way: where the distance is large beside it, no change can lie between.
fn change(
    off: &dyn Fn(f64) -> Option<f64>,
    length: f64,
    [one, two]: [(f64, f64); 2],
    halves: usize,
) -> Option<[f64; 2]> {
    if (one.1 < 0.0) != (two.1 < 0.0) {
        return Some([one.0, two.0]);
    }
    // The ball goes as far as its place, and farther where the first face bends towards it
    if halves == 0 || one.1.abs() + two.1.abs() > 4.0 * length * (two.0 - one.0) {
        return None;
    }
    let share = (one.0 + two.0) * 0.5;
    let middle = (share, off(share)?);
    change(off, length, [one, middle], halves - 1).or_else(|| change(off, length, [middle, two], halves - 1))
}

impl<'a> Skin<'a> {
    pub fn new(body: &'a Body, topology: &'a Topology) -> Skin<'a> {
        let mut owner = vec![0; body.mesh.triangles.len()];
        for (number, face) in (0..).zip(&topology.faces) {
            for t in &face.triangles {
                if let Some(own) = owner.get_mut(*t as usize) {
                    *own = number;
                }
            }
        }
        let mut sides = BTreeMap::new();
        for (t, corners) in (0..).zip(&body.mesh.triangles) {
            for k in 0..3 {
                sides.insert((corners[k], corners[(k + 1) % 3]), t);
            }
        }
        Skin { body, topology, owner, sides }
    }

    /// Every place where a ball of this radius rests on a face of `one` along a side of its triangles, and on a face of
    /// `other` as well. `side` is -1 for a ball inside of the body and 1 for one outside.
    pub fn contacts(&self, shapes: &Shapes, [one, other]: [&[u32]; 2], radius: f64, side: f64) -> Vec<Contact> {
        let points = &self.body.mesh.points;
        let mut found = Vec::new();
        for (f1, f2) in one.iter().flat_map(|a| other.iter().map(move |b| (*a, *b))) {
            let [a, b] = [f1, f2].map(|face| &self.topology.faces[face as usize]);
            let [Some(first), Some(second)] = [a, b].map(|face| shapes.surfaces.get(face.surface as usize)) else {
                continue;
            };
            // The ball that touches the first face beside a place, and how far it is from touching the second one
            let ball = |p: Vec3| -> Option<(Vec3, Vec3, f64)> {
                let (off, normal) = look(first, a.reversed, p)?;
                let touch = p - normal * off;
                let centre = touch + normal * (side * radius);
                let (distance, _) = look(second, b.reversed, centre)?;
                Some((touch, centre, distance - side * radius))
            };
            let mut known: BTreeMap<u32, Option<f64>> = BTreeMap::new();
            for t in &a.triangles {
                let corners = self.body.mesh.triangles[*t as usize];
                let off =
                    corners.map(|i| *known.entry(i).or_insert_with(|| ball(points[i as usize]).map(|(_, _, off)| off)));
                for k in 0..3 {
                    let ends = [corners[k], corners[(k + 1) % 3]];
                    let (Some(from), Some(to)) = (off[k], off[(k + 1) % 3]) else { continue };
                    let [p, q] = ends.map(|i| points[i as usize]);
                    let off = |share: f64| ball(p + (q - p) * share).map(|(_, _, off)| off);
                    let Some([mut low, mut high]) = change(&off, (q - p).length(), [(0.0, from), (1.0, to)], HALVES)
                    else {
                        continue;
                    };
                    let below = off(low).is_some_and(|off| off < 0.0);
                    for _ in 0..60 {
                        let middle = (low + high) * 0.5;
                        match ball(p + (q - p) * middle) {
                            Some((_, _, off)) if (off < 0.0) == below => low = middle,
                            _ => high = middle,
                        }
                    }
                    let on = p + (q - p) * low;
                    let Some((touch, centre, off)) = ball(on) else { continue };
                    let Some((distance, normal)) = look(second, b.reversed, centre) else { continue };
                    let foot = centre - normal * distance;
                    // Where a surface turns over, the sign changes without a contact
                    if off.abs() > 1e-6 || !on_face(self.body, self.topology, f2, foot) {
                        continue;
                    }
                    let [n1, n2] = [(touch - centre) * (1.0 / radius), (foot - centre) * (1.0 / radius)];
                    let Some(across) = n1.cross(n2).unit() else { continue };
                    let Some(half) = (n1 + n2).unit() else { continue };
                    let tip = centre + half * (radius / half.dot(n1).max(1e-6));
                    found.push(Contact { at: [touch, foot], tip, from: (*t, on), across });
                }
            }
        }
        found
    }

    /// The faces on the way over the skin from the first place to the second group, in the plane through the ball. `None`
    /// where the way does not stay between the ball and the corner that it would roll in: then something else begins there,
    /// such as a hole.
    pub fn between(&self, contact: &Contact, one: &[u32], other: &[u32]) -> Option<BTreeSet<u32>> {
        let points = &self.body.mesh.points;
        let (mut t, on) = contact.from;
        let above = |i: u32| (points[i as usize] - on).dot(contact.across) >= 0.0;
        let middle = (contact.at[0] + contact.at[1]) * 0.5;
        let room = 1.1 * (contact.at[0] - contact.tip).length().max((contact.at[1] - middle).length()) + 0.01;
        // The two sides of a triangle that the plane crosses, and where
        let crossed = |t: u32| {
            let corners = self.body.mesh.triangles[t as usize];
            let mut all = Vec::with_capacity(2);
            for k in 0..3 {
                let ends = [corners[k], corners[(k + 1) % 3]];
                if above(ends[0]) != above(ends[1]) {
                    let [p, q] = ends.map(|i| points[i as usize]);
                    let [a, b] = [p, q].map(|p| (p - on).dot(contact.across));
                    all.push((ends, p + (q - p) * (a / (a - b))));
                }
            }
            all
        };
        let way = contact.at[1] - contact.at[0];
        let mut out = crossed(t).into_iter().max_by(|a, b| a.1.dot(way).total_cmp(&b.1.dot(way)))?;
        let mut found = BTreeSet::new();
        for _ in 0..self.owner.len() {
            t = *self.sides.get(&(out.0[1], out.0[0]))?;
            let face = self.owner[t as usize];
            if other.contains(&face) {
                return Some(found);
            }
            if one.contains(&face) {
                found.clear();
            } else {
                found.insert(face);
            }
            let came = [out.0[1], out.0[0]];
            out = crossed(t).into_iter().find(|side| side.0 != came)?;
            if !one.contains(&face) && (out.1 - middle).length() > room {
                return None;
            }
        }
        None
    }
}
