// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies whose size is known, and ways to move them.

use body::Mesh;
use num::{Matrix, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

pub fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Whether two numbers agree within 1e-12 of `size`.
pub fn near(a: f64, b: f64, size: f64) -> bool {
    (a - b).abs() <= 1e-12 * size
}

pub fn near_point(a: Vec3, b: Vec3, size: f64) -> bool {
    near(a.x, b.x, size) && near(a.y, b.y, size) && near(a.z, b.z, size)
}

/// A body made of quadrangles and triangles; each entry names its surface.
#[derive(Default)]
struct Builder {
    mesh: Mesh,
}

impl Builder {
    fn point(&mut self, p: Vec3) -> u32 {
        self.mesh.points.push(p);
        self.mesh.points.len() as u32 - 1
    }

    fn triangle(&mut self, surface: u32, corners: [u32; 3]) {
        self.mesh.triangles.push(corners);
        self.mesh.surfaces.push(surface);
    }

    fn quad(&mut self, surface: u32, [a, b, c, d]: [u32; 4]) {
        self.triangle(surface, [a, b, c]);
        self.triangle(surface, [a, c, d]);
    }
}

/// Stands on a convex outline that turns counter-clockwise. The side from corner i has the surface i; the bottom and
/// the top come after the last side.
pub fn prism(outline: &[Vec2], low: f64, high: f64) -> Mesh {
    let n = outline.len() as u32;
    let mut b = Builder::default();
    for z in [low, high] {
        for p in outline {
            b.point(v(p.x, p.y, z));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        b.quad(i, [i, j, n + j, n + i]);
    }
    for i in 1..n - 1 {
        b.triangle(n, [0, i + 1, i]);
        b.triangle(n + 1, [n, n + i, n + i + 1]);
    }
    b.mesh
}

/// Surfaces 0 to 5: front (-y), right (+x), back (+y), left (-x), bottom, top.
pub fn block(min: Vec3, max: Vec3) -> Mesh {
    let corner = Vec2::new;
    prism(&[corner(min.x, min.y), corner(max.x, min.y), corner(max.x, max.y), corner(min.x, max.y)], min.z, max.z)
}

pub fn circle(radius: f64, sides: usize, start: f64) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let (sin, cos) = (start + TAU * i as f64 / sides as f64).sin_cos();
            Vec2::new(radius * cos, radius * sin)
        })
        .collect()
}

/// A round bar along z. Surface 0 is the round one, 1 the bottom, 2 the top.
pub fn bar(radius: f64, sides: usize, low: f64, high: f64) -> Mesh {
    let mut mesh = prism(&circle(radius, sides, 0.0), low, high);
    for surface in &mut mesh.surfaces {
        *surface = surface.saturating_sub(sides as u32 - 1);
    }
    mesh
}

/// Between two outlines with the same number of corners. `outer` and `inner` name the surface of each side; the bottom
/// is surface 5, the top 6.
pub fn tube(
    outer: &[Vec2],
    inner: &[Vec2],
    low: f64,
    high: f64,
    outer_surface: impl Fn(u32) -> u32,
    inner_surface: impl Fn(u32) -> u32,
) -> Mesh {
    let n = outer.len() as u32;
    let mut b = Builder::default();
    for (outline, z) in [(outer, low), (outer, high), (inner, low), (inner, high)] {
        for p in outline {
            b.point(v(p.x, p.y, z));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        b.quad(outer_surface(i), [i, j, n + j, n + i]);
        b.quad(inner_surface(i), [2 * n + j, 2 * n + i, 3 * n + i, 3 * n + j]);
        b.quad(5, [j, i, 2 * n + i, 2 * n + j]);
        b.quad(6, [n + i, n + j, 3 * n + j, 3 * n + i]);
    }
    b.mesh
}

/// The outline of a square around the origin, with `steps` stretches on each side.
pub fn square(half: f64, steps: usize) -> Vec<Vec2> {
    let corners = [Vec2::new(-half, -half), Vec2::new(half, -half), Vec2::new(half, half), Vec2::new(-half, half)];
    (0..4 * steps)
        .map(|i| {
            let (from, to) = (corners[i / steps], corners[(i / steps + 1) % 4]);
            from + (to - from) * ((i % steps) as f64 / steps as f64)
        })
        .collect()
}

/// A block of 2 half x 2 half x (high - low) with a round hole of `4 * steps` sides along z. Surfaces 0 to 3 are the
/// sides, 4 is the hole, 5 the bottom, 6 the top.
pub fn drilled(half: f64, radius: f64, steps: usize, low: f64, high: f64) -> Mesh {
    let hole = circle(radius, 4 * steps, -0.75 * PI);
    tube(&square(half, steps), &hole, low, high, |i| i / steps as u32, |_| 4)
}

pub fn tetrahedron([a, b, c, d]: [Vec3; 4]) -> Mesh {
    Mesh {
        points: vec![a, b, c, d],
        triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
        surfaces: vec![0, 1, 2, 3],
    }
}

/// The heights and radii of the rings of `ball`, from the lower to the upper pole.
pub fn ball_rings(radius: f64, rings: usize) -> Vec<(f64, f64)> {
    (0..=rings)
        .map(|i| {
            let (sin, cos) = (PI * i as f64 / rings as f64).sin_cos();
            (-radius * cos, if i == 0 || i == rings { 0.0 } else { radius * sin })
        })
        .collect()
}

/// A ball around the origin with facets between circles of latitude; surface 0.
pub fn ball(radius: f64, rings: usize, sides: usize) -> Mesh {
    let mut b = Builder::default();
    let heights = ball_rings(radius, rings);
    let bottom = b.point(v(0.0, 0.0, -radius));
    for &(z, out) in &heights[1..rings] {
        for p in circle(out, sides, 0.0) {
            b.point(v(p.x, p.y, z));
        }
    }
    let top = b.point(v(0.0, 0.0, radius));
    let n = sides as u32;
    let ring = |r: u32, i: u32| 1 + r * n + i % n;
    for i in 0..n {
        b.triangle(0, [bottom, ring(0, i + 1), ring(0, i)]);
        for r in 0..rings as u32 - 2 {
            b.quad(0, [ring(r, i), ring(r, i + 1), ring(r + 1, i + 1), ring(r + 1, i)]);
        }
        b.triangle(0, [top, ring(rings as u32 - 2, i), ring(rings as u32 - 2, i + 1)]);
    }
    b.mesh
}

/// A plate with `cells` x `cells` round holes of 3 mm radius, each in a cell of 10 mm, as one closed body. Surfaces 0
/// to 3 are the sides, 4 is the bottom, 5 the top, and the holes follow row by row.
pub fn plate(cells: usize, steps: usize, thickness: f64) -> Mesh {
    let mut b = Builder::default();
    let mut known: BTreeMap<(usize, usize, usize), u32> = BTreeMap::new();
    let width = cells * steps;
    let mut grid = |b: &mut Builder, x: usize, y: usize, top: usize| {
        *known.entry((x, y, top)).or_insert_with(|| {
            let step = 10.0 / steps as f64;
            b.point(v(x as f64 * step, y as f64 * step, top as f64 * thickness))
        })
    };
    let n = 4 * steps;
    let hole = circle(3.0, n, -0.75 * PI);
    // The way around a cell, as in `square`.
    let around = |i: usize| match (i / steps, i % steps) {
        (0, t) => (t, 0),
        (1, t) => (steps, t),
        (2, t) => (steps - t, steps),
        (_, t) => (0, steps - t),
    };
    for row in 0..cells {
        for column in 0..cells {
            let middle = v(10.0 * column as f64 + 5.0, 10.0 * row as f64 + 5.0, 0.0);
            let mut outer = [Vec::new(), Vec::new()];
            let mut inner = [Vec::new(), Vec::new()];
            for top in 0..2 {
                for (i, p) in hole.iter().enumerate() {
                    let (x, y) = around(i);
                    outer[top].push(grid(&mut b, column * steps + x, row * steps + y, top));
                    inner[top].push(b.point(middle + v(p.x, p.y, top as f64 * thickness)));
                }
            }
            for i in 0..n {
                let j = (i + 1) % n;
                b.quad(4, [outer[0][j], outer[0][i], inner[0][i], inner[0][j]]);
                b.quad(5, [outer[1][i], outer[1][j], inner[1][j], inner[1][i]]);
                b.quad(6 + (row * cells + column) as u32, [inner[0][j], inner[0][i], inner[1][i], inner[1][j]]);
            }
        }
    }
    for i in 0..width {
        for (surface, from, to) in [
            (0, (i, 0), (i + 1, 0)),
            (1, (width, i), (width, i + 1)),
            (2, (i + 1, width), (i, width)),
            (3, (0, i + 1), (0, i)),
        ] {
            let mut at = |(x, y): (usize, usize), top| grid(&mut b, x, y, top);
            let side = [at(from, 0), at(to, 0), at(to, 1), at(from, 1)];
            b.quad(surface, side);
        }
    }
    b.mesh
}

/// Several bodies as one, which do not have to touch.
pub fn together(bodies: &[Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for body in bodies {
        let base = all.points.len() as u32;
        all.points.extend(&body.points);
        all.triangles.extend(body.triangles.iter().map(|t| t.map(|point| point + base)));
        all.surfaces.extend(&body.surfaces);
    }
    all
}

/// The same body with its triangles facing the other way: together with a larger one it is a hollow in that.
pub fn inside_out(mut mesh: Mesh) -> Mesh {
    for triangle in &mut mesh.triangles {
        triangle.swap(1, 2);
    }
    mesh
}

pub fn moved(mut mesh: Mesh, by: &Matrix) -> Mesh {
    for p in &mut mesh.points {
        *p = by.point(*p);
    }
    mesh
}

pub fn shift(x: f64, y: f64, z: f64) -> Matrix {
    Matrix { origin: v(x, y, z), ..Matrix::IDENTITY }
}

pub fn scale(factor: f64) -> Matrix {
    Matrix { x: Vec3::X * factor, y: Vec3::Y * factor, z: Vec3::Z * factor, origin: Vec3::ZERO }
}

/// A turn around an axis through the origin.
pub fn turn(axis: Vec3, angle: f64) -> Matrix {
    let axis = axis.unit().unwrap();
    let (sin, cos) = angle.sin_cos();
    let image = |e: Vec3| e * cos + axis.cross(e) * sin + axis * (axis.dot(e) * (1.0 - cos));
    Matrix { x: image(Vec3::X), y: image(Vec3::Y), z: image(Vec3::Z), origin: Vec3::ZERO }
}

/// Numbers between 0 and 1 that look random and are the same in every run.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A point in the cube from -half to half.
    pub fn point(&mut self, half: f64) -> Vec3 {
        v(self.next() - 0.5, self.next() - 0.5, self.next() - 0.5) * (2.0 * half)
    }

    /// Any turn, then a shift by up to `far` along each axis.
    pub fn place(&mut self, far: f64) -> Matrix {
        let turn = turn(self.point(1.0) + v(0.0, 0.0, 1e-3), TAU * self.next());
        Matrix { origin: self.point(far), ..turn }
    }
}
