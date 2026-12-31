// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Makes the material on two opposite sides of the cell the same, triangle by triangle.
//!
//! The outlines on both sides are the same curves one step apart, but their corners need not be: one side can have a
//! point where the other has a straight piece. Every point that one of them lacks is put into its edge and into all
//! triangles there. That edge can lie on a third side of the cell, whose twin then lacks the point, so this goes on until
//! nothing is missing. Then all points that are one step apart are put into places that are exactly one step apart, and
//! the triangles of the low side are copied to the high one.

use super::cell::Cell;
use super::zip::{Near, Studded, beside, cut_up};
use body::{Body, Mesh, Shapes};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Points this near to each other after a step, in millimetres, are one point of the outline.
const SAME: f64 = 1e-5;
/// A point of one outline lies at most so far beside the straight pieces of the other: both have their corners on one
/// curve, and between them they are up to `DISTANCE` beside it.
const BESIDE: f64 = 2.0 * DISTANCE;
/// How often new points may lead to further ones. Each point goes around the edges of a cell once.
const ROUNDS: usize = 50;

/// What came in the way.
pub enum Mismatch {
    /// The outlines are different ones, here.
    Outline(Vec3),
    Fault(Error),
}

/// Two parts of sides that come together.
pub struct Patch {
    step: usize,
    /// The body where the step begins, and the one where it ends.
    bodies: [u32; 2],
    /// The numbers of their surfaces there.
    surfaces: [u32; 2],
}

/// Two points of an edge, the lower number first.
type Ends = [u32; 2];

pub struct Net<'a> {
    cell: &'a Cell,
    meshes: Vec<Mesh>,
}

/// The triangles of a patch and the directed edges around them, on one side.
struct Rim {
    triangles: Vec<u32>,
    edges: Vec<[u32; 2]>,
}

fn fault(text: &str) -> Mismatch {
    Mismatch::Fault(Error::broken(format!("periodic: {text}")))
}

fn at(mesh: &Mesh, i: u32) -> Vec3 {
    mesh.points[i as usize]
}

/// Which points of each body come together with which others: the place of a point in the net of all bodies.
struct Classes {
    parent: Vec<u32>,
    /// How many steps a point is away from its parent.
    shift: Vec<[i32; 3]>,
}

impl Classes {
    fn new(count: usize) -> Classes {
        Classes { parent: (0..count as u32).collect(), shift: vec![[0; 3]; count] }
    }

    fn of(&self, i: u32) -> (u32, [i32; 3]) {
        let (mut i, mut shift) = (i, [0; 3]);
        while self.parent[i as usize] != i {
            shift = add(shift, self.shift[i as usize]);
            i = self.parent[i as usize];
        }
        (i, shift)
    }

    /// Says that `b` is `way` steps from `a`. False when it is known to be somewhere else.
    fn join(&mut self, a: u32, b: u32, way: [i32; 3]) -> bool {
        let ((a, from), (b, to)) = (self.of(a), self.of(b));
        // The root of b stands this far from the root of a
        let way = add(add(from, way), to.map(|n| -n));
        if a == b {
            return way == [0; 3];
        }
        // The lower number stays, whose place counts
        let (child, parent, way) = if a < b { (b, a, way) } else { (a, b, way.map(|n| -n)) };
        self.parent[child as usize] = parent;
        self.shift[child as usize] = way;
        true
    }
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

impl<'a> Net<'a> {
    pub fn new(bodies: &[Body], cell: &'a Cell) -> Net<'a> {
        Net { cell, meshes: bodies.iter().map(|body| body.mesh.clone()).collect() }
    }

    /// The sides of the bodies as they are, each body beside its own copy. `None` when a side of one has several surfaces,
    /// or when one of several bodies reaches only one of two sides, where it can touch the copy of another one.
    pub fn whole_sides(&self, shapes: &Shapes) -> Option<Vec<Patch>> {
        let is_flat = |number: &u32| matches!(shapes.surfaces.get(*number as usize), Some(Surface::Plane { .. }));
        let mut patches = Vec::new();
        for (body, mesh) in (0..).zip(&self.meshes) {
            let mut surfaces: Vec<[BTreeSet<u32>; 2]> = vec![Default::default(); self.cell.count];
            for (corners, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
                if let Some((step, high)) = self.cell.side(corners.map(|i| at(mesh, i))) {
                    surfaces[step][usize::from(high)].insert(surface);
                }
            }
            for (step, [low, high]) in surfaces.iter().enumerate() {
                match (low.len(), high.len()) {
                    (0, 0) => continue,
                    (0, _) | (_, 0) if self.meshes.len() == 1 => continue,
                    (1, 1) if low.iter().chain(high).all(is_flat) => {}
                    _ => return None,
                }
                let surfaces = [low.first().copied()?, high.first().copied()?];
                patches.push(Patch { step, bodies: [body, body], surfaces });
            }
        }
        Some(patches)
    }

    fn rim(&self, patch: &Patch, side: usize) -> Rim {
        rim(&self.meshes[patch.bodies[side] as usize], self.cell, patch.step, side == 1, patch.surfaces[side])
    }

    /// Makes both sides of each patch the same.
    pub fn fit(&mut self, patches: &[Patch]) -> std::result::Result<(), Mismatch> {
        let before: Vec<(f64, f64)> = self.meshes.iter().map(size).collect();
        for round in 0.. {
            if round == ROUNDS {
                return Err(fault("the points on the edges of the cell come to no end"));
            }
            let mut lacking: BTreeMap<(u32, Ends), Vec<(f64, Vec3)>> = BTreeMap::new();
            for patch in patches {
                self.compare(patch, &mut lacking)?;
            }
            if lacking.is_empty() {
                break;
            }
            self.insert(lacking);
        }
        self.settle(patches)?;
        for patch in patches {
            self.copy(patch)?;
        }
        for (mesh, (volume, area)) in self.meshes.iter().zip(before) {
            mesh.check().map_err(|why| fault(&format!("a body is open after its sides were made the same: {why}")))?;
            let now = size(mesh).0;
            // Points of round outlines moved from straight pieces to the curve
            if (now - volume).abs() > 0.1 * DISTANCE * area {
                return Err(fault(&format!("a body of {volume} mm³ has {now} after its sides were made the same")));
            }
        }
        Ok(())
    }

    /// Finds the points that one side of a patch has and the other lacks.
    fn compare(
        &self,
        patch: &Patch,
        lacking: &mut BTreeMap<(u32, Ends), Vec<(f64, Vec3)>>,
    ) -> std::result::Result<(), Mismatch> {
        let rims = [self.rim(patch, 0), self.rim(patch, 1)];
        for (own, other) in [(0, 1), (1, 0)] {
            let way = self.cell.steps[patch.step] * if own == 0 { 1.0 } else { -1.0 };
            let [mesh, there] = [own, other].map(|side| &self.meshes[patch.bodies[side] as usize]);
            let mut near = Near::new(SAME);
            for edge in &rims[other].edges {
                near.number(at(there, edge[0]));
            }
            let mut points: Vec<u32> = rims[own].edges.iter().map(|edge| edge[0]).collect();
            points.sort_unstable();
            points.dedup();
            for p in points.into_iter().map(|i| at(mesh, i) + way) {
                if near.find(p).is_some() {
                    continue;
                }
                let mut best: Option<(f64, f64, [u32; 2])> = None;
                for edge in &rims[other].edges {
                    let (far, share) = beside(p, edge.map(|i| at(there, i)));
                    if best.is_none_or(|(least, ..)| far < least) {
                        best = Some((far, share, *edge));
                    }
                }
                let Some((_, share, [a, b])) = best.filter(|best| best.0 <= BESIDE) else {
                    return Err(Mismatch::Outline(p - way));
                };
                let (ends, share) = if a < b { ([a, b], share) } else { ([b, a], 1.0 - share) };
                lacking.entry((patch.bodies[other], ends)).or_default().push((share, p));
            }
        }
        Ok(())
    }

    /// Puts points into edges, in all bodies that have the edge.
    fn insert(&mut self, lacking: BTreeMap<(u32, Ends), Vec<(f64, Vec3)>>) {
        // Bodies with a common face have the edge at the same place, and a body that touches itself has it twice
        let mut by_place: HashMap<[[u64; 3]; 2], Vec<Vec3>> = HashMap::new();
        for ((body, ends), mut points) in lacking {
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
            let ends = ends.map(|i| at(&self.meshes[body as usize], i));
            let (key, turned) = placed(ends);
            if turned {
                points.reverse();
            }
            let row = by_place.entry(key).or_default();
            // Two outlines can ask for the same points
            for (_, p) in points {
                if row.iter().all(|q| (*q - p).length() > SAME) {
                    row.push(p);
                }
            }
            let start = if turned { ends[1] } else { ends[0] };
            row.sort_by(|a, b| (*a - start).length().total_cmp(&(*b - start).length()));
        }
        for mesh in &mut self.meshes {
            let mut rows: HashMap<Ends, Vec<u32>> = HashMap::new();
            let mut made = Mesh { points: std::mem::take(&mut mesh.points), ..Mesh::default() };
            for (corners, &surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
                let mut on: [Vec<u32>; 3] = Default::default();
                for k in 0..3 {
                    let (a, b) = (corners[k], corners[(k + 1) % 3]);
                    let ends = [a.min(b), a.max(b)];
                    let (key, turned) = placed(ends.map(|i| at(&made, i)));
                    let Some(points) = by_place.get(&key) else { continue };
                    let row = rows.entry(ends).or_insert_with(|| {
                        let first = made.points.len() as u32;
                        made.points.extend(points);
                        (first..made.points.len() as u32).collect()
                    });
                    on[k] = if (a > b) == turned { row.clone() } else { row.iter().rev().copied().collect() };
                }
                cut_up(Studded { corners: *corners, on }, &made.points, &mut made.triangles);
                made.surfaces.resize(made.triangles.len(), surface);
            }
            *mesh = made;
        }
    }

    /// Moves all points that come together into places that are whole steps apart.
    fn settle(&mut self, patches: &[Patch]) -> std::result::Result<(), Mismatch> {
        // One number for each place in all of the bodies
        let mut numbers: HashMap<[u64; 3], u32> = HashMap::new();
        let mut places: Vec<Vec3> = Vec::new();
        let mut of: Vec<Vec<u32>> = Vec::with_capacity(self.meshes.len());
        for mesh in &self.meshes {
            let number = |p: &Vec3| {
                *numbers.entry(bits(*p)).or_insert_with(|| {
                    places.push(*p);
                    places.len() as u32 - 1
                })
            };
            of.push(mesh.points.iter().map(number).collect());
        }
        let mut classes = Classes::new(places.len());
        for patch in patches {
            let [low, high] = [self.rim(patch, 0), self.rim(patch, 1)];
            let [below, above] = patch.bodies.map(|body| &self.meshes[body as usize]);
            let numbers = patch.bodies.map(|body| &of[body as usize]);
            let mut near = Near::new(SAME);
            let mut known = Vec::new();
            for edge in &high.edges {
                if near.number(at(above, edge[0])) as usize == known.len() {
                    known.push(numbers[1][edge[0] as usize]);
                }
            }
            let mut way = [0; 3];
            way[patch.step] = 1;
            for edge in &low.edges {
                let p = at(below, edge[0]);
                let there = near.find(p + self.cell.steps[patch.step]).ok_or(Mismatch::Outline(p))?;
                if !classes.join(numbers[0][edge[0] as usize], known[there as usize], way) {
                    return Err(Mismatch::Outline(p));
                }
            }
        }
        for (mesh, of) in self.meshes.iter_mut().zip(&of) {
            for (p, &number) in mesh.points.iter_mut().zip(of) {
                let (first, shift) = classes.of(number);
                if first != number {
                    *p = places[first as usize] + self.cell.way(shift);
                }
            }
        }
        Ok(())
    }

    /// Gives the high side of a patch the triangles of the low one.
    fn copy(&mut self, patch: &Patch) -> std::result::Result<(), Mismatch> {
        let [low, high] = [self.rim(patch, 0), self.rim(patch, 1)];
        let step = self.cell.steps[patch.step];
        let [below, above] = patch.bodies.map(|body| &self.meshes[body as usize]);
        // An edge of the high side runs against its twin
        let mut near = Near::new(SAME);
        let mut edges: HashMap<[u32; 2], [u32; 2]> = HashMap::new();
        for &[a, b] in &high.edges {
            let key = [at(above, a), at(above, b)].map(|p| near.number(p));
            if edges.insert(key, [a, b]).is_some() {
                return Err(Mismatch::Outline(at(above, a)));
            }
        }
        let mut twin: HashMap<u32, u32> = HashMap::new();
        for &[a, b] in &low.edges {
            let found = [b, a].map(|i| near.find(at(below, i) + step));
            let [Some(from), Some(to)] = found else { return Err(Mismatch::Outline(at(below, a))) };
            let Some([from, to]) = edges.remove(&[from, to]) else { return Err(Mismatch::Outline(at(below, a))) };
            for (own, other) in [(b, from), (a, to)] {
                if *twin.entry(own).or_insert(other) != other {
                    return Err(fault("a side touches itself in a point where its twin does not"));
                }
            }
        }
        if let Some([a, _]) = edges.values().min() {
            return Err(Mismatch::Outline(at(above, *a)));
        }
        let (mut points, mut triangles) = (Vec::new(), Vec::new());
        let first = above.points.len() as u32;
        for &t in &low.triangles {
            let [a, b, c] = below.triangles[t as usize].map(|i| {
                *twin.entry(i).or_insert_with(|| {
                    points.push(at(below, i) + step);
                    first + points.len() as u32 - 1
                })
            });
            triangles.push([a, c, b]);
        }
        let mesh = &mut self.meshes[patch.bodies[1] as usize];
        let mut old = high.triangles.iter().copied().peekable();
        let mut made = Mesh { points: std::mem::take(&mut mesh.points), ..Mesh::default() };
        for (t, (corners, surface)) in (0..).zip(mesh.triangles.iter().zip(&mesh.surfaces)) {
            if old.next_if_eq(&t).is_none() {
                made.triangles.push(*corners);
                made.surfaces.push(*surface);
            }
        }
        made.points.extend(points);
        made.triangles.extend(triangles);
        made.surfaces.resize(made.triangles.len(), patch.surfaces[1]);
        *mesh = made;
        Ok(())
    }

    /// The bodies as they are now, without points that no triangle has any more.
    pub fn bodies(self) -> Result<Vec<Body>> {
        let whole = |mesh: Mesh| {
            let all: Vec<u32> = (0..mesh.triangles.len() as u32).collect();
            Ok(Body { mesh: body::groups::only(&mesh, &all)?, solid: true })
        };
        self.meshes.into_iter().map(whole).collect()
    }
}

fn rim(mesh: &Mesh, cell: &Cell, step: usize, high: bool, surface: u32) -> Rim {
    let mut triangles = Vec::new();
    let mut edges = Vec::new();
    for (t, corners) in (0..).zip(&mesh.triangles) {
        if mesh.surfaces[t as usize] == surface && cell.side(corners.map(|i| at(mesh, i))) == Some((step, high)) {
            triangles.push(t);
            edges.extend((0..3).map(|k| [corners[k], corners[(k + 1) % 3]]));
        }
    }
    // What runs both ways lies inside
    edges.sort_unstable_by_key(|&[a, b]| (a.min(b), a.max(b), a > b));
    let edges = edges.chunk_by(|a, b| a[0].min(a[1]) == b[0].min(b[1]) && a[0].max(a[1]) == b[0].max(b[1]));
    Rim { triangles, edges: edges.filter(|same| same.len() == 1).map(|same| same[0]).collect() }
}

/// Pairs the faces on two sides: those that have the same area and the same middle, one step apart.
pub fn paired(
    all: &[Body],
    cell: &Cell,
    step: usize,
    bodies: [u32; 2],
    low: &[u32],
    high: &[u32],
) -> Result<Vec<Patch>> {
    // The area of a face and its middle, on the low side
    let look = |side: usize, surface: u32| {
        let mesh = &all[bodies[side] as usize].mesh;
        let rim = rim(mesh, cell, step, side == 1, surface);
        let (mut area, mut middle) = (0.0, Vec3::ZERO);
        for t in rim.triangles {
            let [a, b, c] = mesh.triangles[t as usize].map(|i| at(mesh, i));
            let own = (b - a).cross(c - a).length();
            (area, middle) = (area + own, middle + (a + b + c) * (own / 3.0));
        }
        (surface, area, middle / area - if side == 1 { cell.steps[step] } else { Vec3::ZERO })
    };
    let mut left: Vec<(u32, f64, Vec3)> = high.iter().map(|&surface| look(1, surface)).collect();
    let mut patches = Vec::new();
    for (surface, area, middle) in low.iter().map(|&surface| look(0, surface)) {
        // Round outlines can have other corners on the two sides, so that only the nearest one counts
        let off = |other: &(u32, f64, Vec3)| (other.2 - middle).length() + (other.1 - area).abs() / area.sqrt();
        let best = (0..left.len()).min_by(|&a, &b| off(&left[a]).total_cmp(&off(&left[b])));
        let best = best.ok_or_else(|| Error::broken("periodic: a face on a side of the cell without its twin"))?;
        patches.push(Patch { step, bodies, surfaces: [surface, left.remove(best).0] });
    }
    if !left.is_empty() {
        return Err(Error::broken("periodic: a face on a side of the cell without its twin"));
    }
    Ok(patches)
}

/// The volume within the facets, and their area.
fn size(mesh: &Mesh) -> (f64, f64) {
    let from = mesh.points.first().copied().unwrap_or(Vec3::ZERO);
    let (mut volume, mut area) = (0.0, 0.0);
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| at(mesh, i) - from);
        volume += a.dot(b.cross(c)) / 6.0;
        area += (b - a).cross(c - a).length() / 2.0;
    }
    (volume, area)
}

fn bits(p: Vec3) -> [u64; 3] {
    // Both zeros are one place
    [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits())
}

/// The key of an edge by the places of its ends, and whether they were exchanged for it.
fn placed([a, b]: [Vec3; 2]) -> ([[u64; 3]; 2], bool) {
    let (a, b) = (bits(a), bits(b));
    if a <= b { ([a, b], false) } else { ([b, a], true) }
}
