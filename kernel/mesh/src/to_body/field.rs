// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Heights over a rectangle as a smooth spline of the third degree, found by least squares: it comes near to heights and
//! slopes that are wanted at some places, and bends as little as these allow.

use geom::{Frame, SplineSurface};
use num::Vec3;

const DEGREE: usize = 3;
/// The places inside of a cell at which its bending is taken, with their weights (Gauss).
const PLACES: [(f64, f64); 3] = [(0.112701665379258, 5.0 / 18.0), (0.5, 8.0 / 18.0), (0.887298334620742, 5.0 / 18.0)];

/// Something wanted at a place: `parts` times the height and its two slopes should be `value`.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    pub at: [f64; 2],
    pub parts: [f64; 3],
    pub value: f64,
    pub weight: f64,
}

/// The heights.
#[derive(Clone, Debug)]
pub struct Field {
    knots: [Vec<f64>; 2],
    /// `net[i * count_v + j]`
    net: Vec<f64>,
}

/// The functions that are not zero at a place: the number of the first, and the values and two derivatives of all four.
type Functions = (usize, [[f64; 4]; 3]);

impl Field {
    /// The best field over a rectangle with so many cells. Nothing when a place of a want lies outside, or nothing holds it.
    pub fn new(range: [[f64; 2]; 2], cells: [usize; 2], wants: &[Want], stiff: f64) -> Option<Field> {
        let knots = [0, 1].map(|axis| {
            let [low, high] = range[axis];
            let count = cells[axis];
            let inner =
                (0..=count).map(|i| if i == count { high } else { low + (high - low) * i as f64 / count as f64 });
            let mut all = vec![low; DEGREE];
            all.extend(inner);
            all.extend([high; DEGREE]);
            all
        });
        let counts = cells.map(|count| count + DEGREE);
        let mut field = Field { knots, net: vec![0.0; counts[0] * counts[1]] };
        let mut band = Band::new(field.net.len(), DEGREE * counts[1] + DEGREE);
        for want in wants {
            if (0..2).any(|axis| !(range[axis][0] <= want.at[axis] && want.at[axis] <= range[axis][1])) {
                return None;
            }
            let (u, v) = (functions(&field.knots[0], want.at[0]), functions(&field.knots[1], want.at[1]));
            let [height, one, two] = want.parts;
            let share = |a: usize, b: usize| {
                height * u.1[0][a] * v.1[0][b] + one * u.1[1][a] * v.1[0][b] + two * u.1[0][a] * v.1[1][b]
            };
            band.add([u.0, v.0], counts[1], share, want.value, want.weight);
        }
        let along = |axis: usize| -> Vec<(Functions, f64)> {
            let wide = (range[axis][1] - range[axis][0]) / cells[axis] as f64;
            let places = (0..cells[axis]).flat_map(|i| PLACES.map(|(x, weight)| (i as f64 + x, weight * wide)));
            places.map(|(x, weight)| (functions(&field.knots[axis], range[axis][0] + x * wide), weight)).collect()
        };
        let (across, up) = (along(0), along(1));
        for (u, one) in &across {
            for (v, two) in &up {
                for (i, j, twice) in [(2, 0, 1.0), (1, 1, 2.0), (0, 2, 1.0)] {
                    let share = |a: usize, b: usize| u.1[i][a] * v.1[j][b];
                    band.add([u.0, v.0], counts[1], share, 0.0, stiff * twice * one * two);
                }
            }
        }
        field.net = band.solved()?;
        Some(field)
    }

    /// The height at a place and its two slopes.
    pub fn at(&self, [x, y]: [f64; 2]) -> [f64; 3] {
        let (u, v) = (functions(&self.knots[0], x), functions(&self.knots[1], y));
        let count = self.knots[1].len() - DEGREE - 1;
        let mut found = [0.0; 3];
        for a in 0..=DEGREE {
            for b in 0..=DEGREE {
                let own = self.net[(u.0 + a) * count + v.0 + b];
                found[0] += own * u.1[0][a] * v.1[0][b];
                found[1] += own * u.1[1][a] * v.1[0][b];
                found[2] += own * u.1[0][a] * v.1[1][b];
            }
        }
        found
    }

    /// The surface that stands so high over the plane of a frame, with all lengths multiplied by `size`.
    pub fn surface(&self, frame: &Frame, size: f64) -> SplineSurface {
        let middles = |axis: usize| -> Vec<f64> {
            let knots = &self.knots[axis];
            (0..knots.len() - DEGREE - 1).map(|i| (knots[i + 1] + knots[i + 2] + knots[i + 3]) / 3.0 * size).collect()
        };
        let (across, up) = (middles(0), middles(1));
        let mut points: Vec<Vec3> = Vec::with_capacity(self.net.len());
        for (i, u) in across.iter().enumerate() {
            for (j, v) in up.iter().enumerate() {
                let height = self.net[i * up.len() + j] * size;
                points.push(frame.origin + frame.x * *u + frame.y * *v + frame.z * height);
            }
        }
        let [knots_u, knots_v] = [0, 1].map(|axis| self.knots[axis].iter().map(|k| k * size).collect());
        SplineSurface { degree_u: DEGREE, degree_v: DEGREE, knots_u, knots_v, points, weights: Vec::new() }
    }
}

/// The B-splines at a place (de Boor's recursion), with their derivatives.
fn functions(knots: &[f64], x: f64) -> Functions {
    let last = knots.len() - DEGREE - 2;
    let span = knots.partition_point(|k| *k <= x).saturating_sub(1).clamp(DEGREE, last);
    // Row by row all functions of degree 0, 1, 2, 3
    let mut rows = [[0.0; 4]; 4];
    rows[0][0] = 1.0;
    for degree in 1..=DEGREE {
        for k in 0..degree {
            let (from, to) = (knots[span + 1 + k - degree], knots[span + 1 + k]);
            let share = rows[degree - 1][k] / (to - from);
            rows[degree][k] += share * (to - x);
            rows[degree][k + 1] += share * (x - from);
        }
    }
    // A derivative is made of the functions one degree below
    let lower = |row: &[f64; 4], degree: usize| {
        let mut slopes = [0.0; 4];
        for k in 0..degree {
            let share = degree as f64 * row[k] / (knots[span + 1 + k] - knots[span + 1 + k - degree]);
            slopes[k] -= share;
            slopes[k + 1] += share;
        }
        slopes
    };
    let twice = lower(&lower(&rows[1], 2), 3);
    (span - DEGREE, [rows[3], lower(&rows[2], 3), twice])
}

/// The equations of a least square whose unknowns only touch near ones: the lower half, row by row.
struct Band {
    count: usize,
    wide: usize,
    rows: Vec<f64>,
    right: Vec<f64>,
}

impl Band {
    fn new(count: usize, wide: usize) -> Band {
        Band { count, wide, rows: vec![0.0; count * (wide + 1)], right: vec![0.0; count] }
    }

    fn add(&mut self, at: [usize; 2], step: usize, share: impl Fn(usize, usize) -> f64, value: f64, weight: f64) {
        let mut own = [(0, 0.0); 16];
        for a in 0..4 {
            for b in 0..4 {
                own[a * 4 + b] = ((at[0] + a) * step + at[1] + b, share(a, b));
            }
        }
        for (i, (row, one)) in own.iter().enumerate() {
            let one = one * weight;
            self.right[*row] += one * value;
            for (column, two) in &own[..=i] {
                self.rows[row * (self.wide + 1) + self.wide + column - row] += one * two;
            }
        }
    }

    /// The unknowns (Cholesky). Nothing when some of them are free.
    fn solved(mut self) -> Option<Vec<f64>> {
        let (wide, step) = (self.wide, self.wide + 1);
        for i in 0..self.count {
            let first = i.saturating_sub(wide);
            for j in first..=i {
                let from = first.max(j.saturating_sub(wide));
                let (above, own) = self.rows.split_at_mut(i * step);
                let sum: f64 = {
                    let one = &own[wide + from - i..wide + j - i];
                    if j < i {
                        let two = &above[j * step + wide + from - j..j * step + wide];
                        one.iter().zip(two).map(|(a, b)| a * b).sum()
                    } else {
                        one.iter().map(|a| a * a).sum()
                    }
                };
                let rest = own[wide + j - i] - sum;
                if j < i {
                    own[wide + j - i] = rest / above[j * step + wide];
                } else if rest > 1e-14 * own[wide] {
                    own[wide] = rest.sqrt();
                } else {
                    return None;
                }
            }
        }
        for i in 0..self.count {
            let first = i.saturating_sub(wide);
            let row = &self.rows[i * step..(i + 1) * step];
            let sum: f64 = (first..i).map(|j| row[wide + j - i] * self.right[j]).sum();
            self.right[i] = (self.right[i] - sum) / row[wide];
        }
        for i in (0..self.count).rev() {
            let own = self.right[i] / self.rows[i * step + wide];
            self.right[i] = own;
            for j in i.saturating_sub(wide)..i {
                self.right[j] -= self.rows[i * step + wide + j - i] * own;
            }
        }
        Some(self.right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_of_the_third_degree_is_met_exactly() {
        let height = |x: f64, y: f64| 0.3 + x - 0.5 * y + x * x * y - 0.2 * y * y * y;
        let slopes = |x: f64, y: f64| [1.0 + 2.0 * x * y, -0.5 + x * x - 0.6 * y * y];
        let mut wants = Vec::new();
        for i in 0..=20 {
            for j in 0..=20 {
                let at = [f64::from(i) / 20.0, f64::from(j) / 40.0];
                wants.push(Want { at, parts: [1.0, 0.0, 0.0], value: height(at[0], at[1]), weight: 1.0 });
                wants.push(Want { at, parts: [0.0, 0.0, 1.0], value: slopes(at[0], at[1])[1], weight: 1.0 });
            }
        }
        let field = Field::new([[0.0, 1.0], [0.0, 0.5]], [5, 3], &wants, 0.0).unwrap();
        for (x, y) in [(0.123, 0.456), (0.0, 0.0), (1.0, 0.5), (0.777, 0.2)] {
            let [h, one, two] = field.at([x, y]);
            assert!((h - height(x, y)).abs() < 1e-9);
            assert!((one - slopes(x, y)[0]).abs() < 1e-8 && (two - slopes(x, y)[1]).abs() < 1e-8);
            let frame = Frame::new(Vec3::new(1.0, 2.0, 3.0), Vec3::Z, Vec3::X).unwrap();
            let surface = geom::Surface::Spline(std::sync::Arc::new(field.surface(&frame, 10.0)));
            let on = surface.point(10.0 * x, 10.0 * y) - Vec3::new(1.0 + 10.0 * x, 2.0 + 10.0 * y, 3.0 + 10.0 * h);
            assert!(on.length() < 1e-9);
        }
        assert!(Field::new([[0.0, 1.0], [0.0, 0.4]], [5, 3], &wants, 0.0).is_none(), "a place outside");
        assert!(Field::new([[0.0, 1.0], [0.0, 0.5]], [5, 3], &wants[..4], 0.0).is_none(), "nothing holds it");
    }

    #[test]
    fn without_enough_heights_it_bends_as_little_as_it_can() {
        let at = [[0.1, 0.1], [0.9, 0.2], [0.4, 0.8]];
        let wants = at.map(|at| Want { at, parts: [1.0, 0.0, 0.0], value: 1.0 + at[0] - 2.0 * at[1], weight: 1.0 });
        let field = Field::new([[0.0, 1.0]; 2], [6, 6], &wants, 1e-6).unwrap();
        // The plane through the three
        assert!((field.at([0.7, 0.7])[0] - 0.3).abs() < 1e-6);
    }
}
