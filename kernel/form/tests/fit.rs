// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages fitted to triangles and clouds, against shapes with known places.

use body::Mesh;
use form::{Cage, FitOptions, fit, fit_points, pulled_onto};
use num::{Fault, Vec3};

fn cube(size: f64, at: Vec3) -> Cage {
    let points = (0..8).map(|i| {
        let half = |bit: usize| if i >> bit & 1 == 1 { size / 2.0 } else { -size / 2.0 };
        at + Vec3::new(half(0), half(1), half(2))
    });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    Cage::new(points.collect(), faces.iter().map(|f| f.to_vec()).collect()).unwrap()
}

/// The triangles between the places of a cage after some steps: a mesh that lies on a known surface.
fn mesh_of(cage: &Cage, steps: u32) -> Mesh {
    let fine = cage.refined(steps).unwrap();
    let points = fine.on_surface().unwrap();
    let triangles: Vec<[u32; 3]> = fine.faces.iter().flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).collect();
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

/// A ball of triangles: a cube of `n` by `n` squares on each side, put onto the sphere.
fn ball(radius: f64, centre: Vec3) -> Mesh {
    let mut mesh = mesh_of(&cube(2.0, Vec3::ZERO).refined(1).unwrap(), 3);
    for p in &mut mesh.points {
        *p = centre + *p * (radius / p.length());
    }
    mesh
}

#[test]
fn a_fitted_cube_reaches_its_own_surface_again() {
    let truth = cube(10.0, Vec3::ZERO);
    let target = mesh_of(&truth, 5);
    let mut start = truth.clone();
    start.points.iter_mut().for_each(|p| *p = *p * 1.3 + Vec3::new(0.5, -0.3, 0.2));
    let fitted = fit(&start, &target, &FitOptions::default()).unwrap();
    fitted.cage.check().unwrap();
    assert_eq!(fitted.cage.faces, truth.faces);
    // The side of the cube is 10: the fit is within a two hundredth of it
    assert!(fitted.most < 0.05 && fitted.mean <= fitted.most, "{} {}", fitted.mean, fitted.most);
    for (p, q) in fitted.cage.points.iter().zip(&truth.points) {
        assert!((*p - *q).length() < 0.2, "{p:?} {q:?}");
    }
}

#[test]
fn a_cage_fits_a_ball() {
    let centre = Vec3::new(3.0, 1.0, -2.0);
    let start = cube(20.0, centre).refined(1).unwrap();
    let fitted = fit(&start, &ball(10.0, centre), &FitOptions::default()).unwrap();
    assert!(fitted.most < 0.1, "{} {}", fitted.mean, fitted.most);
    for p in fitted.cage.on_surface().unwrap() {
        assert!(((p - centre).length() - 10.0).abs() < 0.1, "{p:?}");
    }
}

#[test]
fn a_cloud_is_fitted() {
    let target = ball(10.0, Vec3::ZERO);
    let start = cube(18.0, Vec3::ZERO).refined(1).unwrap();
    let fitted = fit_points(&start, &target.points, &FitOptions::default()).unwrap();
    assert!(fitted.most < 0.15 && fitted.mean < 0.05, "{} {}", fitted.mean, fitted.most);
}

#[test]
fn sharp_edges_stay() {
    let mut truth = cube(10.0, Vec3::ZERO);
    truth.edges().iter().for_each(|e| {
        truth.creases.insert(*e, f64::INFINITY);
    });
    let mut start = truth.clone();
    start.points.iter_mut().for_each(|p| *p = *p * 0.8);
    let fitted = fit(&start, &mesh_of(&truth, 3), &FitOptions::default()).unwrap();
    assert_eq!(fitted.cage.creases, truth.creases);
    for (p, q) in fitted.cage.points.iter().zip(&truth.points) {
        assert!((*p - *q).length() < 0.02, "{p:?} {q:?}");
    }
}

#[test]
fn far_from_the_origin() {
    let at = Vec3::new(1e5, -1e5, 2e5);
    let mut start = cube(10.0, at);
    start.points.iter_mut().for_each(|p| *p = at + (*p - at) * 1.2);
    let fitted = fit(&start, &mesh_of(&cube(10.0, at), 4), &FitOptions::default()).unwrap();
    assert!(fitted.most < 0.05, "{}", fitted.most);
}

#[test]
fn an_open_sheet_is_drawn_onto_a_plane() {
    let flat = |z: f64, s: f64| {
        let points = (0..4).flat_map(|i| (0..4).map(move |j| Vec3::new(f64::from(i) * s, f64::from(j) * s, z)));
        let faces = (0..3).flat_map(|i| {
            (0..3).map(move |j| {
                let id = |i: u32, j: u32| i * 4 + j;
                vec![id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)]
            })
        });
        Cage::new(points.collect(), faces.collect()).unwrap()
    };
    let fitted = fit(&flat(1.0, 10.0), &mesh_of(&flat(0.0, 10.0), 3), &FitOptions::default()).unwrap();
    assert!(fitted.most < 0.05, "{}", fitted.most);
    assert!(fitted.cage.on_surface().unwrap().iter().all(|p| p.z.abs() < 0.02));
}

#[test]
fn surface_places_are_pulled_onto_a_ball() {
    let start = cube(17.0, Vec3::ZERO).refined(2).unwrap();
    let target = ball(10.0, Vec3::ZERO);
    let cage = pulled_onto(&start, &target).unwrap();
    cage.check().unwrap();
    for p in cage.on_surface().unwrap() {
        // On the triangles of the ball, which lie less than 0.03 mm inside it
        assert!(p.length() > 9.97 && p.length() < 10.0 + 1e-9, "{}", p.length());
    }
}

#[test]
fn a_fit_at_the_answer_stays_there() {
    let truth = cube(10.0, Vec3::ZERO).refined(1).unwrap();
    let fitted = fit(&truth, &mesh_of(&truth, 4), &FitOptions::default()).unwrap();
    assert!(fitted.most < 0.01 && fitted.settled, "{} {}", fitted.most, fitted.rounds);
}

#[test]
fn wrong_input_is_refused() {
    let start = cube(10.0, Vec3::ZERO);
    let target = mesh_of(&start, 2);
    let options = FitOptions::default();
    let fault = |result: num::Result<form::Fitted>| result.unwrap_err().fault;
    assert_eq!(fault(fit(&start, &Mesh::default(), &options)), Fault::Refused);
    assert_eq!(fault(fit_points(&start, &[], &options)), Fault::Refused);
    assert_eq!(fault(fit_points(&start, &[Vec3::new(f64::INFINITY, 0.0, 0.0)], &options)), Fault::Refused);
    assert_eq!(fault(fit(&start, &target, &FitOptions { rounds: 0, ..options })), Fault::Refused);
    assert_eq!(fault(fit(&start, &target, &FitOptions { smooth: -1.0, ..options })), Fault::Refused);
    assert_eq!(fault(fit(&Cage::default(), &target, &options)), Fault::Refused);
    let mut broken = target.clone();
    broken.triangles[0][0] = 10_000;
    assert_eq!(fault(fit(&start, &broken, &options)), Fault::Refused);
    assert_eq!(pulled_onto(&start, &Mesh::default()).unwrap_err().fault, Fault::Refused);
}
