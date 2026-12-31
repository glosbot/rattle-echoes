// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Small linear systems, and Newton's method for the places where functions are 0.

/// Solves the equations `matrix` x = `right`; each row of the matrix is one equation.
///
/// `None` when the equations do not settle x: when what is left of a row after the ones before it is below 1e-12 of its
/// largest number, or a number is not finite. The size of a row does not matter, so equations may have different units.
pub fn solve<const N: usize>(mut matrix: [[f64; N]; N], mut right: [f64; N]) -> Option<[f64; N]> {
    let mut sizes = matrix.map(|row| row.iter().fold(0.0f64, |size, value| size.max(value.abs())));
    for i in 0..N {
        // The row that has most left in this column, measured by its own size, goes next.
        let left = |k: usize| matrix[k][i].abs() / sizes[k];
        let best = (i + 1..N).fold(i, |best, k| if left(k) > left(best) { k } else { best });
        let most = left(best);
        if most.is_nan() || most <= 1e-12 {
            return None;
        }
        matrix.swap(i, best);
        right.swap(i, best);
        sizes.swap(i, best);
        let row = matrix[i];
        for k in i + 1..N {
            let factor = matrix[k][i] / row[i];
            for (value, known) in matrix[k][i..].iter_mut().zip(&row[i..]) {
                *value -= factor * known;
            }
            right[k] -= factor * right[i];
        }
    }
    for i in (0..N).rev() {
        let known: f64 = (i + 1..N).map(|k| matrix[i][k] * right[k]).sum();
        right[i] = (right[i] - known) / matrix[i][i];
    }
    right.iter().all(|value| value.is_finite()).then_some(right)
}

/// A place between `low` and `high` where a function is 0, as exact as the function itself. `function` gives its value
/// and its slope.
///
/// Newton's method, but never outside of the range: where a step would leave it, or is not much shorter than the one
/// before, the middle comes next instead. So it always ends. When there are several such places it finds one of them.
///
/// `None` when the values at both ends have the same sign, when a value is not a number, or when an end of the range is
/// infinite or not a number.
pub fn root(function: impl Fn(f64) -> (f64, f64), low: f64, high: f64) -> Option<f64> {
    if !(low.is_finite() && high.is_finite()) {
        return None;
    }
    // Half of the way from one place to another one. The difference of two huge numbers can be none.
    let halfway = |from: f64, to: f64| {
        let way = to - from;
        if way.is_finite() { from + way / 2.0 } else { from / 2.0 + to / 2.0 }
    };
    let (first, last) = (function(low).0, function(high).0);
    if first == 0.0 || last == 0.0 {
        return Some(if first == 0.0 { low } else { high });
    }
    if first.is_nan() || last.is_nan() || (first < 0.0) == (last < 0.0) {
        return None;
    }
    // The value is below 0 at one end of what is left and above 0 at the other one.
    let (mut below, mut above) = if first < 0.0 { (low, high) } else { (high, low) };
    let mut place = halfway(below, above);
    let mut width = f64::INFINITY;
    loop {
        let (value, slope) = function(place);
        if value == 0.0 {
            return Some(place);
        }
        if value.is_nan() {
            return None;
        }
        *(if value < 0.0 { &mut below } else { &mut above }) = place;
        let step = -value / slope;
        let next = place + step;
        let inside = below.min(above) < next && next < below.max(above);
        let middle = halfway(below, above);
        // Each step has to be at most half as long as the one before.
        let next = if inside && step != 0.0 && step.abs() <= width / 2.0 { next } else { middle };
        if next == place || next == below || next == above {
            return Some(place);
        }
        width = (next - place).abs();
        place = next;
    }
}

/// A place inside `bounds` where `N` functions of `N` unknowns are all 0 within `close`, searched from `start`.
/// `functions` gives the values and their slopes: one row for each function, one column for each unknown. The values
/// should have one unit, because their squares are added.
///
/// Newton's method, but never outside of the bounds, and each step makes the values smaller. Near the place it goes on
/// until they no longer get smaller, so the answer is usually much nearer than `close`.
///
/// `None` when it gets stuck farther away. Then there is no such place near the start, or it lies behind a place where
/// the slopes do not settle a step.
pub fn root_of_system<const N: usize>(
    functions: impl Fn([f64; N]) -> ([f64; N], [[f64; N]; N]),
    start: [f64; N],
    bounds: [(f64, f64); N],
    close: f64,
) -> Option<[f64; N]> {
    let inside = |place: [f64; N]| -> [f64; N] { std::array::from_fn(|i| place[i].max(bounds[i].0).min(bounds[i].1)) };
    let size = |values: &[f64; N]| values.iter().map(|value| value * value).sum::<f64>().sqrt();
    let mut place = inside(start);
    let (mut values, mut slopes) = functions(place);
    // Far more steps than a search needs that gets there.
    for _ in 0..100 {
        let Some(step) = solve(slopes, values) else { break };
        let shorter = (0..30).map(|half| 0.5f64.powi(half));
        let tries = shorter.map(|share| inside(std::array::from_fn(|i| place[i] - share * step[i])));
        let better = tries.map(|next| (next, functions(next))).find(|(_, (found, _))| size(found) < size(&values));
        let Some((next, found)) = better else { break };
        place = next;
        (values, slopes) = found;
    }
    (size(&values) <= close).then_some(place)
}
