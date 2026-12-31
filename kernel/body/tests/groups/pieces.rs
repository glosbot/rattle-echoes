// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What hangs together, and meshes without some of it.

use crate::tools::{area, ball, beside, block, is_whole, prism, turned, volume, welded};
use body::groups::{Neighbours, borders, combined, numbered, only, pieces, without};
use body::{Body, Mesh};
use num::{Fault, Vec3};

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn sizes(mesh: &Mesh) -> Vec<f64> {
    let found = pieces(mesh).unwrap();
    is_whole(mesh, &found);
    found.iter().map(|piece| volume(&only(mesh, piece).unwrap())).collect()
}

fn near(found: &[f64], wanted: &[f64]) {
    let fits = found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9 * b.abs());
    assert!(fits, "{found:?}, not {wanted:?}");
}

#[test]
fn two_bodies_in_one_mesh() {
    let mesh = beside(&[&block(Vec3::ZERO, at(2.0, 3.0, 4.0)), &block(at(5.0, 0.0, 0.0), at(6.0, 1.0, 1.0))]);
    near(&sizes(&mesh), &[24.0, 1.0]);
    // Their triangles mixed: the same pieces, still in the order of their lowest triangles
    let order: Vec<usize> = (0..24).map(|i| (i * 7 + 13) % 24).collect();
    let mixed = Mesh {
        triangles: order.iter().map(|&i| mesh.triangles[i]).collect(),
        surfaces: order.iter().map(|&i| mesh.surfaces[i]).collect(),
        ..mesh
    };
    near(&sizes(&mixed), &[1.0, 24.0]);
}

#[test]
fn one_inside_the_other() {
    let outer = block(Vec3::ZERO, at(10.0, 10.0, 10.0));
    let inner = block(at(2.0, 2.0, 2.0), at(5.0, 5.0, 5.0));
    // A cavity is a skin of its own, and counts below nothing
    let hollow = beside(&[&outer, &turned(&inner)]);
    near(&sizes(&hollow), &[1000.0, -27.0]);
    assert_eq!(body::pieces(&Body { mesh: hollow, solid: true }).unwrap().len(), 1);
    near(
        &sizes(&beside(&[&outer, &turned(&inner), &block(at(3.0, 3.0, 3.0), at(4.0, 4.0, 4.0))])),
        &[1000.0, -27.0, 1.0],
    );
}

#[test]
fn touching_at_an_edge_and_at_a_corner() {
    let one = block(Vec3::ZERO, at(1.0, 1.0, 1.0));
    for (other, shared) in [(at(1.0, 1.0, 0.0), 2), (at(1.0, 1.0, 1.0), 1)] {
        let both = beside(&[&one, &block(other, other + at(1.0, 1.0, 1.0))]);
        near(&sizes(&both), &[1.0, 1.0]);
        // Also where a file has one number for the points in one place, and an edge gets four triangles
        let both = welded(&both);
        assert_eq!(both.points.len(), 16 - shared);
        near(&sizes(&both), &[1.0, 1.0]);
    }
    // Four blocks around one edge: a chequerboard of two, and with all four of them faces lie on each other
    let four = [at(0.0, 0.0, 0.0), at(-1.0, 0.0, 0.0), at(-1.0, -1.0, 0.0), at(0.0, -1.0, 0.0)];
    let four = four.map(|low| block(low, low + at(1.0, 1.0, 1.0)));
    near(&sizes(&welded(&beside(&[&four[0], &four[2]]))), &[1.0, 1.0]);
    near(&sizes(&welded(&beside(&four.each_ref()))), &[1.0; 4]);
}

#[test]
fn an_edge_with_three_triangles_holds_all_of_them() {
    let points = vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z, at(0.0, -1.0, 0.0)];
    let mesh = Mesh { points, triangles: vec![[0, 1, 2], [0, 1, 3], [1, 0, 4]], surfaces: vec![0; 3] };
    assert_eq!(pieces(&mesh).unwrap(), [[0, 1, 2]]);
    let beside = Neighbours::new(&mesh).unwrap();
    assert_eq!(beside.of(0).collect::<Vec<_>>(), [(0, 1), (0, 2)]);
    assert_eq!((beside.at(0), beside.at(3), beside.at(9)), (&[0, 1, 2][..], &[1][..], &[][..]));
    assert_eq!(beside.of(9).count(), 0);
}

#[test]
fn parts_add_up() {
    let parts = [prism(7, 3.0, 5.0), ball(at(20.0, 0.0, 0.0), 4.0, 9), block(at(40.0, 0.0, 0.0), at(41.0, 2.0, 3.0))];
    let mesh = beside(&parts.each_ref());
    let found = pieces(&mesh).unwrap();
    for (piece, part) in found.iter().zip(&parts) {
        let (own, rest) = (only(&mesh, piece).unwrap(), without(&mesh, piece).unwrap());
        own.check().unwrap();
        rest.check().unwrap();
        near(&[volume(&own) + volume(&rest)], &[volume(&mesh)]);
        near(&[area(&own), area(&own) + area(&rest)], &[area(part), area(&mesh)]);
        assert_eq!((own.points.len(), own.triangles.len()), (part.points.len(), part.triangles.len()));
    }
    // Two of three as one group: the same as without the third
    let two = combined(&[found[2].clone(), found[0].clone()]);
    assert_eq!(only(&mesh, &two).unwrap(), without(&mesh, &found[1]).unwrap());
    assert_eq!(numbered(&mesh, &found).unwrap().surfaces.iter().filter(|&&i| i == 1).count(), found[1].len());
}

#[test]
fn an_open_part_has_a_border_where_the_rest_was() {
    let mesh = block(Vec3::ZERO, at(2.0, 3.0, 4.0));
    assert!(borders(&mesh, &(0..12).collect::<Vec<_>>()).unwrap().is_empty());
    // The upper side: around it once, to the left as seen from above
    let ways = borders(&mesh, &[2, 3]).unwrap();
    assert_eq!(ways, [[4, 5, 7, 6]]);
    let rest = without(&mesh, &[2, 3]).unwrap();
    assert!(rest.check().unwrap_err().contains("open"));
    // All but two opposite sides: two ways around, the other way round than those of the sides
    let around: Vec<u32> = (4..12).collect();
    assert_eq!(borders(&mesh, &around).unwrap(), [[0, 1, 3, 2], [5, 4, 6, 7]]);
    // Two triangles that touch in a corner only: one way for each
    let two = borders(&mesh, &[0, 6]).unwrap();
    assert_eq!(two.iter().map(Vec::len).collect::<Vec<_>>(), [3, 3]);
}

#[test]
fn wrong_input() {
    let mesh = block(Vec3::ZERO, at(1.0, 1.0, 1.0));
    let is_argument = |fault: num::Error| assert_eq!(fault.fault, Fault::Argument, "{fault}");
    is_argument(only(&mesh, &[3, 12]).unwrap_err());
    is_argument(without(&mesh, &[12]).unwrap_err());
    is_argument(borders(&mesh, &[99]).unwrap_err());
    is_argument(numbered(&mesh, &[(0..11).collect()]).unwrap_err());
    is_argument(numbered(&mesh, &[(0..12).collect(), vec![3]]).unwrap_err());
    is_argument(numbered(&mesh, &[(0..13).collect()]).unwrap_err());
    let lost = Mesh { triangles: vec![[0, 1, 8]; 12], ..mesh.clone() };
    is_argument(pieces(&lost).unwrap_err());
    let short = Mesh { surfaces: vec![0], ..mesh.clone() };
    is_argument(pieces(&short).unwrap_err());
    let mut nowhere = mesh.clone();
    nowhere.points[3].y = f64::NAN;
    is_argument(pieces(&nowhere).unwrap_err());
    // Nothing is a mesh, too
    assert!(pieces(&Mesh::default()).unwrap().is_empty());
    assert_eq!(only(&mesh, &[]).unwrap(), Mesh::default());
    assert_eq!(without(&mesh, &[5, 5]).unwrap().triangles.len(), 11);
}
