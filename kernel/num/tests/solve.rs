// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Linear systems with a known solution, and places where functions are 0.

use num::{root, root_of_system, solve};
use std::f64::consts::SQRT_2;

struct Random(u64);

impl Random {
    /// A whole number from -9 to 9.
    fn digit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % 19) as f64 - 9.0
    }
}

fn times<const N: usize>(matrix: &[[f64; N]; N], x: &[f64; N]) -> [f64; N] {
    matrix.map(|row| row.iter().zip(x).map(|(a, b)| a * b).sum())
}

/// Whole numbers, so that the right side is exact. How many of the systems have a solution?
fn check_systems<const N: usize>(random: &mut Random) -> usize {
    let mut solved = 0;
    for _ in 0..2000 {
        let mut matrix = [[0.0; N]; N].map(|row| row.map(|_: f64| random.digit()));
        let x = [0.0; N].map(|_: f64| random.digit());
        let right = times(&matrix, &x);
        let Some(found) = solve(matrix, right) else { continue };
        solved += 1;
        let off = found.iter().zip(&x).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(off < 1e-9, "{matrix:?} {x:?} {found:?}");
        // The last row as a sum of the others leaves nothing that settles the last unknown.
        if N > 1 {
            matrix[N - 1] = [0.0; N];
            for row in 0..N - 1 {
                for column in 0..N {
                    matrix[N - 1][column] += matrix[row][column];
                }
            }
            assert_eq!(solve(matrix, right), None, "{matrix:?}");
        }
    }
    solved
}

#[test]
fn systems_have_their_solution() {
    let mut random = Random(1);
    let solved = [
        check_systems::<1>(&mut random),
        check_systems::<2>(&mut random),
        check_systems::<3>(&mut random),
        check_systems::<4>(&mut random),
        check_systems::<6>(&mut random),
    ];
    // Only few of them have a determinant of 0.
    assert!(solved.iter().all(|count| *count > 1800), "{solved:?}");
}

#[test]
fn the_size_of_a_row_does_not_matter() {
    // x + y = 3 and x - y = 1, in millimetres and in something much larger.
    let found = solve([[1e-12, 1e-12], [1e15, -1e15]], [3e-12, 1e15]).unwrap();
    assert!((found[0] - 2.0).abs() < 1e-15 && (found[1] - 1.0).abs() < 1e-15, "{found:?}");
    // A small number in the first place needs the other row first.
    let found = solve([[1e-20, 1.0], [1.0, 1.0]], [1.0, 2.0]).unwrap();
    assert_eq!(found, [1.0, 1.0]);
}

#[test]
fn systems_without_a_solution_are_refused() {
    assert_eq!(solve([[1.0, 2.0], [2.0, 4.0]], [1.0, 2.0]), None);
    assert_eq!(solve([[0.0, 0.0], [2.0, 4.0]], [0.0, 2.0]), None);
    // Rounding leaves about 1e-17 of the last row.
    assert_eq!(solve([[0.1, 0.3], [0.3, 0.9]], [1.0, 2.0]), None);
    assert_eq!(solve([[f64::NAN, 0.0], [0.0, 1.0]], [1.0, 1.0]), None);
    assert_eq!(solve([[1.0, 0.0], [0.0, 1.0]], [f64::INFINITY, 1.0]), None);
}

#[test]
fn roots_are_found_to_the_last_digit() {
    let square = |x: f64| (x * x - 2.0, 2.0 * x);
    assert!((root(square, 0.0, 2.0).unwrap() - SQRT_2).abs() < 3e-16);
    assert!((root(square, 0.0, -1e9).unwrap() + SQRT_2).abs() < 3e-16);
    // cos x = x, a number that is in every table.
    let found = root(|x| (x.cos() - x, -x.sin() - 1.0), 0.0, 1.0).unwrap();
    assert!((found - 0.739_085_133_215_160_6).abs() < 2e-16, "{found}");
    // An end counts.
    assert_eq!(root(|x| (x, 1.0), 0.0, 1.0), Some(0.0));
    assert_eq!(root(|x| (x - 1.0, 1.0), 0.0, 1.0), Some(1.0));
}

#[test]
fn a_root_does_not_need_a_good_slope() {
    // From the middle, the plain method jumps farther away with each step.
    let found = root(|x| ((x - 1.0).atan(), 1.0 / (1.0 + (x - 1.0) * (x - 1.0))), -100.0, 50.0).unwrap();
    assert!((found - 1.0).abs() < 1e-15, "{found}");
    for slope in [0.0, f64::INFINITY, f64::NAN, -1.0, 1e-9] {
        let found = root(|x| (x - 1.0 / 3.0, slope), -5.0, 7.0).unwrap();
        assert!((found - 1.0 / 3.0).abs() < 1e-15, "{slope}: {found}");
    }
    // A jump has no place with the value 0. The answer is where it jumps.
    let found = root(|x| (if x < 0.7 { -1.0 } else { 1.0 }, 0.0), 0.0, 1.0).unwrap();
    assert!((found - 0.7).abs() < 2e-16, "{found}");
    // Flat at the root, where the plain method is slow.
    let found = root(|x| ((x - 2.0).powi(3), 3.0 * (x - 2.0).powi(2)), 0.0, 5.0).unwrap();
    assert!((found - 2.0).abs() < 1e-15, "{found}");
}

#[test]
fn a_range_without_a_change_of_sign_has_no_root() {
    assert_eq!(root(|x| (x * x + 1.0, 2.0 * x), -1.0, 1.0), None);
    assert_eq!(root(|_| (f64::NAN, 1.0), -1.0, 1.0), None);
    assert_eq!(root(|x| (if x.abs() < 0.5 { f64::NAN } else { x }, 1.0), -1.0, 1.0), None);
}

/// Two circles of radius 5 around (0, 0) and (6, 0) meet at (3, 4) and (3, -4).
fn circles([x, y]: [f64; 2]) -> ([f64; 2], [[f64; 2]; 2]) {
    let (one, two) = (x.hypot(y), (x - 6.0).hypot(y));
    ([one - 5.0, two - 5.0], [[x / one, y / one], [(x - 6.0) / two, y / two]])
}

#[test]
fn systems_of_functions_have_a_root_inside_the_bounds() {
    let everywhere = [(-100.0, 100.0); 2];
    let near = |found: Option<[f64; 2]>, x: f64, y: f64| {
        let [a, b] = found.unwrap();
        assert!((a - x).abs() < 1e-14 && (b - y).abs() < 1e-14, "{a} {b}");
    };
    near(root_of_system(circles, [1.0, 1.0], everywhere, 1e-9), 3.0, 4.0);
    near(root_of_system(circles, [80.0, -3.0], everywhere, 1e-9), 3.0, -4.0);
    // Within the bounds there is only one of them.
    let above = [(-100.0, 100.0), (0.5, 100.0)];
    near(root_of_system(circles, [80.0, -3.0], above, 1e-9), 3.0, 4.0);
    // Three planes, one of them bent: x + y + z = 6, x - y = -1, x z = 3.
    let found = root_of_system(
        |[x, y, z]| ([x + y + z - 6.0, x - y + 1.0, x * z - 3.0], [[1.0; 3], [1.0, -1.0, 0.0], [z, 0.0, x]]),
        [0.5, 0.5, 5.0],
        [(0.0, 1.2), (0.0, 10.0), (0.0, 10.0)],
        1e-9,
    );
    let off = found.unwrap().iter().zip([1.0, 2.0, 3.0]).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(off < 1e-14, "{found:?}");
}

#[test]
fn a_system_without_a_root_inside_the_bounds_has_no_answer() {
    // The circles meet outside.
    assert_eq!(root_of_system(circles, [1.0, 1.0], [(-1.0, 2.0), (-1.0, 9.0)], 1e-9), None);
    let never = |[x]: [f64; 1]| ([x * x + 1.0], [[2.0 * x]]);
    assert_eq!(root_of_system(never, [3.0], [(-10.0, 10.0)], 1e-9), None);
    assert_eq!(root_of_system(|_: [f64; 1]| ([f64::NAN], [[1.0]]), [3.0], [(-10.0, 10.0)], 1e-9), None);
}
