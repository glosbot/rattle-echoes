// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The skin of a body cut into pieces along lines of one value, so that a picture can give each piece a colour.

use crate::{Spot, Subject};
use body::{Body, Mesh};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// The skin of a body, sorted by a value.
#[derive(Clone, Debug, PartialEq)]
pub struct Bands {
    /// One surface body more than there are limits: below the first limit, between each two, from the last one on. One in
    /// which nothing lies is empty.
    pub bodies: Vec<Body>,
    /// What has no value. Often empty.
    pub without: Body,
}

/// Triangles are divided at the most this often: each time their sides become half as long.
const ROUNDS: usize = 14;
/// More triangles than this are refused.
const MOST: usize = 4_000_000;
/// A line that comes this close to a corner of a triangle, as a part of its side, goes through the corner.
const CORNER: f64 = 1e-6;

/// The triangles of one face, while they are cut.
struct Net {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

impl Subject<'_> {
    /// Cuts the skin along the lines on which `value` has one of the `limits`, which rise. The value is read in the
    /// corners of triangles with sides up to `spacing` millimetres, on finer facets only near a line, and goes straight between them, so a line lies the
    /// closer to its true place the smaller the spacing is. The pieces lie on the exact surfaces, as close as the facets of
    /// the body do. Where the value jumps over several limits, the
    /// bands between lie in a strip as wide as the spacing; for kinds that have no order there is [`Subject::sorted`].
    ///
    /// It is made for pictures and for areas; what counts as a number comes from [`Subject::map`]. An `Argument` for limits that do not rise
    /// and for a spacing that is not above 0, a `Limit` for more than four million triangles.
    pub fn bands(&self, spacing: f64, limits: &[f64], value: impl Fn(&Spot) -> Result<Option<f64>>) -> Result<Bands> {
        if !(spacing > 0.0) {
            return Err(Error::argument("the distance between two places must be above 0"));
        }
        if limits.iter().any(|limit| !limit.is_finite()) || limits.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(Error::argument("the limits between bands must rise"));
        }
        let empty = || Body { mesh: Mesh::default(), solid: false };
        let mut bands = Bands { bodies: vec![empty(); limits.len() + 1], without: empty() };
        let mut count = 0;
        for (face, own) in (0..).zip(&self.topology.faces) {
            let mut net = self.net(face, spacing, &mut count)?;
            // In a tip there is no direction, and mostly no value.
            let read = |p: Vec3| self.spot(face, p).map_or(Ok(None), |spot| value(&spot));
            let band = |value: &Option<f64>| value.map(|value| limits.iter().filter(|&&limit| value >= limit).count());
            let values = sparsely(&net.points, [spacing, 0.0], read, band)?;
            let triangles = std::mem::take(&mut net.triangles);
            let (known, unknown): (Vec<[u32; 3]>, Vec<[u32; 3]>) =
                triangles.into_iter().partition(|corners| corners.iter().all(|&i| values[i as usize].is_some()));
            let mut values: Vec<f64> = values.into_iter().map(|value| value.unwrap_or(0.0)).collect();
            put(&mut bands.without.mesh, &net.points, &unknown, own.surface);
            let mut rest = known;
            for (band, &limit) in limits.iter().enumerate() {
                let (below, above) = self.divided(face, &mut net.points, &mut values, &rest, limit);
                put(&mut bands.bodies[band].mesh, &net.points, &below, own.surface);
                rest = above;
            }
            put(&mut bands.bodies[limits.len()].mesh, &net.points, &rest, own.surface);
        }
        Ok(bands)
    }

    /// Sorts the skin into `count` kinds: one surface body for each. `kind` gives the number of the kind from 0 on for the
    /// middle of each triangle, after all triangles are cut until their sides are at most `spacing` millimetres long; so
    /// a border inside of a face is a zigzag, at most as wide as that. Where the facets are finer, not every one is asked: what is
    /// smaller than the spacing can be missed. An `Argument` for a kind that is not below `count` and for a
    /// spacing that is not above 0, a `Limit` for more than four million triangles.
    pub fn sorted(&self, spacing: f64, count: usize, kind: impl Fn(&Spot) -> Result<usize>) -> Result<Vec<Body>> {
        if !(spacing > 0.0) {
            return Err(Error::argument("the distance between two places must be above 0"));
        }
        let mut bodies = vec![Body { mesh: Mesh::default(), solid: false }; count];
        let mut triangles = 0;
        for (face, own) in (0..).zip(&self.topology.faces) {
            let net = self.net(face, spacing, &mut triangles)?;
            let mut kinds = vec![Vec::new(); count];
            let middle = |corners: &[u32; 3]| {
                let [a, b, c] = corners.map(|i| net.points[i as usize]);
                (a + b + c) / 3.0
            };
            let middles: Vec<Vec3> = net.triangles.iter().map(middle).collect();
            let found = sparsely(&middles, [spacing, FINE * spacing], |p| kind(&self.spot(face, p)?), |kind| *kind)?;
            for (corners, kind) in net.triangles.iter().zip(found) {
                let own = kinds.get_mut(kind).ok_or_else(|| Error::argument("there is no such kind"))?;
                own.push(*corners);
            }
            for (body, triangles) in bodies.iter_mut().zip(&kinds) {
                put(&mut body.mesh, &net.points, triangles, own.surface);
            }
        }
        Ok(bodies)
    }

    /// The triangles of a face with sides up to `spacing`, without gaps between them.
    fn net(&self, face: u32, spacing: f64, count: &mut usize) -> Result<Net> {
        let mesh = &self.body.mesh;
        let mut numbers = BTreeMap::new();
        let mut net = Net { points: Vec::new(), triangles: Vec::new() };
        for &t in &self.topology.faces[face as usize].triangles {
            net.triangles.push(mesh.triangles[t as usize].map(|i| {
                *numbers.entry(i).or_insert_with(|| {
                    net.points.push(mesh.points[i as usize]);
                    net.points.len() as u32 - 1
                })
            }));
        }
        let ground = self.ground(face)?;
        for _ in 0..ROUNDS {
            let mut middles: BTreeMap<(u32, u32), u32> = BTreeMap::new();
            let mut next = Vec::with_capacity(net.triangles.len());
            for corners in &net.triangles {
                let middle = [0, 1, 2].map(|k| {
                    let (a, b) = (corners[k], corners[(k + 1) % 3]);
                    let (p, q) = (net.points[a as usize], net.points[b as usize]);
                    if (p - q).length() <= spacing {
                        return None;
                    }
                    Some(*middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let foot = ground.place((p + q) / 2.0);
                        net.points.push(ground.surface.point(foot.u, foot.v));
                        net.points.len() as u32 - 1
                    }))
                });
                cut(*corners, middle, &mut next);
            }
            let is_done = middles.is_empty();
            net.triangles = next;
            if *count + net.triangles.len() > MOST {
                return Err(Error::limit("the bands of a body need too many triangles, a larger distance is needed"));
            }
            if is_done {
                break;
            }
        }
        *count += net.triangles.len();
        Ok(net)
    }

    /// The parts of triangles in which the value lies below a limit, and the others.
    fn divided(
        &self,
        face: u32,
        points: &mut Vec<Vec3>,
        values: &mut Vec<f64>,
        triangles: &[[u32; 3]],
        limit: f64,
    ) -> (Vec<[u32; 3]>, Vec<[u32; 3]>) {
        let ground = &self.grounds[face as usize];
        let (mut below, mut above) = (Vec::new(), Vec::new());
        let mut cuts: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for corners in triangles {
            let is_low = corners.map(|i| values[i as usize] < limit);
            let low = is_low.iter().filter(|&&is_low| is_low).count();
            if low == 0 || low == 3 {
                if low == 3 { &mut below } else { &mut above }.push(*corners);
                continue;
            }
            // The corner that lies alone on its side comes first.
            let alone = (0..3).find(|&k| is_low[k] == (low == 1)).unwrap_or(0);
            let [a, b, c] = [0, 1, 2].map(|k| corners[(alone + k) % 3]);
            let mut on = |i: u32, j: u32| {
                *cuts.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    let (i, j) = (i.min(j), i.max(j));
                    let (one, two) = (values[i as usize], values[j as usize]);
                    let part = (limit - one) / (two - one);
                    if part < CORNER {
                        return i;
                    }
                    if part > 1.0 - CORNER {
                        return j;
                    }
                    let foot = ground.place(points[i as usize] * (1.0 - part) + points[j as usize] * part);
                    points.push(ground.surface.point(foot.u, foot.v));
                    values.push(limit);
                    points.len() as u32 - 1
                })
            };
            let (ab, ca) = (on(a, b), on(c, a));
            let (tip, rest) = if low == 1 { (&mut below, &mut above) } else { (&mut above, &mut below) };
            tip.push([a, ab, ca]);
            rest.extend([[ab, b, c], [ab, c, ca]]);
        }
        for list in [&mut below, &mut above] {
            list.retain(|[a, b, c]| a != b && b != c && c != a);
        }
        (below, above)
    }
}

/// Where two kinds meet, `sorted` tells places apart that lie this part of its spacing from each other.
const FINE: f64 = 0.0625;

/// Reads a value in many places of one face, but not in all of them, as the facets of a round face lie much closer
/// together than `spacing`: first in one place of each cell as wide as that. Where the cells all around a place have the
/// same kind of value, it has that of its own cell. For the others the cells are halved, until each place is read or the
/// cells are no wider than `least`.
fn sparsely<V: Copy, K: PartialEq>(
    places: &[Vec3],
    [spacing, least]: [f64; 2],
    read: impl Fn(Vec3) -> Result<V>,
    kind: impl Fn(&V) -> K,
) -> Result<Vec<V>> {
    let mut values: Vec<Option<V>> = vec![None; places.len()];
    let mut open: Vec<usize> = (0..places.len()).collect();
    let mut wide = spacing;
    while !open.is_empty() {
        let cell = |p: Vec3| [p.x, p.y, p.z].map(|x| (x / wide).floor() as i64);
        // The place nearest to the middle of a cell speaks for it.
        let mut first: BTreeMap<[i64; 3], (f64, usize)> = BTreeMap::new();
        for &i in &open {
            let own = cell(places[i]);
            let middle = Vec3::new(own[0] as f64 + 0.5, own[1] as f64 + 0.5, own[2] as f64 + 0.5) * wide;
            let away = (places[i] - middle).length();
            let best = first.entry(own).or_insert((away, i));
            if away < best.0 {
                *best = (away, i);
            }
        }
        if 2 * first.len() > open.len() {
            for i in open.drain(..) {
                if values[i].is_none() {
                    values[i] = Some(read(places[i])?);
                }
            }
            break;
        }
        let mut known = BTreeMap::new();
        for (&own, &(_, i)) in &first {
            let value = match values[i] {
                Some(value) => value,
                None => read(places[i])?,
            };
            values[i] = Some(value);
            known.insert(own, value);
        }
        // Whether all cells around one agree with it. Alone it says nothing.
        let mut calm = BTreeMap::new();
        for (own, value) in &known {
            let mut count = 0;
            let mut agree = true;
            for step in 0..27 {
                let other = [own[0] + step % 3 - 1, own[1] + step / 3 % 3 - 1, own[2] + step / 9 - 1];
                if let Some(other) = known.get(&other) {
                    count += 1;
                    agree &= kind(other) == kind(value);
                }
            }
            if agree && count > 2 || wide <= least {
                calm.insert(*own, *value);
            }
        }
        // What was read stays among the open ones: in the smaller cells it speaks again.
        open.retain(|&i| match calm.get(&cell(places[i])) {
            Some(value) => {
                values[i].get_or_insert(*value);
                false
            }
            None => true,
        });
        wide *= 0.5;
    }
    values.into_iter().map(|value| value.ok_or_else(|| Error::broken("a place without a value"))).collect()
}

/// A triangle in two, three or four, as many of its sides have a new point.
fn cut([a, b, c]: [u32; 3], middle: [Option<u32>; 3], into: &mut Vec<[u32; 3]>) {
    match middle {
        [None, None, None] => into.push([a, b, c]),
        [Some(x), Some(y), Some(z)] => into.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]),
        [Some(x), None, None] => into.extend([[a, x, c], [x, b, c]]),
        [Some(x), Some(y), None] => into.extend([[x, b, y], [a, x, y], [a, y, c]]),
        // The other cases are these, with the corners counted from another one.
        [first, second, third] => cut([b, c, a], [second, third, first], into),
    }
}

/// Adds triangles to a mesh, with the points that they need.
fn put(mesh: &mut Mesh, points: &[Vec3], triangles: &[[u32; 3]], surface: u32) {
    let mut numbers = BTreeMap::new();
    for corners in triangles {
        let corners = corners.map(|i| {
            *numbers.entry(i).or_insert_with(|| {
                mesh.points.push(points[i as usize]);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(corners);
        mesh.surfaces.push(surface);
    }
}
