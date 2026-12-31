// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Meshes of triangles joined into cages.

use form::{Cage, QuadOptions, quads_of};
use num::{Fault, Vec3};
use std::f64::consts::PI;

fn euler(cage: &Cage) -> i64 {
    cage.points.len() as i64 - cage.edges().len() as i64 + cage.faces.len() as i64
}

fn quads(cage: &Cage) -> usize {
    cage.faces.iter().filter(|f| f.len() == 4).count()
}

/// Squares of side `s` on n by m, each cut into two triangles, lifted by `height(i, j)`.
fn grid(n: u32, m: u32, s: f64, height: impl Fn(u32, u32) -> f64) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let points = (0..=n)
        .flat_map(|i| (0..=m).map(move |j| (i, j)))
        .map(|(i, j)| Vec3::new(f64::from(i) * s, f64::from(j) * s, height(i, j)))
        .collect();
    let id = |i: u32, j: u32| i * (m + 1) + j;
    let triangles = (0..n)
        .flat_map(|i| (0..m).map(move |j| (i, j)))
        .flat_map(|(i, j)| {
            let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
            [[a, b, c], [a, c, d]]
        })
        .collect();
    (points, triangles)
}

fn cube(s: f64, from: Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let points = (0..8).map(|i| {
        let at = |bit: usize| f64::from(i >> bit & 1) * s;
        from + Vec3::new(at(0), at(1), at(2))
    });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let triangles = faces.iter().flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]]);
    (points.collect(), triangles.collect())
}

fn make(mesh: &(Vec<Vec3>, Vec<[u32; 3]>)) -> Cage {
    let cage = quads_of(&mesh.0, &mesh.1, &QuadOptions::default()).unwrap();
    cage.check().unwrap();
    cage
}

#[test]
fn a_flat_grid_gives_its_squares() {
    let cage = make(&grid(5, 3, 2.0, |_, _| 0.0));
    assert_eq!((cage.faces.len(), quads(&cage), cage.points.len()), (15, 15, 24));
    assert!(cage.creases.is_empty() && euler(&cage) == 1 && !cage.is_closed());
}

#[test]
fn a_cube_gives_six_faces_with_sharp_edges() {
    for (s, from) in [(10.0, Vec3::ZERO), (0.001, Vec3::new(1e6, 1e6, -1e6))] {
        let cage = make(&cube(s, from));
        assert_eq!((cage.faces.len(), quads(&cage), cage.creases.len()), (6, 6, 12));
        assert!(cage.is_closed() && euler(&cage) == 2);
        let normal = cage.normal(0).unwrap();
        assert!((cage.middle(0) - (from + Vec3::new(s, s, s) * 0.5)).dot(normal) > 0.0);
    }
}

#[test]
fn a_bent_grid_keeps_its_fold() {
    // Folded along i = 2 by a right angle
    let (mut points, triangles) = grid(4, 2, 10.0, |_, _| 0.0);
    for p in &mut points {
        if p.x > 20.0 {
            *p = Vec3::new(20.0, p.y, p.x - 20.0);
        }
    }
    let cage = make(&(points, triangles));
    assert_eq!((quads(&cage), cage.creases.len()), (8, 2));
    assert!(cage.creases.values().all(|s| s.is_infinite()));
}

#[test]
fn a_tetrahedron_and_a_single_triangle_stay() {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
    let cage = make(&(points.clone(), vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]]));
    assert_eq!((cage.faces.len(), quads(&cage), cage.creases.len()), (4, 0, 6));
    let one = make(&(points, vec![[0, 1, 2]]));
    assert_eq!((one.faces.len(), one.points.len()), (1, 3));
}

#[test]
fn long_thin_triangles_join_the_way_that_is_nearest_to_a_rectangle() {
    // A strip of 1 by 100: each square cell is long, and only the diagonal of a cell may vanish
    let cage = make(&grid(3, 1, 1.0, |_, _| 0.0));
    assert_eq!(quads(&cage), 3);
    let flat = |v: Vec<Vec3>| v.iter().map(|p| Vec3::new(p.x * 100.0, p.y, p.z)).collect::<Vec<_>>();
    let (points, triangles) = grid(3, 1, 1.0, |_, _| 0.0);
    let cage = make(&(flat(points), triangles));
    assert_eq!(quads(&cage), 3);
}

#[test]
fn no_face_bends_more_than_the_angle_allows() {
    let (points, triangles) = grid(6, 6, 1.0, |i, j| f64::from((i * 7 + j * 3) % 5) * 0.3);
    let sharp = PI / 9.0;
    let cage = quads_of(&points, &triangles, &QuadOptions { sharp }).unwrap();
    cage.check().unwrap();
    for face in cage.faces.iter().filter(|f| f.len() == 4) {
        let p = |i: usize| cage.points[face[i] as usize];
        // One of the two ways of cutting the face is the pair that was joined
        let bend = |a: usize, b: usize, c: usize, d: usize| {
            let (n, m) = ((p(b) - p(a)).cross(p(c) - p(a)), (p(c) - p(a)).cross(p(d) - p(a)));
            n.cross(m).length().atan2(n.dot(m))
        };
        assert!(bend(0, 1, 2, 3).min(bend(1, 2, 3, 0)) <= sharp + 1e-12);
    }
}

#[test]
fn unused_points_are_left_out() {
    let (mut points, triangles) = grid(1, 1, 1.0, |_, _| 0.0);
    points.insert(0, Vec3::new(50.0, 0.0, 0.0));
    let moved: Vec<[u32; 3]> = triangles.iter().map(|t| t.map(|i| i + 1)).collect();
    let cage = make(&(points, moved));
    assert_eq!((cage.points.len(), cage.faces.len()), (4, 1));
    assert!(cage.points.iter().all(|p| p.x < 2.0));
}

#[test]
fn wrong_meshes_are_refused() {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z];
    let options = QuadOptions::default();
    let refused = |p: &[Vec3], t: &[[u32; 3]], o: &QuadOptions| {
        assert_eq!(quads_of(p, t, o).unwrap_err().fault, Fault::Refused);
    };
    refused(&points, &[], &options);
    refused(&points, &[[0, 1, 9]], &options);
    refused(&points, &[[0, 1, 1]], &options);
    refused(&points, &[[0, 1, 2], [0, 1, 3]], &options);
    refused(&points, &[[0, 1, 2], [1, 0, 3], [0, 1, 3]], &options);
    refused(&[Vec3::ZERO, Vec3::X, Vec3::new(f64::NAN, 0.0, 0.0)], &[[0, 1, 2]], &options);
    refused(&points, &[[0, 1, 2]], &QuadOptions { sharp: -1.0 });
    refused(&points, &[[0, 1, 2]], &QuadOptions { sharp: f64::NAN });
}
