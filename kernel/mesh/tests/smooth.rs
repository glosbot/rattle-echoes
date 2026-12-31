// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Smoother skins, against the shapes that the noise was put on.

use body::Mesh;
use common::{ball, cuboid, heap, volume};
use mesh::even::{Even, even, refine};
use mesh::reduce::apart;
use mesh::smooth::{Smooth, Way, smooth};
use num::Vec3;

mod common;

/// A number between -1 and 1 that looks like chance and is the same on every computer.
fn chance(i: u32) -> f64 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    f64::from(x ^ (x >> 16)) / f64::from(u32::MAX) * 2.0 - 1.0
}

fn noisy(mesh: &Mesh, high: f64) -> Mesh {
    let mut made = mesh.clone();
    for (i, p) in (0u32..).zip(&mut made.points) {
        *p = *p + Vec3::new(chance(3 * i), chance(3 * i + 1), chance(3 * i + 2)) * high;
    }
    made
}

#[test]
fn what_is_flat_and_sharp_stays() {
    let block = refine(&cuboid([0.0; 3], [10.0, 8.0, 6.0]), 1.0).unwrap();
    for way in [Way::Gentle, Way::Strong, Way::Flats] {
        let made = smooth(&block, &Smooth { way, ..Smooth::new(10) }).unwrap();
        assert!(made.moved < 1e-12, "{way:?} {}", made.moved);
        assert!(made.rough[0] < 1e-9 && made.rough[1] < 1e-9);
    }
}

#[test]
fn bumps_on_flat_sides_go_and_the_volume_stays() {
    let block = even(&cuboid([0.0; 3], [20.0; 3]), &Even::new(1.5, 0.01)).unwrap().mesh;
    let mut bumpy = block.clone();
    // Points inside of the six sides move in and out, those on edges do not
    for (i, p) in (0u32..).zip(&mut bumpy.points) {
        let on = [p.x, p.y, p.z].map(|x| x.abs() < 1e-9 || (x - 20.0).abs() < 1e-9);
        if on.iter().filter(|on| **on).count() == 1 {
            let up = Vec3::new(f64::from(on[0]), f64::from(on[1]), f64::from(on[2]));
            *p = *p + up * (0.2 * chance(i));
        }
    }
    let wanted = volume(&bumpy);
    for (way, rounds) in [(Way::Gentle, 20), (Way::Strong, 60)] {
        let made = smooth(&bumpy, &Smooth { way, rounds, ..Smooth::new(1) }).unwrap();
        assert!((volume(&made.mesh) / wanted - 1.0).abs() < 1e-11);
        let far = apart(&made.mesh, &block, 1e-3).unwrap().most();
        println!("{way:?}: rough {:?}, {far} from the block", made.rough);
        assert!(made.rough[1] < 0.3 * made.rough[0]);
        assert!(far < if way == Way::Strong { 0.05 } else { 0.15 });
        // The edges are where they were
        for (p, q) in made.mesh.points.iter().zip(&block.points) {
            let on = [q.x, q.y, q.z].iter().filter(|x| x.abs() < 1e-9 || (**x - 20.0).abs() < 1e-9).count();
            assert!(on < 2 || (*p - *q).length() < 1e-12);
        }
    }
}

#[test]
fn a_noisy_ball_becomes_round_and_keeps_its_volume() {
    let clean = ball(Vec3::ZERO, 10.0, 30);
    let clean = even(&clean, &Even::new(0.9, 0.1)).unwrap().mesh;
    let bumpy = noisy(&clean, 0.1);
    let off = |mesh: &Mesh| {
        (mesh.points.iter().map(|p| (p.length() - 10.0).powi(2)).sum::<f64>() / mesh.points.len() as f64).sqrt()
    };
    let made = smooth(&bumpy, &Smooth { sharp: std::f64::consts::PI, ..Smooth::new(15) }).unwrap();
    println!("off {} then {}, rough {:?}, moved {}", off(&bumpy), off(&made.mesh), made.rough, made.moved);
    assert!((volume(&made.mesh) / volume(&bumpy) - 1.0).abs() < 1e-11);
    assert!(off(&made.mesh) < 0.45 * off(&bumpy) && made.rough[1] < 0.4 * made.rough[0]);
}

#[test]
fn a_noisy_block_gets_flat_sides_and_crisp_edges_back() {
    let block = even(&cuboid([0.0; 3], [20.0, 16.0, 12.0]), &Even::new(1.0, 0.01)).unwrap().mesh;
    let bumpy = noisy(&block, 0.12);
    let how = Smooth { way: Way::Flats, sharp: 60f64.to_radians(), ..Smooth::new(20) };
    let made = smooth(&bumpy, &how).unwrap();
    let before = apart(&bumpy, &block, 1e-3).unwrap().most();
    let after = apart(&made.mesh, &block, 1e-3).unwrap().most();
    println!("{before} then {after}, rough {:?}", made.rough);
    assert!((volume(&made.mesh) / volume(&bumpy) - 1.0).abs() < 1e-11);
    assert!(made.rough[1] < 0.15 * made.rough[0] && after < before);
}

#[test]
fn no_point_goes_farther_than_allowed() {
    let clean = even(&ball(Vec3::ZERO, 10.0, 24), &Even::new(1.0, 0.2)).unwrap().mesh;
    let bumpy = noisy(&clean, 0.15);
    let how = Smooth { farthest: 0.05, sharp: std::f64::consts::PI, ..Smooth::new(20) };
    let made = smooth(&bumpy, &how).unwrap();
    println!("moved {:e}", made.moved - 0.05);
    assert!(made.moved <= 0.05 && made.moved > 0.049);
    assert!(apart(&made.mesh, &bumpy, 1e-3).unwrap().most() <= 0.051);
    assert!((volume(&made.mesh) / volume(&bumpy) - 1.0).abs() < 1e-11);
}

#[test]
fn an_open_sheet_keeps_its_corners() {
    let mut sheet = cuboid([0.0; 3], [10.0, 10.0, 1.0]);
    sheet.triangles.truncate(2);
    sheet.surfaces.truncate(2);
    let sheet = refine(&sheet, 1.0).unwrap();
    let mut bumpy = sheet.clone();
    for (i, p) in (0u32..).zip(&mut bumpy.points) {
        p.z += 0.1 * chance(i);
    }
    let made = smooth(&bumpy, &Smooth { way: Way::Strong, sharp: 1.5, ..Smooth::new(30) }).unwrap();
    assert!(made.rough[1] < 0.2 * made.rough[0]);
    for (p, q) in made.mesh.points.iter().zip(&bumpy.points) {
        let corner = [q.x, q.y].iter().all(|x| x.abs() < 1e-9 || (x - 10.0).abs() < 1e-9);
        assert!(!corner || p == q);
    }
}

#[test]
fn wrong_input_is_refused() {
    let block = cuboid([0.0; 3], [1.0; 3]);
    assert_eq!(smooth(&block, &Smooth::new(0)).unwrap().mesh, block);
    assert!(smooth(&block, &Smooth { farthest: 0.0, ..Smooth::new(1) }).is_err());
    assert!(smooth(&block, &Smooth { sharp: f64::NAN, ..Smooth::new(1) }).is_err());
    let crossing = heap(&[block.clone(), cuboid([0.5; 3], [1.5; 3])]);
    assert!(smooth(&crossing, &Smooth::new(1)).unwrap_err().to_string().contains("cross"));
    assert!(smooth(&Mesh::default(), &Smooth::new(3)).unwrap().mesh.triangles.is_empty());
}
