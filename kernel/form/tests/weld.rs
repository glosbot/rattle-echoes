// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Welding, cutting open, erasing, filling and bridging.

mod shapes;

use form::{
    Cage, End, Fill, WeldAt, bridge, crease, delete_faces, divide_faces, edge_loop, erase_edges, erase_points,
    fill_hole, insert_loop, merge_edges, merge_rims, sharp_points, unweld_edges, weld_near, weld_points,
};
use num::Vec3;
use shapes::{area, cube, near, sheet, sound, torus, volume};

fn moved(cage: &Cage, by: Vec3) -> Cage {
    let mut cage = cage.clone();
    cage.points.iter_mut().for_each(|p| *p = *p + by);
    cage
}

#[test]
fn points_become_one() {
    let cage = crease(&crease(&cube(), &[[0, 2]], 3.0).unwrap(), &[[1, 3]], 1.0).unwrap();
    let cage = sharp_points(&cage, &[1], 2.0).unwrap();
    let one = weld_points(&cage, &[vec![1, 0]], WeldAt::Middle).unwrap();
    sound(&one.cage, 2, true);
    assert_eq!((one.cage.points.len(), one.cage.faces.len()), (7, 6));
    assert_eq!(one.cage.points[0], Vec3::new(0.0, -1.0, -1.0));
    assert_eq!(one.points[..4], [Some(0), Some(0), Some(1), Some(2)]);
    assert_eq!(one.cage.faces.iter().filter(|f| f.len() == 3).count(), 2);
    assert_eq!((one.cage.creases[&[0, 1]], one.cage.creases[&[0, 2]], one.cage.corners[&0]), (3.0, 1.0, 2.0));
    let first = weld_points(&cube(), &[vec![1, 0]], WeldAt::First).unwrap();
    assert_eq!(first.cage.points[0], Vec3::new(1.0, -1.0, -1.0));
    // A square of a sheet shrunk to a triangle
    sound(&weld_points(&sheet(2, 2), &[vec![0, 1]], WeldAt::First).unwrap().cage, 1, false);
    assert!(weld_points(&cube(), &[], WeldAt::First).is_err());
    assert!(weld_points(&cube(), &[vec![]], WeldAt::First).is_err());
    assert!(weld_points(&cube(), &[vec![0, 1], vec![1, 2]], WeldAt::First).is_err());
    assert!(weld_points(&cube(), &[vec![0, 8]], WeldAt::First).is_err());
    // Opposite corners of a face: faces that no cage has
    assert!(weld_points(&cube(), &[vec![0, 3]], WeldAt::First).is_err());
    assert!(weld_points(&cube(), &[(0..8).collect()], WeldAt::First).is_err());
}

#[test]
fn near_points_are_welded() {
    let two = Cage::together(&[sheet(1, 1), moved(&sheet(1, 1), Vec3::new(1.0 + 1e-7, 0.0, 0.0))]);
    let one = weld_near(&two, 1e-6).unwrap();
    sound(&one.cage, 1, false);
    assert_eq!((one.cage.points.len(), one.cage.faces.len()), (6, 2));
    near(area(&one.cage), 2.0 + 1e-7);
    // Nothing within the distance
    assert_eq!(weld_near(&two, 1e-9).unwrap().cage, two);
    // Far from the origin
    let far = moved(&two, Vec3::new(1e6, 1e6, 0.0));
    assert_eq!(weld_near(&far, 1e-6).unwrap().cage.points.len(), 6);
    for bad in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(weld_near(&two, bad).is_err());
    }
    // Two boxes on each other would keep a wall inside; without the walls they are one box
    let stack = Cage::together(&[cube(), moved(&cube(), Vec3::Z * 2.0)]);
    assert!(weld_near(&stack, 1e-6).is_err());
    let open = delete_faces(&stack, &[1, 6]).unwrap().cage;
    let one = weld_near(&open, 1e-6).unwrap().cage;
    sound(&one, 2, true);
    assert_eq!((one.points.len(), one.faces.len()), (12, 10));
    near(volume(&one), 16.0);
    // All points within the distance of each other
    assert!(weld_near(&cube(), 10.0).is_err());
}

#[test]
fn the_net_cut_open() {
    let top = [[4, 5], [5, 7], [7, 6], [6, 4]];
    let cage = sharp_points(&crease(&cube(), &[[4, 5], [0, 4]], 2.0).unwrap(), &[4], 1.0).unwrap();
    let open = unweld_edges(&cage, &top).unwrap();
    // A lid and a box without one
    sound(&open, 2, false);
    assert_eq!((open.points.len(), open.faces.len(), open.rims().len()), (12, 6, 2));
    assert_eq!((open.creases.len(), open.corners.len()), (3, 2));
    near(area(&open), 24.0);
    let flat = sheet(3, 2);
    let halves = unweld_edges(&flat, &edge_loop(&flat, [4, 5]).unwrap().edges()).unwrap();
    sound(&halves, 2, false);
    assert_eq!(halves.points.len(), 16);
    let ring = torus(8, 6);
    let tube = unweld_edges(&ring, &edge_loop(&ring, [0, 8]).unwrap().edges()).unwrap();
    sound(&tube, 0, false);
    assert_eq!(tube.rims().len(), 2);
    // Two edges in a row open a slit
    let slit = unweld_edges(&sheet(2, 4), &[[4, 7], [7, 10]]).unwrap();
    sound(&slit, 0, false);
    assert!(unweld_edges(&cube(), &[[0, 1]]).is_err());
    assert!(unweld_edges(&flat, &[[0, 1]]).is_err());
    assert!(unweld_edges(&cube(), &[]).is_err());
    assert!(unweld_edges(&cube(), &[[0, 7]]).is_err());
}

#[test]
fn rims_and_edges_joined() {
    let ring = torus(8, 6);
    let tube = unweld_edges(&ring, &edge_loop(&ring, [0, 8]).unwrap().edges()).unwrap();
    let whole = merge_rims(&tube, 0, 1, WeldAt::Middle).unwrap().cage;
    sound(&whole, 0, true);
    near(volume(&whole), volume(&ring));
    // Two open boxes, a little apart
    let low = delete_faces(&cube(), &[1]).unwrap().cage;
    let high = delete_faces(&moved(&cube(), Vec3::new(0.0, 0.0, 2.5)), &[0]).unwrap().cage;
    let two = Cage::together(&[low, high]);
    let one = merge_rims(&two, 0, 1, WeldAt::Middle).unwrap().cage;
    sound(&one, 2, true);
    near(volume(&one), 2.0 * 2.0 * 4.5);
    let first = merge_rims(&two, 0, 1, WeldAt::First).unwrap().cage;
    near(volume(&first), 2.0 * 2.0 * (2.0 + 2.5));
    assert!(merge_rims(&two, 0, 0, WeldAt::First).is_err());
    assert!(merge_rims(&two, 0, 2, WeldAt::First).is_err());
    assert!(merge_rims(&cube(), 0, 1, WeldAt::First).is_err());
    let odd = Cage::together(&[sheet(1, 1), moved(&sheet(2, 1), Vec3::Z)]);
    assert!(merge_rims(&odd, 0, 1, WeldAt::First).is_err());
    // Two squares apart, one edge each
    let apart = Cage::together(&[sheet(1, 1), moved(&sheet(1, 1), Vec3::X * 1.5)]);
    let apart = crease(&crease(&apart, &[[1, 3]], 1.0).unwrap(), &[[4, 6]], 4.0).unwrap();
    let one = merge_edges(&apart, [1, 3], [6, 4], WeldAt::First).unwrap().cage;
    sound(&one, 1, false);
    assert_eq!((one.points.len(), one.creases[&[1, 3]]), (6, 4.0));
    // The second square is stretched to the edge of the first
    near(area(&one), 2.5);
    assert!(merge_edges(&apart, [1, 3], [1, 3], WeldAt::First).is_err());
    assert!(merge_edges(&apart, [1, 3], [4, 7], WeldAt::First).is_err());
    assert!(merge_edges(&cube(), [0, 1], [2, 3], WeldAt::First).is_err());
}

#[test]
fn edges_and_points_erased() {
    let five = erase_edges(&cube(), &[[4, 5]], false).unwrap().cage;
    sound(&five, 2, true);
    assert_eq!((five.faces.len(), five.points.len()), (5, 8));
    assert!(five.faces.iter().any(|f| f.len() == 6));
    // A loop that was put in is gone again
    let new = insert_loop(&crease(&cube(), &[[0, 1]], 2.0).unwrap(), [0, 1], &[0.3]).unwrap();
    let back = erase_edges(&new.cage, &new.loops[0].edges(), true).unwrap().cage;
    sound(&back, 2, true);
    assert_eq!((back.points.len(), back.faces.len(), back.creases.len()), (8, 6, 1));
    near(volume(&back), 8.0);
    // The middle point of a 2 by 2 sheet
    let one = erase_points(&sheet(2, 2), &[4]).unwrap();
    sound(&one.cage, 1, false);
    assert_eq!((one.cage.faces.len(), one.cage.faces[0].len(), one.points[4]), (1, 8, None));
    near(area(&one.cage), 4.0);
    // A corner of a cube: three faces become one with six corners
    let cut = erase_points(&cube(), &[7]).unwrap().cage;
    sound(&cut, 2, true);
    assert_eq!((cut.faces.len(), cut.points.len()), (4, 7));
    // A point of the rim is cut off the rim
    let rim = erase_points(&sheet(2, 2), &[1]).unwrap().cage;
    sound(&rim, 1, false);
    near(area(&rim), 4.0);
    assert_eq!(rim.points.len(), 8);
    near(area(&erase_points(&sheet(3, 1), &[1, 2]).unwrap().cage), 3.0);
    let ring = erase_edges(&torus(8, 6), &[[0, 1]], false).unwrap().cage;
    sound(&ring, 0, true);
    assert!(erase_edges(&sheet(2, 2), &[[0, 1]], false).is_err());
    assert!(erase_edges(&cube(), &[], false).is_err());
    assert!(erase_edges(&cube(), &[[0, 7]], false).is_err());
    // A whole band around a ring is no disc
    let band: Vec<[u32; 2]> = (0..8).map(|i| [i + 8, i]).collect();
    assert!(erase_edges(&torus(8, 6), &band, false).is_err());
    assert!(erase_points(&cube(), &[0, 7]).is_err());
    assert!(erase_points(&cube(), &[]).is_err());
    assert!(erase_points(&cube(), &[8]).is_err());
}

#[test]
fn faces_taken_away_and_holes_closed() {
    let cage = crease(&cube(), &[[4, 5], [6, 7]], 2.0).unwrap();
    let open = delete_faces(&cage, &[1]).unwrap();
    sound(&open.cage, 1, false);
    assert_eq!((open.cage.points.len(), open.cage.creases.len()), (8, 2));
    let flat = delete_faces(&sheet(2, 1), &[0]).unwrap();
    assert_eq!((flat.cage.points.len(), flat.points[0]), (4, None));
    assert!(delete_faces(&cube(), &[0, 1, 2, 3, 4, 5]).is_err());
    assert!(delete_faces(&cube(), &[]).is_err());
    assert!(delete_faces(&cube(), &[6]).is_err());
    // Two faces that would hang together in a point only
    assert!(delete_faces(&sheet(2, 2), &[1, 2]).is_err());
    for (fill, points, faces) in [(Fill::Face, 8, 6), (Fill::Fan, 9, 9), (Fill::Strips, 8, 6)] {
        let shut = fill_hole(&open.cage, 0, fill).unwrap().cage;
        sound(&shut, 2, true);
        assert_eq!((shut.points.len(), shut.faces.len(), shut.creases.len()), (points, faces, 2));
        near(volume(&shut), 8.0);
        near(area(&shut), 24.0);
    }
    // A hole of six edges: two faces with four corners
    let six = delete_faces(&erase_edges(&cube(), &[[4, 5]], false).unwrap().cage, &[1]).unwrap().cage;
    assert_eq!(six.rims()[0].len(), 6);
    let shut = fill_hole(&six, 0, Fill::Strips).unwrap();
    sound(&shut.cage, 2, true);
    assert_eq!(shut.faces.len(), 2);
    assert!(fill_hole(&open.cage, 1, Fill::Face).is_err());
    assert!(fill_hole(&cube(), 0, Fill::Face).is_err());
    assert!(fill_hole(&sheet(1, 1), 0, Fill::Face).is_err());
    let odd = delete_faces(&weld_points(&cube(), &[vec![4, 5]], WeldAt::First).unwrap().cage, &[1]).unwrap().cage;
    assert!(fill_hole(&odd, 0, Fill::Strips).is_err());
    let ring = delete_faces(&torus(8, 6), &[0]).unwrap().cage;
    sound(&fill_hole(&ring, 0, Fill::Fan).unwrap().cage, 0, true);
}

#[test]
fn tubes_between_holes() {
    // Two cubes three apart become one bar
    let two = Cage::together(&[cube(), moved(&cube(), Vec3::Z * 5.0)]);
    let two = crease(&two, &[[4, 5]], 2.0).unwrap();
    for rows in [1, 3] {
        let one = bridge(&two, End::Faces(&[1]), End::Faces(&[6]), rows, 0).unwrap();
        sound(&one.cage, 2, true);
        assert_eq!(one.cage.faces.len(), 10 + 4 * rows as usize);
        assert_eq!(one.points.len(), 4 * (rows as usize - 1));
        near(volume(&one.cage), 28.0);
        near(area(&one.cage), 8.0 + 2.0 * 16.0 + 24.0);
        assert_eq!(one.cage.creases.len(), 1);
    }
    // Turned by one point the tube is a twisted one and still sound; a full turn is none
    let turned = bridge(&two, End::Faces(&[1]), End::Faces(&[6]), 1, 1).unwrap();
    sound(&turned.cage, 2, true);
    assert_eq!(
        bridge(&two, End::Faces(&[1]), End::Faces(&[6]), 1, -4).unwrap(),
        bridge(&two, End::Faces(&[1]), End::Faces(&[6]), 1, 0).unwrap()
    );
    // Rims of two open boxes
    let low = delete_faces(&cube(), &[1]).unwrap().cage;
    let high = delete_faces(&moved(&cube(), Vec3::Z * 5.0), &[0]).unwrap().cage;
    let open = Cage::together(&[low, high]);
    let one = bridge(&open, End::Rim(0), End::Rim(1), 2, 0).unwrap().cage;
    sound(&one, 2, true);
    near(volume(&one), 28.0);
    // A hole through a box: the middle faces of top and bottom, each a ninth of its side
    let cage = divide_faces(&cube(), &[0, 1], [3, 3]).unwrap().cage;
    let middle: Vec<u32> = form::faces_with(&cage, |m| m.x.abs() < 0.1 && m.y.abs() < 0.1 && m.z.abs() > 0.9).unwrap();
    let holed = bridge(&cage, End::Faces(&middle[..1]), End::Faces(&middle[1..]), 1, 0).unwrap().cage;
    sound(&holed, 0, true);
    near(volume(&holed), 8.0 - 2.0 * (2.0 / 3.0) * (2.0 / 3.0));
    let mut small = cube();
    small.points.iter_mut().for_each(|p| *p = *p * 0.5);
    let with = Cage::together(&[cube(), moved(&small, Vec3::Z * 4.0)]);
    near(volume(&bridge(&with, End::Faces(&[1]), End::Faces(&[6]), 1, 0).unwrap().cage), 8.0 + 1.0 + 2.5 / 3.0 * 7.0);
    let face = |a: &[u32], b: &[u32], rows| bridge(&two, End::Faces(a), End::Faces(b), rows, 0);
    assert!(face(&[1], &[6], 0).is_err());
    assert!(face(&[1], &[6], 1001).is_err());
    assert!(face(&[1], &[1], 1).is_err());
    // Faces beside each other share points
    assert!(face(&[1], &[2], 1).is_err());
    assert!(face(&[1], &[], 1).is_err());
    assert!(face(&[1], &[6, 7], 1).is_err());
    assert!(face(&[0, 1], &[6], 1).is_err());
    assert!(bridge(&two, End::Rim(0), End::Rim(1), 1, 0).is_err());
    // Two opposite faces of one box leave no body between them
    assert!(bridge(&cube(), End::Faces(&[0]), End::Faces(&[1]), 1, 0).is_err());
}
