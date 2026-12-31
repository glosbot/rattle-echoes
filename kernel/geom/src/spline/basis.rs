// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Knots, and the weights with which a spline mixes its points.

/// The highest degree that is taken: OpenCascade reads STEP files up to this one, and Fusion writes up to 14.
pub const MAX_DEGREE: usize = 25;

/// One number for each point that counts at a place.
pub type Row = [f64; MAX_DEGREE + 1];

/// Where a spline begins and ends. Knots outside of it belong to closed splines that are written without a seam.
pub fn domain(knots: &[f64], degree: usize) -> (f64, f64) {
    (knots[degree], knots[knots.len() - degree - 1])
}

/// The step from knot `i` to `i + 1` that holds t. Before the beginning it is the first step, behind the end the last one,
/// never an empty one.
pub fn span(knots: &[f64], degree: usize, t: f64) -> usize {
    let (mut low, mut high) = (degree, knots.len() - degree - 1);
    if t >= knots[high] {
        let end = knots[high];
        while high > low + 1 && knots[high - 1] >= end {
            high -= 1;
        }
        return high - 1;
    }
    if t <= knots[low] {
        let start = knots[low];
        while low + 1 < high && knots[low + 1] <= start {
            low += 1;
        }
        return low;
    }
    while high - low > 1 {
        let middle = (low + high) / 2;
        if t < knots[middle] {
            high = middle;
        } else {
            low = middle;
        }
    }
    low
}

/// The steps that are not empty, as indices of their first knot.
pub fn spans(knots: &[f64], degree: usize) -> Vec<usize> {
    (degree..knots.len() - degree - 1).filter(|&i| knots[i] < knots[i + 1]).collect()
}

/// The step that ends at t or holds it. t lies behind the beginning.
pub fn span_before(knots: &[f64], degree: usize, t: f64) -> usize {
    let mut s = span(knots, degree, t);
    while s > degree && (knots[s] >= t || knots[s] >= knots[s + 1]) {
        s -= 1;
    }
    s
}

/// The places between which the spline runs without a kink: its ends, and the knots that are there as often as the
/// degree.
pub fn smooth_parts(knots: &[f64], degree: usize) -> Vec<f64> {
    let (first, last) = domain(knots, degree);
    let mut result = vec![first];
    let mut times = 0;
    for i in 0..knots.len() {
        times = if i > 0 && knots[i] == knots[i - 1] { times + 1 } else { 1 };
        if times == degree && knots[i] > first && knots[i] < last {
            result.push(knots[i]);
        }
    }
    result.push(last);
    result
}

/// The part of `parts` that holds t; at a border the one behind it, or the one before it when `rising` is false.
pub fn part_with(parts: &[f64], t: f64, rising: bool) -> (f64, f64) {
    let after = if rising { parts.partition_point(|&k| k <= t) } else { parts.partition_point(|&k| k < t) };
    let after = after.clamp(1, parts.len() - 1);
    (parts[after - 1], parts[after])
}

/// The step at t that belongs to the part from `low` to `high`.
pub fn span_inside(knots: &[f64], degree: usize, t: f64, high: f64) -> usize {
    if t >= high { span_before(knots, degree, high) } else { span(knots, degree, t) }
}

/// The ways to leave a place: the parameter from which one starts, the step of the spline there, and 1 for rising and
/// -1 for falling. From an end only one way leads into the spline, unless it is closed.
pub fn ways_off(knots: &[f64], degree: usize, t: f64, closed: bool) -> Vec<(f64, usize, f64)> {
    let (first, last) = domain(knots, degree);
    let mut result = Vec::with_capacity(2);
    if t < last || closed {
        let t = if t < last { t } else { first };
        result.push((t, span(knots, degree, t), 1.0));
    }
    if t > first || closed {
        let t = if t > first { t } else { last };
        result.push((t, span_before(knots, degree, t), -1.0));
    }
    result
}

/// The share of the points `span - degree ..= span` in the point at t, and, when `ROWS` is 2 or 3, in its first and
/// second derivative. The first rows do not depend on how many are asked for.
pub fn shares<const ROWS: usize>(knots: &[f64], degree: usize, span: usize, t: f64) -> [Row; ROWS] {
    shares_in(knots, degree, span, t)
}

/// The same with rows of `WIDTH` numbers, more than the degree. Short rows are worked out much faster, in the same
/// steps and so with the same digits.
#[inline(always)]
pub fn shares_in<const ROWS: usize, const WIDTH: usize>(
    knots: &[f64],
    degree: usize,
    span: usize,
    t: f64,
) -> [[f64; WIDTH]; ROWS] {
    // Row r is the value of the functions of degree - r, until the end
    let mut rows = [[0.0; WIDTH]; ROWS];
    let mut value = [0.0; WIDTH];
    value[0] = 1.0;
    // The function j of degree k - 1 lives from knot span - k + 1 + j to knot span + 1 + j
    let knots = &knots[span + 1 - degree..=span + degree];
    for k in 1..=degree {
        if (1..ROWS).contains(&(degree + 1 - k)) {
            rows[degree + 1 - k] = value;
        }
        let mut carried = 0.0;
        for j in 0..k {
            let (from, to) = (knots[degree + j - k], knots[degree + j]);
            let part = value[j] / (to - from);
            value[j] = carried + (to - t) * part;
            carried = (t - from) * part;
        }
        value[k] = carried;
    }
    rows[0] = value;
    // A derivative of a higher order than the degree stays 0
    for order in 1..ROWS.min(degree + 1) {
        for lowered in (0..order).rev() {
            let degree_now = degree - lowered;
            let lower = rows[order];
            let mut result = [0.0; WIDTH];
            for j in 0..degree_now {
                let part = degree_now as f64 * lower[j] / (knots[degree + j] - knots[degree + j - degree_now]);
                result[j] -= part;
                result[j + 1] += part;
            }
            rows[order] = result;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_sum_to_one_and_follow_their_derivatives() {
        let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.5, 1.5, 4.0, 4.0, 4.0, 4.0];
        for i in 0..=80 {
            let t = i as f64 * 0.05;
            let s = span(&knots, 3, t);
            assert!(knots[s] < knots[s + 1]);
            let rows: [Row; 3] = shares(&knots, 3, s, t);
            assert!((rows[0].iter().sum::<f64>() - 1.0).abs() < 1e-14);
            assert_eq!((shares(&knots, 3, s, t), shares(&knots, 3, s, t)), ([rows[0]], [rows[0], rows[1]]));
            assert!(rows[1].iter().sum::<f64>().abs() < 1e-13 && rows[2].iter().sum::<f64>().abs() < 1e-12);
            let (before, after): ([Row; 2], [Row; 2]) =
                (shares(&knots, 3, s, t - 1e-5), shares(&knots, 3, s, t + 1e-5));
            for j in 0..4 {
                assert!(((after[0][j] - before[0][j]) / 2e-5 - rows[1][j]).abs() < 1e-7);
                assert!(((after[1][j] - before[1][j]) / 2e-5 - rows[2][j]).abs() < 1e-7);
            }
        }
    }

    #[test]
    fn short_rows_have_the_same_digits() {
        let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.5, 1.5, 4.0, 4.0, 4.0, 4.0];
        for i in -3..=90 {
            let t = i as f64 * 0.05;
            let s = span(&knots, 3, t);
            let (long, short): ([Row; 3], [[f64; 4]; 3]) = (shares(&knots, 3, s, t), shares_in(&knots, 3, s, t));
            assert_eq!(long.map(|row| [row[0], row[1], row[2], row[3]]), short);
        }
    }

    #[test]
    fn a_step_is_never_empty() {
        let knots = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0];
        assert_eq!(span(&knots, 2, -1.0), 2);
        assert_eq!(span(&knots, 2, 1.0), 4);
        assert_eq!(span(&knots, 2, 2.0), 4);
        assert_eq!(spans(&knots, 2), [2, 4]);
        assert_eq!(domain(&knots, 2), (0.0, 2.0));
    }
}
