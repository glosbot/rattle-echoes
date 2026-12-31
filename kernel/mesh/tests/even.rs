// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Even triangles, against sizes worked out by hand.

use body::Mesh;
use common::{ball, cuboid, heap, volume};
use mesh::even::{Even, even, quality, refine};
use mesh::reduce::apart;
use num::Vec3;
use std::f64::consts::{PI, TAU};

mod common;

/// A round bar with a bore, as a CAD program writes it: long thin triangles.
fn tube(outer: f64, inner: f64, height: f64, steps: u32) -> Mesh {
    let mut mesh = Mesh::default();
    for (r, z) in [(outer, 0.0), (outer, height), (inner, height), (inner, 0.0)] {
        for i in 0..steps {
            let a = TAU * f64::from(i) / f64::from(steps);
            mesh.points.push(Vec3::new(r * a.cos(), r * a.sin(), z));
        }
    }
    for ring in 0..4 {
        for i in 0..steps {
            let (a, b) = (ring * steps + i, ring * steps + (i + 1) % steps);
            let (c, d) = ((a + steps) % (4 * steps), (b + steps) % (4 * steps));
            mesh.triangles.extend([[a, b, d], [a, d, c]]);
            mesh.surfaces.extend([ring; 2]);
        }
    }
    mesh
}

fn is_clean(mesh: &Mesh) {
    mesh.check().unwrap();
    assert!(mesh::unclean::touches(mesh).unwrap().is_empty());
}

#[test]
fn a_finer_mesh_is_the_same_body() {
    let block = cuboid([0.0; 3], [10.0, 4.0, 3.0]);
    let made = refine(&block, 1.5).unwrap();
    is_clean(&made);
    assert!(quality(&made).unwrap().sides[1] <= 1.5);
    assert!((volume(&made) - 120.0).abs() < 1e-12);
    assert!(apart(&made, &block, 1e-6).unwrap().most() <= 1e-6);
    assert_eq!(refine(&block, 100.0).unwrap().triangles.len(), 12);
    assert!(refine(&block, 0.0).is_err() && refine(&block, f64::NAN).is_err());
    assert!(refine(&block, 1e-3).is_err(), "too many triangles");
}

#[test]
fn a_block_stays_exact_and_gets_even_triangles() {
    let block = cuboid([0.0; 3], [40.0, 30.0, 10.0]);
    let made = even(&block, &Even::new(2.0, 0.01)).unwrap();
    is_clean(&made.mesh);
    let good = quality(&made.mesh).unwrap();
    println!("{} triangles, {good:?}, {:?}", made.mesh.triangles.len(), made.apart);
    assert!((volume(&made.mesh) - 12000.0).abs() < 1e-8);
    assert!(made.apart.most() <= 1e-4);
    assert!((good.mean - 2.0).abs() < 0.3 && good.sides[1] < 3.0 && good.sides[0] > 0.9);
    assert!(good.least > 30f64.to_radians() && good.usual > 50f64.to_radians());
    // Each side of the block keeps its surface number
    for (t, &side) in made.mesh.triangles.iter().zip(&made.mesh.surfaces) {
        let [a, b, c] = t.map(|p| made.mesh.points[p as usize]);
        let up = (b - a).cross(c - a).unit().unwrap();
        let wanted = [-Vec3::Z, Vec3::Z, -Vec3::Y, Vec3::Y, -Vec3::X, Vec3::X][side as usize];
        assert!((up - wanted).length() < 1e-9);
    }
}

#[test]
fn a_tube_keeps_its_edges() {
    let old = tube(20.0, 12.0, 15.0, 96);
    let made = even(&old, &Even::new(1.6, 0.05)).unwrap();
    is_clean(&made.mesh);
    let good = quality(&made.mesh).unwrap();
    println!("{} triangles, {good:?}, {:?}", made.mesh.triangles.len(), made.apart);
    assert!(made.apart.most() <= 0.0505);
    assert!(good.least > 25f64.to_radians() && good.usual > 48f64.to_radians());
    let formula = PI * (400.0 - 144.0) * 15.0;
    assert!((volume(&made.mesh) / formula - 1.0).abs() < 3e-3);
    // The rim is a line of points at the full height, all around
    let rim = made.mesh.points.iter().filter(|p| p.z == 15.0 && p.x.hypot(p.y) > 19.98).count();
    assert!(rim as f64 > TAU * 20.0 / 2.2, "{rim}");
}

#[test]
fn sides_get_shorter_where_the_skin_bends() {
    let old = tube(20.0, 2.0, 5.0, 180);
    let how = Even { finest: 0.2, ..Even::new(4.0, 0.02) };
    let made = even(&old, &how).unwrap();
    is_clean(&made.mesh);
    assert!(made.apart.most() <= 0.0202);
    let one = even(&old, &Even::new(0.45, 0.02));
    println!("{} triangles, one length {:?}", made.mesh.triangles.len(), one.map(|made| made.mesh.triangles.len()));
    assert!(made.mesh.triangles.len() < 6000);
    // One length that is too long is refused and says so
    let why = even(&old, &Even::new(4.0, 0.02)).unwrap_err();
    assert!(why.to_string().contains("shorter sides"), "{why}");
}

#[test]
fn a_ball_gets_triangles_of_one_size() {
    let old = ball(Vec3::new(1.0, 2.0, 3.0), 10.0, 40);
    let made = even(&old, &Even::new(1.0, 0.05)).unwrap();
    is_clean(&made.mesh);
    let good = quality(&made.mesh).unwrap();
    println!("{} triangles, {good:?}, {:?}", made.mesh.triangles.len(), made.apart);
    assert!(good.least > 30f64.to_radians() && good.usual > 50f64.to_radians());
    assert!(made.mesh.points.iter().all(|p| (*p - Vec3::new(1.0, 2.0, 3.0)).length() > 9.96));
}

#[test]
fn an_open_sheet_keeps_its_border() {
    let mut sheet = cuboid([0.0; 3], [12.0, 9.0, 1.0]);
    sheet.triangles.truncate(2);
    sheet.surfaces.truncate(2);
    let made = even(&sheet, &Even::new(1.0, 0.01)).unwrap().mesh;
    let area: f64 = made
        .triangles
        .iter()
        .map(|t| t.map(|p| made.points[p as usize]))
        .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
        .sum();
    assert!((area - 108.0).abs() < 1e-10);
}

#[test]
fn wrong_input_is_refused() {
    let block = cuboid([0.0; 3], [4.0; 3]);
    for how in [
        Even::new(0.0, 0.1),
        Even::new(1.0, 0.0),
        Even::new(f64::NAN, 0.1),
        Even { finest: 2.0, ..Even::new(1.0, 0.1) },
    ] {
        assert!(even(&block, &how).is_err());
    }
    let crossing = heap(&[block.clone(), cuboid([2.0; 3], [6.0; 3])]);
    let why = even(&crossing, &Even::new(1.0, 0.1)).unwrap_err();
    assert!(why.to_string().contains("cross"), "{why}");
    assert!(even(&Mesh::default(), &Even::new(1.0, 0.1)).unwrap().mesh.triangles.is_empty());
    assert!(quality(&Mesh::default()).is_err());
}
