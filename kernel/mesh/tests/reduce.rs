// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fewer triangles, and the distance between two meshes, against sizes worked out by hand.

use body::Mesh;
use common::{ball, cuboid, heap, volume};
use mesh::reduce::{Apart, Reduce, apart, reduce};
use num::Vec3;
use std::f64::consts::PI;

mod common;

/// Every triangle divided into four, `times` times.
fn finer(mesh: &Mesh, times: usize) -> Mesh {
    let mut mesh = mesh.clone();
    for _ in 0..times {
        let mut middles = std::collections::BTreeMap::new();
        let mut next = Mesh { points: mesh.points.clone(), ..Mesh::default() };
        for (t, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
            let [ab, bc, ca] = [0, 1, 2].map(|k| {
                let (a, b) = (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
                *middles.entry((a, b)).or_insert_with(|| {
                    next.points.push((mesh.points[a as usize] + mesh.points[b as usize]) / 2.0);
                    next.points.len() as u32 - 1
                })
            });
            let [a, b, c] = *t;
            next.triangles.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            next.surfaces.extend([*surface; 4]);
        }
        mesh = next;
    }
    mesh
}

/// A wavy square of `count` times `count` steps, `side` long.
fn waves(count: u32, side: f64, high: f64) -> Mesh {
    let mut mesh = Mesh::default();
    let step = side / f64::from(count);
    for i in 0..=count {
        for j in 0..=count {
            let (x, y) = (f64::from(i) * step, f64::from(j) * step);
            mesh.points.push(Vec3::new(x, y, high * (x / 5.0).sin() * (y / 7.0).cos()));
        }
    }
    let at = |i, j| i * (count + 1) + j;
    for i in 0..count {
        for j in 0..count {
            mesh.triangles
                .extend([[at(i, j), at(i + 1, j), at(i + 1, j + 1)], [at(i, j), at(i + 1, j + 1), at(i, j + 1)]]);
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

#[test]
fn boxes_in_each_other_are_as_far_apart_as_their_corners() {
    let small = cuboid([0.0; 3], [10.0; 3]);
    let large = cuboid([-1.0; 3], [11.0; 3]);
    let Apart { there, back } = apart(&small, &large, 1e-6).unwrap();
    assert!((there - 1.0).abs() < 1e-6, "{there}");
    assert!((back - 3f64.sqrt()).abs() <= 1e-6 && back >= 3f64.sqrt() - 1e-12, "{back}");
}

#[test]
fn the_farthest_point_may_lie_inside_a_triangle() {
    // One plate over two that leave a gap of 4: the middle of the gap is 2 beside both and 1 above
    let plate = |from: f64, to: f64, z: f64| {
        let points = [(from, 0.0), (to, 0.0), (to, 9.0), (from, 9.0)].map(|(x, y)| Vec3::new(x, y, z)).to_vec();
        Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![0; 2] }
    };
    let two = heap(&[plate(-20.0, 3.0, 0.0), plate(7.0, 30.0, 0.0)]);
    let far = apart(&plate(-20.0, 30.0, 1.0), &two, 1e-4).unwrap();
    assert!((far.there - 5f64.sqrt()).abs() <= 1e-4 && far.there >= 5f64.sqrt() - 1e-9, "{far:?}");
    assert!((far.back - 1.0).abs() <= 1e-4);
    assert_eq!(apart(&two, &two, 1e-4).unwrap(), Apart::default());
}

#[test]
fn flat_sides_come_back_to_the_fewest_triangles_exactly() {
    let block = cuboid([0.0; 3], [40.0, 30.0, 10.0]);
    let fine = finer(&block, 4);
    assert_eq!(fine.triangles.len(), 12 * 256);
    let made = reduce(&fine, &Reduce::within(0.01)).unwrap();
    assert_eq!(made.mesh.triangles.len(), 12);
    made.mesh.check().unwrap();
    assert!((volume(&made.mesh) - 12000.0).abs() < 1e-9);
    assert!(made.apart.most() < 1e-9, "{:?}", made.apart);
    // Without sharp edges the distance alone keeps the corners near
    let made = reduce(&fine, &Reduce { sharp: PI, ..Reduce::within(0.01) }).unwrap();
    assert_eq!(made.mesh.triangles.len(), 12);
}

#[test]
fn a_ball_keeps_the_distance_and_loses_most_triangles() {
    let fine = ball(Vec3::new(3.0, -5.0, 8.0), 20.0, 40);
    for within in [0.5, 0.1, 0.02] {
        let made = reduce(&fine, &Reduce::within(within)).unwrap();
        made.mesh.check().unwrap();
        // Measured again by the public function, and by points of the ball itself
        let again = apart(&fine, &made.mesh, 1e-5 * within).unwrap();
        assert!(again.most() <= (1.0 + 1e-5) * within, "{again:?}");
        assert!(made.apart.most() <= 1.01 * within);
        println!("within {within}: {} of {} triangles, {again:?}", made.mesh.triangles.len(), fine.triangles.len());
        // A net of even triangles with sides s lies s²/6r from its ball in the middle of each; both sides are used here
        let side = (6.0 * 20.0 * 2.0 * within).sqrt();
        let fewest = 4.0 * PI * 400.0 / (3f64.sqrt() / 4.0 * side * side);
        assert!((made.mesh.triangles.len() as f64) < (2.5 * fewest).max(12.0), "{fewest}");
    }
}

#[test]
fn borders_and_groups_stay_as_lines() {
    let mut sheet = waves(40, 40.0, 1.0);
    let middle = |t: &[u32; 3]| t.iter().map(|&p| sheet.points[p as usize].x).sum::<f64>() / 3.0;
    sheet.surfaces = sheet.triangles.iter().map(|t| u32::from(middle(t) > 20.0)).collect();
    let made = reduce(&sheet, &Reduce { groups: true, ..Reduce::within(0.05) }).unwrap();
    println!("{} of {}", made.mesh.triangles.len(), sheet.triangles.len());
    assert!(made.mesh.triangles.len() < 1000);
    let mut left = 0;
    for (t, &group) in made.mesh.triangles.iter().zip(&made.mesh.surfaces) {
        for p in t.map(|p| made.mesh.points[p as usize]) {
            assert!(if group == 1 { p.x > 19.95 } else { p.x < 20.05 });
            left += usize::from(p.x < 0.05 && p.y < 0.05);
        }
    }
    assert!(left > 0, "the corner of the sheet is there");
}

#[test]
fn a_number_of_triangles_is_met_or_refused() {
    let fine = ball(Vec3::ZERO, 10.0, 20);
    let made = reduce(&fine, &Reduce { count: 400, ..Reduce::within(1.0) }).unwrap();
    assert!(made.mesh.triangles.len() <= 400 && made.mesh.triangles.len() >= 398);
    assert!(made.apart.most() < 0.3);
    let why = reduce(&fine, &Reduce { count: 10, ..Reduce::within(0.05) }).unwrap_err();
    assert!(why.to_string().contains("fewest"), "{why}");
}

#[test]
fn thin_walls_do_not_go_through_each_other() {
    // A wall of 0.2 mm around a ball: 0.15 mm on both sides are more than it has
    let wall = heap(&[ball(Vec3::ZERO, 10.0, 24), mesh::repair::reversed(&ball(Vec3::ZERO, 9.8, 24))]);
    let made = reduce(&wall, &Reduce::within(0.15)).unwrap();
    made.mesh.check().unwrap();
    assert!(mesh::unclean::touches(&made.mesh).unwrap().is_empty());
    println!("{} of {}", made.mesh.triangles.len(), wall.triangles.len());
    assert!(made.mesh.triangles.len() < wall.triangles.len() / 2);
}

#[test]
fn far_away_and_tiny() {
    let far = Vec3::new(1e6, -2e6, 3e5);
    let mut block = finer(&cuboid([0.0; 3], [4.0, 3.0, 2.0]), 3);
    block.points.iter_mut().for_each(|p| *p = *p + far);
    assert_eq!(reduce(&block, &Reduce::within(1e-3)).unwrap().mesh.triangles.len(), 12);
    let tiny = finer(&cuboid([0.0; 3], [4e-4, 3e-4, 2e-4]), 3);
    assert_eq!(reduce(&tiny, &Reduce::within(1e-6)).unwrap().mesh.triangles.len(), 12);
}

#[test]
fn sides_stay_shorter_than_asked() {
    let fine = finer(&cuboid([0.0; 3], [8.0; 3]), 4);
    let made = reduce(&fine, &Reduce { longest: 3.0, ..Reduce::within(0.01) }).unwrap().mesh;
    for t in &made.triangles {
        for k in 0..3 {
            assert!((made.points[t[k] as usize] - made.points[t[(k + 1) % 3] as usize]).length() <= 3.0);
        }
    }
    assert!(made.triangles.len() < fine.triangles.len() / 4);
}

#[test]
fn wrong_input_is_refused() {
    let block = cuboid([0.0; 3], [1.0; 3]);
    for within in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(reduce(&block, &Reduce::within(within)).is_err());
        assert!(apart(&block, &block, within).is_err());
    }
    assert!(apart(&block, &Mesh::default(), 0.1).is_err());
    let crossing = heap(&[block.clone(), cuboid([0.5; 3], [1.5; 3])]);
    let why = reduce(&crossing, &Reduce::within(0.01)).unwrap_err();
    assert!(why.to_string().contains("crosses"), "{why}");
    let mut doubled = block.clone();
    doubled.triangles.push(doubled.triangles[0]);
    doubled.surfaces.push(0);
    assert!(reduce(&doubled, &Reduce::within(0.01)).is_err());
    assert!(reduce(&Mesh::default(), &Reduce::within(0.01)).unwrap().mesh.triangles.is_empty());
}

#[test]
#[ignore = "takes about half a minute without --release"]
fn a_large_ball() {
    let fine = ball(Vec3::ZERO, 50.0, 160);
    let time = std::time::Instant::now();
    let made = reduce(&fine, &Reduce::within(0.05)).unwrap();
    println!(
        "{} to {} triangles in {:.1?}, {:?}",
        fine.triangles.len(),
        made.mesh.triangles.len(),
        time.elapsed(),
        made.apart
    );
}
