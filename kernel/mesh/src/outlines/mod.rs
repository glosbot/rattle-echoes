// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cuts a mesh with planes and gives what one sees in them: closed lines from point to point, areas with holes, and
//! exact curves through them.
//!
//! Which triangles the plane goes through, and in which order, is decided by the corners alone: each lies above or below,
//! never on the plane, because [`Skin`] says to which side those in the plane belong. So the lines of a closed mesh always
//! close, also when the plane goes through corners, along sides or through whole faces.

mod areas;
mod curves;

pub use areas::{Region, regions};
pub use curves::curves;

use body::Mesh;
use geom::Frame;
use num::{Error, Result, Vec3};
use std::collections::HashMap;

/// What counts where a part of the skin lies in the plane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Skin {
    /// The outlines are those of the solid just below the plane: a top face in the plane is seen, a floor is not.
    #[default]
    Below,
    /// Those just above the plane: a floor in the plane is seen, a top face is not.
    Above,
}

/// A line from point to point in the plane of a cut. Seen from the tip of the plane's z axis the material lies on its
/// left: it runs counter-clockwise around material and clockwise around a hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The points in the order of the line. Points within a straight stretch are left out. The first point of a closed
    /// line is not repeated.
    pub points: Vec<Vec3>,
    /// Whether the last point is joined with the first. Always so for a closed mesh.
    pub closed: bool,
}

impl Outline {
    /// The length in millimetres.
    pub fn length(&self) -> f64 {
        let count = self.points.len();
        let sides = if self.closed { count } else { count.saturating_sub(1) };
        (0..sides).map(|i| (self.points[(i + 1) % count] - self.points[i]).length()).sum()
    }

    /// The area inside, above 0 when the line runs counter-clockwise seen from the tip of this unit vector. An open line
    /// is closed by a straight one for it.
    pub fn area(&self, normal: Vec3) -> f64 {
        let Some(&from) = self.points.first() else { return 0.0 };
        let fan = self.points.windows(2).map(|ends| (ends[0] - from).cross(ends[1] - from).dot(normal));
        fan.sum::<f64>() / 2.0
    }
}

/// Heights smaller than this part of the largest number in the mesh are 0: they come from rounding.
const ROUNDING: f64 = 1e-14;
/// A point this near to the straight line between its neighbours, in millimetres, is left out.
const STRAIGHT: f64 = 1e-9;

/// What a plane shows of a mesh: the plane z = 0 of a frame, whose axes have length 1. The lines come in the order of
/// their first triangles; pieces without area are left out.
///
/// The mesh may be open, and then the lines may be, too. Where parts of it cross each other their lines cross as well:
/// [`crate::unclean::join`] makes them one before. An `Argument`: a mesh whose numbers lead nowhere.
pub fn outlines(mesh: &Mesh, plane: &Frame, skin: Skin) -> Result<Vec<Outline>> {
    let mut all = slices(mesh, plane, &[0.0], skin)?;
    Ok(all.pop().unwrap_or_default())
}

/// The outlines in several planes beside each other: `heights` are measured from the given plane along its z axis.
pub fn slices(mesh: &Mesh, plane: &Frame, heights: &[f64], skin: Skin) -> Result<Vec<Vec<Outline>>> {
    crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
    let axes = [plane.x, plane.y, plane.z];
    let is_right = |i: usize| (axes[i].dot(axes[i]) - 1.0).abs() < 1e-9 && axes[i].dot(axes[(i + 1) % 3]).abs() < 1e-9;
    if !(plane.origin.is_finite() && (0..3).all(is_right) && plane.x.cross(plane.y).dot(plane.z) > 0.0) {
        return Err(Error::argument("the plane of a cut needs three axes of length 1 at right angles"));
    }
    if !heights.iter().all(|height| height.is_finite()) {
        return Err(Error::argument("the height of a slice is no number"));
    }
    let far = |p: &Vec3| p.x.abs().max(p.y.abs()).max(p.z.abs());
    let size = mesh.points.iter().map(far).fold(far(&plane.origin), f64::max);
    let above: Vec<f64> = mesh.points.iter().map(|p| (*p - plane.origin).dot(plane.z)).collect();
    // For many slices each looks only at the triangles that reach it
    let mut reach: Vec<(f64, f64, u32)> = Vec::with_capacity(mesh.triangles.len());
    for (i, t) in mesh.triangles.iter().enumerate() {
        let [a, b, c] = t.map(|corner| above[corner as usize]);
        reach.push((a.min(b).min(c), a.max(b).max(c), i as u32));
    }
    let slack = ROUNDING * size;
    let one = |&height: &f64| {
        let touched: Vec<u32> = reach
            .iter()
            .filter(|(low, high, _)| *low <= height + slack && *high >= height - slack)
            .map(|(_, _, i)| *i)
            .collect();
        Cut { mesh, above: &above, height, slack, skin }.lines(&touched)
    };
    Ok(heights.iter().map(one).collect())
}

struct Cut<'a> {
    mesh: &'a Mesh,
    /// The height of each point over the given plane.
    above: &'a [f64],
    height: f64,
    slack: f64,
    skin: Skin,
}

impl Cut<'_> {
    fn over(&self, point: u32) -> f64 {
        let over = self.above[point as usize] - self.height;
        if over.abs() <= self.slack { 0.0 } else { over }
    }

    fn is_above(&self, point: u32) -> bool {
        let over = self.over(point);
        over > 0.0 || (over == 0.0 && self.skin == Skin::Below)
    }

    /// The point of a side in the plane. Both triangles at the side get the same digits.
    fn point(&self, [a, b]: [u32; 2]) -> Vec3 {
        let (a, b) = (a.min(b), a.max(b));
        let (p, q) = (self.mesh.points[a as usize], self.mesh.points[b as usize]);
        let (over, under) = (self.over(a), self.over(b));
        if over == 0.0 {
            p
        } else if under == 0.0 {
            q
        } else {
            p + (q - p) * (over / (over - under))
        }
    }

    fn lines(&self, triangles: &[u32]) -> Vec<Outline> {
        // In each triangle the line goes from the side that runs down to the one that runs up
        let mut steps: Vec<[[u32; 2]; 2]> = Vec::new();
        for &t in triangles {
            let corners = self.mesh.triangles[t as usize];
            let is_above = corners.map(|corner| self.is_above(corner));
            let side = |from: bool| {
                (0..3)
                    .find(|&k| is_above[k] == from && is_above[(k + 1) % 3] != from)
                    .map(|k| [corners[k], corners[(k + 1) % 3]])
            };
            if let (Some(down), Some(up)) = (side(true), side(false)) {
                steps.push([down, up]);
            }
        }
        let key = |[a, b]: [u32; 2]| [a.min(b), a.max(b)];
        // The steps that begin at a side, the first one last
        let mut begins: HashMap<[u32; 2], Vec<usize>> = HashMap::with_capacity(steps.len());
        let mut comes: HashMap<[u32; 2], usize> = HashMap::with_capacity(steps.len());
        for (i, step) in steps.iter().enumerate().rev() {
            begins.entry(key(step[0])).or_default().push(i);
            *comes.entry(key(step[1])).or_default() += 1;
        }
        let mut gone = vec![false; steps.len()];
        let mut lines = Vec::new();
        for only_open in [true, false] {
            for first in 0..steps.len() {
                let from = key(steps[first][0]);
                let is_end = || begins[&from].len() > comes.get(&from).copied().unwrap_or(0);
                if gone[first] || (only_open && !is_end()) {
                    continue;
                }
                let mut points = vec![self.point(from)];
                let mut next = Some(first);
                let mut last = from;
                while let Some(step) = next {
                    gone[step] = true;
                    if let Some(all) = begins.get_mut(&key(steps[step][0])) {
                        all.retain(|&other| other != step);
                    }
                    last = key(steps[step][1]);
                    if let Some(count) = comes.get_mut(&last) {
                        *count -= 1;
                    }
                    points.push(self.point(last));
                    next = begins.get(&last).and_then(|all| all.last().copied());
                }
                let closed = !only_open && last == from;
                if closed {
                    points.pop();
                }
                lines.extend(tidy(points, closed));
            }
        }
        lines
    }
}

/// The line without doubled points and without those in straight stretches; nothing when it has no area or no length.
fn tidy(mut points: Vec<Vec3>, closed: bool) -> Option<Outline> {
    points.dedup_by(|b, a| (*b - *a).length() <= STRAIGHT);
    while closed && points.len() > 1 && (points[0] - points[points.len() - 1]).length() <= STRAIGHT {
        points.pop();
    }
    if closed && points.len() > 2 {
        // Begin at the corner that bends most, so that the first point is not in a straight stretch
        let count = points.len();
        let bend = |i: usize| {
            let (before, here, next) = (points[(i + count - 1) % count], points[i], points[(i + 1) % count]);
            let (a, b) = (here - before, next - here);
            a.cross(b).length() / (a.length() * b.length()) + if a.dot(b) < 0.0 { 1.0 } else { 0.0 }
        };
        let bends: Vec<f64> = (0..count).map(bend).collect();
        let most = bends.iter().fold(0.0, |most: f64, bend| most.max(*bend));
        let first = bends.iter().position(|bend| *bend >= 0.999 * most).unwrap_or(0);
        points.rotate_left(first);
        points.push(points[0]);
    }
    let mut kept: Vec<Vec3> = Vec::with_capacity(points.len());
    let mut from = 0;
    while from + 1 < points.len() {
        kept.push(points[from]);
        // As far as a straight line stays near all points on the way
        let mut to = from + 1;
        while to + 1 < points.len() && is_straight(&points[from..=to + 1]) {
            to += 1;
        }
        from = to;
    }
    kept.extend(points.get(from));
    if closed && kept.len() > 1 {
        kept.pop();
    }
    (kept.len() >= if closed { 3 } else { 2 }).then_some(Outline { points: kept, closed })
}

fn is_straight(points: &[Vec3]) -> bool {
    let (first, last) = (points[0], points[points.len() - 1]);
    let Some(way) = (last - first).unit() else { return false };
    let mut before = 0.0;
    points[1..].iter().all(|p| {
        let along = (*p - first).dot(way);
        let is_next = along >= before;
        before = along;
        is_next && (*p - first - way * along).length() <= STRAIGHT
    })
}
