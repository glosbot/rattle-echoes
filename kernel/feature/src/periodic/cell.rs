// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The room of one copy.

use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};

/// What lies this near to a side of the cell, in millimetres, lies on it. The points of a cut are right to 2e-6.
pub const ON: f64 = 5e-6;
/// The shortest step, in millimetres. No edge of a part may be shorter.
const SHORTEST: f64 = 0.01;
/// Steps whose cell is flatter than this share of a block with the same edges lie in one plane.
const FLAT: f64 = 1e-6;
/// So many cells at most may a body reach into.
const CELLS: usize = 4096;

pub struct Cell {
    low: Vec3,
    /// The steps, and behind them directions of 1 mm square to them, so that there are always three.
    pub steps: [Vec3; 3],
    /// How many of them are steps.
    pub count: usize,
    /// The scalar product of `across[i]` with the way from `low` counts the steps along `steps[i]`.
    across: [Vec3; 3],
}

/// The lowest and the highest place of a mesh, counted in steps from the low corner.
pub type Ranges = [(f64, f64); 3];

impl Cell {
    pub fn new(low: Vec3, given: &[Vec3]) -> Result<Cell> {
        if !low.is_finite() || given.iter().any(|step| !step.is_finite()) {
            return Err(Error::argument("periodic: a step or the corner of the cell is no number"));
        }
        if given.is_empty() || given.len() > 3 {
            return Err(Error::refused(format!("periodic: {} steps; there can be one, two or three", given.len())));
        }
        if let Some(step) = given.iter().find(|step| step.length() < SHORTEST) {
            return Err(Error::refused(format!("periodic: a step of {} mm; {SHORTEST} is the least", step.length())));
        }
        let unit = |v: Vec3| v.unit().unwrap_or(Vec3::Z);
        let first = unit(given[0]);
        let second =
            given.get(1).map_or_else(|| Frame::around(low, first).map_or(Vec3::X, |frame| frame.x), |&s| unit(s));
        let normal = first.cross(second);
        if normal.length() < FLAT {
            return Err(Error::refused("periodic: two steps along one line"));
        }
        let third = given.get(2).map_or_else(|| unit(normal), |&s| unit(s));
        if normal.dot(third).abs() < FLAT {
            return Err(Error::refused("periodic: three steps in one plane"));
        }
        let steps = [given[0], *given.get(1).unwrap_or(&second), *given.get(2).unwrap_or(&third)];
        let [a, b, c] = steps;
        let size = a.dot(b.cross(c));
        let across = [b.cross(c) / size, c.cross(a) / size, a.cross(b) / size];
        Ok(Cell { low, steps, count: given.len(), across })
    }

    /// The place in steps from the low corner.
    pub fn place(&self, p: Vec3) -> [f64; 3] {
        self.across.map(|across| across.dot(p - self.low))
    }

    /// `ON` in steps.
    pub fn near(&self, step: usize) -> f64 {
        ON * self.across[step].length()
    }

    pub fn way(&self, shift: [i32; 3]) -> Vec3 {
        (0..3).fold(Vec3::ZERO, |way, i| way + self.steps[i] * f64::from(shift[i]))
    }

    pub fn ranges(&self, mesh: &Mesh) -> Ranges {
        let mut ranges = [(f64::INFINITY, f64::NEG_INFINITY); 3];
        for p in &mesh.points {
            for (range, at) in ranges.iter_mut().zip(self.place(*p)) {
                *range = (range.0.min(at), range.1.max(at));
            }
        }
        ranges
    }

    /// Whether nothing sticks out.
    pub fn holds(&self, ranges: &Ranges) -> bool {
        (0..self.count).all(|i| ranges[i].0 >= -self.near(i) && ranges[i].1 <= 1.0 + self.near(i))
    }

    /// The cells into which something reaches.
    pub fn shifts(&self, ranges: &Ranges) -> Result<Vec<[i32; 3]>> {
        let span = |i: usize| -> (f64, f64) {
            if i >= self.count {
                return (0.0, 0.0);
            }
            let first = (ranges[i].0 + self.near(i)).floor();
            (first, ((ranges[i].1 - self.near(i)).ceil() - 1.0).max(first))
        };
        let spans = [span(0), span(1), span(2)];
        let count: f64 = spans.iter().map(|(first, last)| last - first + 1.0).product();
        let far = spans.iter().any(|(first, last)| first.abs().max(last.abs()) > 1e9);
        if !(count <= CELLS as f64) || far {
            return Err(Error::limit(format!("periodic: the body reaches into {count} cells, more than {CELLS}")));
        }
        let [x, y, z] = spans.map(|(first, last)| first as i32..=last as i32);
        let mut shifts = Vec::new();
        for i in x {
            for j in y.clone() {
                shifts.extend(z.clone().map(|k| [i, j, k]));
            }
        }
        Ok(shifts)
    }

    /// The cell as a solid. Where it has no end it reaches beyond everything within the ranges.
    pub fn body(&self, shapes: &mut Shapes, ranges: &Ranges) -> Result<Body> {
        let span = |i: usize| {
            if i < self.count {
                return (0.0, 1.0);
            }
            let (low, high) = ranges[i];
            let beyond = 1.0 + 0.1 * (high - low);
            (low - beyond, high + beyond)
        };
        let spans = [span(0), span(1), span(2)];
        let at = |bits: usize| {
            (0..3).fold(self.low, |p, i| p + self.steps[i] * if bits >> i & 1 == 0 { spans[i].0 } else { spans[i].1 })
        };
        let points: Vec<Vec3> = (0..8).map(at).collect();
        let right = self.steps[0].dot(self.steps[1].cross(self.steps[2])) > 0.0;
        let mut mesh = Mesh { points, ..Mesh::default() };
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            for high in [false, true] {
                let first = usize::from(high) << i;
                let mut ring = [first, first | 1 << j, first | 1 << j | 1 << k, first | 1 << k];
                if high != right {
                    ring.reverse();
                }
                let [a, b, c, d] = ring.map(|corner| corner as u32);
                let normal = self.across[i] * if high { 1.0 } else { -1.0 };
                let frame = Frame::around(mesh.points[a as usize], normal);
                let frame = frame.ok_or_else(|| Error::broken("periodic: a side without a plane"))?;
                let number = shapes.number(Surface::Plane { frame });
                mesh.triangles.extend([[a, b, c], [a, c, d]]);
                mesh.surfaces.extend([number; 2]);
            }
        }
        Ok(Body { mesh, solid: true })
    }

    /// On which side of the cell a triangle lies: the step, and whether at its end.
    pub fn side(&self, corners: [Vec3; 3]) -> Option<(usize, bool)> {
        let places = corners.map(|p| self.place(p));
        for i in 0..self.count {
            for high in [false, true] {
                let at = if high { 1.0 } else { 0.0 };
                if places.iter().all(|place| (place[i] - at).abs() <= self.near(i)) {
                    let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]).dot(self.across[i]);
                    if out != 0.0 && (out > 0.0) == high {
                        return Some((i, high));
                    }
                }
            }
        }
        None
    }
}
