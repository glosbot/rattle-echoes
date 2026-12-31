// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far the points of a flat piece lie from a skin at most, without missing any of them.
//!
//! The distance to one triangle is a convex function, so over a flat piece with straight sides it is largest at a corner.
//! A piece is therefore cut along the planes between the triangles under it until each part belongs to one of them. Where
//! the parts still disagree, they are halved. (After M. Tang, M. Lee, Y. Kim, "Interactive Hausdorff distance computation
//! for general polygonal models", 2009.)

use body::{Mesh, measure::Tree};
use num::{Result, Vec3};

/// The square root of the square: shorter to compute than `Vec3::length`, for numbers of a usual size.
pub fn long(v: Vec3) -> f64 {
    v.dot(v).sqrt()
}

/// The point of a triangle that is nearest to another one (C. Ericson, "Real-Time Collision Detection", 2005). Also right
/// for a triangle that is only a line or a point.
pub fn nearest(p: Vec3, &[a, b, c]: &[Vec3; 3]) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let sum = va + vb + vc;
    a + ab * (vb / sum) + ac * (vc / sum)
}

/// A plane through a point.
type Fence = (Vec3, Vec3);

/// Triangles that can be asked for the nearest one.
pub trait Ground {
    /// The number of the nearest triangle, and how far it is.
    fn nearest(&self, p: Vec3) -> (u32, f64);
    fn triangle(&self, number: u32) -> [Vec3; 3];
    /// The planes at the three sides of a triangle, looking towards it.
    fn fences(&self, number: u32) -> [Fence; 3];
}

/// A whole mesh.
pub struct Skin {
    pub corners: Vec<[Vec3; 3]>,
    normals: Vec<Vec3>,
    beside: Vec<[u32; 3]>,
    tree: Tree,
}

/// For each side of each triangle, from corner k to the next, the triangle beside it. `u32::MAX`: none, or several.
pub fn beside(triangles: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut sides: Vec<(u32, u32, u32)> = Vec::with_capacity(3 * triangles.len());
    for (i, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            sides.push((a.min(b), a.max(b), 3 * i as u32 + k as u32));
        }
    }
    sides.sort_unstable();
    let mut beside = vec![[u32::MAX; 3]; triangles.len()];
    for same in sides.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        if let [(_, _, one), (_, _, two)] = *same {
            beside[one as usize / 3][one as usize % 3] = two / 3;
            beside[two as usize / 3][two as usize % 3] = one / 3;
        }
    }
    beside
}

/// The direction in which a triangle looks, as long as twice its area.
pub fn normal([a, b, c]: [Vec3; 3]) -> Vec3 {
    (b - a).cross(c - a)
}

impl Skin {
    /// The mesh has triangles, and two at each side at most.
    pub fn new(mesh: &Mesh) -> Result<Skin> {
        let corners: Vec<[Vec3; 3]> =
            mesh.triangles.iter().map(|t| t.map(|corner| mesh.points[corner as usize])).collect();
        let normals = corners.iter().map(|t| normal(*t).unit().unwrap_or(Vec3::ZERO)).collect();
        Ok(Skin { corners, normals, beside: beside(&mesh.triangles), tree: Tree::new(mesh)? })
    }

    /// The nearest point of the skin.
    pub fn foot(&self, p: Vec3) -> body::measure::Nearest {
        self.tree.nearest(p)
    }
}

/// The plane in the middle between a triangle and its neighbour, through the side from `a` to `b`.
fn fence(a: Vec3, b: Vec3, own: Vec3, other: Vec3) -> Fence {
    let middle = own + other;
    let up = if middle.dot(middle) > 1e-6 { middle } else { own };
    (a, up.cross(b - a))
}

impl Ground for Skin {
    fn nearest(&self, p: Vec3) -> (u32, f64) {
        let near = self.tree.nearest(p);
        (near.triangle, near.distance)
    }

    fn triangle(&self, number: u32) -> [Vec3; 3] {
        self.corners[number as usize]
    }

    fn fences(&self, number: u32) -> [Fence; 3] {
        let corners = self.corners[number as usize];
        let own = self.normals[number as usize];
        [0, 1, 2].map(|k| {
            let other = self.beside[number as usize][k];
            let other = if other == u32::MAX { Vec3::ZERO } else { self.normals[other as usize] };
            fence(corners[k], corners[(k + 1) % 3], own, other)
        })
    }
}

/// A few triangles.
pub struct Few<'a>(pub &'a [[Vec3; 3]]);

impl Ground for Few<'_> {
    fn nearest(&self, p: Vec3) -> (u32, f64) {
        let mut best = (0, f64::INFINITY);
        for (i, triangle) in self.0.iter().enumerate() {
            let way = p - nearest(p, triangle);
            let square = way.dot(way);
            if square < best.1 {
                best = (i as u32, square);
            }
        }
        (best.0, best.1.sqrt())
    }

    fn triangle(&self, number: u32) -> [Vec3; 3] {
        self.0[number as usize]
    }

    fn fences(&self, number: u32) -> [Fence; 3] {
        let corners = self.0[number as usize];
        let own = normal(corners);
        [0, 1, 2].map(|k| (corners[k], own.cross(corners[(k + 1) % 3] - corners[k])))
    }
}

/// What is known of a largest distance.
#[derive(Clone, Copy, Debug, Default)]
pub struct Far {
    /// A point that was looked at lies this far away.
    pub least: f64,
    /// No point lies farther.
    pub most: f64,
}

/// Adds the points of a triangle to a largest distance from the ground, so that `most` is at most `near` above `least`.
/// Ends early when some point lies farther than `stop`. `None` after `steps` pieces.
pub fn farthest(
    ground: &impl Ground,
    triangle: [Vec3; 3],
    mut far: Far,
    (near, stop): (f64, f64),
    mut steps: usize,
) -> Option<Far> {
    let mut open: Vec<Vec<Vec3>> = vec![triangle.to_vec()];
    while let Some(piece) = open.pop() {
        steps = steps.checked_sub(1)?;
        let middle = piece.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / piece.len() as f64;
        let (number, distance) = ground.nearest(middle);
        far.least = far.least.max(distance);
        if far.least > stop {
            return Some(Far { most: f64::INFINITY, ..far });
        }
        let reach = piece.iter().map(|p| long(*p - middle)).fold(0.0, f64::max);
        let under = ground.triangle(number);
        let high = piece.iter().map(|p| long(*p - nearest(*p, &under))).fold(0.0, f64::max).min(distance + reach);
        if high > far.least + near {
            for p in &piece {
                far.least = far.least.max(ground.nearest(*p).1);
            }
            if high > far.least + near {
                divide(piece, ground.fences(number), &mut open);
                continue;
            }
        }
        far.most = far.most.max(high);
    }
    Some(far)
}

/// Whether no point of a triangle lies farther than `limit` from the ground. Where that is too hard to tell within so many
/// steps the answer is no. `used` is told the numbers of the triangles that are near enough.
pub fn is_within(
    ground: &impl Ground,
    triangle: [Vec3; 3],
    limit: f64,
    mut steps: usize,
    mut used: impl FnMut(u32),
) -> bool {
    let fits = |piece: &[Vec3], under: &[Vec3; 3]| {
        piece.iter().all(|p| {
            let way = *p - nearest(*p, under);
            way.dot(way) <= limit * limit
        })
    };
    // Most need one step
    let (number, distance) = ground.nearest((triangle[0] + triangle[1] + triangle[2]) / 3.0);
    if distance > limit {
        return false;
    }
    if fits(&triangle, &ground.triangle(number)) {
        used(number);
        return true;
    }
    let mut open = Vec::new();
    divide(triangle.to_vec(), ground.fences(number), &mut open);
    while let Some(piece) = open.pop() {
        if steps == 0 {
            return false;
        }
        steps -= 1;
        let middle = piece.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / piece.len() as f64;
        let (number, distance) = ground.nearest(middle);
        if distance > limit {
            return false;
        }
        if fits(&piece, &ground.triangle(number)) {
            used(number);
        } else {
            divide(piece, ground.fences(number), &mut open);
        }
    }
    true
}

/// Cuts a piece along the three planes, or into halves when it lies on one side of all of them.
fn divide(piece: Vec<Vec3>, fences: [Fence; 3], open: &mut Vec<Vec<Vec3>>) {
    let count = open.len();
    let mut rest = piece;
    for fence in fences {
        let [inside, outside] = clip(&rest, fence);
        if inside.len() < 3 {
            rest = outside;
            break;
        }
        if outside.len() >= 3 {
            open.push(outside);
        }
        rest = inside;
    }
    if open.len() > count {
        open.push(rest);
        return;
    }
    // Across the longest way through it
    let (mut from, mut to) = (0, 0);
    let square = |i: usize, j: usize| (rest[i] - rest[j]).dot(rest[i] - rest[j]);
    for i in 0..rest.len() {
        for j in 0..i {
            if square(i, j) > square(from, to) {
                (from, to) = (i, j);
            }
        }
    }
    let halves = clip(&rest, ((rest[from] + rest[to]) / 2.0, rest[to] - rest[from]));
    open.extend(halves.into_iter().filter(|half| half.len() >= 3));
}

/// The parts of a flat piece before and behind a plane. Corners up to a billionth of its size beside the plane lie on it.
fn clip(piece: &[Vec3], (origin, up): Fence) -> [Vec<Vec3>; 2] {
    let mut parts = [Vec::with_capacity(piece.len() + 1), Vec::with_capacity(piece.len() + 1)];
    let over: Vec<f64> = piece.iter().map(|p| (*p - origin).dot(up)).collect();
    let most = over.iter().fold(0.0, |most: f64, x| most.max(x.abs()));
    let side = |x: f64| if x > 1e-9 * most { 1 } else { -i32::from(x < -1e-9 * most) };
    if !over.iter().any(|x| side(*x) < 0) {
        parts[0].extend_from_slice(piece);
        return parts;
    }
    if !over.iter().any(|x| side(*x) > 0) {
        parts[1].extend_from_slice(piece);
        return parts;
    }
    for i in 0..piece.len() {
        let j = (i + 1) % piece.len();
        let (here, next) = (side(over[i]), side(over[j]));
        if here >= 0 {
            parts[0].push(piece[i]);
        }
        if here <= 0 {
            parts[1].push(piece[i]);
        }
        if here * next < 0 {
            let p = piece[i] + (piece[j] - piece[i]) * (over[i] / (over[i] - over[j]));
            parts.iter_mut().for_each(|part| part.push(p));
        }
    }
    parts
}
