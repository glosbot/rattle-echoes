// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! New points, loops and faces: flat shapes keep their volume and area, and counts follow by hand.

mod shapes;

use body::{Shapes, measure};
use form::{
    Cage, Chain, Faces, Inset, Limits, bevel_edges, crease, cut_face, cut_faces, divide_all_flat, divide_faces,
    edge_loop, insert_loop, insert_point, inset, sharp_points, slide_edges, smooth_body,
};
use num::Vec3;
use shapes::{area, cube, near, sheet, sound, torus, volume};

#[test]
fn a_point_on_an_edge() {
    let cage = crease(&cube(), &[[0, 1]], 2.0).unwrap();
    let new = insert_point(&cage, [1, 0], 0.25).unwrap();
    assert_eq!((new.points.clone(), new.cage.points[8]), (vec![8], Vec3::new(-0.5, -1.0, -1.0)));
    sound(&new.cage, 2, true);
    near(volume(&new.cage), 8.0);
    near(area(&new.cage), 24.0);
    assert_eq!(new.cage.creases.keys().copied().collect::<Vec<_>>(), vec![[0, 8], [1, 8]]);
    assert!(new.cage.creases.values().all(|s| *s == 2.0));
    sound(&insert_point(&sheet(2, 2), [0, 1], 0.5).unwrap().cage, 1, false);
    for share in [0.0, 1.0, -0.5, f64::NAN] {
        assert!(insert_point(&cube(), [0, 1], share).is_err());
    }
    assert!(insert_point(&cube(), [0, 7], 0.5).is_err());
}

#[test]
fn a_point_on_an_edge_of_a_cube_still_gets_a_smooth_body() {
    // The new point has two edges. The normals of the pieces at it are rounding and must not count as a kink.
    for share in [0.3, 0.5, 0.001] {
        let new = insert_point(&shapes::cube(), [4, 5], share).unwrap();
        let mut shapes = Shapes::default();
        let (body, smooth) = smooth_body(&mut shapes, &new.cage, Faces::Each, &Limits::default()).unwrap();
        assert!(smooth.kink.to_degrees() <= 0.3);
        assert!(measure(&shapes, &body).unwrap().volume > 0.0);
    }
}

#[test]
fn loops_across_a_ring() {
    let new = insert_loop(&cube(), [0, 1], &[0.25]).unwrap();
    sound(&new.cage, 2, true);
    assert_eq!((new.cage.points.len(), new.cage.faces.len(), new.faces.len()), (12, 10, 4));
    assert!(new.loops[0].closed);
    // A quarter of the way from x = -1 to x = 1, the same way all around
    assert!(new.loops[0].points.iter().all(|&i| new.cage.points[i as usize].x == -0.5));
    near(volume(&new.cage), 8.0);
    near(area(&new.cage), 24.0);
    // The new loop is one
    let found = edge_loop(&new.cage, new.loops[0].edges()[0]).unwrap();
    assert_eq!((found.points.len(), found.closed), (4, true));
    let two = insert_loop(&torus(8, 6), [0, 1], &[0.25, 0.5]).unwrap();
    sound(&two.cage, 0, true);
    assert_eq!((two.cage.points.len(), two.cage.faces.len(), two.loops.len()), (60, 60, 2));
    // An open sheet: the loop runs from rim to rim
    let open = insert_loop(&sheet(3, 2), [0, 4], &[0.5]).unwrap();
    sound(&open.cage, 1, false);
    assert_eq!((open.cage.faces.len(), open.loops[0].points.len(), open.loops[0].closed), (9, 4, false));
    near(area(&open.cage), 6.0);
    // Sharp edges of the ring stay sharp in all pieces
    let sharp = insert_loop(&crease(&cube(), &[[0, 1]], 1.0).unwrap(), [0, 1], &[0.3, 0.6]).unwrap();
    assert_eq!(sharp.cage.creases.len(), 3);
    for bad in [&[][..], &[0.0], &[1.0], &[0.5, 0.5], &[0.6, 0.4], &[f64::NAN]] {
        assert!(insert_loop(&cube(), [0, 1], bad).is_err(), "{bad:?}");
    }
    assert!(insert_loop(&cube(), [0, 7], &[0.5]).is_err());
}

#[test]
fn a_loop_ends_at_a_triangle() {
    let mut cage = sheet(1, 1);
    cage.points.push(Vec3::new(2.0, 0.5, 0.0));
    cage.faces.push(vec![1, 4, 3]);
    let new = insert_loop(&cage, [0, 2], &[0.5]).unwrap();
    sound(&new.cage, 1, false);
    // The triangle got the point as a fourth corner
    assert_eq!((new.cage.faces.len(), new.cage.faces[1].len()), (3, 4));
    near(area(&new.cage), area(&cage));
}

#[test]
fn a_face_cut_between_two_corners() {
    let new = cut_face(&cube(), 1, 4, 7).unwrap();
    sound(&new.cage, 2, true);
    assert_eq!((new.cage.faces.len(), new.faces.clone()), (7, vec![6]));
    assert_eq!((new.cage.faces[1].clone(), new.cage.faces[6].clone()), (vec![4, 5, 7], vec![7, 6, 4]));
    near(volume(&new.cage), 8.0);
    let sharp = sharp_points(&cube(), &[4], 1.0).unwrap();
    assert_eq!(cut_face(&sharp, 1, 7, 4).unwrap().cage.corners.len(), 1);
    sound(&cut_face(&sheet(2, 1), 0, 0, 4).unwrap().cage, 1, false);
    assert!(cut_face(&cube(), 1, 4, 5).is_err());
    assert!(cut_face(&cube(), 1, 4, 4).is_err());
    assert!(cut_face(&cube(), 1, 4, 0).is_err());
    assert!(cut_face(&cube(), 9, 4, 7).is_err());
    // The other diagonal exists as an edge already
    assert!(cut_face(&new.cage, 1, 4, 7).is_err());
}

#[test]
fn cuts_from_edge_to_edge() {
    // All around the middle of a cube
    let places = [([0, 1], 0.5), ([2, 3], 0.5), ([6, 7], 0.5), ([4, 5], 0.5)];
    let new = cut_faces(&cube(), &places, true).unwrap();
    sound(&new.cage, 2, true);
    assert_eq!((new.cage.points.len(), new.cage.faces.len()), (12, 10));
    near(volume(&new.cage), 8.0);
    near(area(&new.cage), 24.0);
    // An open cut, from a corner to the middle of an edge
    let open = cut_faces(&sheet(2, 1), &[([0, 1], 0.0), ([1, 4], 0.5)], false).unwrap();
    sound(&open.cage, 1, false);
    assert_eq!((open.cage.points.len(), open.cage.faces.len()), (7, 3));
    assert!(cut_faces(&cube(), &places[..1], false).is_err());
    assert!(cut_faces(&cube(), &places[..2], true).is_err());
    // Two places of one edge lie on no line across a face
    assert!(cut_faces(&cube(), &[([0, 1], 0.2), ([0, 1], 0.8)], false).is_err());
    assert!(cut_faces(&cube(), &[([0, 1], 0.5), ([6, 7], 0.5)], false).is_err());
    assert!(cut_faces(&cube(), &[([0, 1], 1.5), ([2, 3], 0.5)], false).is_err());
    assert!(cut_faces(&cube(), &[([0, 7], 0.5), ([2, 3], 0.5)], false).is_err());
}

#[test]
fn faces_in_rows_and_columns() {
    let new = divide_faces(&cube(), &[1], [2, 3]).unwrap();
    sound(&new.cage, 2, true);
    // 5 old faces and 6 new ones; 2 + 3 points on two sides each, and 2 inside
    assert_eq!((new.cage.faces.len(), new.cage.points.len()), (11, 16));
    near(volume(&new.cage), 8.0);
    near(area(&new.cage), 24.0);
    // Two along the side from the first corner to the second: x = 0 is a column
    assert!(new.cage.points.iter().any(|p| p.x == 0.0 && p.z == 1.0));
    assert!(!new.cage.points.iter().any(|p| p.y == 0.0 && p.z == 1.0));
    // Neighbouring faces agree on their rows
    let two = divide_faces(&sheet(2, 1), &[0, 1], [3, 2]).unwrap();
    sound(&two.cage, 1, false);
    assert_eq!((two.cage.faces.len(), two.cage.points.len()), (12, 21));
    near(area(&two.cage), 2.0);
    let all = divide_faces(&torus(8, 6), &(0..48).collect::<Vec<_>>(), [2, 3]).unwrap();
    sound(&all.cage, 0, true);
    assert_eq!(all.cage.faces.len(), 288);
    let sharp = divide_faces(&crease(&cube(), &[[4, 5]], 1.0).unwrap(), &[1], [4, 4]).unwrap();
    assert_eq!(sharp.cage.creases.len(), 4);
    // Three faces around a corner: the same number both ways is fine, 2 by 3 cannot be
    sound(&divide_faces(&cube(), &[1, 2, 5], [3, 3]).unwrap().cage, 2, true);
    assert!(divide_faces(&cube(), &[1, 2, 5], [2, 3]).is_err());
    for parts in [[0, 2], [1, 1], [65, 1]] {
        assert!(divide_faces(&cube(), &[1], parts).is_err());
    }
    assert!(divide_faces(&cube(), &[], [2, 2]).is_err());
    let cut = cut_face(&cube(), 1, 4, 7).unwrap().cage;
    assert!(divide_faces(&cut, &[1], [2, 2]).is_err());
}

#[test]
fn every_face_into_quads_without_smoothing() {
    let new = divide_all_flat(&cube()).unwrap();
    sound(&new.cage, 2, true);
    assert_eq!((new.cage.points.len(), new.cage.faces.len()), (26, 24));
    near(volume(&new.cage), 8.0);
    near(area(&new.cage), 24.0);
    let cage = sharp_points(&crease(&cube(), &[[0, 1]], 2.0).unwrap(), &[0], 1.0).unwrap();
    let kept = divide_all_flat(&cage).unwrap().cage;
    assert_eq!((kept.creases.len(), kept.corners.len()), (2, 1));
    sound(&divide_all_flat(&sheet(2, 2)).unwrap().cage, 1, false);
    let ring = divide_all_flat(&torus(8, 6)).unwrap().cage;
    sound(&ring, 0, true);
    assert_eq!(ring.faces.len(), 192);
    near(volume(&ring), volume(&torus(8, 6)));
    assert!(divide_all_flat(&form::Cage::default()).is_err());
}

#[test]
fn faces_inside_faces() {
    let new = inset(&cube(), &[1], Inset::Distance(0.5)).unwrap();
    sound(&new.cage, 2, true);
    assert_eq!((new.cage.points.len(), new.cage.faces.len(), new.faces.len()), (12, 10, 4));
    near(volume(&new.cage), 8.0);
    near(area(&new.cage), 24.0);
    assert!(new.points.iter().all(|&i| {
        let p = new.cage.points[i as usize];
        p.x.abs() == 0.5 && p.y.abs() == 0.5 && p.z == 1.0
    }));
    // A quarter of the way to the middle
    let share = inset(&cube(), &[1], Inset::Share(0.25)).unwrap();
    assert!(share.points.iter().all(|&i| share.cage.points[i as usize].x.abs() == 0.75));
    // Two squares as one region, half a unit would leave nothing of their height
    let two = inset(&sheet(3, 3), &[3, 4], Inset::Distance(0.25)).unwrap();
    sound(&two.cage, 1, false);
    assert_eq!((two.cage.faces.len(), two.points.len()), (15, 6));
    near(area(&two.cage), 9.0);
    // A region at the rim of an open sheet
    near(area(&inset(&sheet(2, 2), &[0], Inset::Distance(0.1)).unwrap().cage), 4.0);
    // A band around a ring: two borders
    let band = inset(&torus(8, 6), &(0..8).collect::<Vec<_>>(), Inset::Share(0.2)).unwrap();
    sound(&band.cage, 0, true);
    assert_eq!(band.faces.len(), 16);
    // Sharp edges of the border stay outside
    let cage = crease(&cube(), &[[4, 5]], 2.0).unwrap();
    let kept = inset(&cage, &[1], Inset::Distance(0.1)).unwrap().cage;
    assert_eq!(kept.creases.keys().copied().collect::<Vec<_>>(), vec![[4, 5]]);
    // Tiny on huge and far from the origin
    let mut huge = cube();
    huge.points.iter_mut().for_each(|p| *p = *p * 1e5 + Vec3::new(1e7, 0.0, 0.0));
    sound(&inset(&huge, &[1], Inset::Distance(1e-3)).unwrap().cage, 2, true);
    for by in [Inset::Distance(0.0), Inset::Distance(-1.0), Inset::Share(1.0), Inset::Share(f64::NAN)] {
        assert!(inset(&cube(), &[1], by).is_err());
    }
    // As large as half the face and larger
    assert!(inset(&cube(), &[1], Inset::Distance(1.0)).is_err());
    assert!(inset(&cube(), &[1], Inset::Distance(3.0)).is_err());
    assert!(inset(&cube(), &[0, 1, 2, 3, 4, 5], Inset::Share(0.5)).is_err());
    assert!(inset(&sheet(2, 2), &[0, 3], Inset::Share(0.5)).is_err());
}

#[test]
fn loops_that_slide() {
    let cage = sheet(3, 3);
    let line = edge_loop(&cage, [4, 5]).unwrap();
    // Walked towards +x, so left is +y
    let up = slide_edges(&cage, &line, 0.5).unwrap();
    assert!(line.points.iter().all(|&i| up.points[i as usize].y == 1.5));
    let down = slide_edges(&cage, &line, -0.25).unwrap();
    assert!(line.points.iter().all(|&i| down.points[i as usize].y == 0.75));
    assert_eq!(slide_edges(&cage, &line, 0.0).unwrap(), cage);
    sound(&up, 1, false);
    near(area(&up), 9.0);
    // Part of a line that ends inside the sheet
    let part = Chain { points: vec![5, 6], closed: false };
    let moved = slide_edges(&cage, &part, 0.5).unwrap();
    assert_eq!((moved.points[5].y, moved.points[6].y), (1.5, 1.5));
    // A loop in a cube slides to where another share would have put it
    let new = insert_loop(&cube(), [0, 1], &[0.5]).unwrap();
    let slid = slide_edges(&new.cage, &new.loops[0], 0.5).unwrap();
    assert!(new.loops[0].points.iter().all(|&i| slid.points[i as usize].x.abs() == 0.5));
    near(volume(&slid), 8.0);
    near(area(&slid), 24.0);
    let ring = torus(8, 6);
    sound(&slide_edges(&ring, &edge_loop(&ring, [0, 1]).unwrap(), 0.9).unwrap(), 0, true);
    // The rim slides inwards, but not at the corners of the sheet, where no edge crosses it
    let rim = edge_loop(&cage, [0, 1]).unwrap();
    assert!(slide_edges(&cage, &rim, 0.5).is_err());
    for share in [1.0, -1.0, f64::NAN] {
        assert!(slide_edges(&cage, &line, share).is_err());
    }
    let none = Chain { points: vec![0, 5], closed: false };
    assert!(slide_edges(&cage, &none, 0.5).is_err());
    assert!(slide_edges(&cube(), &Chain { points: vec![0, 1], closed: false }, 0.5).is_err());
}

#[test]
fn a_loop_becomes_a_strip() {
    let new = insert_loop(&cube(), [4, 0], &[0.5]).unwrap();
    let cage = crease(&new.cage, &new.loops[0].edges(), 2.0).unwrap();
    let bevel = bevel_edges(&cage, &new.loops[0], 0.5).unwrap();
    sound(&bevel.cage, 2, true);
    assert_eq!((bevel.cage.points.len(), bevel.cage.faces.len(), bevel.faces.len()), (16, 14, 4));
    near(volume(&bevel.cage), 8.0);
    near(area(&bevel.cage), 24.0);
    assert!(bevel.cage.points[8..].iter().all(|p| p.z.abs() == 0.5));
    // Both long sides of the strip are as sharp as the loop was
    assert_eq!(bevel.cage.creases.len(), 8);
    let ring = torus(8, 6);
    let around = bevel_edges(&ring, &edge_loop(&ring, [0, 1]).unwrap(), 0.3).unwrap();
    sound(&around.cage, 0, true);
    assert_eq!((around.cage.points.len(), around.cage.faces.len()), (56, 56));
    // From rim to rim: full width at both ends
    let flat = sheet(3, 3);
    let open = bevel_edges(&flat, &edge_loop(&flat, [4, 5]).unwrap(), 0.25).unwrap();
    sound(&open.cage, 1, false);
    assert_eq!((open.cage.points.len(), open.cage.faces.len()), (20, 12));
    near(area(&open.cage), 9.0);
    // Both ends inside: two triangles
    let flat = sheet(4, 4);
    let part = Chain { points: vec![11, 12, 13], closed: false };
    let inner = bevel_edges(&flat, &part, 0.5).unwrap();
    sound(&inner.cage, 1, false);
    assert_eq!((inner.cage.points.len(), inner.cage.faces.len()), (26, 18));
    assert!(inner.faces.iter().all(|&f| inner.cage.faces[f as usize].len() == 3));
    near(area(&inner.cage), 16.0);
    let one = Chain { points: vec![11, 12], closed: false };
    assert!(bevel_edges(&flat, &one, 0.5).is_err());
    assert!(bevel_edges(&flat, &edge_loop(&flat, [0, 1]).unwrap(), 0.5).is_err());
    assert!(bevel_edges(&cube(), &Chain { points: vec![0, 1, 3, 2], closed: true }, 0.5).is_err());
    for width in [0.0, 1.0, f64::NAN] {
        assert!(bevel_edges(&flat, &part, width).is_err());
    }
}

#[test]
fn a_sharp_bevel_that_ends_inside_gets_a_smooth_body() {
    // At the ends of the band four faces lie between the two sharp lines, and no tangent plane exists there
    let points = (0..25).map(|n| (f64::from(n / 5), f64::from(n % 5)));
    let points = points.map(|(i, j)| Vec3::new(10.0 * i, 10.0 * j, 5.0 * (1.2 * i).sin() * (0.8 * j).cos())).collect();
    let faces = (0..16).map(|n| 5 * (n / 4) + n % 4).map(|a| vec![a, a + 5, a + 6, a + 1]).collect();
    let hills = Cage::new(points, faces).unwrap();
    let sharp = crease(&hills, &[[7, 12], [12, 17]], f64::INFINITY).unwrap();
    let new = bevel_edges(&sharp, &Chain { points: vec![7, 12, 17], closed: false }, 0.4).unwrap();
    let mut shapes = Shapes::default();
    let (_, smooth) = smooth_body(&mut shapes, &new.cage, Faces::Each, &Limits::default()).unwrap();
    assert!(smooth.kink.to_degrees() <= 0.3 && smooth.gap <= 0.0005);
}
