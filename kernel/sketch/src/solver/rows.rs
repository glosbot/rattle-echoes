// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The little linear algebra that the solver needs.

/// Rows of a matrix, made perpendicular to each other one after the other.
pub struct Basis {
    /// Perpendicular directions of length 1 that span the rows, each with the column where it begins.
    directions: Vec<(usize, Vec<f64>)>,
    /// The rows that added a direction; the others follow from these.
    pub kept: Vec<usize>,
    /// How much of each direction is in each row.
    shares: Vec<Vec<f64>>,
    lengths: Vec<f64>,
    columns: usize,
}

/// The product of a row with a direction.
fn product(row: &[f64], direction: &(usize, Vec<f64>)) -> f64 {
    let (from, values) = direction;
    row[*from..].iter().zip(values).map(|(a, b)| a * b).sum()
}

fn subtract(row: &mut [f64], direction: &(usize, Vec<f64>), factor: f64) {
    let (from, values) = direction;
    for (a, b) in row[*from..].iter_mut().zip(values) {
        *a -= factor * b;
    }
}

pub fn length(values: &[f64]) -> f64 {
    values.iter().map(|x| x * x).sum::<f64>().sqrt()
}

impl Basis {
    /// A row counts as following from the ones before when less than `tolerance` of it is left without them.
    pub fn new(rows: &[Vec<(usize, f64)>], columns: usize, tolerance: f64) -> Basis {
        let mut basis =
            Basis { directions: Vec::new(), kept: Vec::new(), shares: Vec::new(), lengths: Vec::new(), columns };
        for (index, entries) in rows.iter().enumerate() {
            let mut row = vec![0.0; columns];
            for &(column, value) in entries {
                row[column] += value;
            }
            let whole = length(&row);
            let mut shares = vec![0.0; basis.directions.len()];
            let mut left = whole;
            // What is left after one pass is not perpendicular enough when it is short.
            loop {
                for (share, direction) in shares.iter_mut().zip(&basis.directions) {
                    let part = product(&row, direction);
                    if part != 0.0 {
                        subtract(&mut row, direction, part);
                        *share += part;
                    }
                }
                let before = left;
                left = length(&row);
                if !(left < 0.5 * before && left > tolerance * whole) {
                    break;
                }
            }
            if left > tolerance * whole {
                shares.push(left);
                let from = row.iter().position(|&x| x != 0.0).unwrap_or(0);
                let to = row.iter().rposition(|&x| x != 0.0).unwrap_or(0) + 1;
                basis.directions.push((from, row[from..to].iter().map(|x| x / left).collect()));
                basis.kept.push(index);
            }
            basis.shares.push(shares);
            basis.lengths.push(whole);
        }
        basis
    }

    /// The shortest vector whose product with each kept row is the wanted one.
    pub fn reach(&self, wanted: &[f64]) -> Vec<f64> {
        let mut parts: Vec<f64> = Vec::new();
        for &row in &self.kept {
            let shares = &self.shares[row];
            let known: f64 = shares.iter().zip(&parts).map(|(a, b)| a * b).sum();
            parts.push((wanted[row] - known) / shares[parts.len()]);
        }
        let mut sum = vec![0.0; self.columns];
        for (direction, part) in self.directions.iter().zip(&parts) {
            subtract(&mut sum, direction, -part);
        }
        sum
    }

    /// The part of a vector that is perpendicular to all rows.
    pub fn along(&self, vector: &[f64]) -> Vec<f64> {
        let mut left = vector.to_vec();
        for _ in 0..2 {
            for direction in &self.directions {
                let part = product(&left, direction);
                subtract(&mut left, direction, part);
            }
        }
        left
    }

    /// The factors of all rows whose sum is the part of a vector that is not perpendicular to them; 0 for those not kept.
    pub fn factors(&self, vector: &[f64]) -> Vec<f64> {
        let mut parts: Vec<f64> = self.directions.iter().map(|direction| product(vector, direction)).collect();
        let mut factors = vec![0.0; self.shares.len()];
        for i in (0..parts.len()).rev() {
            let shares = &self.shares[self.kept[i]];
            let factor = parts[i] / shares[i];
            for (part, share) in parts.iter_mut().zip(&shares[..i]) {
                *part -= factor * share;
            }
            factors[self.kept[i]] = factor;
        }
        factors
    }

    /// How freely each column can move while no row changes, from 0 to 1.
    pub fn freedom(&self) -> Vec<f64> {
        let mut freedom = vec![1.0; self.columns];
        for (from, values) in &self.directions {
            for (free, value) in freedom[*from..].iter_mut().zip(values) {
                *free -= value * value;
            }
        }
        freedom
    }

    /// How much two columns move together while no row changes: positive when both grow.
    pub fn shared_freedom(&self, one: usize, two: usize) -> f64 {
        let value = |(from, values): &(usize, Vec<f64>), column: usize| {
            column.checked_sub(*from).and_then(|at| values.get(at)).copied().unwrap_or(0.0)
        };
        -self.directions.iter().map(|direction| value(direction, one) * value(direction, two)).sum::<f64>()
    }

    /// The kept rows that make up a row that was not kept.
    pub fn makers(&self, row: usize) -> Vec<usize> {
        let mut left = self.shares[row].clone();
        let mut makers = Vec::new();
        for i in (0..left.len()).rev() {
            let shares = &self.shares[self.kept[i]];
            let factor = left[i] / shares[i];
            for (rest, share) in left.iter_mut().zip(&shares[..i]) {
                *rest -= factor * share;
            }
            if factor.abs() * self.lengths[self.kept[i]] > 1e-6 * self.lengths[row] {
                makers.push(self.kept[i]);
            }
        }
        makers
    }
}

/// Solves a system of equations whose matrix is symmetric and positive; only its lower half is read. `None` when it is
/// not positive.
pub fn solve_symmetric(mut matrix: Vec<Vec<f64>>, mut right: Vec<f64>) -> Option<Vec<f64>> {
    let size = right.len();
    for i in 0..size {
        let (above, rest) = matrix.split_at_mut(i);
        let row = &mut rest[0];
        for j in 0..i {
            let known: f64 = row[..j].iter().zip(&above[j][..j]).map(|(a, b)| a * b).sum();
            row[j] = (row[j] - known) / above[j][j];
        }
        let square = row[i] - row[..i].iter().map(|x| x * x).sum::<f64>();
        if !(square > 0.0) {
            return None;
        }
        row[i] = square.sqrt();
        let known: f64 = row[..i].iter().zip(&right).map(|(a, b)| a * b).sum();
        right[i] = (right[i] - known) / row[i];
    }
    for i in (0..size).rev() {
        right[i] /= matrix[i][i];
        let value = right[i];
        for (rest, factor) in right[..i].iter_mut().zip(&matrix[i]) {
            *rest -= factor * value;
        }
    }
    Some(right)
}
