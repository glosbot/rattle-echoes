// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies for the tests, their measures, and numbers that look random but are the same in every run.

use body::solid::{self, Fault};
use body::{Mesh, Shapes};
use geom::{Frame, Surface};
use num::Vec3;

// The operations on meshes whose surfaces are only numbers.

pub fn join(a: &Mesh, b: &Mesh) -> Result<Mesh, Fault> {
    solid::join(&[], a, b)
}

pub fn join_all(bodies: &[&Mesh]) -> Result<Mesh, Fault> {
    solid::join_all(&[], bodies)
}

pub fn cut(body: &Mesh, tools: &[&Mesh]) -> Result<Mesh, Fault> {
    solid::cut(&[], body, tools)
}

pub fn intersect(a: &Mesh, b: &Mesh) -> Result<Mesh, Fault> {
    solid::intersect(&[], a, b)
}

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A straight body over a convex polygon that goes counter-clockwise seen from above. Surfaces: `first` below, then
/// above, then one per side.
pub fn prism(base: &[(f64, f64)], low: f64, high: f64, first: u32) -> Mesh {
    let n = base.len() as u32;
    let mut mesh = Mesh::default();
    for z in [low, high] {
        mesh.points.extend(base.iter().map(|&(x, y)| v(x, y, z)));
    }
    let mut add = |t: [u32; 3], surface: u32| {
        mesh.triangles.push(t);
        mesh.surfaces.push(first + surface);
    };
    for i in 1..n - 1 {
        add([0, i + 1, i], 0);
        add([n, n + i, n + i + 1], 1);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        add([i, j, n + j], 2 + i);
        add([i, n + j, n + i], 2 + i);
    }
    mesh
}

pub fn cube(low: [f64; 3], high: [f64; 3], first: u32) -> Mesh {
    let base = [(low[0], low[1]), (high[0], low[1]), (high[0], high[1]), (low[0], high[1])];
    prism(&base, low[2], high[2], first)
}

/// Gives a prism over `sides` points one more point in the middle of each edge of its top or its bottom, where `place`
/// says. The end gets an ear there, a triangle without height if the point stays on the edge.
pub fn add_ears(mesh: &mut Mesh, sides: u32, top: bool, place: impl Fn(Vec3, Vec3) -> Vec3) {
    let n = sides;
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b, tip, own) = if top { (n + j, n + i, i, 1) } else { (i, j, n + j, 0) };
        let side = (2 * (n - 2) + 2 * i + own) as usize;
        let middle = mesh.points.len() as u32;
        mesh.points.push(place(mesh.points[a as usize], mesh.points[b as usize]));
        mesh.triangles[side] = [a, middle, tip];
        mesh.triangles.extend([[middle, b, tip], [a, b, middle]]);
        mesh.surfaces.extend([mesh.surfaces[side], mesh.surfaces[own as usize]]);
    }
}

/// All its sides are one surface.
pub fn cylinder(x: f64, y: f64, radius: f64, sides: u32, low: f64, high: f64, first: u32) -> Mesh {
    let point = |i: u32| {
        let angle = std::f64::consts::TAU * i as f64 / sides as f64;
        (x + radius * angle.cos(), y + radius * angle.sin())
    };
    let base: Vec<(f64, f64)> = (0..sides).map(point).collect();
    let mut mesh = prism(&base, low, high, first);
    for surface in &mut mesh.surfaces {
        *surface = (*surface).min(first + 2);
    }
    mesh
}

pub fn volume(mesh: &Mesh) -> f64 {
    let from = mesh.points.first().copied().unwrap_or(Vec3::ZERO);
    let part = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize] - from);
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(part).sum()
}

pub fn area(mesh: &Mesh) -> f64 {
    let part = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        (b - a).cross(c - a).length() / 2.0
    };
    mesh.triangles.iter().map(part).sum()
}

/// The box around it: low and high.
pub fn extent(mesh: &Mesh) -> [Vec3; 2] {
    let mut low = v(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut high = -low;
    for p in &mesh.points {
        low = v(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        high = v(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    [low, high]
}

/// The numbers of the surfaces, each once.
pub fn surfaces(mesh: &Mesh) -> Vec<u32> {
    let mut surfaces = mesh.surfaces.clone();
    surfaces.sort_unstable();
    surfaces.dedup();
    surfaces
}

pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    /// From 0 to `count` - 1.
    pub fn below(&mut self, count: u64) -> u64 {
        self.next() % count
    }
}

/// The table for bodies of flat faces: each surface is the plane of the first triangle that names it. Numbers between them
/// that nothing names are planes far away.
pub fn planes(bodies: &[&Mesh]) -> Shapes {
    let named = || bodies.iter().flat_map(|mesh| mesh.triangles.iter().zip(&mesh.surfaces).map(move |one| (mesh, one)));
    let count = named().map(|(_, (_, surface))| surface + 1).max().unwrap_or(0);
    let plane = |number: u32| {
        let found = named().find(|(_, (_, surface))| **surface == number).map(|(mesh, (t, _))| {
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            Frame::around(a, (b - a).cross(c - a)).unwrap()
        });
        Surface::Plane { frame: found.unwrap_or(Frame { origin: v(0.0, 0.0, 1e3 + number as f64), ..Frame::WORLD }) }
    };
    Shapes { surfaces: (0..count).map(plane).collect(), ..Shapes::default() }
}
