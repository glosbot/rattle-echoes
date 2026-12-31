// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Meshes of functions, against the formulas for volume and area.

use lattice::{Lattice, mesh};
use num::{Fault, Result, Vec3};
use std::f64::consts::{FRAC_PI_4, PI, SQRT_2};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn cube(half: f64) -> [Vec3; 2] {
    [v(-half, -half, -half), v(half, half, half)]
}

/// In a cube of 12 mm around the origin.
fn small(function: &(dyn Fn(Vec3) -> f64 + Sync), step: f64, limit: f64) -> Lattice {
    let [low, high] = cube(6.0);
    let made = mesh(function, low, high, step, limit).unwrap();
    made.check().unwrap();
    made
}

fn block(p: Vec3, half: Vec3) -> f64 {
    (p.x.abs() - half.x).max(p.y.abs() - half.y).max(p.z.abs() - half.z)
}

/// Turned around z and then around x.
fn turn(p: Vec3, around_z: f64, around_x: f64) -> Vec3 {
    let ((s, c), (t, d)) = (around_z.sin_cos(), around_x.sin_cos());
    let y = p.x * s + p.y * c;
    v(p.x * c - p.y * s, y * d - p.z * t, y * t + p.z * d)
}

/// The volume of a body whose surface moves by the limit everywhere changes by no more than this.
fn is_within(made: &Lattice, volume: f64, area: f64, limit: f64) {
    let off = (made.volume() - volume).abs();
    assert!(
        off <= area * limit,
        "volume {} instead of {volume}: off by {off}, at most {}",
        made.volume(),
        area * limit
    );
}

/// Every corner of the mesh lies on the surface.
fn lies_on(made: &Lattice, function: impl Fn(Vec3) -> f64, close: f64) {
    let far = made.points.iter().map(|&p| function(p).abs()).fold(0.0, f64::max);
    assert!(far <= close, "a corner {far} mm beside the surface");
}

#[test]
fn a_ball_gets_better_with_the_square_of_the_step() {
    let exact = 4.0 / 3.0 * PI * 125.0;
    let off = [2.0, 1.0, 0.5].map(|step| {
        let made = small(&|p| p.length() - 5.0, step, 10.0);
        lies_on(&made, |p| p.length() - 5.0, 1e-3);
        1.0 - made.volume() / exact
    });
    // All corners lie on the ball, so the mesh is inside of it.
    assert!(off[2] > 0.0 && off[2] < 3e-3, "{off:?}");
    for pair in off.windows(2) {
        assert!((3.0..5.0).contains(&(pair[0] / pair[1])), "{off:?}");
    }
}

#[test]
fn the_limit_holds_without_a_small_step() {
    for limit in [0.1, 0.03, 0.01] {
        let ball = small(&|p| p.length() - 5.0, 3.0, limit);
        is_within(&ball, 4.0 / 3.0 * PI * 125.0, 4.0 * PI * 25.0, limit);
        let ring = small(&|p| (p.x.hypot(p.y) - 3.0).hypot(p.z) - 1.0, 1.0, limit);
        is_within(&ring, 6.0 * PI * PI, 12.0 * PI * PI, limit);
        // The hole of the ring is still there: corners - edges + triangles = 0.
        assert_eq!(ring.triangles.len(), 2 * ring.points.len());
    }
}

#[test]
fn blocks_keep_their_edges_and_corners() {
    for (half, step) in [
        (v(5.0, 4.0, 3.0), 1.0),
        (v(5.0, 4.0, 3.3), 0.5),
        (v(5.13, 4.21, 3.3), 1.0),
        (v(5.13, 4.21, 3.3), 0.5),
        (v(0.7, 5.5, 2.0), 1.0),
    ] {
        let volume = 8.0 * half.x * half.y * half.z;
        let made = small(&|p| block(p, half), step, 0.01);
        assert!((made.volume() / volume - 1.0).abs() < 1e-4, "{half:?} {step}: {} of {volume}", made.volume());
        lies_on(&made, |p| block(p, half), 1e-3);
    }
    // Turned ones: edges that run along no side of the net.
    let half = v(3.2, 2.1, 1.3);
    for (a, b) in [(0.3, 0.2), (FRAC_PI_4, 0.0), (0.7, 1.1), (0.01, 0.02)] {
        let made = small(&|p| block(turn(p, a, b), half), 1.0, 0.01);
        is_within(&made, 8.0 * half.x * half.y * half.z, 0.05, 0.05);
        let area = 8.0 * (half.x * half.y + half.y * half.z + half.z * half.x);
        assert!((made.area() / area - 1.0).abs() < 2e-3, "{a} {b}: area {} of {area}", made.area());
    }
}

#[test]
fn the_box_cuts_with_sharp_edges() {
    // Everything, nothing, and a half
    let [low, high] = [v(1.0, 2.0, 3.0), v(4.0, 6.0, 8.0)];
    let full = mesh(&|_| -1.0, low, high, 1.0, 0.1).unwrap();
    full.check().unwrap();
    assert!((full.volume() - 60.0).abs() < 1e-9 && (full.area() - 94.0).abs() < 1e-9);
    assert_eq!(mesh(&|_| 1.0, low, high, 1.0, 0.1).unwrap(), Lattice::default());
    let half = mesh(&|p| p.x - 2.5, low, high, 1.0, 0.1).unwrap();
    let off = half.points.iter().filter(|p| p.x > 2.4 && p.x != 2.5).count();
    assert!(
        (half.volume() - 30.0).abs() < 1e-6 && (half.area() - 67.0).abs() < 1e-6,
        "{} {} {off} of {}",
        half.volume(),
        half.area(),
        half.points.len()
    );
    // A ball larger than the box in one direction: pi (25 * 6 - 2 * 27 / 3)
    let [low, high] = [v(-3.0, -6.0, -6.0), v(3.0, 6.0, 6.0)];
    let ball = mesh(&|p| p.length() - 5.0, low, high, 1.0, 0.01).unwrap();
    is_within(&ball, PI * 132.0, 2.0 * PI * 5.0 * 6.0, 0.01);
    let on_side = ball.points.iter().filter(|p| p.x == 3.0).count();
    assert!(on_side > 20, "{on_side} corners exactly on the side of the box");
    // A slanted plane through corners of the box: 1/6 of a cube
    let [low, high] = [Vec3::ZERO, v(6.0, 6.0, 6.0)];
    let part = mesh(&|p| p.x + p.y + p.z - 6.0, low, high, 1.0, 0.01).unwrap();
    assert!((part.volume() - 36.0).abs() < 1e-4, "{}", part.volume());
}

#[test]
fn round_and_sharp_together() {
    let limit = 0.02;
    let cylinder = |p: Vec3| (p.x.hypot(p.y) - 3.0).max(p.z.abs() - 2.0);
    is_within(&small(&cylinder, 1.0, limit), 36.0 * PI, 42.0 * PI, limit);
    is_within(&small(&|p| cylinder(turn(p, 0.4, 0.9)), 1.0, limit), 36.0 * PI, 42.0 * PI, limit);
    // A cone, radius 3 and height 4, with its tip
    let cone = |p: Vec3| (p.x.hypot(p.y) - 1.5 + p.z * 0.75).max(-p.z - 2.0);
    is_within(&small(&|p| cone(turn(p, 0.4, 0.9)), 1.0, limit), 12.0 * PI, 24.0 * PI, limit);
    // Three bars that cross at right angles, radius 1: three cylinders less twice their common part, counted by
    // V1 + V2 + V3 - 3 * 16/3 + 8 (2 - sqrt 2)
    let bars = |p: Vec3| p.x.hypot(p.y).min(p.y.hypot(p.z)).min(p.z.hypot(p.x)) - 1.0;
    is_within(&small(&bars, 1.0, limit), 36.0 * PI - 16.0 + 8.0 * (2.0 - SQRT_2), 72.0 * PI, limit);
    // Two balls with radius 2 and 3 mm between them: each loses a cap of height 1/2.
    let two = |p: Vec3| (p - Vec3::X * 1.5).length().min((p + Vec3::X * 1.5).length()) - 2.0;
    is_within(&small(&two, 1.0, limit), 64.0 / 3.0 * PI - 2.0 * PI * 0.25 * 5.5 / 3.0, 32.0 * PI, limit);
}

#[test]
fn balls_that_touch_make_a_closed_mesh() {
    let two = |p: Vec3| (p - Vec3::X * 2.0).length().min((p + Vec3::X * 2.0).length()) - 2.0;
    is_within(&small(&two, 1.0, 0.02), 64.0 / 3.0 * PI, 32.0 * PI, 0.02);
}

#[test]
fn walls_and_bars_much_thinner_than_the_step_are_found() {
    // A wall of a tenth of the step, along the net and slanted
    let wall = small(&|p| (p.x - 0.3).abs() - 0.05, 1.0, 0.02);
    assert!((wall.volume() / 14.4 - 1.0).abs() < 1e-3, "{}", wall.volume());
    let slanted = small(&|p| ((p.x + p.y) / SQRT_2 - 0.3).abs() - 0.1, 1.0, 0.02);
    // Between the lines x + y = sqrt 2 (0.3 +- 0.1): two triangles taken from the larger one, times 12
    let share = |far: f64| (12.0 - SQRT_2 * far).powi(2) / 2.0;
    let volume = (share(0.2) - share(0.4)) * 12.0;
    is_within(&slanted, volume, 2.0 * volume / 0.2, 0.02);
    // A gap in a full box
    let gap = small(&|p| 0.05 - (p.z + 0.2).abs(), 1.0, 0.02);
    assert!((gap.volume() - (1728.0 - 14.4)).abs() < 0.1, "{}", gap.volume());
    // A bar half as wide as the step
    let bar = small(&|p| (p.x - 0.4).hypot(p.y - 0.7) - 0.25, 1.0, 0.01);
    is_within(&bar, PI * 0.75, 6.0 * PI, 0.01);
}

#[test]
fn far_away_it_is_the_same_body() {
    let from = v(5000.0, -7000.0, 9000.0);
    let [low, high] = cube(6.0);
    let made = mesh(&|p| (p - from).length() - 5.0, low + from, high + from, 1.0, 0.01).unwrap();
    is_within(&made, 4.0 / 3.0 * PI * 125.0, 100.0 * PI, 0.01);
}

#[test]
fn the_function_needs_not_be_a_distance() {
    // The same ball by values that grow with the third power, and a thousand times larger
    for function in [|p: Vec3| p.length().powi(3) - 125.0, |p: Vec3| (p.dot(p) - 25.0) * 1000.0] {
        is_within(&small(&function, 1.0, 0.01), 4.0 / 3.0 * PI * 125.0, 100.0 * PI, 0.01);
    }
}

#[test]
fn twice_gives_the_same() {
    let function = |p: Vec3| p.x.sin() * p.y.cos() + p.y.sin() * p.z.cos() + p.z.sin() * p.x.cos();
    let made = small(&function, 0.8, 0.05);
    assert_eq!(made, small(&function, 0.8, 0.05));
    // The surface is odd in space, so it halves the box.
    assert!((made.volume() / 1728.0 - 0.5).abs() < 1e-4, "{}", made.volume());
}

fn fault(result: Result<Lattice>) -> Fault {
    result.unwrap_err().fault
}

#[test]
fn wrong_input_is_refused() {
    let ball = |p: Vec3| p.length() - 5.0;
    let [low, high] = cube(6.0);
    for (from, to) in
        [(high, low), (low, v(6.0, 6.0, -6.0)), (v(f64::NAN, 0.0, 0.0), high), (low, high * f64::INFINITY)]
    {
        assert_eq!(fault(mesh(&ball, from, to, 1.0, 0.1)), Fault::Argument);
    }
    for (step, limit) in [(0.0, 0.1), (-1.0, 0.1), (f64::NAN, 0.1), (1.0, 0.0), (1.0, f64::INFINITY), (1.0, 1e-12)] {
        assert_eq!(fault(mesh(&ball, low, high, step, limit)), Fault::Argument);
    }
    assert_eq!(fault(mesh(&|p| if p.x > 2.0 { f64::NAN } else { 1.0 }, low, high, 1.0, 0.1)), Fault::Refused);
    assert_eq!(fault(mesh(&|p| 1.0 / (p.x * 0.0), low, high, 1.0, 0.1)), Fault::Refused);
    // Too many cells
    assert_eq!(fault(mesh(&ball, low, high, 1e-4, 0.1)), Fault::Limit);
}
