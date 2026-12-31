// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Convex hulls against volumes known by formulas, with every point behind every side.

mod help;

use help::*;
use inspect::Hull;
use num::{Fault, Result, Vec3};
use std::collections::HashMap;
use std::f64::consts::PI;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Numbers from 0 to 1, the same every time.
fn numbers(mut seed: u64) -> impl FnMut() -> f64 {
    move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn volume(hull: &Hull) -> f64 {
    hull.triangles.iter().map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0).sum()
}

fn area(hull: &Hull) -> f64 {
    hull.triangles.iter().map(|[a, b, c]| 0.5 * (*b - *a).cross(*c - *a).length()).sum()
}

/// Every point is behind every side, and the skin closes: each side of a triangle belongs to one other, the other way.
fn is_sound(hull: &Hull, points: &[Vec3], limit: f64) {
    for p in points {
        assert!(hull.depth(*p) >= -limit, "{p:?} {}", hull.depth(*p));
    }
    let key = |p: Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let mut sides = HashMap::new();
    for t in &hull.triangles {
        for i in 0..3 {
            *sides.entry((key(t[i]), key(t[(i + 1) % 3]))).or_insert(0) += 1;
        }
    }
    for (&(a, b), &count) in &sides {
        assert_eq!(count, 1);
        assert_eq!(sides.get(&(b, a)), Some(&1), "an open side");
    }
}

/// Points on a ball, spread evenly by the golden angle.
fn ball(count: usize, radius: f64) -> Vec<Vec3> {
    let turn = PI * (3.0 - 5f64.sqrt());
    (0..count)
        .map(|i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / count as f64;
            let r = (1.0 - z * z).sqrt();
            v(r * (turn * i as f64).cos(), r * (turn * i as f64).sin(), z) * radius
        })
        .collect()
}

#[test]
fn points_on_a_ball() -> Result<()> {
    let points = ball(2000, 10.0);
    let hull = Hull::of(&points)?;
    is_sound(&hull, &points, 1e-9);
    // All points are corners: 2 n - 4 triangles.
    assert_eq!(hull.triangles.len(), 2 * points.len() - 4);
    let full = 4.0 / 3.0 * PI * 1000.0;
    assert!(volume(&hull) < full && volume(&hull) > 0.995 * full, "{}", volume(&hull));
    assert!(area(&hull) < 4.0 * PI * 100.0 && area(&hull) > 0.997 * 4.0 * PI * 100.0);
    // The middle lies a little less than the radius deep.
    let deep = hull.depth(Vec3::ZERO);
    assert!(deep < 10.0 && deep > 9.9, "{deep}");
    Ok(())
}

#[test]
fn random_points_in_a_box() -> Result<()> {
    let mut random = numbers(7);
    let mut points: Vec<Vec3> = (0..3000).map(|_| v(random() * 4.0, random() * 3.0, random() * 2.0)).collect();
    for i in 0..8 {
        points.push(v(4.0 * (i & 1) as f64, 3.0 * (i >> 1 & 1) as f64, 2.0 * (i >> 2) as f64));
    }
    let hull = Hull::of(&points)?;
    is_sound(&hull, &points, 1e-12);
    assert!((volume(&hull) - 24.0).abs() < 1e-12);
    assert!((area(&hull) - 52.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn a_grid_with_every_point_on_a_plane_or_a_line() -> Result<()> {
    let mut points = Vec::new();
    for i in 0..1000 {
        points.push(v((i % 10) as f64, (i / 10 % 10) as f64, (i / 100) as f64));
    }
    for order in [false, true] {
        if order {
            points.reverse();
        }
        let hull = Hull::of(&points)?;
        is_sound(&hull, &points, 1e-12);
        assert!((volume(&hull) - 729.0).abs() < 1e-9, "{}", volume(&hull));
        assert!((area(&hull) - 486.0).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn a_thin_flat_body() -> Result<()> {
    // A plate of 100 x 80 and 0.001 mm, far from the origin.
    let shift = v(1e5, -2e5, 3e5);
    let mut points = Vec::new();
    for i in 0..8 {
        let p = v(100.0 * (i & 1) as f64, 80.0 * (i >> 1 & 1) as f64, 0.001 * (i >> 2) as f64);
        points.push(p + shift);
    }
    let hull = Hull::of(&points)?;
    is_sound(&hull, &points, 1e-9);
    assert!((area(&hull) - 2.0 * (8000.0 + 100.0 * 0.001 + 80.0 * 0.001)).abs() < 1e-3, "{}", area(&hull));
    assert!((hull.depth(shift + v(50.0, 40.0, 0.0005)) - 0.0005).abs() < 1e-9);
    assert!((hull.depth_along(shift + v(50.0, 40.0, 0.0005), Vec3::X)? - 50.0).abs() < 1e-3);
    Ok(())
}

#[test]
fn a_twisted_prism() -> Result<()> {
    // A square of the side 2 turned by 45 degrees on the way up by 3: an antiprism.
    let r = 2f64.sqrt();
    let mut points = Vec::new();
    for k in 0..4 {
        let a = PI / 2.0 * k as f64;
        points.push(v(r * a.cos(), r * a.sin(), 0.0));
        points.push(v(r * (a + PI / 4.0).cos(), r * (a + PI / 4.0).sin(), 3.0));
    }
    let hull = Hull::of(&points)?;
    is_sound(&hull, &points, 1e-12);
    // The volume of a square antiprism is h (A0 + A1 + 4 Am) / 6 with the middle section an octagon.
    // Its corners lie halfway between the turned ones, at the radius r cos(pi / 8).
    let middle = 8.0 / 2.0 * (r * (PI / 8.0).cos()).powi(2) * (PI / 4.0).sin();
    let expected = 3.0 / 6.0 * (4.0 + 4.0 + 4.0 * middle);
    assert!((volume(&hull) - expected).abs() < 1e-12, "{} {expected}", volume(&hull));
    Ok(())
}

#[test]
fn a_cylinder_a_cone_and_a_tetrahedron() -> Result<()> {
    let n = 360;
    let ring = |z: f64, r: f64| {
        (0..n).map(move |i| {
            let a = 2.0 * PI * i as f64 / n as f64;
            v(r * a.cos(), r * a.sin(), z)
        })
    };
    let part = n as f64 * (2.0 * PI / n as f64).sin() / 2.0;
    let cylinder: Vec<Vec3> = ring(0.0, 5.0).chain(ring(7.0, 5.0)).collect();
    let hull = Hull::of(&cylinder)?;
    is_sound(&hull, &cylinder, 1e-9);
    assert!((volume(&hull) - part * 25.0 * 7.0).abs() < 1e-9);
    let cone: Vec<Vec3> = ring(0.0, 5.0).chain([v(0.0, 0.0, 12.0)]).collect();
    let hull = Hull::of(&cone)?;
    is_sound(&hull, &cone, 1e-9);
    assert!((volume(&hull) - part * 25.0 * 12.0 / 3.0).abs() < 1e-9);
    let corners = [Vec3::ZERO, v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)];
    let hull = Hull::of(&corners)?;
    assert_eq!(hull.triangles.len(), 4);
    assert!((volume(&hull) - 1.0 / 6.0).abs() < 1e-15);
    Ok(())
}

#[test]
fn flat_and_wrong_points_are_refused() -> Result<()> {
    let line: Vec<Vec3> = (0..10).map(|i| v(i as f64, 2.0 * i as f64, 3.0 * i as f64)).collect();
    let flat: Vec<Vec3> = (0..100).map(|i| v((i % 10) as f64, (i / 10) as f64, 5.0)).collect();
    let tilted: Vec<Vec3> = (0..100).map(|i| v((i % 10) as f64, (i / 10) as f64, (i % 10 + i / 10) as f64)).collect();
    let same = vec![v(1.0, 1.0, 1.0); 20];
    for points in [line, flat, tilted, same, Vec::new(), vec![Vec3::ZERO, Vec3::X, Vec3::Y]] {
        assert_eq!(Hull::of(&points).unwrap_err().fault, Fault::Refused);
    }
    let wrong = [Vec3::ZERO, Vec3::X, Vec3::Y, v(0.0, f64::INFINITY, 0.0)];
    assert_eq!(Hull::of(&wrong).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn points_nearly_in_one_plane() -> Result<()> {
    // A grid on a plane, one point above it by the last digit of 1: the hull has a volume and nothing is in front.
    let mut points: Vec<Vec3> = (0..100).map(|i| v((i % 10) as f64, (i / 10) as f64, 1.0)).collect();
    points.push(v(4.5, 4.5, 1.0 + f64::EPSILON));
    let hull = Hull::of(&points)?;
    is_sound(&hull, &points, 1e-12);
    Ok(())
}

#[test]
fn many_points_close_together_on_a_ball() -> Result<()> {
    let mut random = numbers(99);
    let points: Vec<Vec3> = (0..4000)
        .map(|_| {
            let p = v(random() - 0.5, random() - 0.5, random() - 0.5);
            p.unit().expect("a direction") * 0.01
        })
        .collect();
    let hull = Hull::of(&points)?;
    is_sound(&hull, &points, 1e-12);
    Ok(())
}

#[test]
fn depth_of_points_and_along_directions() -> Result<()> {
    let cube: Vec<Vec3> = (0..8).map(|i| v((i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64) * 10.0).collect();
    let hull = Hull::of(&cube)?;
    assert!((hull.depth(v(2.0, 5.0, 5.0)) - 2.0).abs() < 1e-12);
    assert!((hull.depth(v(5.0, 5.0, 12.0)) + 2.0).abs() < 1e-12);
    assert!(hull.depth(v(0.0, 3.0, 3.0)).abs() < 1e-12);
    // Along a diagonal the way out of the middle of the cube is 5 sqrt 3.
    assert!((hull.depth_along(v(5.0, 5.0, 5.0), v(1.0, 1.0, 1.0))? - 5.0 * 3f64.sqrt()).abs() < 1e-12);
    assert_eq!(hull.depth_along(v(5.0, 5.0, 5.0), Vec3::ZERO).unwrap_err().fault, Fault::Argument);
    Ok(())
}

#[test]
fn the_hull_of_a_body_with_a_pocket_and_a_hole() -> Result<()> {
    let part = made(|s| {
        let plate = block(s, Vec3::ZERO, v(40.0, 30.0, 10.0))?;
        let pocket = block(s, v(10.0, 10.0, 4.0), v(30.0, 20.0, 11.0))?;
        let drill = prism(s, &[circle([5.0, 5.0], 2.0, false)], -1.0, 11.0)?;
        without(s, &plate, &[&pocket, &drill])
    })?;
    let subject = part.subject()?;
    let hull = subject.hull()?;
    assert!((volume(&hull) - 12000.0).abs() < 1e-9);
    // The floor of the pocket lies 6 mm deep.
    assert!((hull.depth(v(20.0, 15.0, 4.0)) - 4.0).abs() < 1e-12);
    assert!((hull.depth_along(v(20.0, 15.0, 4.0), Vec3::Z)? - 6.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn a_torus_and_a_ball() -> Result<()> {
    let ring = made(|s| feature::torus(s, &feature::Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 3.0))?;
    let hull = ring.subject()?.hull()?;
    // Around a ring: the outer quarters of the tube and a disc between, after Pappus.
    let full =
        2.0 * PI * 10.0 * (PI * 9.0 / 2.0) + 2.0 * PI * (4.0 * 3.0 / (3.0 * PI)) * (PI * 9.0 / 2.0) + PI * 100.0 * 6.0;
    assert!((volume(&hull) - full).abs() < 0.001 * full, "{} {full}", volume(&hull));
    assert!(volume(&hull) < full);
    let ball = made(|s| feature::sphere(s, Vec3::ZERO, 5.0))?;
    let hull = ball.subject()?.hull()?;
    let full = 4.0 / 3.0 * PI * 125.0;
    // The facets lie up to 0.002 mm inside.
    assert!(volume(&hull) < full && volume(&hull) > full * (1.0 - 3.0 * 0.002 / 5.0));
    Ok(())
}
