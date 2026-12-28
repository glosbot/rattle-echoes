// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Linear equations between neighbours, as splines have them: solved exactly, or by least squares.

use crate::spline::net::Weighted;

/// One equation: the numbers of its unknowns with their factors.
pub type Shares = Vec<(usize, f64)>;

/// The unknowns that miss the equations least, as rows of `width` points; `right` has one row for each equation.
/// `None` when the equations leave an unknown open.
///
/// The normal equations are solved by the method of Cholesky inside their envelope: from the first unknown with which
/// each one has to do. So unknowns that go around a ring cost little more than those in a row. A second round takes away
/// what rounding left.
pub fn least_squares(count: usize, rows: &[Shares], right: &[Weighted], width: usize) -> Option<Vec<Weighted>> {
    let mut first: Vec<usize> = (0..count).collect();
    for row in rows {
        let low = row.iter().map(|share| share.0).min()?;
        for &(i, _) in row {
            first[i] = first[i].min(low);
        }
    }
    let mut matrix: Vec<Vec<f64>> = first.iter().enumerate().map(|(i, &low)| vec![0.0; i + 1 - low]).collect();
    for row in rows {
        for &(i, a) in row {
            for &(j, b) in row.iter().filter(|share| share.0 <= i) {
                matrix[i][j - first[i]] += a * b;
            }
        }
    }
    for i in 0..count {
        let size = matrix[i][i - first[i]];
        for j in first[i]..=i {
            let from = first[i].max(first[j]);
            let known: f64 = (from..j).map(|k| matrix[i][k - first[i]] * matrix[j][k - first[j]]).sum();
            let left = matrix[i][j - first[i]] - known;
            matrix[i][j - first[i]] = if i > j {
                left / matrix[j][j - first[j]]
            } else if left > 1e-13 * size {
                left.sqrt()
            } else {
                return None;
            };
        }
    }
    let mut result = vec![Weighted::ZERO; count * width];
    for _ in 0..3 {
        let mut sums = vec![Weighted::ZERO; count * width];
        for (row, own) in rows.iter().zip(right.chunks(width)) {
            for column in 0..width {
                let known = |sum: Weighted, share: &(usize, f64)| sum.add(result[share.0 * width + column], -share.1);
                let missing = row.iter().fold(own[column], known);
                for &(i, share) in row {
                    sums[i * width + column] = sums[i * width + column].add(missing, share);
                }
            }
        }
        for i in 0..count {
            let (done, rest) = sums.split_at_mut(i * width);
            for column in 0..width {
                for j in first[i]..i {
                    rest[column] = rest[column].add(done[j * width + column], -matrix[i][j - first[i]]);
                }
                rest[column] = Weighted::ZERO.add(rest[column], 1.0 / matrix[i][i - first[i]]);
            }
        }
        for i in (0..count).rev() {
            for column in 0..width {
                let own = Weighted::ZERO.add(sums[i * width + column], 1.0 / matrix[i][i - first[i]]);
                sums[i * width + column] = own;
                for j in first[i]..i {
                    sums[j * width + column] = sums[j * width + column].add(own, -matrix[i][j - first[i]]);
                }
            }
        }
        for (sum, change) in result.iter_mut().zip(sums) {
            *sum = sum.add(change, 1.0);
        }
    }
    result.iter().all(|q| (q.p.x + q.p.y + q.p.z + q.w).is_finite()).then_some(result)
}

/// The unknowns that fulfil as many equations as there are unknowns. `None` when the equations do not settle them.
///
/// Elimination with the largest factor first. It keeps the digits that `least_squares` loses by squaring the factors,
/// where some points lie a million times closer together than others. Only the rows that begin with an unknown have to do
/// with it, so a row of neighbours, open or around a ring, costs a few steps for each unknown.
pub fn exact(count: usize, rows: &[Shares], right: &[Weighted]) -> Option<Vec<Weighted>> {
    // The equations by their first unknown, each divided by its largest factor
    let mut waiting: Vec<Vec<(Shares, Weighted)>> = vec![Vec::new(); count];
    for (row, &value) in rows.iter().zip(right) {
        let largest = row.iter().map(|share| share.1.abs()).fold(0.0, f64::max);
        let mut row: Shares = row.iter().filter(|share| share.1 != 0.0).map(|&(i, a)| (i, a / largest)).collect();
        row.sort_by_key(|share| share.0);
        waiting[row.first()?.0].push((row, Weighted::ZERO.add(value, 1.0 / largest)));
    }
    let mut done: Vec<(Shares, Weighted)> = Vec::with_capacity(count);
    for i in 0..count {
        let mut here = std::mem::take(&mut waiting[i]);
        let best = (0..here.len()).max_by(|&a, &b| here[a].0[0].1.abs().total_cmp(&here[b].0[0].1.abs()))?;
        let (pivot, value) = here.swap_remove(best);
        if !(pivot[0].1.abs() > 1e-14) {
            return None;
        }
        for (row, own) in here {
            let factor = row[0].1 / pivot[0].1;
            let mut less: Shares = Vec::with_capacity(row.len() + pivot.len());
            let (mut a, mut b) = (row[1..].iter().peekable(), pivot[1..].iter().peekable());
            loop {
                let (one, two) = (a.peek().map_or(count, |s| s.0), b.peek().map_or(count, |s| s.0));
                let k = one.min(two);
                if k == count {
                    break;
                }
                let mut sum = 0.0;
                if one == k {
                    sum += a.next().map_or(0.0, |s| s.1);
                }
                if two == k {
                    sum -= factor * b.next().map_or(0.0, |s| s.1);
                }
                if sum != 0.0 {
                    less.push((k, sum));
                }
            }
            waiting[less.first()?.0].push((less, own.add(value, -factor)));
        }
        done.push((pivot, value));
    }
    let mut result = vec![Weighted::ZERO; count];
    for (i, (row, value)) in done.iter().enumerate().rev() {
        let sum = row[1..].iter().fold(*value, |sum, &(k, a)| sum.add(result[k], -a));
        result[i] = Weighted::ZERO.add(sum, 1.0 / row[0].1);
    }
    result.iter().all(|q| (q.p.x + q.p.y + q.p.z + q.w).is_finite()).then_some(result)
}
