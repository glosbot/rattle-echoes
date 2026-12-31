// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Free surfaces over meshes whose true shape is known.

mod common;

use body::{Mesh, Shapes, examine};
use mesh::to_body::{Made, Rest, ToBody, body, free};
use num::{Result, Vec3};
use std::f64::consts::{PI, TAU};

/// A net of `around` times `rows` points, closed around u, both from 0 to 1. Each end gets a flat lid.
fn tube(around: u32, rows: u32, at: impl Fn(f64, f64) -> Vec3) -> Mesh {
    let mut mesh = Mesh::default();
    for j in 0..=rows {
        (0..around)
            .for_each(|i| mesh.points.push(at(f64::from(i) / f64::from(around), f64::from(j) / f64::from(rows))));
    }
    let number = |i: u32, j: u32| j * around + i % around;
    for j in 0..rows {
        for i in 0..around {
            let [a, b, c, d] = [number(i, j), number(i + 1, j), number(i + 1, j + 1), number(i, j + 1)];
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    // A lid that may be hollow at its side: all its triangles meet in the middle
    let lids = mesh.points.len() as u32;
    for (lid, row) in [(lids, 0), (lids + 1, rows)] {
        let ring = (0..around).map(|i| mesh.points[number(i, row) as usize]);
        let middle = ring.fold(Vec3::ZERO, |sum, p| sum + p) / f64::from(around);
        mesh.points.push(middle);
        for i in 0..around {
            let (a, b) = (number(i, row), number(i + 1, row));
            mesh.triangles.push(if row == 0 { [lid, b, a] } else { [lid, a, b] });
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

fn shown(name: &str, mesh: &Mesh, volume: f64, off: f64, make: impl Fn(&mut Shapes, &Mesh) -> Result<Made>) -> Made {
    let mut shapes = Shapes::default();
    let time = std::time::Instant::now();
    let made = make(&mut shapes, mesh).unwrap_or_else(|error| panic!("{name}: {error:?}"));
    let took = time.elapsed();
    let size = examine(&shapes, &made.body).unwrap().1.expect("a closed body");
    let miss = size.volume / volume - 1.0;
    println!(
        "{name}: {} triangles, {took:.1?}, {:?}, volume {miss:.1e}, farthest {:.1e} mm, kink {:.3}",
        mesh.triangles.len(),
        made.kinds,
        made.farthest,
        made.kink
    );
    assert!(miss.abs() < off, "{name}: volume {} instead of {volume}", size.volume);
    made
}

fn laid(within: f64) -> ToBody {
    ToBody { rest: Rest::Laid(within), ..ToBody::default() }
}

#[test]
fn an_egg() {
    // Half axes of 6, 9 and 12 mm
    for (rows, off) in [(12, 2e-3), (24, 3e-4)] {
        let mut egg = common::ball(Vec3::ZERO, 1.0, rows);
        egg.points.iter_mut().for_each(|p| *p = Vec3::new(p.x * 6.0, p.y * 9.0, p.z * 12.0));
        let volume = 4.0 / 3.0 * PI * 6.0 * 9.0 * 12.0;
        let made = shown("egg", &egg, volume, off, |shapes, mesh| free(shapes, mesh, 0.01, 0.6));
        assert!(made.kinds[..5] == [0; 5] && made.farthest < 0.012 && made.kink < 0.1);
    }
}

#[test]
fn a_vase() {
    // Its cross section is an ellipse with half axes r and 0.7 r, r = 10 + 3 sin(2 pi z / 40)
    let r = |z: f64| 10.0 + 3.0 * (TAU * z / 40.0).sin();
    let vase = tube(48, 36, |u, v| {
        let (sin, cos) = (TAU * u).sin_cos();
        let z = 32.0 * v;
        Vec3::new(r(z) * cos, 0.7 * r(z) * sin, z)
    });
    // The integral of r² from 0 to 32
    let w = TAU / 40.0;
    let square = 100.0 * 32.0 + 60.0 * (1.0 - (w * 32.0).cos()) / w + 9.0 * (16.0 - (2.0 * w * 32.0).sin() / (4.0 * w));
    let made = shown("vase", &vase, 0.7 * PI * square, 1e-3, |shapes, mesh| body(shapes, mesh, &laid(0.01)));
    assert!(made.kinds[0] == 2 && made.kinds[1..5] == [0; 4]);
}

#[test]
fn a_dome_on_a_cylinder() {
    // A half egg of 6 x 6 x 9 mm on a rod of 6 mm: they go over into each other smoothly
    let high = 0.95 * PI / 2.0;
    let mut rod = tube(48, 25, |u, v| {
        let (sin, cos) = (TAU * u).sin_cos();
        let row = 25.0 * v;
        let (up, out) = ((row - 1.0).max(0.0) / 24.0 * high).sin_cos();
        let (r, z) = (6.0 * out, 10.0 * row.min(1.0) + 9.0 * up);
        Vec3::new(r * cos, r * sin, z)
    });
    // The middle of the upper lid is the tip of the egg
    let last = rod.points.len() - 1;
    rod.points[last].z = 19.0;
    let volume = PI * 36.0 * (10.0 + 6.0);
    let made = shown("dome", &rod, volume, 1e-3, |shapes, mesh| body(shapes, mesh, &laid(0.01)));
    assert_eq!(made.kinds[..5], [1, 1, 0, 0, 0]);
    let radius = made.exact.faces.iter().find_map(|face| match face.surface {
        geom::Surface::Cylinder { radius, .. } => Some(radius),
        _ => None,
    });
    assert_eq!(radius, Some(6.0));
}

#[test]
fn a_knob_with_five_waves() {
    let r = |u: f64| 15.0 + 1.5 * (5.0 * TAU * u).cos();
    let knob = tube(120, 12, |u, v| {
        let (sin, cos) = (TAU * u).sin_cos();
        // A little wider in the middle
        let wide = 1.0 + 0.1 * (PI * v).sin();
        Vec3::new(r(u) * wide * cos, r(u) * wide * sin, 14.0 * v)
    });
    let area = PI * (225.0 + 1.5 * 1.5 / 2.0);
    let square = 1.0 + 0.2 * 2.0 / PI + 0.01 / 2.0;
    shown("knob", &knob, area * square * 14.0, 1e-3, |shapes, mesh| body(shapes, mesh, &laid(0.01)));
}

#[test]
fn a_bent_ring() {
    // Around a circle of 20 mm that waves up and down, an oval of 4 x 6 mm that stands upright
    let (long, short) = (60, 24);
    let mut ring = Mesh::default();
    for i in 0..long {
        let (sin, cos) = (TAU * f64::from(i) / f64::from(long)).sin_cos();
        for j in 0..short {
            let (up, out) = (TAU * f64::from(j) / f64::from(short)).sin_cos();
            let r = 20.0 + 4.0 * out;
            ring.points.push(Vec3::new(r * cos, r * sin, 6.0 * up + 3.0 * (2.0 * cos * cos - 1.0)));
        }
    }
    let at = |i: u32, j: u32| i % long * short + j % short;
    for i in 0..long {
        for j in 0..short {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            ring.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    ring.surfaces = vec![0; ring.triangles.len()];
    // The waves only push it up and down: it stays as large as the flat one (Pappus)
    let volume = 24.0 * PI * TAU * 20.0;
    shown("ring", &ring, volume, 2e-3, |shapes, mesh| free(shapes, mesh, 0.01, 0.6));
}

/// A plate of 40 x 30 mm whose top is a wave, 8 + 1.5 sin(x / 7) cos(y / 6), with `count` steps along x.
fn waved(count: u32) -> Mesh {
    let rows = count * 3 / 4;
    let mut plate = Mesh::default();
    let number = |i: u32, j: u32| 2 * (j * (count + 1) + i);
    for j in 0..=rows {
        for i in 0..=count {
            let (x, y) = (40.0 * f64::from(i) / f64::from(count), 30.0 * f64::from(j) / f64::from(rows));
            plate.points.push(Vec3::new(x, y, 0.0));
            plate.points.push(Vec3::new(x, y, 8.0 + 1.5 * (x / 7.0).sin() * (y / 6.0).cos()));
        }
    }
    for j in 0..rows {
        for i in 0..count {
            let [a, b, c, d] = [number(i, j), number(i + 1, j), number(i + 1, j + 1), number(i, j + 1)];
            plate.triangles.extend([[a, c, b], [a, d, c], [a + 1, b + 1, c + 1], [a + 1, c + 1, d + 1]]);
        }
    }
    let mut wall = |a: u32, b: u32| plate.triangles.extend([[a, b, b + 1], [a, b + 1, a + 1]]);
    (0..count).for_each(|i| wall(number(i, 0), number(i + 1, 0)));
    (0..count).for_each(|i| wall(number(i + 1, rows), number(i, rows)));
    (0..rows).for_each(|j| wall(number(count, j), number(count, j + 1)));
    (0..rows).for_each(|j| wall(number(0, j + 1), number(0, j)));
    plate.surfaces = vec![0; plate.triangles.len()];
    plate
}

#[test]
fn a_plate_with_a_waved_top() {
    let volume = 40.0 * 30.0 * 8.0 + 1.5 * 7.0 * (1.0 - (40.0_f64 / 7.0).cos()) * 6.0 * (30.0_f64 / 6.0).sin();
    for (x, y, z) in [(0.0, 0.0, 0.0), (0.4, 0.7, 0.2)] {
        let plate = common::turned(&waved(40), x, y, z);
        let made = shown("plate", &plate, volume, 1e-4, |shapes, mesh| body(shapes, mesh, &laid(0.005)));
        assert_eq!(made.kinds[..5], [5, 0, 0, 0, 0]);
        assert!(made.farthest < 0.01);
    }
}

#[test]
fn an_open_skin() {
    // Only the wave: a surface body with one border
    let mut wave = waved(40);
    let is_top = |t: &[u32; 3]| t.iter().all(|p| p % 2 == 1);
    wave.triangles.retain(is_top);
    wave.surfaces.truncate(wave.triangles.len());
    let mut shapes = Shapes::default();
    let made = free(&mut shapes, &wave, 0.005, 0.6).unwrap();
    assert!(!made.exact.solid && made.kinds[..5] == [0; 5]);
    // On the true wave everywhere
    let far = made.body.mesh.points.iter().map(|p| p.z - 8.0 - 1.5 * (p.x / 7.0).sin() * (p.y / 6.0).cos());
    assert!(far.map(f64::abs).fold(0.0, f64::max) < 0.02);
}

#[test]
fn what_cannot_be_laid_is_refused() {
    let mut shapes = Shapes::default();
    let plate = waved(12);
    for within in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(body(&mut shapes, &plate, &laid(within)).unwrap_err().fault, num::Fault::Refused);
        assert_eq!(free(&mut shapes, &plate, within, 0.6).unwrap_err().fault, num::Fault::Refused);
    }
    assert_eq!(free(&mut shapes, &plate, 0.01, 2.0).unwrap_err().fault, num::Fault::Refused);
    // A mesh with three triangles at one side is no skin
    let mut bad = plate.clone();
    bad.triangles.push([0, 2, 5]);
    bad.surfaces.push(0);
    assert_eq!(free(&mut shapes, &bad, 0.01, 0.6).unwrap_err().fault, num::Fault::Refused);
    // Points that scatter by more than `within` lie on no smooth skin
    let mut rough = waved(24);
    for (i, p) in rough.points.iter_mut().enumerate().filter(|(i, _)| i % 2 == 1) {
        p.z += if (i / 2) % 3 == 0 { 0.4 } else { -0.2 };
    }
    let error = free(&mut shapes, &rough, 1e-4, 1.0).unwrap_err();
    assert!(matches!(error.fault, num::Fault::Refused | num::Fault::Limit), "{error:?}");
}

#[test]
fn a_flat_egg_turned() {
    // Cut in the first way it has a patch with a corner of 5 degrees, on which no triangles fit
    let mut egg = common::ball(Vec3::ZERO, 1.0, 21);
    let half = [12.45455075800518, 14.254319451405502, 3.436280213529773];
    egg.points.iter_mut().for_each(|p| *p = Vec3::new(p.x * half[0], p.y * half[1], p.z * half[2]));
    let egg = common::turned(&egg, 2.8507482485792472, 0.4610082706940335, -0.6351798856500683);
    let volume = 4.0 / 3.0 * PI * half[0] * half[1] * half[2];
    let made = shown("flat egg", &egg, volume, 1e-3, |shapes, mesh| free(shapes, mesh, 0.02, 0.7));
    assert!(made.kinds[..5] == [0; 5] && made.farthest < 0.025 && made.kink < 0.1);
}

#[test]
fn a_twisted_bar_with_three_lobes() {
    // Somewhere on it a few sides always lie on a cylinder or a ring by chance
    let bar = tube(150, 25, |u, v| {
        let (sin, cos) = (TAU * u).sin_cos();
        let r = 8.0 * (1.0 + 0.07 * (3.0 * TAU * u + 2.0 * v).cos()) * (1.0 - 0.2 * v * v);
        Vec3::new(r * cos, r * sin, 4.0 * v)
    });
    let volume = PI * 64.0 * (1.0 + 0.07 * 0.07 / 2.0) * (1.0 - 0.4 / 3.0 + 0.04 / 5.0) * 4.0;
    let made = shown("bar", &bar, volume, 1e-4, |shapes, mesh| body(shapes, mesh, &laid(0.02)));
    assert_eq!(made.kinds[..5], [2, 0, 0, 0, 0]);
}
