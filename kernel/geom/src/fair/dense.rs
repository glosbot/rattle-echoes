// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small full matrices for the search of the smoothest curve, stored as rows.

/// The product of two rows of numbers.
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Reflections that turn a few rows of length n into a triangle: they part all vectors into those that the rows can see
/// and those that they cannot (A. S. Householder, 1958).
pub struct Reflections {
    /// The unit vector of each reflection; its first numbers are 0.
    ways: Vec<Vec<f64>>,
    /// For each row what is left of it: the numbers up to its own place.
    triangle: Vec<Vec<f64>>,
}

impl Reflections {
    /// None when a row follows from the others.
    pub fn new(rows: &[Vec<f64>]) -> Option<Reflections> {
        let mut result = Reflections { ways: Vec::new(), triangle: Vec::new() };
        for (i, row) in rows.iter().enumerate() {
            let size = dot(row, row).sqrt();
            let mut row = row.clone();
            result.turn(&mut row);
            let rest = dot(&row[i..], &row[i..]).sqrt();
            if !(rest > 1e-11 * size) {
                return None;
            }
            let end = if row[i] > 0.0 { -rest } else { rest };
            let mut way = row.clone();
            way[..i].fill(0.0);
            way[i] -= end;
            let long = dot(&way, &way).sqrt();
            way.iter_mut().for_each(|x| *x /= long);
            row.truncate(i);
            row.push(end);
            result.ways.push(way);
            result.triangle.push(row);
        }
        Some(result)
    }

    /// A vector in the turned axes: its first numbers are what the rows see.
    pub fn turn(&self, x: &mut [f64]) {
        for way in &self.ways {
            let share = 2.0 * dot(way, x);
            x.iter_mut().zip(way).for_each(|(x, w)| *x -= share * w);
        }
    }

    /// The way back from `turn`.
    pub fn back(&self, x: &mut [f64]) {
        for way in self.ways.iter().rev() {
            let share = 2.0 * dot(way, x);
            x.iter_mut().zip(way).for_each(|(x, w)| *x -= share * w);
        }
    }

    /// The first numbers of the turned vector with which the rows have the given products.
    pub fn seen(&self, values: &[f64]) -> Vec<f64> {
        let mut result: Vec<f64> = Vec::with_capacity(values.len());
        for (row, value) in self.triangle.iter().zip(values) {
            let (last, before) = (row[row.len() - 1], &row[..row.len() - 1]);
            result.push((value - dot(before, &result)) / last);
        }
        result
    }

    /// The factors of the rows whose sum comes nearest to a vector, given turned.
    pub fn factors(&self, turned: &[f64]) -> Vec<f64> {
        let count = self.triangle.len();
        let mut result = turned[..count].to_vec();
        for i in (0..count).rev() {
            result[i] /= self.triangle[i][i];
            let own = result[i];
            for (j, sum) in result.iter_mut().enumerate().take(i) {
                *sum -= own * self.triangle[i][j];
            }
        }
        result
    }
}

/// Solves the equations of a symmetric matrix whose values are all above 0. None when they are not
/// (A.-L. Cholesky, 1910).
pub fn solve(matrix: &[Vec<f64>], right: &[f64]) -> Option<Vec<f64>> {
    let count = right.len();
    let mut half: Vec<Vec<f64>> = Vec::with_capacity(count);
    for i in 0..count {
        let mut row: Vec<f64> = Vec::with_capacity(i + 1);
        for j in 0..i {
            let known = dot(&row, &half[j][..j]);
            row.push((matrix[i][j] - known) / half[j][j]);
        }
        let left = matrix[i][i] - dot(&row, &row);
        // Written so that a number that is not finite is none
        if !(left > 1e-13 * matrix[i][i].abs()) {
            return None;
        }
        row.push(left.sqrt());
        half.push(row);
    }
    let mut x: Vec<f64> = Vec::with_capacity(count);
    for i in 0..count {
        let known = dot(&half[i][..i], &x);
        x.push((right[i] - known) / half[i][i]);
    }
    for i in (0..count).rev() {
        x[i] /= half[i][i];
        let own = x[i];
        for j in 0..i {
            x[j] -= own * half[i][j];
        }
    }
    x.iter().all(|x| x.is_finite()).then_some(x)
}

/// Places and weights of Gauss' rule with `count` points over 0 to 1.
pub fn gauss(count: usize) -> Vec<(f64, f64)> {
    let n = count as f64;
    (0..count)
        .map(|i| {
            // A good guess, then Newton's method, which doubles the digits with each step
            let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n + 0.5)).cos();
            let mut slope = 1.0;
            for _ in 0..8 {
                let row = legendre(x, count + 1);
                slope = n * (x * row[count] - row[count - 1]) / (x * x - 1.0);
                x -= row[count] / slope;
            }
            (0.5 * (1.0 - x), 1.0 / ((1.0 - x * x) * slope * slope))
        })
        .collect()
}

/// The values of the first `count` polynomials of Legendre at x, from -1 to 1.
pub fn legendre(x: f64, count: usize) -> Vec<f64> {
    let mut row = vec![1.0, x];
    for k in 1..count.max(2) - 1 {
        let k = k as f64;
        row.push(((2.0 * k + 1.0) * x * row[row.len() - 1] - k * row[row.len() - 2]) / (k + 1.0));
    }
    row.truncate(count);
    row
}
