// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One flat cut across a body, measured on its exact surfaces: much quicker than a whole section, because only the outline
//! around one place is followed.

use crate::outline::SAME;
use body::{Body, Shapes, Topology};
use geom::{Finder, Foot, Frame, Surface};
use num::{Error, Result, Vec3, solve};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

/// So many triangles that lie close together share one ball around them. A plane passes nearly all of the balls, and only
/// the triangles of the others are looked at.
const TOGETHER: usize = 48;
/// By which angle the outline of a cut turns between two places that are looked for on the exact surfaces, in radians. A
/// parabola through three places of a circle is then off by a part of 1e-6 of its radius, to both sides.
const TURN: f64 = 0.06;

/// A body whose triangles know their neighbours.
pub(super) struct Slicer<'a> {
    shapes: &'a Shapes,
    body: &'a Body,
    topology: &'a Topology,
    /// The triangle beside each side of each triangle, counted from the corner where the side begins.
    beside: Vec<[u32; 3]>,
    /// The face of each triangle.
    face: Vec<u32>,
    /// The first and the last face of the pipe. A cut never goes through them.
    ends: [u32; 2],
    finders: BTreeMap<u32, (Finder<'a>, Cell<(f64, f64)>)>,
    /// All triangles, those that are close together one behind the other.
    order: Vec<u32>,
    /// A ball around each `TOGETHER` triangles of `order`: its middle and its radius.
    balls: Vec<(Vec3, f64)>,
    /// The number of the cut that has seen each triangle last, and that of the last cut.
    seen: RefCell<(Vec<u32>, u32)>,
}

/// What a cut shows around one place.
#[derive(Clone, Debug)]
pub(super) struct Cut {
    /// The centre of the area inside the outer outline.
    pub centre: Vec3,
    /// That area, with whatever is hollow in it, in mm².
    pub area: f64,
    /// The area of the material alone.
    pub net: f64,
    /// The surfaces on which the outer outline lies.
    pub walls: BTreeSet<u32>,
}

/// One closed way around. The side `i` runs from point `i` to the next one, on the triangle `i`.
struct Way {
    points: Vec<Vec3>,
    triangles: Vec<u32>,
    centre: Vec3,
    /// Below 0 for the way around a hole.
    area: f64,
}

impl<'a> Slicer<'a> {
    pub fn new(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology, ends: [u32; 2]) -> Result<Slicer<'a>> {
        let triangles = &body.mesh.triangles;
        let strange = || Error::argument("these are the faces of another body");
        let mut face = vec![u32::MAX; triangles.len()];
        for (number, one) in (0..).zip(&topology.faces) {
            for triangle in &one.triangles {
                *face.get_mut(*triangle as usize).ok_or_else(strange)? = number;
            }
        }
        if face.contains(&u32::MAX) || body.mesh.surfaces.iter().any(|s| *s as usize >= shapes.surfaces.len()) {
            return Err(strange());
        }
        // The sides that leave each corner, those of corner i from `first[i]` to `first[i + 1]`
        let mut first = vec![0u32; body.mesh.points.len() + 1];
        for corner in triangles.iter().flatten() {
            first[*corner as usize + 1] += 1;
        }
        for i in 1..first.len() {
            first[i] += first[i - 1];
        }
        let (mut next, mut sides) = (first.clone(), vec![(0u32, 0u32); 3 * triangles.len()]);
        for (number, corners) in (0u32..).zip(triangles) {
            for k in 0..3 {
                let place = &mut next[corners[k] as usize];
                sides[*place as usize] = (corners[(k + 1) % 3], number);
                *place += 1;
            }
        }
        let mut beside = Vec::with_capacity(triangles.len());
        for corners in triangles {
            let mut own = [0; 3];
            for (k, other) in own.iter_mut().enumerate() {
                let from = corners[(k + 1) % 3] as usize;
                let leaving = &sides[first[from] as usize..first[from + 1] as usize];
                let found = leaving.iter().find(|(to, _)| *to == corners[k]).map(|(_, number)| *number);
                *other = found.ok_or_else(|| Error::refused("a middle line needs a closed solid"))?;
            }
            beside.push(own);
        }
        let used: BTreeSet<u32> = body.mesh.surfaces.iter().copied().collect();
        let mut finders = BTreeMap::new();
        for number in used {
            if let Surface::Spline(spline) = &shapes.surfaces[number as usize] {
                finders.insert(number, (spline.finder(), Cell::new((f64::NAN, f64::NAN))));
            }
        }
        let order = close_together(body);
        let balls = order.chunks(TOGETHER).map(|some| {
            let corners =
                || some.iter().flat_map(|t| &triangles[*t as usize]).map(|corner| body.mesh.points[*corner as usize]);
            let middle = corners().fold(Vec3::ZERO, |sum, p| sum + p) / (3 * some.len()) as f64;
            (middle, corners().map(|p| (p - middle).length()).fold(0.0, f64::max) * (1.0 + 1e-9) + 1e-9)
        });
        let balls = balls.collect();
        let seen = RefCell::new((vec![0; triangles.len()], 0));
        Ok(Slicer { shapes, body, topology, beside, face, ends, finders, order, balls, seen })
    }

    /// The cut through a point across a direction, measured on the facets alone. `None` where the plane goes through an end
    /// face, or through no material around the point.
    /// With `only`, it is none either when its outline lies on any other wall.
    pub fn quick(&self, at: Vec3, across: Vec3, only: Option<&BTreeSet<u32>>) -> Option<Cut> {
        let ways = self.ways(at, across);
        let outer = self.around(&ways, at)?;
        let allowed = |t: &u32| only.is_none_or(|only| only.contains(&self.body.mesh.surfaces[*t as usize]));
        if !outer.triangles.iter().all(allowed) {
            return None;
        }
        Some(self.cut(&ways, outer, across, outer.centre, outer.area))
    }

    /// The same cut on the exact surfaces.
    pub fn exact(&self, at: Vec3, across: Vec3) -> Option<Cut> {
        let ways = self.ways(at, across);
        let outer = self.around(&ways, at)?;
        let (centre, area) = self.measured(&outer.points, &outer.triangles, at, across);
        Some(self.cut(&ways, outer, across, centre, area))
    }

    /// One of the two end faces: its plane with the normal out of the body, and what a cut would show there.
    pub fn end(&self, which: usize) -> Result<(Vec3, Cut)> {
        let number = self.ends[which];
        let face = self.topology.faces.get(number as usize);
        let face = face.ok_or_else(|| Error::argument(format!("the body has no face {number}")))?;
        let Surface::Plane { frame } = &self.shapes.surfaces[face.surface as usize] else {
            return Err(Error::refused("a middle line begins and ends in flat faces"));
        };
        let out = if face.reversed { -frame.z } else { frame.z };
        // The sides that the face shares with others, one behind the other
        let mut next = BTreeMap::new();
        for triangle in &face.triangles {
            let corners = self.body.mesh.triangles[*triangle as usize];
            for k in 0..3 {
                let other = self.beside[*triangle as usize][k];
                if self.face[other as usize] != number {
                    next.insert(corners[k], (corners[(k + 1) % 3], other));
                }
            }
        }
        let mut ways = Vec::new();
        while let Some((&first, _)) = next.first_key_value() {
            let (mut points, mut triangles, mut corner) = (Vec::new(), Vec::new(), first);
            while let Some((then, triangle)) = next.remove(&corner) {
                points.push(self.body.mesh.points[corner as usize]);
                triangles.push(triangle);
                corner = then;
            }
            if corner != first {
                return Err(Error::refused("the outline of an end face touches itself"));
            }
            ways.push(way(points, triangles, out));
        }
        let outer = ways.iter().max_by(|a, b| a.area.total_cmp(&b.area));
        let outer = outer.ok_or_else(|| Error::refused("an end face without an outline"))?;
        let (centre, area) = self.measured(&outer.points, &outer.triangles, frame.origin, out);
        Ok((out, self.cut(&ways, outer, out, centre, area)))
    }

    /// The volume inside the triangles.
    pub fn volume(&self) -> f64 {
        let mesh = &self.body.mesh;
        let first = mesh.points[0];
        let part = |corners: &[u32; 3]| {
            let [a, b, c] = corners.map(|corner| mesh.points[corner as usize] - first);
            a.cross(b).dot(c) / 6.0
        };
        mesh.triangles.iter().map(part).sum()
    }

    /// The wall with this number.
    pub fn wall(&self, number: u32) -> &Surface {
        &self.shapes.surfaces[number as usize]
    }

    fn cut(&self, ways: &[Way], outer: &Way, across: Vec3, centre: Vec3, area: f64) -> Cut {
        let holes = ways.iter().filter(|way| way.area < 0.0 && inside(&outer.points, way.points[0], across));
        let walls = outer.triangles.iter().map(|t| self.body.mesh.surfaces[*t as usize]).collect();
        Cut { centre, area, net: area + holes.map(|way| way.area).sum::<f64>(), walls }
    }

    /// The outline whose centre is nearest to the point, among those around material.
    fn around<'w>(&self, ways: &'w [Way], at: Vec3) -> Option<&'w Way> {
        let far = |way: &&Way| (way.centre - at).length();
        let outer = ways.iter().filter(|way| way.area > 0.0).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let through_an_end = outer.triangles.iter().any(|t| self.ends.contains(&self.face[*t as usize]));
        // From the centre of an outline to its farthest point it is about the root of its area
        (!through_an_end && far(&outer) <= outer.area.sqrt()).then_some(outer)
    }

    /// All closed ways in which a plane goes through the skin. The material lies on their left, seen against `across`.
    fn ways(&self, at: Vec3, across: Vec3) -> Vec<Way> {
        let mesh = &self.body.mesh;
        let height = |corner: u32| (mesh.points[corner as usize] - at).dot(across);
        // A corner in the plane counts as before it, so that every triangle has either no or two sides that cross
        let before = |corner: u32| height(corner) >= 0.0;
        let mut marks = self.seen.borrow_mut();
        let (seen, cut) = &mut *marks;
        *cut += 1;
        let near =
            self.balls.iter().enumerate().filter(|(_, (middle, radius))| (*middle - at).dot(across).abs() <= *radius);
        let near = near.flat_map(|(k, _)| k * TOGETHER..((k + 1) * TOGETHER).min(self.order.len()));
        let near = near.map(|place| self.order[place] as usize);
        let mut ways = Vec::new();
        for first in near {
            let count = mesh.triangles[first].iter().filter(|corner| before(**corner)).count();
            if count == 0 || count == 3 || seen[first] == *cut {
                continue;
            }
            let (mut points, mut triangles, mut triangle) = (Vec::new(), Vec::new(), first as u32);
            while seen[triangle as usize] != *cut {
                seen[triangle as usize] = *cut;
                let corners = mesh.triangles[triangle as usize];
                let side = |from_before: bool| {
                    let crosses = |k: &usize| {
                        let (a, b) = (before(corners[*k]), before(corners[(*k + 1) % 3]));
                        a == from_before && b != from_before
                    };
                    (0..3).find(crosses).unwrap_or(0)
                };
                let k = side(true);
                let [(p, above), (q, below)] =
                    [corners[k], corners[(k + 1) % 3]].map(|c| (mesh.points[c as usize], height(c)));
                points.push(p + (q - p) * (above / (above - below)));
                triangles.push(triangle);
                triangle = self.beside[triangle as usize][side(false)];
            }
            ways.push(way(points, triangles, across));
        }
        ways
    }

    /// Centre and area of a closed way after its points were laid onto the exact surfaces. Between two of them the way bends
    /// through a third one in the middle.
    fn measured(&self, points: &[Vec3], triangles: &[u32], at: Vec3, across: Vec3) -> (Vec3, f64) {
        let (points, triangles) = &self.fewer(points, triangles);
        let count = points.len();
        let wall = |i: usize| self.body.mesh.surfaces[triangles[i % count] as usize];
        let corners: Vec<Vec3> =
            (0..count).map(|i| self.settled(points[i], [wall(i + count - 1), wall(i)], at, across)).collect();
        let Some(plane) = Frame::around(points[0], across) else { return (points[0], 0.0) };
        let (mut area, mut moment) = (0.0, [0.0; 2]);
        for i in 0..count {
            let (a, b) = (corners[i], corners[(i + 1) % count]);
            let middle = match self.wall(wall(i)) {
                Surface::Plane { .. } => (a + b) * 0.5,
                _ => self.settled((a + b) * 0.5, [wall(i); 2], at, across),
            };
            let [a, m, b] = [a, middle, b].map(|p| plane.local(p));
            // Three places after Gauss count this exactly
            let root = 0.6f64.sqrt();
            for (t, weight) in [(-root, 5.0 / 9.0), (0.0, 8.0 / 9.0), (root, 5.0 / 9.0)] {
                let p = a * (t * (t - 1.0) / 2.0) + m * (1.0 - t * t) + b * (t * (t + 1.0) / 2.0);
                let way = a * (t - 0.5) - m * (2.0 * t) + b * (t + 0.5);
                area += weight * (p.x * way.y - p.y * way.x) / 2.0;
                moment[0] += weight * p.x * p.x * way.y / 2.0;
                moment[1] -= weight * p.y * p.y * way.x / 2.0;
            }
        }
        (plane.point(Vec3::new(moment[0] / area, moment[1] / area, 0.0)), area)
    }

    /// The way without the points at which it hardly bends: it stays on the same wall, and since the last point that was
    /// kept it has turned by less than `TURN`.
    fn fewer(&self, points: &[Vec3], triangles: &[u32]) -> (Vec<Vec3>, Vec<u32>) {
        let count = points.len();
        let wall = |i: usize| self.body.mesh.surfaces[triangles[i % count] as usize];
        let way = |i: usize| (points[(i + 1) % count] - points[i % count]).unit();
        let corner = (0..count).find(|i| wall(*i) != wall(i + count - 1)).unwrap_or(0);
        let (mut kept, mut last) = ((Vec::new(), Vec::new()), None);
        for i in corner..corner + count {
            let turned =
                |from: &Vec3| way(i).is_none_or(|way| way.cross(*from).length() < TURN && way.dot(*from) > 0.0);
            if i == corner || wall(i) != wall(i + count - 1) || !last.as_ref().is_some_and(turned) {
                kept.0.push(points[i % count]);
                kept.1.push(triangles[i % count]);
                last = way(i);
            }
        }
        if kept.0.len() < 3 { (points.to_vec(), triangles.to_vec()) } else { kept }
    }

    /// A point close to one or two surfaces, laid onto them within a plane.
    fn settled(&self, start: Vec3, walls: [u32; 2], at: Vec3, across: Vec3) -> Vec3 {
        let mut p = start;
        for _ in 0..6 {
            let feet = walls.map(|wall| {
                let foot = self.foot(wall, p);
                (foot.distance, self.wall(wall).normal(foot.u, foot.v))
            });
            let [(one, Some(a)), (two, b)] = feet else { break };
            let lift = -(p - at).dot(across);
            let row = |v: Vec3| [v.x, v.y, v.z];
            // Where both walls run into each other smoothly, the second one says nothing new
            let step = match b {
                Some(b) if walls[0] != walls[1] && across.dot(a.cross(b)).abs() > 0.05 => {
                    solve([row(across), row(a), row(b)], [lift, -one, -two])
                }
                _ => solve([row(across), row(a), row(across.cross(a))], [lift, -one, 0.0]),
            };
            let Some(step) = step.map(|s| Vec3::new(s[0], s[1], s[2])) else { break };
            // The facets are never that far from their surface
            if !(step.length() < 0.1) {
                break;
            }
            p = p + step;
            if step.length() < 1e-11 {
                break;
            }
        }
        p
    }

    fn foot(&self, wall: u32, p: Vec3) -> Foot {
        let (Surface::Spline(spline), Some((finder, last))) = (self.wall(wall), self.finders.get(&wall)) else {
            return self.wall(wall).nearest(p);
        };
        let (u, v) = last.get();
        let within = |t: f64, (low, high): (f64, f64)| t > low && t < high;
        let walk = u.is_finite().then(|| spline.nearest_from(p, u, v)).filter(|foot| {
            foot.distance.abs() < 0.01 && within(foot.u, spline.domain_u()) && within(foot.v, spline.domain_v())
        });
        let foot = walk.unwrap_or_else(|| finder.nearest(p));
        last.set((foot.u, foot.v));
        foot
    }
}

/// The numbers of all triangles along a curve that fills space, after G. M. Morton (1966): the places are cut into cells of
/// a 1024th of the body, and the digits of the three numbers of a cell taken in turn.
fn close_together(body: &Body) -> Vec<u32> {
    let mesh = &body.mesh;
    let far = f64::INFINITY;
    let (mut low, mut high) = (Vec3::new(far, far, far), -Vec3::new(far, far, far));
    for p in &mesh.points {
        low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    let size = high - low;
    let scale = 1023.0 / size.x.max(size.y).max(size.z).max(SAME);
    let spread = |x: f64| (0..10).fold(0u32, |all, bit| all | ((x as u32) >> bit & 1) << (3 * bit));
    let mut order: Vec<(u32, u32)> = (0u32..)
        .zip(&mesh.triangles)
        .map(|(number, corners)| {
            let p = (mesh.points[corners[0] as usize] - low) * scale;
            (spread(p.x) | spread(p.y) << 1 | spread(p.z) << 2, number)
        })
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, number)| number).collect()
}

fn way(points: Vec<Vec3>, triangles: Vec<u32>, across: Vec3) -> Way {
    let first = points[0];
    let (mut double, mut sum) = (0.0, Vec3::ZERO);
    for i in 1..points.len().saturating_sub(1) {
        let (a, b) = (points[i] - first, points[i + 1] - first);
        let part = a.cross(b).dot(across);
        double += part;
        sum = sum + (a + b) * (part / 3.0);
    }
    let centre = if double.abs() > SAME * SAME { first + sum / double } else { first };
    Way { points, triangles, centre, area: double / 2.0 }
}

/// Whether a point lies within a closed way of straight sides in one plane.
fn inside(way: &[Vec3], p: Vec3, across: Vec3) -> bool {
    let Some(plane) = Frame::around(p, across) else { return false };
    let flat: Vec<Vec3> = way.iter().map(|q| plane.local(*q)).collect();
    let crosses = |(a, b): (&Vec3, &Vec3)| (a.y > 0.0) != (b.y > 0.0) && a.x + (b.x - a.x) * a.y / (a.y - b.y) > 0.0;
    flat.iter().zip(flat.iter().cycle().skip(1)).filter(|pair| crosses(*pair)).count() % 2 == 1
}
