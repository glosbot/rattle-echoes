// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The skin that a mesh began with: its smooth patches between lines, the lines themselves, and how long the sides of
//! new triangles may be at each place.

use crate::reduce::ground::{long, normal};
use crate::reduce::net::{Kind, Net, key};
use crate::unclean::Groups;
use body::Mesh;
use body::measure::Tree;
use num::{Error, Result, Vec3};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// A side may be so much longer for each millimetre from a place where it has to be short.
const GROWTH: f64 = 0.25;

/// A place on the old skin.
#[derive(Clone, Copy)]
pub struct Foot {
    pub place: Vec3,
    /// How the skin looks there: length 1, or 0 on a triangle without area.
    pub up: Vec3,
    /// The old triangle.
    pub triangle: u32,
}

/// A part of the skin without lines inside.
struct Patch {
    tree: Tree,
    /// The number of each of its triangles in the mesh.
    numbers: Vec<u32>,
}

/// A line between two corners, or a closed one.
struct Chain {
    tree: Tree,
    points: Vec<u32>,
}

pub struct Old<'a> {
    mesh: &'a Mesh,
    /// Unit normals.
    ups: Vec<Vec3>,
    /// The patch of each triangle.
    pub patch: Vec<u32>,
    patches: Vec<Patch>,
    /// The line that a point lies on, for points that may move along one.
    pub chain: Vec<u32>,
    chains: Vec<Chain>,
    /// The lines that are a single side between two corners.
    pub straight: HashMap<[u32; 2], u32>,
    /// How long sides may be at each old point.
    pub sizes: Vec<f64>,
}

impl<'a> Old<'a> {
    pub fn new(mesh: &'a Mesh, net: &Net) -> Result<Old<'a>> {
        let ups = mesh.triangles.iter().map(|t| normal(t.map(|p| mesh.points[p as usize])).unit());
        let ups = ups.map(|up| up.unwrap_or(Vec3::ZERO)).collect();
        let (patch, patches) = patches(mesh, net)?;
        let (chain, chains) = chains(net)?;
        let mut old = Old { mesh, ups, patch, patches, chain, chains, straight: HashMap::new(), sizes: Vec::new() };
        for t in &mesh.triangles {
            for ends in [0, 1, 2].map(|k| key(t[k], t[(k + 1) % 3])) {
                let corners = ends.iter().all(|&p| net.kinds[p as usize] == Kind::Corner);
                if corners && net.is_line(ends[0], ends[1]) && !old.straight.contains_key(&ends) {
                    old.straight.insert(ends, old.chains.len() as u32);
                    old.chains.push(chain_of(net, ends.to_vec())?);
                }
            }
        }
        Ok(old)
    }

    /// The nearest place in a patch.
    pub fn foot(&self, patch: u32, p: Vec3) -> Foot {
        let own = &self.patches[patch as usize];
        let near = own.tree.nearest(p);
        let triangle = own.numbers[near.triangle as usize];
        Foot { place: near.point, up: self.ups[triangle as usize], triangle }
    }

    /// The nearest place on a line, and how long sides may be there.
    pub fn on_line(&self, chain: u32, p: Vec3) -> (Vec3, f64) {
        let own = &self.chains[chain as usize];
        let near = own.tree.nearest(p);
        let [a, b] = [0, 1].map(|i| own.points[near.triangle as usize + i]);
        let [p, q] = [a, b].map(|i| self.mesh.points[i as usize]);
        let share = if p == q { 0.0 } else { long(near.point - p) / long(q - p) };
        (near.point, self.sizes[a as usize] * (1.0 - share) + self.sizes[b as usize] * share)
    }

    /// How long sides may be at a place in an old triangle.
    pub fn size(&self, foot: &Foot) -> f64 {
        let t = self.mesh.triangles[foot.triangle as usize];
        let corners = t.map(|p| self.mesh.points[p as usize]);
        let up = self.ups[foot.triangle as usize];
        let shares = [0, 1, 2].map(|k| {
            let (a, b) = (corners[(k + 1) % 3], corners[(k + 2) % 3]);
            (b - a).cross(foot.place - a).dot(up).max(0.0)
        });
        let sum: f64 = shares.iter().sum();
        let sizes = t.map(|p| self.sizes[p as usize]);
        if sum > 0.0 {
            sizes.iter().zip(shares).map(|(size, share)| size * share / sum).sum()
        } else {
            sizes.into_iter().fold(f64::INFINITY, f64::min)
        }
    }

    /// Sides that keep a flat triangle within a distance of a skin that bends as the old one does (M. Dunyach et al.,
    /// "Adaptive remeshing for real-time mesh deformation", 2013), between the two given lengths.
    pub fn measure(&mut self, net: &Net, within: f64, [finest, longest]: [f64; 2]) {
        let mesh = self.mesh;
        let mut bends = vec![0.0f64; mesh.points.len()];
        // The normals of a point in each of its patches
        let mut ups: Vec<(u32, u32, Vec3)> = Vec::with_capacity(3 * mesh.triangles.len());
        for (i, t) in mesh.triangles.iter().enumerate() {
            let corners = t.map(|p| mesh.points[p as usize]);
            for k in 0..3 {
                let (a, b) = (corners[(k + 1) % 3] - corners[k], corners[(k + 2) % 3] - corners[k]);
                let angle = a.cross(b).length().atan2(a.dot(b));
                ups.push((t[k], self.patch[i], self.ups[i] * angle));
            }
        }
        ups.sort_by_key(|(p, patch, _)| (*p, *patch));
        for same in ups.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            let (p, patch) = (same[0].0, same[0].1);
            let Some(up) = same.iter().fold(Vec3::ZERO, |sum, own| sum + own.2).unit() else { continue };
            let here = mesh.points[p as usize];
            for &t in net.around[p as usize].iter().filter(|&&t| self.patch[t as usize] == patch) {
                for q in mesh.triangles[t as usize].into_iter().filter(|&q| q != p) {
                    let way = mesh.points[q as usize] - here;
                    let bend = 2.0 * up.dot(way).abs() / way.dot(way);
                    if bend.is_finite() {
                        bends[p as usize] = bends[p as usize].max(bend);
                    }
                }
            }
        }
        // Lines have a bend of their own; a side along them is a chord
        for chain in &self.chains {
            for three in chain.points.windows(3) {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.points[three[i] as usize]);
                let (from, to) = (b - a, c - b);
                let bend = 2.0 * from.cross(to).length() / (long(from) * long(to) * long(c - a));
                if bend.is_finite() {
                    bends[three[1] as usize] = bends[three[1] as usize].max(bend * 4.0 / 3.0);
                }
            }
        }
        // An even triangle on a ball lies s² / 6 r beside it in its middle. A part is left for the bend between points
        let size = |bend: f64| (6.0 * 0.6 * within / bend).sqrt().clamp(finest, longest);
        self.sizes = bends.into_iter().map(size).collect();
        self.graded(net);
    }

    /// Lets sizes grow only slowly from place to place.
    pub fn graded(&mut self, net: &Net) {
        let mut heap: BinaryHeap<Small> =
            self.sizes.iter().enumerate().map(|(p, &size)| Small { size, p: p as u32 }).collect();
        while let Some(Small { size, p }) = heap.pop() {
            if size > self.sizes[p as usize] {
                continue;
            }
            for &t in &net.around[p as usize] {
                for q in self.mesh.triangles[t as usize].into_iter().filter(|&q| q != p) {
                    let way = self.mesh.points[q as usize] - self.mesh.points[p as usize];
                    let most = size + GROWTH * long(way);
                    if most < self.sizes[q as usize] {
                        self.sizes[q as usize] = most;
                        heap.push(Small { size: most, p: q });
                    }
                }
            }
        }
    }
}

/// The smallest is the largest, for a heap that gives the largest first.
struct Small {
    size: f64,
    p: u32,
}
impl PartialEq for Small {
    fn eq(&self, other: &Small) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Small {}
impl PartialOrd for Small {
    fn partial_cmp(&self, other: &Small) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Small {
    fn cmp(&self, other: &Small) -> Ordering {
        other.size.total_cmp(&self.size).then(other.p.cmp(&self.p))
    }
}

fn patches(mesh: &Mesh, net: &Net) -> Result<(Vec<u32>, Vec<Patch>)> {
    let mut groups = Groups::new(mesh.triangles.len());
    for (t, beside) in crate::reduce::ground::beside(&mesh.triangles).iter().enumerate() {
        for k in 0..3 {
            let corners = mesh.triangles[t];
            if beside[k] != u32::MAX && !net.is_line(corners[k], corners[(k + 1) % 3]) {
                groups.join(t as u32, beside[k]);
            }
        }
    }
    let mut names = vec![u32::MAX; mesh.triangles.len()];
    let mut members: Vec<Vec<u32>> = Vec::new();
    let mut patch = Vec::with_capacity(mesh.triangles.len());
    for t in 0..mesh.triangles.len() as u32 {
        let name = &mut names[groups.of(t) as usize];
        if *name == u32::MAX {
            *name = members.len() as u32;
            members.push(Vec::new());
        }
        members[*name as usize].push(t);
        patch.push(*name);
    }
    let made = members.into_iter().map(|numbers| {
        // Only the points that it uses, for a mesh of thousands of patches
        let mut points: Vec<u32> = numbers.iter().flat_map(|&t| mesh.triangles[t as usize]).collect();
        points.sort_unstable();
        points.dedup();
        let place = |p: u32| points.binary_search(&p).map_or(0, |i| i as u32);
        let own = Mesh {
            triangles: numbers.iter().map(|&t| mesh.triangles[t as usize].map(place)).collect(),
            surfaces: vec![0; numbers.len()],
            points: points.iter().map(|&p| mesh.points[p as usize]).collect(),
        };
        Ok(Patch { tree: Tree::new(&own)?, numbers })
    });
    Ok((patch, made.collect::<Result<_>>()?))
}

fn chains(net: &Net) -> Result<(Vec<u32>, Vec<Chain>)> {
    let mut chain = vec![u32::MAX; net.points.len()];
    let mut chains: Vec<Chain> = Vec::new();
    let next = |p: u32, before: u32| net.neighbours(p).into_iter().find(|&q| q != before && net.is_line(p, q));
    for first in 0..net.points.len() as u32 {
        if net.kinds[first as usize] != Kind::Line || chain[first as usize] != u32::MAX {
            continue;
        }
        let Some(one) = net.neighbours(first).into_iter().find(|&q| net.is_line(first, q)) else { continue };
        // Back to where the line begins, or once around
        let (mut before, mut from) = (first, one);
        while net.kinds[from as usize] == Kind::Line && from != first {
            let Some(q) = next(from, before) else { break };
            (before, from) = (from, q);
        }
        let mut points = vec![from, before];
        let is_open = |p: u32| net.kinds[p as usize] == Kind::Line;
        while is_open(points[points.len() - 1]) && points[points.len() - 1] != from {
            let count = points.len();
            let Some(q) = next(points[count - 1], points[count - 2]) else { break };
            points.push(q);
        }
        for &p in points.iter().filter(|&&p| is_open(p)) {
            chain[p as usize] = chains.len() as u32;
        }
        chains.push(chain_of(net, points)?);
    }
    Ok((chain, chains))
}

fn chain_of(net: &Net, points: Vec<u32>) -> Result<Chain> {
    let places: Vec<Vec3> = points.iter().map(|&p| net.points[p as usize]).collect();
    let tree = Tree::line(&places).ok_or_else(|| Error::broken("a line of a mesh has no points"))?;
    Ok(Chain { tree, points })
}
