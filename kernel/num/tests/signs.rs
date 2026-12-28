// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sides of points against exact fractions. `signs.py` wrote the tables and describes them.

use num::{Vec2, Vec3, side_of_line, side_of_plane, sign_of_sum};
use std::cmp::Ordering;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

fn rows(folder: &str, name: &str, width: usize) -> Vec<Vec<f64>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder).join(format!("{name}.bin"));
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}. signs.py writes it", path.display()));
    let numbers: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    assert!(!numbers.is_empty() && numbers.len().is_multiple_of(width), "{} is damaged", path.display());
    numbers.chunks_exact(width).map(|row| row.to_vec()).collect()
}

fn in_plane(row: &[f64]) -> [Vec2; 3] {
    std::array::from_fn(|i| Vec2::new(row[2 * i], row[2 * i + 1]))
}

fn in_space(row: &[f64]) -> [Vec3; 4] {
    std::array::from_fn(|i| Vec3::new(row[3 * i], row[3 * i + 1], row[3 * i + 2]))
}

fn expected(row: &[f64]) -> Ordering {
    row[row.len() - 1].partial_cmp(&0.0).unwrap()
}

fn check(folder: &str) {
    for (number, row) in rows(folder, "line", 7).iter().enumerate() {
        let ([a, b, c], sign) = (in_plane(row), expected(row));
        assert_eq!(side_of_line(a, b, c), sign, "line {number}: {row:?}");
        assert_eq!(side_of_line(c, a, b), sign, "line {number}, turned: {row:?}");
        assert_eq!(side_of_line(b, a, c), sign.reverse(), "line {number}, swapped: {row:?}");
    }
    for (number, row) in rows(folder, "plane", 13).iter().enumerate() {
        let ([a, b, c, d], sign) = (in_space(row), expected(row));
        assert_eq!(side_of_plane(a, b, c, d), sign, "plane {number}: {row:?}");
        assert_eq!(side_of_plane(b, c, a, d), sign, "plane {number}, turned: {row:?}");
        assert_eq!(side_of_plane(a, b, d, c), sign.reverse(), "plane {number}, swapped: {row:?}");
    }
}

#[test]
fn sample_has_the_sides_of_exact_fractions() {
    check("tests/signs");
}

#[test]
#[ignore = "reads out/signs: first run python -I signs.py 100000"]
fn all_have_the_sides_of_exact_fractions() {
    check("out/signs");
}

#[test]
fn sides_have_the_directions_that_are_written_down() {
    let (o, x, y) = (Vec3::ZERO, Vec3::X, Vec3::Y);
    assert_eq!(side_of_line(Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)), Ordering::Greater);
    assert_eq!(side_of_plane(o, x, y, Vec3::Z), Ordering::Greater);
    assert_eq!(side_of_plane(o, x, y, -Vec3::Z), Ordering::Less);
    assert_eq!(side_of_plane(o, x, y, x + y), Ordering::Equal);
}

#[test]
fn sums_are_exact_from_the_smallest_to_the_largest_number() {
    let (least, most) = (f64::from_bits(1), f64::MAX);
    assert_eq!(sign_of_sum(&[]), Ordering::Equal);
    assert_eq!(sign_of_sum(&[[most, most, most], [least, least, least], [-most, most, most]]), Ordering::Greater);
    assert_eq!(sign_of_sum(&[[most, most, -most], [-least, least, -least], [most, most, most]]), Ordering::Greater);
    assert_eq!(sign_of_sum(&[[0.1, 0.2, 0.3], [-0.3, 0.1, 0.2]]), Ordering::Equal);
    assert_eq!(sign_of_sum(&[[1.0, -0.0, 5.0], [0.0, 1.0, 1.0]]), Ordering::Equal);
    // Carries through many digits: 1000 times the largest product against 999 times and one smallest more.
    let mut terms = vec![[most, most, most]; 1000];
    terms.extend(vec![[-most, most, most]; 1000]);
    assert_eq!(sign_of_sum(&terms), Ordering::Equal);
    terms.push([least, -least, least]);
    assert_eq!(sign_of_sum(&terms), Ordering::Less);
}

#[test]
#[should_panic(expected = "finite")]
fn infinite_points_are_refused() {
    side_of_line(Vec2::ZERO, Vec2::new(f64::INFINITY, 1.0), Vec2::new(1.0, 1.0));
}

/// Prints nanoseconds per call. Only a build with --release says something about speed.
#[test]
#[ignore = "measures, does not check"]
fn speed() {
    let lines: Vec<_> = rows("tests/signs", "line", 7).iter().map(|row| in_plane(row)).collect();
    let planes: Vec<_> = rows("tests/signs", "plane", 13).iter().map(|row| in_space(row)).collect();
    for (what, ways) in
        [("anywhere", 0..1), ("nearly flat", 1..5), ("exactly flat, whole numbers", 5..6), ("along the axes", 6..7)]
    {
        let picked = |number: &usize| ways.contains(&(number % 10));
        let numbers: Vec<usize> = (0..1000).filter(picked).collect();
        let rounds = 1_000_000 / numbers.len();
        let time = |call: &dyn Fn(usize) -> Ordering| {
            let start = Instant::now();
            for _ in 0..rounds {
                for &number in &numbers {
                    black_box(call(number));
                }
            }
            start.elapsed().as_nanos() as f64 / (rounds * numbers.len()) as f64
        };
        let line = time(&|i| side_of_line(lines[i][0], lines[i][1], black_box(lines[i][2])));
        let plane = time(&|i| side_of_plane(planes[i][0], planes[i][1], planes[i][2], black_box(planes[i][3])));
        println!("{what}: line {line:.0} ns, plane {plane:.0} ns");
    }
}
