// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sets the outer tip of a corner between the two runs that end there.
//!
//! The walls of the tip go on smoothly from those of the runs. Along a border like that two curved walls stay nearly one
//! for some tenths of a millimetre, and `join` has to decide there facet by facet which of them counts. But nothing has
//! to be decided: the tip stands with two flat sides on what the runs show there, with the same points around them. So
//! both sides are taken away, and the skins are put together along their borders.

use crate::outline::SAME;
use body::{Mesh, Shapes};
use geom::Surface;
use num::Vec3;
use std::collections::{HashMap, HashSet};

/// A point of one border can lie on a chord of the other one, and there it is as far beside it as a facet beside its
/// surface.
const BESIDE: f64 = 2.0 * geom::DISTANCE;

/// Where two walls cross at a flat angle, the place on both of them can be this far from one within a facet's distance.
const FAR: f64 = 5.0 * BESIDE;

/// So many steps lead to the exact place of a corner.
const STEPS: usize = 20;

/// A flat side on which the tip stands: a point of it, and the direction across.
pub(super) type Side = (Vec3, Vec3);

/// One skin without its flat sides, and the edges around them in the direction of the triangles that stay.
struct Open {
    points: Vec<Vec3>,
    triangles: Vec<([u32; 3], u32)>,
    border: Vec<[u32; 2]>,
}

/// The runs with the tip between them. `reach` is the greatest distance of the outline from the corner. None where the
/// two borders do not have the same points: then only `join` can tell.
pub(super) fn glued(shapes: &Shapes, runs: &Mesh, tip: &Mesh, sides: &[Side; 2], reach: f64) -> Option<Mesh> {
    let (mut runs, mut tip) = (Open::new(runs, sides, reach), Open::new(tip, sides, reach));
    if tip.border.is_empty() {
        return None;
    }
    // The two points on the axis around which the path turns: there the tip ends in a wedge, and both skins can have
    // several points in one place
    let axis = sides[0].1.cross(sides[1].1);
    let onto = |p: &&Vec3| (**p - sides[0].0).cross(axis).length() <= SAME * axis.length();
    let border = tip.corners().into_iter().map(|i| tip.points[i as usize]);
    let ends: Vec<Vec3> = border.filter(|p| onto(&p)).collect();
    let along = |p: &&Vec3| (**p - sides[0].0).dot(axis);
    let high = *ends.iter().max_by(|a, b| along(a).total_cmp(&along(b)))?;
    let low = *ends.iter().min_by(|a, b| along(a).total_cmp(&along(b)))?;
    let (high, low) = (tip.exact(shapes, high, axis)?, tip.exact(shapes, low, axis)?);
    for corner in [high, low] {
        tip.pull(corner);
        runs.pull(corner);
    }
    runs.divide(&tip)?;
    runs.gather(&tip, [high, low], reach / 10.0)?;
    tip.divide(&runs)?;
    // Each point of the border of the tip becomes the one of the runs
    let own = tip.corners();
    let theirs = runs.corners();
    let mut names: HashMap<u32, u32> = HashMap::new();
    for &i in &own {
        let near = |&&j: &&u32| (runs.points[j as usize] - tip.points[i as usize]).length() <= SAME;
        names.insert(i, *theirs.iter().find(near)?);
    }
    let mut open: HashSet<[u32; 2]> = runs.border.iter().copied().collect();
    if open.len() != tip.border.len() || !tip.border.iter().all(|[a, b]| open.remove(&[names[b], names[a]])) {
        return None;
    }
    let first = runs.points.len() as u32;
    let name = |i: u32| names.get(&i).copied().unwrap_or(first + i);
    let points = [runs.points, tip.points].concat();
    let mut triangles = runs.triangles;
    triangles.extend(tip.triangles.iter().map(|(t, s)| (t.map(name), *s)));
    unfold(&mut triangles);
    // Points that nothing uses any more go
    let mut numbers = vec![u32::MAX; points.len()];
    let mut mesh = Mesh::default();
    for (corners, surface) in triangles {
        let corners = corners.map(|i| {
            let number = &mut numbers[i as usize];
            if *number == u32::MAX {
                *number = mesh.points.len() as u32;
                mesh.points.push(points[i as usize]);
            }
            *number
        });
        mesh.triangles.push(corners);
        mesh.surfaces.push(surface);
    }
    Some(mesh)
}

/// The points where walls cross go onto each of them, as `join` leaves them within a facet's distance only. `near` tells
/// which points count. One that would have to go farther than `FAR` stays.
pub(super) fn placed(shapes: &Shapes, mesh: &mut Mesh, near: impl Fn(Vec3) -> bool) {
    let mut walls: HashMap<u32, Vec<u32>> = HashMap::new();
    for (corners, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for &i in corners.iter().filter(|&&i| near(mesh.points[i as usize])) {
            let own = walls.entry(i).or_default();
            if !own.contains(&surface) {
                own.push(surface);
            }
        }
    }
    for (i, own) in walls {
        let from = mesh.points[i as usize];
        let own: Vec<&Surface> = own.iter().filter_map(|&wall| shapes.surfaces.get(wall as usize)).collect();
        if let [one, two] = own[..]
            && let Some(place) = crossing(one, two, from)
        {
            mesh.points[i as usize] = place;
        }
    }
}

/// The place on two surfaces beside a point near both.
fn crossing(one: &Surface, two: &Surface, from: Vec3) -> Option<Vec3> {
    let mut place = from;
    for _ in 0..STEPS {
        let feet = [one, two].map(|wall| (wall, wall.nearest(place)));
        if feet.iter().all(|(_, foot)| foot.distance.abs() <= SAME / 100.0) {
            return Some(place);
        }
        let [a, b] = feet.map(|(wall, foot)| wall.normal(foot.u, foot.v));
        let (a, b) = (a?, b?);
        // The shortest way that ends on both tangent planes
        let (lean, [p, q]) = (a.dot(b), feet.map(|(_, foot)| foot.distance));
        let square = 1.0 - lean * lean;
        if square < 1e-9 {
            return None;
        }
        place = place - a * ((p - q * lean) / square) - b * ((q - p * lean) / square);
        if (place - from).length() > FAR {
            return None;
        }
    }
    None
}

/// A triangle from its lowest corner on, so that each has one name only.
fn named(t: [u32; 3]) -> [u32; 3] {
    (0..3).map(|k| [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]).min().unwrap_or(t)
}

/// Where a thin fold has closed, two triangles lie back to back with the same corners, or four of one wall close around
/// nothing and hang on the skin at an edge. All of them vanish.
fn unfold(triangles: &mut Vec<([u32; 3], u32)>) {
    let all: HashSet<[u32; 3]> = triangles.iter().map(|(t, _)| named(*t)).collect();
    triangles.retain(|([a, b, c], _)| !all.contains(&named([*c, *b, *a])));
    let all: HashMap<[u32; 3], u32> = triangles.iter().map(|(t, surface)| (named(*t), *surface)).collect();
    // What lies left of each edge
    let mut beside: HashMap<[u32; 2], Vec<u32>> = HashMap::new();
    for ([a, b, c], _) in triangles.iter() {
        for (edge, tip) in [([*a, *b], *c), ([*b, *c], *a), ([*c, *a], *b)] {
            beside.entry(edge).or_default().push(tip);
        }
    }
    let mut empty: HashSet<[u32; 3]> = HashSet::new();
    for ([a, b], tips) in beside.iter().filter(|(_, tips)| tips.len() > 1) {
        for (&c, &d) in tips.iter().flat_map(|c| beside.get(&[*b, *a]).into_iter().flatten().map(move |d| (c, d))) {
            let four = [[*a, *b, c], [*b, *a, d], [c, *b, d], [*a, c, d]].map(named);
            let wall = all.get(&four[0]);
            if wall.is_some() && four.iter().all(|t| all.get(t) == wall) {
                empty.extend(four);
            }
        }
    }
    triangles.retain(|(t, _)| !empty.contains(&named(*t)));
}

impl Open {
    fn new(mesh: &Mesh, sides: &[Side; 2], reach: f64) -> Open {
        let lies = |t: &[u32; 3]| {
            let corners = t.map(|i| mesh.points[i as usize]);
            sides.iter().any(|(at, way)| {
                corners.iter().all(|p| (*p - *at).dot(*way).abs() <= SAME && (*p - *at).length() <= reach + BESIDE)
            })
        };
        let both = mesh.triangles.iter().copied().zip(mesh.surfaces.iter().copied());
        let mut open = Open { points: mesh.points.clone(), triangles: Vec::new(), border: Vec::new() };
        open.triangles = both.filter(|(t, _)| !lies(t)).collect();
        open.around();
        open
    }

    /// Finds the edges that only one triangle has.
    fn around(&mut self) {
        let edges = || self.triangles.iter().flat_map(|(t, _)| (0..3).map(|k| [t[k], t[(k + 1) % 3]]));
        let all: HashSet<[u32; 2]> = edges().collect();
        self.border = edges().filter(|[a, b]| !all.contains(&[*b, *a])).collect();
    }

    fn corners(&self) -> Vec<u32> {
        let mut corners: Vec<u32> = self.border.iter().flatten().copied().collect();
        corners.sort_unstable();
        corners.dedup();
        corners
    }

    /// On the axis around which the path turns, both runs and the tip meet in a point. Close to it the walls of the runs
    /// cross at a flat angle, and their facets do it a little beside that point. What lies there and not beside the
    /// border of the tip goes into the nearer of these two `ends`, which are on both walls. None where that is farther than
    /// `far`.
    fn gather(&mut self, tip: &Open, ends: [Vec3; 2], far: f64) -> Option<()> {
        let corners = self.corners();
        let place = |i: u32| self.points[i as usize];
        let chords: Vec<[Vec3; 2]> = tip.border.iter().map(|edge| edge.map(|i| tip.points[i as usize])).collect();
        let is_beside = |p: Vec3| {
            chords.iter().any(|&[a, b]| {
                let share = (p - a).dot(b - a) / (b - a).dot(b - a);
                let between = share > 0.0 && share < 1.0 && (a + (b - a) * share - p).length() <= BESIDE;
                between || (p - a).length() <= SAME
            })
        };
        let mut names = HashMap::new();
        for stray in corners.iter().copied().filter(|&i| !is_beside(place(i))) {
            let off = |end: Vec3| (end - place(stray)).length();
            let end = if off(ends[0]) < off(ends[1]) { ends[0] } else { ends[1] };
            if off(end) > far {
                return None;
            }
            names.insert(stray, *corners.iter().find(|&&i| (place(i) - end).length() <= SAME)?);
        }
        self.rename(&names);
        Some(())
    }

    /// The place on the axis where the walls around a point of it meet. Between two points of the outline a facet cuts it
    /// off a little too early.
    fn exact(&self, shapes: &Shapes, near: Vec3, axis: Vec3) -> Option<Vec3> {
        let is_there = |&i: &u32| (self.points[i as usize] - near).length() <= SAME;
        let walls: HashSet<u32> =
            self.triangles.iter().filter(|(t, _)| t.iter().any(is_there)).map(|(_, surface)| *surface).collect();
        let walls: Vec<&Surface> =
            walls.iter().map(|&wall| shapes.surfaces.get(wall as usize)).collect::<Option<_>>()?;
        let axis = axis.unit()?;
        let mut place = near;
        for _ in 0..STEPS {
            // The wall that is farthest away leads there
            let foot = walls.iter().map(|wall| (wall, wall.nearest(place)));
            let (wall, foot) = foot.max_by(|a, b| a.1.distance.abs().total_cmp(&b.1.distance.abs()))?;
            if foot.distance.abs() <= SAME / 100.0 {
                return ((place - near).length() <= BESIDE).then_some(place);
            }
            let slope = wall.normal(foot.u, foot.v)?.dot(axis);
            if slope.abs() < 1e-3 {
                return None;
            }
            place = place - axis * (foot.distance / slope);
        }
        None
    }

    /// All points that are as near to a corner as a facet to its surface become one there: it lies on every wall that
    /// passes close to it.
    fn pull(&mut self, to: Vec3) {
        let near = |i: &u32| (self.points[*i as usize] - to).length() <= BESIDE;
        let all: Vec<u32> = (0..self.points.len() as u32).filter(near).collect();
        let Some((&first, others)) = all.split_first() else { return };
        self.points[first as usize] = to;
        self.rename(&others.iter().map(|&other| (other, first)).collect());
    }

    /// Points become others, and triangles between fewer than three of them vanish.
    fn rename(&mut self, names: &HashMap<u32, u32>) {
        for (t, _) in &mut self.triangles {
            *t = t.map(|i| names.get(&i).copied().unwrap_or(i));
        }
        self.triangles.retain(|(t, _)| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]);
        unfold(&mut self.triangles);
        self.around();
    }

    /// Where the border of the other skin has a point more, an edge of this one is divided. None where the point does not
    /// lie at any edge.
    fn divide(&mut self, other: &Open) -> Option<()> {
        for i in other.corners() {
            let p = other.points[i as usize];
            if self.corners().iter().any(|&j| (self.points[j as usize] - p).length() <= SAME) {
                continue;
            }
            let beside = |[a, b]: [u32; 2]| {
                let (a, b) = (self.points[a as usize], self.points[b as usize]);
                let share = (p - a).dot(b - a) / (b - a).dot(b - a);
                let off = (a + (b - a) * share - p).length();
                (share > 0.0 && share < 1.0 && off <= BESIDE).then_some(off)
            };
            let edges = self.border.iter().enumerate().filter_map(|(k, &edge)| Some((k, beside(edge)?)));
            let (k, _) = edges.min_by(|a, b| a.1.total_cmp(&b.1))?;
            let [a, b] = self.border[k];
            let new = self.points.len() as u32;
            let has = |t: &[u32; 3]| (0..3).position(|k| [t[k], t[(k + 1) % 3]] == [a, b]);
            let (at, turn) = self.triangles.iter().enumerate().find_map(|(at, (t, _))| Some((at, has(t)?)))?;
            let (t, surface) = self.triangles[at];
            let far = t[(turn + 2) % 3];
            self.points.push(p);
            self.triangles[at] = ([a, new, far], surface);
            self.triangles.push(([new, b, far], surface));
            self.border[k] = [a, new];
            self.border.push([new, b]);
        }
        Some(())
    }
}
