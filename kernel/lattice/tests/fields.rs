// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The functions themselves, against distances that are measured in another way.

use lattice::{
    Bar, Skin, Struts, Wall, bars, bars_everywhere, common, cut, join, join_round, mesh, repeat, skin, skin_by, struts,
};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{PI, SQRT_2, TAU};

const SKINS: [Skin; 3] = [Skin::Gyroid, Skin::Primitive, Skin::Diamond];
const KINDS: [Struts; 4] = [Struts::Cubic, Struts::BodyCentred, Struts::FaceCentred, Struts::Octet];

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Numbers from 0 to 1 that look as if by chance, always the same ones.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn point(&mut self, low: Vec3, high: Vec3) -> Vec3 {
        let size = high - low;
        low + v(self.next() * size.x, self.next() * size.y, self.next() * size.z)
    }
}

/// The function of a skin as the books have it.
fn formula(kind: Skin, p: Vec3, cell: Vec3) -> f64 {
    let ((a, x), (b, y), (c, z)) =
        ((TAU * p.x / cell.x).sin_cos(), (TAU * p.y / cell.y).sin_cos(), (TAU * p.z / cell.z).sin_cos());
    match kind {
        Skin::Gyroid => a * y + b * z + c * x,
        Skin::Primitive => x + y + z,
        Skin::Diamond => x * y * z - a * b * c,
    }
}

#[test]
fn a_skin_has_the_sign_of_its_formula() {
    let cell = v(8.0, 9.0, 7.0);
    let mut chance = Chance(1);
    for kind in SKINS {
        let [below, above] = [Wall::Below, Wall::Above].map(|wall| skin(kind, cell, wall).unwrap());
        for _ in 0..20_000 {
            let p = chance.point(cell * -2.0, cell * 2.0);
            let value = formula(kind, p, cell);
            assert!(
                below(p).is_finite() && (below(p) < 0.0) == (value < 0.0) && above(p) == -below(p),
                "{kind:?} {p:?}"
            );
        }
    }
}

/// The nearest distance from a point to a skin: along many straight ways from it, the first change of the sign.
fn measured(kind: Skin, cell: Vec3, p: Vec3, most: f64) -> f64 {
    let first = formula(kind, p, cell) < 0.0;
    let mut best = most;
    let ways = 40_000;
    for i in 0..ways {
        // Points spread evenly over a ball, by the golden angle
        let z = 1.0 - (2 * i + 1) as f64 / ways as f64;
        let (s, c) = (i as f64 * PI * (3.0 - 5f64.sqrt())).sin_cos();
        let way = v(c * (1.0 - z * z).sqrt(), s * (1.0 - z * z).sqrt(), z);
        if (formula(kind, p + way * best, cell) < 0.0) != first {
            let (mut low, mut high) = (0.0, best);
            for _ in 0..40 {
                let middle = (low + high) / 2.0;
                if (formula(kind, p + way * middle, cell) < 0.0) == first { low = middle } else { high = middle }
            }
            best = high;
        }
    }
    best
}

#[test]
fn a_wall_is_as_thick_as_asked_for() {
    let mut chance = Chance(2);
    for kind in SKINS {
        for cell in [v(8.0, 8.0, 8.0), v(8.0, 11.0, 9.0)] {
            for (thickness, close) in [(0.8, 1e-3), (1.6, 1e-2)] {
                let wall = skin(kind, cell, Wall::Thick(thickness)).unwrap();
                let mut worst = 0.0f64;
                for _ in 0..40 {
                    // A point on the wall's surface, by halving the way between a point inside and one outside
                    let (a, b) = (chance.point(Vec3::ZERO, cell), chance.point(Vec3::ZERO, cell));
                    if (wall(a) < 0.0) == (wall(b) < 0.0) {
                        continue;
                    }
                    let (mut low, mut high) = (a, b);
                    for _ in 0..50 {
                        let middle = (low + high) * 0.5;
                        if (wall(middle) < 0.0) == (wall(a) < 0.0) { low = middle } else { high = middle }
                    }
                    let far = measured(kind, cell, low, thickness);
                    worst = worst.max((2.0 * far / thickness - 1.0).abs());
                }
                assert!(worst < close, "{kind:?} {cell:?} {thickness}: off by {worst} of it");
            }
        }
    }
}

#[test]
fn no_wall_stands_where_there_is_no_surface() {
    let cell = v(8.0, 8.0, 8.0);
    let mut chance = Chance(3);
    for kind in SKINS {
        let wall = skin(kind, cell, Wall::Thick(1.6)).unwrap();
        let slowest = 3f64.sqrt() * TAU / 8.0;
        for _ in 0..200_000 {
            let p = chance.point(Vec3::ZERO, cell);
            // The slope of the formula is nowhere more than the root of 3 for each radian.
            if formula(kind, p, cell).abs() > 0.8 * slowest {
                assert!(wall(p) > 0.0, "{kind:?} {p:?}");
            }
            let step = 1e-4;
            let next = p + v(step, step, step);
            let slope = (formula(kind, next, cell) - formula(kind, p, cell)).abs() / (step * 3f64.sqrt());
            assert!(slope <= slowest * (1.0 + 1e-6), "{kind:?} {p:?}: {slope}");
            assert!((wall(next) - wall(p)).abs() < 0.05, "{kind:?} {p:?}: the wall has a step");
        }
    }
}

#[test]
fn half_of_a_cell_is_on_each_side() {
    let cell = v(6.0, 7.0, 5.0);
    for kind in SKINS {
        let made = mesh(&skin(kind, cell, Wall::Below).unwrap(), Vec3::ZERO, cell, 0.5, 0.01).unwrap();
        made.check().unwrap();
        assert!((made.volume() / 210.0 - 0.5).abs() < 1e-4, "{kind:?}: {}", made.volume() / 210.0);
    }
}

#[test]
fn a_skin_that_changes_from_place_to_place() {
    let cell = v(8.0, 9.0, 7.0);
    let mut chance = Chance(4);
    for kind in SKINS {
        for wall in [Wall::Thick(0.8), Wall::Below, Wall::Above] {
            let even = skin(kind, cell, wall).unwrap();
            let same = skin_by(kind, |p| v(p.x / 8.0, p.y / 9.0, p.z / 7.0), |_| wall);
            for _ in 0..2000 {
                let p = chance.point(cell * -1.0, cell);
                // Near the surface both are the distance; far away only the sign counts.
                if even(p).abs() < 0.1 {
                    assert!((even(p) - same(p)).abs() < 2e-2, "{kind:?} {wall:?} {p:?}: {} {}", even(p), same(p));
                }
            }
        }
    }
    // A wall that gets thicker along z, twelve cells around an axis, over the seam of the angle
    let around = |p: Vec3| v(p.y.atan2(p.x) / TAU * 12.0, p.x.hypot(p.y) / 5.0, p.z / 5.0);
    let wall = skin_by(Skin::Gyroid, around, |p| Wall::Thick(0.4 + 0.05 * p.z));
    for i in 0..1000 {
        let [r, z] = [6.0 + f64::from(i % 10), f64::from(i / 10) * 0.1];
        let (above, below) = (wall(v(-r, 1e-9, z)), wall(v(-r, -1e-9, z)));
        assert!((above - below).abs() < 1e-3, "{r} {z}: {above} {below}");
    }
    assert!(skin_by(Skin::Gyroid, |p| p, |_| Wall::Thick(-1.0))(v(0.1, 0.2, 0.3)).is_nan());
}

/// The bar as the hull of thin discs is wide: the distance to the nearest of many points of its surface.
fn by_points(bar: &Bar, p: Vec3) -> f64 {
    let way = bar.to - bar.from;
    let axis = way.unit().unwrap();
    let mut best = f64::INFINITY;
    let part = (p - bar.from).dot(axis);
    let off = (p - bar.from - axis * part).length();
    let [a, b] = bar.radius;
    let long = way.length();
    for i in 0..=20_000 {
        let at = f64::from(i) / 20_000.0;
        for (x, y) in [(at * long, a + (b - a) * at), (0.0, a * at), (long, b * at)] {
            best = best.min((part - x).hypot(off - y));
        }
    }
    let is_in = part > 0.0 && part < long && off < a + (b - a) * part / long;
    let balls = ((p - bar.from).length() - a).min((p - bar.to).length() - b);
    balls.min(if is_in { -best } else { best })
}

#[test]
fn a_bar_is_a_cone_with_balls() {
    let mut chance = Chance(5);
    let low = v(-6.0, -6.0, -6.0);
    for radius in [[1.0, 1.0], [2.0, 0.5], [0.0, 1.5]] {
        let bar = Bar { from: v(-2.0, 1.0, 0.5), to: v(3.0, -1.0, 2.0), radius };
        let own = bars(&[bar]).unwrap();
        for _ in 0..300 {
            let p = chance.point(low, low * -1.0);
            assert!((own(p) - by_points(&bar, p)).abs() < 1e-3, "{radius:?} {p:?}: {} {}", own(p), by_points(&bar, p));
        }
    }
    let ball = bars(&[Bar { from: v(1.0, 2.0, 3.0), to: v(1.0, 2.0, 3.0), radius: [2.0, 1.0] }]).unwrap();
    assert!((ball(v(1.0, 2.0, 8.0)) - 3.0).abs() < 1e-12);
}

#[test]
fn many_bars_are_the_nearest_of_them() {
    let mut chance = Chance(6);
    let cell = v(6.0, 5.0, 8.0);
    for kind in KINDS {
        let one = struts(kind, cell, 0.5).unwrap();
        let many = repeat(&one, cell, [3, 3, 3]).unwrap();
        let (all, everywhere) = (bars(&many).unwrap(), bars_everywhere(&one, cell).unwrap());
        for _ in 0..2000 {
            let p = chance.point(cell, cell * 2.0);
            let slow = many.iter().map(|bar| bars(&[*bar]).unwrap()(p)).fold(f64::INFINITY, f64::min);
            assert_eq!(all(p), slow, "{kind:?}");
            assert!((everywhere(p) - slow).abs() < 1e-12, "{kind:?}");
            assert!((everywhere(p - cell * 5.0) - slow).abs() < 1e-12, "{kind:?}");
        }
    }
}

#[test]
fn cells_have_the_right_bars() {
    // The bars of n cells along each axis, by counting: edges 3 n (n + 1)^2; the middle to 8 corners; 4 for each side of a
    // cell, of which there are 3 n^2 (n + 1); and 12 between the middles of the sides of each cell.
    let cell = v(2.0, 2.0, 2.0);
    for n in 1..4u32 {
        let count = |kind| repeat(&struts(kind, cell, 0.1).unwrap(), cell, [n; 3]).unwrap().len() as u32;
        assert_eq!(count(Struts::Cubic), 3 * n * (n + 1) * (n + 1));
        assert_eq!(count(Struts::BodyCentred), 8 * n * n * n);
        assert_eq!(count(Struts::FaceCentred), 12 * n * n * (n + 1));
        assert_eq!(count(Struts::Octet), 12 * n * n * (n + 1) + 12 * n * n * n);
    }
}

#[test]
fn a_cubic_cell_has_the_volume_of_the_formula() {
    // Three bars that cross at a right angle: 3 pi r^2 a - 8 sqrt 2 r^3 for each cell
    let (a, r) = (6.0, 1.0);
    let cell = v(a, a, a);
    let lattice = bars_everywhere(&struts(Struts::Cubic, cell, r).unwrap(), cell).unwrap();
    let made = mesh(&lattice, cell * -0.5, cell * 0.5, 0.5, 0.002).unwrap();
    let exact = 3.0 * PI * r * r * a - 8.0 * SQRT_2 * r * r * r;
    assert!((made.volume() / exact - 1.0).abs() < 1.5e-3, "{} of {exact}", made.volume());
}

#[test]
fn two_functions_together() {
    let a = |p: Vec3| p.x - 1.0;
    let b = |p: Vec3| p.y - 2.0;
    let mut chance = Chance(7);
    for _ in 0..1000 {
        let p = chance.point(v(-3.0, -3.0, -3.0), v(5.0, 5.0, 5.0));
        let (in_a, in_b) = (a(p) < 0.0, b(p) < 0.0);
        assert_eq!(join(a, b)(p) < 0.0, in_a || in_b);
        assert_eq!(common(a, b)(p) < 0.0, in_a && in_b);
        assert_eq!(cut(a, b)(p) < 0.0, in_a && !in_b);
        // The rounding of the corner at (1, 2) with a radius of 1.5: beyond both walls, but outside of its circle
        let is_in_corner = p.x < 2.5 && p.y < 3.5 && (p.x - 2.5).hypot(p.y - 3.5) > 1.5;
        assert_eq!(join_round(a, b, 1.5)(p) < 0.0, in_a || in_b || is_in_corner);
    }
}

#[test]
fn wrong_input_is_refused() {
    let cell = v(8.0, 8.0, 8.0);
    let fault = |result: num::Result<()>| result.unwrap_err().fault;
    for bad in [v(0.0, 8.0, 8.0), v(8.0, -8.0, 8.0), v(8.0, 8.0, f64::NAN)] {
        assert_eq!(fault(skin(Skin::Gyroid, bad, Wall::Below).map(|_| ())), Fault::Argument);
        assert_eq!(fault(struts(Struts::Octet, bad, 1.0).map(|_| ())), Fault::Argument);
        let one = [Bar { from: Vec3::ZERO, to: Vec3::X, radius: [1.0; 2] }];
        assert_eq!(fault(bars_everywhere(&one, bad).map(|_| ())), Fault::Argument);
        assert_eq!(fault(repeat(&one, bad, [1; 3]).map(|_| ())), Fault::Argument);
    }
    for thickness in [0.0, -1.0, 2.0, f64::NAN] {
        assert_eq!(fault(skin(Skin::Gyroid, cell, Wall::Thick(thickness)).map(|_| ())), Fault::Argument);
    }
    assert_eq!(fault(struts(Struts::Cubic, cell, 0.0).map(|_| ())), Fault::Argument);
    assert_eq!(fault(bars(&[]).map(|_| ())), Fault::Argument);
    for radius in [[-1.0, 1.0], [0.0, 0.0], [f64::NAN, 1.0]] {
        assert_eq!(fault(bars(&[Bar { from: Vec3::ZERO, to: Vec3::X, radius }]).map(|_| ())), Fault::Argument);
    }
    let one = [Bar { from: Vec3::ZERO, to: Vec3::X, radius: [1.0; 2] }];
    assert_eq!(fault(repeat(&one, cell, [0, 1, 1]).map(|_| ())), Fault::Argument);
    assert_eq!(fault(repeat(&one, cell, [1000; 3]).map(|_| ())), Fault::Limit);
    let long = [Bar { from: Vec3::ZERO, to: Vec3::X * 1e6, radius: [1.0; 2] }];
    assert_eq!(fault(bars_everywhere(&long, cell).map(|_| ())), Fault::Limit);
}

/// Three slanted bars that meet in one ball had two rooms in their shallow corners, some 1e-4 mm wide.
#[test]
fn no_rooms_in_shallow_corners() {
    let bar = |to: Vec3, end: f64| Bar { from: Vec3::ZERO, to, radius: [2.0, end] };
    let all = [bar(v(10.0, 4.0, 3.0), 1.0), bar(v(-3.0, 9.0, 5.0), 1.2), bar(v(2.0, -3.0, 11.0), 0.8)];
    let function = bars(&all).unwrap();
    for limit in [0.02, 0.01] {
        let made = mesh(&function, v(-6.0, -6.0, -3.0), v(12.5, 11.5, 13.0), 0.8, limit).unwrap();
        // One closed surface without a hole through it: Euler's number is 2.
        let (corners, sides) = (made.points.len() as i64, made.triangles.len() as i64);
        assert_eq!(corners - sides / 2, 2, "limit {limit}");
    }
}

#[test]
fn moved_and_mirrored() {
    let low = v(-2.5, -2.5, -2.5);
    let made = mesh(&|p| p.length() - 2.0, low, low * -1.0, 1.0, 0.05).unwrap();
    let mirror = Matrix { x: v(-1.0, 0.0, 0.0), origin: v(5.0, 6.0, 7.0), ..Matrix::IDENTITY };
    let other = made.moved(&mirror).unwrap();
    other.check().unwrap();
    assert!((other.volume() - made.volume()).abs() < 1e-9);
    for (p, q) in made.points.iter().zip(&other.points) {
        assert_eq!(*q, v(5.0 - p.x, 6.0 + p.y, 7.0 + p.z));
    }
    let flat = Matrix { x: Vec3::ZERO, ..Matrix::IDENTITY };
    assert_eq!(made.moved(&flat).unwrap_err().fault, num::Fault::Argument);
}
