// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smooth surface against closed formulas and against the steps of refinement themselves.

use body::{Shapes, measure, topology};
use form::{Cage, Faces, Limits, edge, smooth, smooth_body};
use num::{Fault, Vec3};

fn cube(size: f64) -> Cage {
    let points = (0..8).map(|i| {
        let at = |bit: usize| if i >> bit & 1 == 1 { size } else { -size };
        Vec3::new(at(0), at(1), at(2))
    });
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    Cage::new(points.collect(), faces.iter().map(|f| f.to_vec()).collect()).unwrap()
}

/// The limit of the volume of the cube of 20 mm: the flat triangles between points on the surface after 5 and 6 steps, with
/// their error taken off twice. The test after this one does the same.
const CUBE: f64 = 2620.4190;

#[test]
fn a_cube_becomes_round() {
    let mut areas = Vec::new();
    for faces in [Faces::Each, Faces::Large] {
        for distance in [1e-2, 5e-4, 1e-4] {
            let mut shapes = Shapes::default();
            let limits = Limits { distance, ..Limits::default() };
            let (body, smooth) = smooth_body(&mut shapes, &cube(10.0), faces, &limits).unwrap();
            let size = measure(&shapes, &body).unwrap();
            let parts = topology(&shapes, &body).unwrap();
            assert_eq!((parts.faces.len(), parts.edges.len()), (6, 12));
            assert!(smooth.gap <= limits.distance && smooth.kink <= limits.angle);
            // No farther off than the gap on all of the skin
            assert!((size.volume - CUBE).abs() < size.area * smooth.gap + 1e-3, "{} {}", size.volume, smooth.gap);
            assert!(size.centre.length() < 1e-6);
            areas.push(size.area);
        }
    }
    assert!(areas.iter().all(|a| (a - areas[2]).abs() < 0.05), "{areas:?}");
}

#[test]
fn the_steps_run_to_the_surface() {
    let cage = cube(10.0);
    let volume = |steps| {
        let net = cage.refined(steps).unwrap();
        let p = net.on_surface().unwrap();
        let six = |f: &Vec<u32>| {
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| p[f[i] as usize]);
            let m = (a + b + c + d) * 0.25;
            [(a, b), (b, c), (c, d), (d, a)].iter().map(|(a, b)| m.dot(a.cross(*b))).sum::<f64>()
        };
        net.faces.iter().map(six).sum::<f64>() / 6.0
    };
    let v: Vec<f64> = (3..7).map(volume).collect();
    let [one, two] = [(4.0 * v[2] - v[1]) / 3.0, (4.0 * v[3] - v[2]) / 3.0];
    // What is left of the error falls with the fourth power of the size of the faces
    let end = (16.0 * two - one) / 15.0;
    assert!((end - CUBE).abs() < 1e-3 && (one - two).abs() < 1e-2, "{one} {two} {end}");
}

/// A flat body with n faces around the middle of its top and as many around that of its bottom.
fn star(n: u32) -> Cage {
    let ring = |r: f64, z: f64, half: f64| {
        (0..n).map(move |i| {
            let a = (f64::from(i) + half) * std::f64::consts::TAU / f64::from(n);
            Vec3::new(r * a.cos(), r * a.sin(), z)
        })
    };
    let mut points = vec![Vec3::Z * 6.0, Vec3::Z * -6.0];
    points.extend(ring(10.0, 5.0, 0.0));
    points.extend(ring(14.0, 4.0, 0.5));
    points.extend(ring(10.0, -5.0, 0.0));
    points.extend(ring(14.0, -4.0, 0.5));
    let (a, b, c, d) = (2, 2 + n, 2 + 2 * n, 2 + 3 * n);
    let faces = (0..n).flat_map(|i| {
        let j = (i + 1) % n;
        [
            vec![0, a + i, b + i, a + j],
            vec![1, c + j, d + i, c + i],
            vec![a + i, c + i, d + i, b + i],
            vec![b + i, d + i, c + j, a + j],
        ]
    });
    Cage::new(points, faces.collect()).unwrap()
}

#[test]
fn many_faces_at_a_point() {
    for n in [3, 5, 6, 8, 12, 20] {
        let cage = star(n);
        let smooth = smooth(&cage, Faces::Large, &Limits::default()).unwrap();
        assert!(smooth.gap <= 5e-4 && smooth.kink <= Limits::default().angle, "{n}");
        let net = cage.through().unwrap().on_surface().unwrap();
        assert!(net.iter().zip(&cage.points).all(|(a, b)| (*a - *b).length() < 1e-9));
    }
    // More than the pieces can follow: said, not hidden
    assert_eq!(smooth(&star(60), Faces::Large, &Limits::default()).unwrap_err().fault, Fault::Limit);
}

#[test]
fn a_body_does_not_depend_on_the_order_of_the_points() {
    // A sharp square around one face of a cube
    let points = [[0, 0, 0], [0, 1, 0], [0, 1, 1], [0, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]];
    let points = points.map(|[x, y, z]| Vec3::new(f64::from(x), f64::from(y), f64::from(z)) * 10.0);
    let faces = [[3, 2, 1, 0], [4, 5, 6, 7], [4, 7, 3, 0], [1, 2, 6, 5], [1, 5, 4, 0], [3, 7, 6, 2]];
    let mut volumes = Vec::new();
    for turn in 0..8u32 {
        let new = |i: u32| (i * 3 + turn) % 8;
        let mut cage = Cage { points: vec![Vec3::ZERO; 8], ..Cage::default() };
        (0..8).for_each(|i| cage.points[new(i) as usize] = points[i as usize]);
        cage.faces = faces.iter().map(|f| f.iter().map(|i| new(*i)).collect()).collect();
        for [a, b] in [[0, 1], [0, 4], [1, 5], [4, 5]] {
            cage.creases.insert(edge(new(a), new(b)), f64::INFINITY);
        }
        let mut shapes = Shapes::default();
        let (body, _) = smooth_body(&mut shapes, &cage, Faces::Each, &Limits::default()).unwrap();
        let parts = topology(&shapes, &body).unwrap();
        assert_eq!((parts.faces.len(), parts.edges.len()), (6, 12), "{turn}");
        volumes.push(measure(&shapes, &body).unwrap().volume);
    }
    assert!(volumes.iter().all(|v| (v - volumes[0]).abs() < 1e-3), "{volumes:?}");
}

#[test]
fn a_bumpy_sheet_is_met_at_its_rim() {
    let points = (0..16)
        .map(|k| (k / 4, k % 4))
        .map(|(i, j)| Vec3::new(10.0 * i as f64, 10.0 * j as f64, ((3 * i + 5 * j) % 7) as f64));
    let faces =
        (0..9).map(|k| (k / 3, k % 3)).map(|(i, j)| vec![4 * i + j, 4 * i + 4 + j, 4 * i + 5 + j, 4 * i + 1 + j]);
    let cage = Cage::new(points.collect(), faces.collect()).unwrap();
    let mut shapes = Shapes::default();
    let (body, _) = smooth_body(&mut shapes, &cage, Faces::Each, &Limits::default()).unwrap();
    topology(&shapes, &body).unwrap();
    // Every place of the steps lies on a face
    for p in cage.refined(3).unwrap().on_surface().unwrap() {
        let off = shapes.surfaces.iter().map(|s| s.nearest(p).distance.abs()).fold(f64::INFINITY, f64::min);
        assert!(off < 1e-6, "{p:?} {off}");
    }
}

#[test]
fn wrong_limits_are_refused() {
    for limits in [Limits { distance: 0.0, ..Limits::default() }, Limits { angle: f64::NAN, ..Limits::default() }] {
        assert_eq!(smooth(&cube(1.0), Faces::Each, &limits).unwrap_err().fault, Fault::Refused);
    }
}

#[test]
fn a_point_with_two_edges_ends_in_a_tip() {
    // A cube whose top has one more point on two opposite edges, so that three faces have five and six corners
    let mut cage = cube(10.0);
    let new = cage.points.len() as u32;
    cage.points.extend([Vec3::new(0.0, -10.0, 10.0), Vec3::new(0.0, 10.0, 10.0)]);
    cage.faces = vec![
        vec![0, 2, 3, 1],
        vec![4, new, 5, 7, new + 1, 6],
        vec![0, 1, 5, new, 4],
        vec![2, 6, new + 1, 7, 3],
        vec![0, 4, 6, 2],
        vec![1, 3, 7, 5],
    ];
    let mut shapes = Shapes::default();
    let (body, smooth) = smooth_body(&mut shapes, &cage, Faces::Each, &Limits::default()).unwrap();
    assert!(smooth.gap <= 5e-4);
    topology(&shapes, &body).unwrap();
    // Against the volume of the places after five and six steps
    let volume = |steps| {
        let net = cage.refined(steps).unwrap();
        let p = net.on_surface().unwrap();
        let six = |f: &Vec<u32>| {
            let at: Vec<Vec3> = f.iter().map(|i| p[*i as usize]).collect();
            let m = at.iter().fold(Vec3::ZERO, |sum, q| sum + *q) / at.len() as f64;
            (0..at.len()).map(|i| m.dot(at[i].cross(at[(i + 1) % at.len()]))).sum::<f64>()
        };
        net.faces.iter().map(six).sum::<f64>() / 6.0
    };
    let end = (4.0 * volume(6) - volume(5)) / 3.0;
    let ours = measure(&shapes, &body).unwrap().volume;
    assert!((ours - end).abs() < 0.02, "{ours} {end}");
}
