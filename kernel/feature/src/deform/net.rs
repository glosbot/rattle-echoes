// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A body pulled by a net of control points around it.
//!
//! The net fills a box. A point of the box follows the control points as a point of a Bézier volume does: with the shares
//! of Bernstein in each of the three directions (Sederberg and Parry, "Free-form deformation of solid geometric models",
//! 1986). So a net that is not pulled changes nothing, and the pull of each point is smooth and reaches everywhere.

use super::image::{Deformed, Rule, deformed};
use crate::checks::{finite, known};
use crate::moved::moved;
use body::measure::bounds;
use body::{Body, Shapes};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};

/// So many points a row can have. Each more lifts the degree by one.
const MOST: usize = 10;
/// A box is at least this wide in each direction, in millimetres.
const THIN: f64 = 1e-3;
/// By this share of its size a body may stick out of the box.
const OUTSIDE: f64 = 1e-6;
/// Points of the net count as moved all alike when they agree within this share of its size.
const ALIKE: f64 = 1e-14;

/// Control points around a body, in rows along x, y and z of a box.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlNet {
    frame: Frame,
    size: Vec3,
    counts: [usize; 3],
    points: Vec<Vec3>,
}

impl ControlNet {
    /// A net at rest around a body: its box is the smallest one along the axes of the frame that holds the body, and the
    /// points stand in it at even distances, `counts` of them in a row along x, y and z, each from 2 to 10.
    pub fn around(body: &Body, frame: &Frame, counts: [usize; 3]) -> Result<ControlNet> {
        let found = bounds(&body.mesh, frame)?;
        let frame = Frame { origin: frame.point(found.min), ..*frame };
        // A flat sheet has a box without a height
        let size = found.max - found.min;
        ControlNet::new(&frame, Vec3::new(size.x.max(THIN), size.y.max(THIN), size.z.max(THIN)), counts)
    }

    /// A net at rest in the box that begins in the origin of the frame and has this size along its axes, in millimetres.
    pub fn new(frame: &Frame, size: Vec3, counts: [usize; 3]) -> Result<ControlNet> {
        let sizes = [size.x, size.y, size.z];
        if !(finite(frame.origin) && finite(size) && sizes.iter().all(|size| *size >= THIN)) {
            return Err(Error::refused("a control net needs a box with three sizes above 0"));
        }
        if crate::checks::is_left_handed(frame) {
            return Err(Error::refused("a control net needs a right-handed frame"));
        }
        if !counts.iter().all(|count| (2..=MOST).contains(count)) {
            return Err(Error::refused(format!("a control net has from 2 to {MOST} points in a row, not {counts:?}")));
        }
        let mut net = ControlNet { frame: *frame, size, counts, points: Vec::new() };
        for i in 0..counts[0] {
            for j in 0..counts[1] {
                for k in 0..counts[2] {
                    net.points.push(net.rest([i, j, k]));
                }
            }
        }
        Ok(net)
    }

    /// How many points stand in a row along x, y and z.
    pub fn counts(&self) -> [usize; 3] {
        self.counts
    }

    /// A control point, by its place in the three rows. `None` outside of the net.
    pub fn point(&self, at: [usize; 3]) -> Option<Vec3> {
        self.points.get(self.number(at)?).copied()
    }

    /// Pulls one control point by a way, in millimetres.
    pub fn pull(&mut self, at: [usize; 3], by: Vec3) -> Result<()> {
        let number = self.number(at).filter(|_| finite(by));
        let number = number.ok_or_else(|| Error::refused(format!("the net has no point {at:?}, or no such way")))?;
        self.points[number] = self.points[number] + by;
        Ok(())
    }

    /// Puts every control point somewhere else: the function gets its place in the rows and where it is.
    pub fn change(&mut self, to: impl Fn([usize; 3], Vec3) -> Vec3) -> Result<()> {
        let [_, along_y, along_z] = self.counts;
        for (number, point) in self.points.iter_mut().enumerate() {
            let at = [number / (along_y * along_z), number / along_z % along_y, number % along_z];
            *point = to(at, *point);
        }
        if self.points.iter().all(|p| finite(*p)) {
            Ok(())
        } else {
            Err(Error::refused("a control point has a place that is not a number"))
        }
    }

    /// Where a point of space goes when it follows the net: a point of a drawing, or one of a cage in a sculpted form.
    pub fn place(&self, p: Vec3) -> Vec3 {
        self.follow(p)[0]
    }

    fn number(&self, [i, j, k]: [usize; 3]) -> Option<usize> {
        let [a, b, c] = self.counts;
        (i < a && j < b && k < c).then_some((i * b + j) * c + k)
    }

    /// Where a control point stands before it is pulled.
    fn rest(&self, at: [usize; 3]) -> Vec3 {
        let share = |axis: usize| at[axis] as f64 / (self.counts[axis] - 1) as f64;
        self.frame.point(Vec3::new(self.size.x * share(0), self.size.y * share(1), self.size.z * share(2)))
    }

    /// Where a point goes, and how that place moves with a millimetre along each axis of the frame.
    fn follow(&self, p: Vec3) -> [Vec3; 4] {
        let local = self.frame.local(p);
        let sizes = [self.size.x, self.size.y, self.size.z];
        let at = [local.x / sizes[0], local.y / sizes[1], local.z / sizes[2]];
        let shares = [0, 1, 2].map(|axis| bernstein(self.counts[axis], at[axis]));
        let mut result = [Vec3::ZERO; 4];
        let mut points = self.points.iter();
        for i in 0..self.counts[0] {
            for j in 0..self.counts[1] {
                for k in 0..self.counts[2] {
                    let Some(point) = points.next() else { return result };
                    let ([a, da], [b, db], [c, dc]) = (shares[0][i], shares[1][j], shares[2][k]);
                    let weights = [a * b * c, da * b * c / sizes[0], a * db * c / sizes[1], a * b * dc / sizes[2]];
                    for (sum, weight) in result.iter_mut().zip(weights) {
                        // From a point of the box, so that far from the origin no digits are lost
                        *sum = *sum + (*point - self.frame.origin) * weight;
                    }
                }
            }
        }
        result[0] = result[0] + self.frame.origin;
        result
    }

    /// The matrix that does the same as the net, if all its points have moved alike.
    fn alike(&self) -> Option<Matrix> {
        let [a, b, c] = self.counts;
        let corner = |at| self.point(at);
        let origin = corner([0, 0, 0])?;
        let (x, y, z) =
            (corner([a - 1, 0, 0])? - origin, corner([0, b - 1, 0])? - origin, corner([0, 0, c - 1])? - origin);
        let (x, y, z) = (x / self.size.x, y / self.size.y, z / self.size.z);
        let Frame { x: u, y: v, z: w, origin: old } = self.frame;
        let column = |way: Vec3| x * way.dot(u) + y * way.dot(v) + z * way.dot(w);
        let inner = Matrix { x: column(Vec3::X), y: column(Vec3::Y), z: column(Vec3::Z), origin: Vec3::ZERO };
        let matrix = Matrix { origin: origin - inner.vector(old), ..inner };
        let far = ALIKE * (self.size.length() + origin.length() + old.length());
        let mut all = (0..a).flat_map(|i| (0..b).flat_map(move |j| (0..c).map(move |k| [i, j, k])));
        let same = all.all(|at| corner(at).is_some_and(|p| (matrix.point(self.rest(at)) - p).length() <= 8.0 * far));
        same.then_some(matrix)
    }
}

/// The share of each of `count` points at a place from 0 to 1, and how it changes there.
fn bernstein(count: usize, t: f64) -> [[f64; 2]; MOST] {
    let mut row = [0.0; MOST];
    row[0] = 1.0;
    let mut slopes = [0.0; MOST];
    for degree in 1..count {
        if degree + 1 == count {
            // The slope comes from the shares of one degree less
            for i in 0..count {
                let before = if i > 0 { row[i - 1] } else { 0.0 };
                slopes[i] = degree as f64 * (before - if i < degree { row[i] } else { 0.0 });
            }
        }
        for i in (0..=degree).rev() {
            row[i] = row[i] * (1.0 - t) + if i > 0 { row[i - 1] * t } else { 0.0 };
        }
    }
    let mut result = [[0.0; 2]; MOST];
    for (i, both) in result.iter_mut().enumerate() {
        *both = [row[i], slopes[i]];
    }
    result
}

struct Pulled<'a>(&'a ControlNet);

impl Rule for Pulled<'_> {
    fn point(&self, p: Vec3) -> Result<Vec3> {
        Ok(self.0.place(p))
    }

    fn growth(&self, p: Vec3) -> Result<f64> {
        let [_, x, y, z] = self.0.follow(p);
        Ok(x.dot(y.cross(z)))
    }
}

/// The body with every point where the net takes it. Faces and edges are splines at most `within` millimetres (from 1e-7
/// to 0.01) beside the exact shape. When all points of the net have moved alike, as in a move or a stretch, they stay
/// exact.
///
/// Refused: a body that sticks out of the box of the net, a net that folds the body or turns it inside out, and one that
/// leads it through itself.
pub fn reshape(shapes: &mut Shapes, body: &Body, net: &ControlNet, within: f64) -> Result<Deformed> {
    known(shapes, Some(body), None)?;
    if body.mesh.triangles.is_empty() {
        return Ok(Deformed { body: body.clone(), gap: 0.0 });
    }
    let found = bounds(&body.mesh, &net.frame)?;
    let slack = OUTSIDE * net.size.length();
    let inside = |low: f64, high: f64, size: f64| low >= -slack && high <= size + slack;
    let (min, max) = (found.min, found.max);
    if !(inside(min.x, max.x, net.size.x) && inside(min.y, max.y, net.size.y) && inside(min.z, max.z, net.size.z)) {
        return Err(Error::refused("the body sticks out of the box of the control net"));
    }
    if let Some(matrix) = net.alike() {
        if matrix.determinant() <= 0.0 {
            return Err(Error::refused("a control net that turns the body inside out"));
        }
        let body = if matrix.even_scale().is_some() {
            moved(shapes, body, &matrix)?
        } else {
            super::transformed(shapes, body, &matrix)?
        };
        return Ok(Deformed { body, gap: 0.0 });
    }
    let result = deformed(shapes, body, &Pulled(net), within)?;
    super::apart(shapes, &result.body, "the control net")?;
    Ok(result)
}
