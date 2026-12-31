// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a user picks, on cages whose edges can be counted by hand.

mod shapes;

use form::{Cage, edge, edge_loop, edge_ring, edges_between, face_strip, faces_with, points_of, shortest_way};
use shapes::{cube, sheet, torus};

#[test]
fn loops_go_straight_until_a_special_point() {
    // Three edges at each corner of a cube: nothing goes on
    let one = edge_loop(&cube(), [1, 0]).unwrap();
    assert_eq!((one.points, one.closed), (vec![0, 1], false));
    // The middle line of a sheet ends at the rim
    let line = edge_loop(&sheet(3, 3), [5, 6]).unwrap();
    assert_eq!((line.points.clone(), line.closed), (vec![4, 5, 6, 7], false));
    assert_eq!(line.edges(), vec![[4, 5], [5, 6], [6, 7]]);
    // From a rim edge the whole rim: 12 points of a 3 by 3 sheet
    let rim = edge_loop(&sheet(3, 3), [0, 1]).unwrap();
    assert_eq!((rim.points.len(), rim.closed), (12, true));
    // Both ways around a ring
    let around = edge_loop(&torus(8, 6), [0, 1]).unwrap();
    assert_eq!((around.points, around.closed), ((0..8).collect(), true));
    let tube = edge_loop(&torus(8, 6), [8, 0]).unwrap();
    assert_eq!((tube.points, tube.closed), ((0..6).map(|j| j * 8).collect(), true));
    // Starting in the middle of an open loop gives the same
    assert_eq!(edge_loop(&sheet(3, 3), [6, 7]).unwrap().points.len(), 4);
    assert!(edge_loop(&cube(), [0, 7]).is_err());
    assert!(edge_loop(&cube(), [0, 99]).is_err());
    assert!(edge_loop(&Cage::default(), [0, 1]).is_err());
    // A flap of one face: its rim is its own loop
    assert_eq!(edge_loop(&sheet(1, 1), [0, 1]).unwrap().points.len(), 4);
}

#[test]
fn rings_cross_faces_with_four_corners() {
    let ring = edge_ring(&cube(), [0, 1]).unwrap();
    assert_eq!((ring.edges.len(), ring.faces.len(), ring.closed), (4, 4, true));
    // The first ends all lie on the side x = -1
    let cage = cube();
    assert!(ring.edges.iter().all(|e| cage.points[e[0] as usize].x < 0.0 && cage.points[e[1] as usize].x > 0.0));
    // Across a sheet of three columns: four upright edges, three faces
    let across = edge_ring(&sheet(3, 2), [0, 4]).unwrap();
    assert_eq!((across.edges.clone(), across.closed), (vec![[0, 4], [1, 5], [2, 6], [3, 7]], false));
    assert_eq!(across.faces, vec![0, 1, 2]);
    // From the middle, both ways
    assert_eq!(edge_ring(&sheet(3, 2), [5, 1]).unwrap().edges.len(), 4);
    assert_eq!(face_strip(&sheet(3, 2), [1, 5]).unwrap().len(), 3);
    let tube = edge_ring(&torus(8, 6), [0, 1]).unwrap();
    assert_eq!((tube.edges.len(), tube.faces.len(), tube.closed), (6, 6, true));
    // A ring ends at a triangle, which is not in the strip
    let mut cage = sheet(1, 1);
    cage.points.push(num::Vec3::new(2.0, 0.5, 0.0));
    cage.faces.push(vec![1, 4, 3]);
    let ring = edge_ring(&cage, [0, 2]).unwrap();
    assert_eq!((ring.edges.len(), ring.faces, ring.closed), (2, vec![0], false));
    assert_eq!(edge_ring(&cage, [1, 4]).unwrap().faces, Vec::<u32>::new());
    assert!(edge_ring(&cage, [0, 4]).is_err());
    assert!(face_strip(&cage, [7, 7]).is_err());
}

#[test]
fn borders_of_faces() {
    let one = edges_between(&cube(), &[1]).unwrap();
    assert_eq!(one.len(), 1);
    // The top, walked counter-clockwise from above
    assert_eq!((one[0].points.clone(), one[0].closed), (vec![4, 5, 7, 6], true));
    // Top and front together: six edges
    assert_eq!(edges_between(&cube(), &[1, 2, 2]).unwrap()[0].points.len(), 6);
    // A closed cage as a whole has no border, a sheet as a whole has its rim
    assert!(edges_between(&cube(), &[0, 1, 2, 3, 4, 5]).unwrap().is_empty());
    assert_eq!(edges_between(&sheet(2, 2), &[0, 1, 2, 3]).unwrap()[0].points.len(), 8);
    // A band around a ring has two borders
    let band = edges_between(&torus(8, 6), &(0..8).collect::<Vec<_>>()).unwrap();
    assert_eq!(band.iter().map(|c| c.points.len()).collect::<Vec<_>>(), vec![8, 8]);
    // Two faces that touch in a point keep their own chains
    let two = edges_between(&sheet(2, 2), &[0, 3]).unwrap();
    assert_eq!(two.iter().map(|c| c.points.clone()).collect::<Vec<_>>(), vec![vec![0, 1, 4, 3], vec![4, 5, 8, 7]]);
    // All but the middle face of a 3 by 3 sheet: the rim and the hole
    let holed = edges_between(&sheet(3, 3), &[0, 1, 2, 3, 5, 6, 7, 8]).unwrap();
    assert_eq!(holed.iter().map(|c| c.points.len()).collect::<Vec<_>>(), vec![12, 4]);
    assert!(edges_between(&cube(), &[]).is_err());
    assert!(edges_between(&cube(), &[6]).is_err());
}

#[test]
fn faces_points_and_ways() {
    assert_eq!(faces_with(&cube(), |m| m.z > 0.5).unwrap(), vec![1]);
    assert_eq!(faces_with(&cube(), |m| m.z >= 0.0).unwrap().len(), 5);
    assert!(faces_with(&cube(), |_| false).unwrap().is_empty());
    assert!(faces_with(&Cage::default(), |_| true).is_err());
    assert_eq!(points_of(&cube(), &[1]).unwrap(), vec![4, 5, 6, 7]);
    assert_eq!(points_of(&cube(), &[1, 2]).unwrap(), vec![0, 1, 4, 5, 6, 7]);
    assert!(points_of(&cube(), &[9]).is_err());
    // Corner to corner of a cube: three edges
    assert_eq!(shortest_way(&cube(), 0, 7).unwrap().len(), 4);
    assert_eq!(shortest_way(&sheet(3, 3), 0, 3).unwrap(), vec![0, 1, 2, 3]);
    assert_eq!(shortest_way(&sheet(3, 3), 3, 0).unwrap(), vec![3, 2, 1, 0]);
    assert_eq!(shortest_way(&cube(), 2, 2).unwrap(), vec![2]);
    // The short way around the ring
    assert_eq!(shortest_way(&torus(8, 6), 0, 7).unwrap(), vec![0, 7]);
    assert!(shortest_way(&cube(), 0, 8).is_err());
    let two = Cage::together(&[cube(), cube()]);
    assert!(shortest_way(&two, 0, 8).is_err());
    assert_eq!(edge(5, 2), [2, 5]);
}
