// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far the triangles are from the true surface, and what to do about the last few that are too far.

use super::cross::{Rooms, cross};
use super::decide::slope;
use super::grid::{Grid, Map};
use super::many::pieces;
use super::surface::{FREE, INNER, Surface};
use num::{Result, Vec3, solve};

/// So often the triangles that are too far away are halved. A cut edge gets half as wide each time.
const PASSES: usize = 24;
/// So many triangles may come up for each one that is too far away.
const MORE: usize = 40;
/// Two triangles whose directions have a smaller cosine than this lie on each other: 143 degrees.
const BACK: f64 = -0.8;

impl Surface {
    /// The triangles that lie farther than `limit` from the true surface, each with a point that does.
    pub fn far(&self, grid: &Grid, limit: f64) -> Result<Vec<(usize, Vec3)>> {
        let far = pieces(self.triangles.len(), 1024, |range| -> Result<Vec<(usize, Vec3)>> {
            let mut far = Vec::new();
            for i in range {
                far.extend(self.far_point(grid, i, limit)?.map(|p| (i, p)));
            }
            Ok(far)
        });
        Ok(far.into_iter().collect::<Result<Vec<_>>>()?.concat())
    }

    /// The first of seven points of a triangle that is farther than `limit` from the true surface: four in it, and the
    /// middle of each side, which can hang over an inner corner although the triangles beside it do not.
    fn far_point(&self, grid: &Grid, i: usize, limit: f64) -> Result<Option<Vec3>> {
        const PLACES: [[f64; 3]; 7] = [
            [1.0 / 3.0; 3],
            [0.7, 0.15, 0.15],
            [0.15, 0.7, 0.15],
            [0.15, 0.15, 0.7],
            [0.5, 0.5, 0.0],
            [0.0, 0.5, 0.5],
            [0.5, 0.0, 0.5],
        ];
        let t = self.triangles[i];
        if t[0] == t[1] || self.sides[i] != INNER {
            return Ok(None);
        }
        let [a, b, c] = t.map(|corner| self.points[corner as usize]);
        // A triangle this small has no direction worth a question, and its corners lie on the surface.
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        let Some(normal) = (b - a).cross(c - a).unit().filter(|_| longest > limit) else { return Ok(None) };
        for [u, v, w] in PLACES {
            let p = a * u + b * v + c * w;
            if !is_near(grid, p, normal, limit)? {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    /// Turns the sides of the triangles that are too far away, or halves them along the longest one and puts the new points
    /// onto the surface or onto its edge, until none is left. The two triangles at a side are changed together, so the mesh
    /// stays closed. Gives the places where that did not help; if there is one, the triangles are of no use.
    pub fn mend(&mut self, grid: &Grid, far: &[(usize, Vec3)], limit: f64) -> Result<Vec<Vec3>> {
        let mut far: Vec<usize> = far.iter().map(|(i, _)| *i).collect();
        let most = self.triangles.len() + MORE * far.len();
        let step = (grid.high.x - grid.low.x) / f64::from(grid.count[0]);
        let mut rooms = Rooms::new((10.0 * limit).max(step / 8.0));
        for i in (0..self.triangles.len()).filter(|&i| self.triangles[i][0] != self.triangles[i][1]) {
            rooms.add(i, self.places(i));
        }
        for _ in 0..PASSES {
            // The triangles beside these, by their sides in the direction in which they run around them
            let corners: Map<u32, ()> =
                far.iter().flat_map(|&i| self.triangles[i]).map(|corner| (corner, ())).collect();
            let mut beside: Map<(u32, u32), usize> = Map::default();
            for (i, t) in self.triangles.iter().enumerate() {
                if t[0] != t[1] && t.iter().filter(|corner| corners.contains_key(corner)).count() > 1 {
                    beside.extend((0..3).map(|k| ((t[k], t[(k + 1) % 3]), i)));
                }
            }
            let mut done: Map<usize, ()> = Map::default();
            let mut look: Vec<usize> = Vec::new();
            for &i in &far {
                if done.contains_key(&i) {
                    continue;
                }
                if let Some(other) = self.turn(grid, i, &beside, &done, &rooms, limit)? {
                    done.extend([(i, ()), (other, ())]);
                    [i, other].into_iter().for_each(|i| rooms.add(i, self.places(i)));
                    continue;
                }
                let side = self.longest(i);
                let Some(&other) = beside.get(&(side[1], side[0])) else {
                    look.push(i);
                    continue;
                };
                // The next pass sees both of them anew.
                if done.contains_key(&other) {
                    look.push(i);
                    continue;
                }
                let first = self.triangles.len();
                if !self.halve(grid, [i, other], side, &rooms)? {
                    look.push(i);
                    continue;
                }
                done.extend([(i, ()), (other, ())]);
                look.extend([i, other]);
                look.extend(first..self.triangles.len());
                [i, other].into_iter().chain(first..self.triangles.len()).for_each(|i| rooms.add(i, self.places(i)));
            }
            far.clear();
            for i in look {
                if self.far_point(grid, i, limit)?.is_some() {
                    far.push(i);
                }
            }
            if far.is_empty() {
                return Ok(Vec::new());
            }
            if done.is_empty() || self.triangles.len() > most {
                break;
            }
        }
        // The surface goes through the cells at the corners, and not always through the one in the middle.
        let corners = far.into_iter().flat_map(|i| self.triangles[i]).map(|corner| self.points[corner as usize]);
        Ok(corners.collect())
    }

    /// The places near these spots where the surface folds: all up to `reach` away, and some up to three times as far.
    pub fn edges_near(&self, spots: &[Vec3], reach: f64) -> Vec<Vec3> {
        let room = |p: Vec3| [p.x, p.y, p.z].map(|k| (k / reach).floor() as i64);
        let mut near: Map<[i64; 3], ()> = Map::default();
        for at in spots.iter().map(|&spot| room(spot)) {
            near.extend((0..27).map(|i| ([at[0] + i % 3 - 1, at[1] + i / 3 % 3 - 1, at[2] + i / 9 - 1], ())));
        }
        let folds = self.points.iter().zip(&self.owners).filter(|(_, owner)| owner[2] != FREE);
        folds.map(|(&point, _)| point).filter(|&point| near.contains_key(&room(point))).collect()
    }

    /// Turns a side of a triangle between it and the one beside it, when both are right then: a side from one face to
    /// another one across a sharp corner becomes one along the edge. The number of the other triangle.
    fn turn(
        &mut self,
        grid: &Grid,
        i: usize,
        beside: &Map<(u32, u32), usize>,
        done: &Map<usize, ()>,
        rooms: &Rooms,
        limit: f64,
    ) -> Result<Option<usize>> {
        for k in 0..3 {
            let old = self.triangles[i];
            let [a, b, c] = [old[k], old[(k + 1) % 3], old[(k + 2) % 3]];
            let Some(&other) = beside.get(&(b, a)).filter(|other| !done.contains_key(other)) else { continue };
            let next = self.triangles[other];
            let Some(d) = next.into_iter().find(|&corner| corner != a && corner != b) else { continue };
            if self.sides[other] != INNER || c == d || self.is_side(c, d) {
                continue;
            }
            (self.triangles[i], self.triangles[other]) = ([c, a, d], [d, b, c]);
            let new = [self.triangles[i], self.triangles[other]];
            if self.is_right(grid, i, limit)?
                && self.is_right(grid, other, limit)?
                && self.is_free(&new, None, [i, other], rooms)
            {
                return Ok(Some(other));
            }
            (self.triangles[i], self.triangles[other]) = (old, next);
        }
        Ok(None)
    }

    /// Whether a triangle is near the surface and shows the right side.
    fn is_right(&self, grid: &Grid, i: usize, limit: f64) -> Result<bool> {
        let [a, b, c] = self.triangles[i].map(|corner| self.points[corner as usize]);
        let middle = (a + b + c) * (1.0 / 3.0);
        let Some(normal) = (b - a).cross(c - a).unit() else { return Ok(false) };
        let up = slope(grid, middle, grid.at(middle)?, 1e-3 * limit)?;
        Ok(normal.dot(up) > 0.0 && self.far_point(grid, i, limit)?.is_none())
    }

    /// Where the corners of a triangle are.
    fn places(&self, i: usize) -> [Vec3; 3] {
        self.triangles[i].map(|corner| self.points[corner as usize])
    }

    /// Whether these triangles go through no other one but for the two whose place they take. `point` is the place of a
    /// corner that is not in the mesh yet.
    fn is_free(&self, new: &[[u32; 3]], point: Option<Vec3>, old: [usize; 2], rooms: &Rooms) -> bool {
        new.iter().all(|&t| {
            let at = t.map(|corner| self.points.get(corner as usize).copied().or(point).unwrap_or(Vec3::ZERO));
            let near = rooms.near(at).into_iter().filter(|i| !old.contains(i));
            near.into_iter().all(|i| !cross((t, at), (self.triangles[i], self.places(i))))
        })
    }

    /// Whether two points have a side between them.
    fn is_side(&self, a: u32, b: u32) -> bool {
        self.triangles.iter().any(|t| t[0] != t[1] && t.contains(&a) && t.contains(&b))
    }

    /// The longest side of a triangle, and its third corner.
    fn longest(&self, i: usize) -> [u32; 3] {
        let t = self.triangles[i];
        let turned = [t, [t[1], t[2], t[0]], [t[2], t[0], t[1]]];
        let long = |t: &[u32; 3]| (self.points[t[0] as usize] - self.points[t[1] as usize]).length();
        turned.into_iter().max_by(|a, b| long(a).total_cmp(&long(b))).unwrap_or(t)
    }

    /// Halves the two triangles at a side, or turns it when they lie on each other. `false` when there is no place for the
    /// new point at which none of the four folds back onto the next one.
    fn halve(&mut self, grid: &Grid, [i, other]: [usize; 2], [a, b, c]: [u32; 3], rooms: &Rooms) -> Result<bool> {
        if self.sides[other] != INNER {
            return Ok(false);
        }
        let Some(d) = self.triangles[other].into_iter().find(|&corner| corner != a && corner != b) else {
            return Ok(false);
        };
        let [from, to, left, right] = [a, b, c, d].map(|corner| self.points[corner as usize]);
        let normal = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a);
        let sheets = [normal([from, to, left]), normal([to, from, right])];
        if let [Some(one), Some(two)] = sheets.map(Vec3::unit)
            && one.dot(two) < BACK
        {
            // The two lie on each other like the sheets of a fin, which is gone when the side between them runs the other way.
            let new = [[c, a, d], [d, b, c]];
            if c == d || self.is_side(c, d) || !self.is_free(&new, None, [i, other], rooms) {
                return Ok(false);
            }
            (self.triangles[i], self.triangles[other]) = (new[0], new[1]);
            return Ok(true);
        }
        let out = sheets[0] + sheets[1];
        let reach = 0.75 * (to - from).length();
        for place in [edge_between(grid, from, to, out)?, Some((from + to) * 0.5)].into_iter().flatten() {
            let Some(middle) = onto(grid, place, reach)? else { continue };
            let new = [[from, middle, left], [middle, to, left], [to, middle, right], [middle, from, right]];
            let up = new.map(|corners| normal(corners).unit().unwrap_or(Vec3::ZERO));
            if (0..4).any(|k| up[k].length() == 0.0 || up[k].dot(up[(k + 1) % 4]) < BACK) {
                continue;
            }
            let point = self.points.len() as u32;
            let new = [[a, point, c], [b, point, d], [point, b, c], [point, a, d]];
            if !self.is_free(&new, Some(middle), [i, other], rooms) {
                continue;
            }
            self.points.push(middle);
            self.owners.push([FREE; 4]);
            (self.triangles[i], self.triangles[other]) = (new[0], new[1]);
            self.triangles.extend([new[2], new[3]]);
            self.sides.extend([INNER; 2]);
            return Ok(true);
        }
        Ok(false)
    }
}

/// Where the edge of the surface passes a side that goes from one of its faces to another one, over the side as seen along
/// `out`. `None` where the surface hardly bends.
fn edge_between(grid: &Grid, from: Vec3, to: Vec3, out: Vec3) -> Result<Option<Vec3>> {
    let way = to - from;
    let mut faces = [(from, Vec3::ZERO); 2];
    for (face, part) in faces.iter_mut().zip([0.2, 0.8]) {
        let Some(at) = onto(grid, from + way * part, way.length())? else { return Ok(None) };
        let Some(normal) = slope(grid, at, grid.at(at)?, 1e-5 * way.length())?.unit() else { return Ok(None) };
        *face = (at, normal);
    }
    let [(one, up), (other, over)] = faces;
    let Some(side) = way.cross(out).unit() else { return Ok(None) };
    if up.cross(over).length() < 0.1 {
        return Ok(None);
    }
    let rows = [up, over, side].map(|n| [n.x, n.y, n.z]);
    let right = [up.dot(one - from), over.dot(other - from), 0.0];
    Ok(solve(rows, right).map(|[x, y, z]| from + Vec3::new(x, y, z)))
}

/// The place on the surface to which the function leads from a point, `None` when it is farther than `reach`.
fn onto(grid: &Grid, p: Vec3, reach: f64) -> Result<Option<Vec3>> {
    let mut at = p;
    for _ in 0..40 {
        let value = grid.at(at)?;
        let slope = slope(grid, at, value, 1e-5 * reach)?;
        let step = slope * (value / slope.dot(slope));
        // Also where the slope is 0 and the step no number
        if value != 0.0 && !((at - step - p).length() <= reach) {
            return Ok(None);
        }
        if value == 0.0 || step.length() <= 1e-6 * reach {
            return Ok(Some(at));
        }
        at = at - step;
    }
    Ok(None)
}

/// Whether the true surface is no farther than `limit` from a point of a triangle with this normal: it is there as soon as
/// the function has two signs that near.
pub fn is_near(grid: &Grid, p: Vec3, normal: Vec3, limit: f64) -> Result<bool> {
    let mut reach = limit;
    for _ in 0..7 {
        let (out, back) = (grid.at(p + normal * reach)?, grid.at(p - normal * reach)?);
        if (back < 0.0) != (out < 0.0) {
            return Ok(true);
        }
        reach /= 3.0;
    }
    // Beside an edge the nearest surface may lie in another direction: where the function leads.
    let value = grid.at(p)?;
    // On an edge itself, where all places along the normal can be outside or on the surface.
    if value == 0.0 {
        return Ok(true);
    }
    let Some(up) = slope(grid, p, value, 1e-3 * limit)?.unit() else { return Ok(false) };
    let toward = if value < 0.0 { up } else { -up };
    let mut reach = limit;
    for _ in 0..3 {
        if (grid.at(p + toward * reach)? < 0.0) != (value < 0.0) {
            return Ok(true);
        }
        reach /= 3.0;
    }
    // In a sharp inner corner the way out of one face leads into the other: there it takes some steps, each a little longer
    // than the function asks for.
    let (mut at, mut now) = (p, value);
    for _ in 0..12 {
        let slope = slope(grid, at, now, 1e-3 * limit)?;
        at = at - slope * (1.5 * now / slope.dot(slope));
        // Also where the slope is 0 and the place no number
        if !((at - p).length() <= limit) {
            return Ok(false);
        }
        now = grid.at(at)?;
        if (now < 0.0) != (value < 0.0) {
            return Ok(true);
        }
    }
    Ok(false)
}
