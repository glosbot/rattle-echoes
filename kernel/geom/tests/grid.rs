// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces through a grid of points and near a function. The numbers are worked out by hand; those of OpenCascade
//! come from grid.py.

use geom::{Ends, SplineSurface, Way};
use num::Vec3;

fn near(a: Vec3, b: Vec3, limit: f64) {
    assert!((a - b).length() <= limit, "{a:?} for {b:?}");
}

/// Points over a grid, at 2 mm along x and 3 mm along y.
fn grid(rows: usize, columns: usize, height: impl Fn(usize, usize) -> f64) -> Vec<Vec3> {
    let place = |i, j| Vec3::new(2.0 * i as f64, 3.0 * j as f64, height(i, j));
    (0..rows).flat_map(|i| (0..columns).map(move |j| (i, j))).map(|(i, j)| place(i, j)).collect()
}

#[test]
fn a_cubic_comes_back() {
    let place = |u: f64, v: f64| Vec3::new(u + v, v - u * u * u / 9.0, u * u * v * v * v / 20.0 - u * v);
    let us: Vec<f64> = (0..12).map(|i| (i * i) as f64 / 50.0 + i as f64 / 9.0 - 1.0).collect();
    // Up to nine points all of them say how the row begins, with more the eight next to the end and the far one
    for columns in [4, 5, 9, 10] {
        let vs: Vec<f64> = (0..columns).map(|j| 0.3 * j as f64 + 0.1 * (j % 3) as f64).collect();
        let points: Vec<Vec3> = us.iter().flat_map(|&u| vs.iter().map(move |&v| place(u, v))).collect();
        let way = |places: &[f64]| Way { places: places.to_vec(), ends: Ends::Open };
        let surface = SplineSurface::through_grid(&points, &way(&us), &way(&vs)).unwrap();
        surface.check().unwrap();
        assert_eq!((surface.degree_u, surface.degree_v, surface.points.len()), (3, 3, 14 * (columns + 2)));
        for a in 0..=20 {
            let (u, v) = (us[0] + (us[11] - us[0]) * a as f64 / 20.0, vs[columns - 1] * ((a * 7) % 21) as f64 / 20.0);
            near(surface.point(u, v), place(u, v), 1e-11);
        }
    }
}

#[test]
fn short_rows() {
    // Two and three points lie on a line and on a parabola
    let points = grid(3, 2, |i, j| (i * i) as f64 + j as f64);
    let surface =
        SplineSurface::through_grid(&points, &Way::even(3, 0.0, 2.0, Ends::Open), &Way::even(2, 0.0, 1.0, Ends::Open));
    let surface = surface.unwrap();
    assert_eq!((surface.degree_u, surface.degree_v), (2, 1));
    near(surface.point(1.5, 0.5), Vec3::new(3.0, 1.5, 2.75), 1e-12);
}

#[test]
fn how_a_row_begins() {
    let lift = |raised: usize, ends: Ends| {
        let points = grid(12, 2, |i, _| if i == raised { 1.0 } else { 0.0 });
        let steps = if ends == Ends::Open { 11.0 } else { 12.0 };
        let way = Way::even(12, 0.0, steps, ends);
        let surface = SplineSurface::through_grid(&points, &way, &Way::even(2, 0.0, 1.0, Ends::Open)).unwrap();
        for (i, p) in points.iter().enumerate() {
            near(surface.point((i / 2) as f64, (i % 2) as f64), *p, 1e-12);
        }
        [surface.derivatives(0.0, 0.5).u.z, surface.derivatives(steps, 0.5).u.z]
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} for {b}");
    // The polynomial that is 1 at 0 and 0 at 1 to 7 and 11 has at 0 the slope -(1 + 1/2 + ... + 1/7 + 1/11)
    let slope: f64 = [1, 2, 3, 4, 5, 6, 7, 11].iter().map(|k| 1.0 / *k as f64).sum();
    near(lift(0, Ends::Open)[0], -slope);
    near(lift(11, Ends::Open)[1], slope);
    // The ninth point does not count
    near(lift(8, Ends::Open)[0], 0.0);
    // Closed: 1 at 1 and 0 at 0, 2 to 7 and 12 gives (2/1)(3/2)...(7/6)(12/11) = 84/11; from the other side it gives 0
    let [start, end] = lift(1, Ends::Seam);
    near(start, 42.0 / 11.0);
    near(end, 42.0 / 11.0);
    let [start, end] = lift(11, Ends::Seam);
    near(start, -42.0 / 11.0);
    near(end, -42.0 / 11.0);
}

#[test]
fn a_ring_has_no_first_point() {
    let height = |i: usize, j: usize| ((i * i + 3 * i * j) % 7) as f64;
    let ring = |shift: usize| {
        let points: Vec<Vec3> = (0..9)
            .flat_map(|i| (0..5).map(move |j| (i, j)))
            .map(|(i, j)| Vec3::X * height((i + shift) % 9, j))
            .collect();
        let (u, v) = (Way::even(9, 0.0, 9.0, Ends::Ring), Way::even(5, 0.0, 4.0, Ends::Open));
        SplineSurface::through_grid(&points, &u, &v).unwrap()
    };
    let (one, other) = (ring(0), ring(4));
    for k in 0..36 {
        let (u, v) = (k as f64 / 4.0, k as f64 / 9.0);
        near(one.point((u + 4.0) % 9.0, v), other.point(u, v), 1e-11);
    }
    let (start, end) = (one.derivatives(0.0, 1.3), one.derivatives(9.0, 1.3));
    near(start.u, end.u, 1e-11);
    near(start.uu, end.uu, 1e-11);
}

/// Two parameters and OpenCascade's point there.
type Row = ([f64; 2], [f64; 3]);

const OPEN: [Row; 4] = [
    ([0.01, 0.02], [0.2204091660257152, 0.35999999999952054, -1.4561320361650747]),
    ([0.3, 0.45], [6.5999857155990025, 8.099999999999934, 1.4207698181691693]),
    ([0.77, 0.99], [16.93995026701076, 17.81999999999988, 1.07491690879159]),
    ([0.98, 0.5], [21.55934562022603, 9.000000000003446, 2.2585985371833073]),
];

const CLOSED: [Row; 4] = [
    ([0.01, 0.02], [-2.8531640306393045, 0.3599999999997725, 0.696646420274943]),
    ([0.3, 0.45], [7.282962792139884, 8.099999999999987, 1.621260528385738]),
    ([0.77, 0.99], [18.248294265058554, 17.820000000000412, 1.9447093360271226]),
    ([0.98, 0.5], [6.987306452299757, 8.999999999999563, 3.8692863347156607]),
];

/// OpenCascade 7.8.1, `GeomAPI_PointsToBSplineSurface::Interpolate` with `Approx_IsoParametric`, open and periodic.
#[test]
fn as_opencascade_does_it() {
    let points = grid(12, 7, |i, j| ((3 * i * i + 5 * i * j + 7 * j) % 11) as f64 / 4.0);
    for (ends, rows) in [(Ends::Open, OPEN), (Ends::Seam, CLOSED)] {
        let (u, v) = (Way::even(12, 0.0, 1.0, ends), Way::even(7, 0.0, 1.0, Ends::Open));
        let surface = SplineSurface::through_grid(&points, &u, &v).unwrap();
        for ([u, v], [x, y, z]) in rows {
            // Its slopes at the ends have few digits: the x of the open one should be 22 u, and is 0.0007 beside it
            near(surface.point(u, v), Vec3::new(x, y, z), 1e-3);
        }
    }
}

#[test]
fn near_a_function() {
    let near_function = |place: &dyn Fn(f64, f64) -> Vec3| {
        SplineSurface::near_function((0.0, 8.0), (-4.0, 4.0), [8, 4], place).unwrap()
    };
    // What is straight comes back, up to the sides
    let tilted = |u: f64, v: f64| Vec3::new(u, v, 1.0 + 0.5 * u - 0.25 * v);
    let surface = near_function(&tilted);
    surface.check().unwrap();
    assert_eq!(surface.points.len(), 11 * 7);
    for (u, v) in [(0.0, -4.0), (0.3, 3.9), (4.7, 0.1), (8.0, 4.0)] {
        near(surface.point(u, v), tilted(u, v), 1e-13);
    }
    // One control point at 1, over a knot: there it counts 2/3 along each way, one knot further 1/6
    let peak = |u: f64, v: f64| Vec3::Z * if (u - 4.0).abs() + v.abs() < 1e-9 { 1.0 } else { 0.0 };
    let surface = near_function(&peak);
    for (u, v, height) in [(4.0, 0.0, 4.0 / 9.0), (5.0, 0.0, 1.0 / 9.0), (3.0, -2.0, 1.0 / 36.0), (6.0, 0.0, 0.0)] {
        near(surface.point(u, v), Vec3::Z * height, 1e-13);
    }
    // It never leaves the range of the values
    let jumps = |u: f64, v: f64| Vec3::Z * if (u * 3.0 + v).sin() > 0.0 { 3.0 } else { 1.0 };
    let surface = near_function(&jumps);
    for k in 0..400 {
        let z = surface.point((k % 20) as f64 * 8.0 / 19.0, (k / 20) as f64 * 8.0 / 19.0 - 4.0).z;
        assert!((1.0 - 1e-12..=3.0 + 1e-12).contains(&z), "{z}");
    }
}

#[test]
fn what_is_refused() {
    let open = |count| Way::even(count, 0.0, 1.0, Ends::Open);
    let points = grid(4, 4, |_, _| 0.0);
    let through = |points: &[Vec3], u: Way, v: Way| SplineSurface::through_grid(points, &u, &v).unwrap_err();
    assert_eq!(through(&points, open(4), open(3)), "the number of points does not fit the grid");
    assert_eq!(through(&points[..4], open(4), open(1)), "a grid needs two points in a row, and three in a closed one");
    let two = Way::even(2, 0.0, 1.0, Ends::Seam);
    assert_eq!(through(&points[..8], open(4), two), "a grid needs two points in a row, and three in a closed one");
    let still = Way { places: vec![0.0, 1.0, 1.0, 2.0], ends: Ends::Open };
    assert_eq!(through(&points, open(4), still), "the parameters of the points do not rise");
    let mut torn = points.clone();
    torn[5].z = f64::NAN;
    assert_eq!(through(&torn, open(4), open(4)), "a point is infinite or not a number");

    let flat = |u, v| Vec3::new(u, v, 0.0);
    assert!(SplineSurface::near_function((0.0, 1.0), (1.0, 1.0), [2, 2], flat).is_err());
    assert!(SplineSurface::near_function((0.0, 1.0), (0.0, 1.0), [2, 0], flat).is_err());
    assert!(SplineSurface::near_function((0.0, 1.0), (0.0, 1.0), [2, 2], |u, _| Vec3::X / u).is_err());
}
