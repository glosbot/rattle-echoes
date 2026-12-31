// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The operations that add to a cage and take from it, with faces, edges and points that are not there.

use crate::bad::*;
use crate::table::{Row, run};
use form::{
    Chain, Creased, End, Fill, Inset, Wall, Way, WeldAt, bevel_edges, bridge, cut_face, cut_faces, delete_faces,
    divide_all_flat, divide_faces, edge_loop, edge_ring, edges_between, erase_edges, erase_points, extrude_each,
    extrude_edges, extrude_faces, face_strip, faces_with, fill_hole, insert_loop, insert_point, inset, merge_edges,
    merge_rims, points_of, shortest_way, slide_edges, surface_offset, thicken, unweld_edges, weld_near, weld_points,
};

fn chain(points: &[u32]) -> Chain {
    Chain { points: points.to_vec(), closed: false }
}

const UP: Way = Way::Normal(1.0);

fn plain() -> Creased {
    Creased::default()
}

#[test]
fn picking() {
    let rows: &[Row] = &[
        ("edge_loop missing", || done(edge_loop(&plate(), [0, NO])), "not in the cage"),
        ("edge_loop empty cage", || done(edge_loop(&empty(), [0, 1])), "without faces"),
        ("edge_ring missing", || done(edge_ring(&plate(), [NO, NO])), "not in the cage"),
        ("face_strip same point", || done(face_strip(&plate(), [1, 1])), "not in the cage"),
        ("edges_between none", || done(edges_between(&plate(), &[])), "no faces"),
        ("edges_between missing", || done(edges_between(&plate(), &[NO])), "not in the cage"),
        ("faces_with broken", || done(faces_with(&missing_point(), |_| true)), "not there"),
        ("points_of missing", || done(points_of(&plate(), &[9])), "not in the cage"),
        ("shortest_way missing", || done(shortest_way(&plate(), 0, NO)), "not in the cage"),
        ("shortest_way broken", || done(shortest_way(&no_corners(), 0, 1)), "fewer than three"),
    ];
    run(rows);
}

#[test]
fn dividing_and_bevelling() {
    let rows: &[Row] = &[
        ("insert_point edge", || done(insert_point(&plate(), [0, NO], 0.5)), "not in the cage"),
        ("insert_point share NaN", || done(insert_point(&plate(), [0, 1], NAN)), "share"),
        ("insert_point share 0", || done(insert_point(&plate(), [0, 1], 0.0)), "share"),
        ("insert_loop none", || done(insert_loop(&plate(), [0, 1], &[])), "loops"),
        ("insert_loop NaN", || done(insert_loop(&plate(), [0, 1], &[NAN])), "shares"),
        ("insert_loop twice", || done(insert_loop(&plate(), [0, 1], &[0.5, 0.5])), "shares"),
        ("cut_face missing", || done(cut_face(&plate(), NO, 0, 5)), "not in the cage"),
        ("cut_face corners", || done(cut_face(&plate(), 0, 0, NO)), "not both corners"),
        ("cut_face same", || done(cut_face(&plate(), 0, 0, 0)), "same corner"),
        ("cut_faces none", || done(cut_faces(&plate(), &[], false)), "two places"),
        ("cut_faces edge", || done(cut_faces(&plate(), &[([0, NO], 0.5), ([0, 1], 0.5)], false)), "not in the cage"),
        ("cut_faces share", || done(cut_faces(&plate(), &[([0, 1], NAN), ([4, 5], 0.5)], false)), "share"),
        ("cut_faces same", || done(cut_faces(&plate(), &[([0, 1], 0.5); 2], false)), "across one face"),
        ("divide_faces none", || done(divide_faces(&plate(), &[], [2, 2])), "no faces"),
        ("divide_faces 0", || done(divide_faces(&plate(), &[0], [0, 2])), "parts"),
        ("divide_faces 4e9", || done(divide_faces(&plate(), &[0], [NO, NO])), "parts"),
        ("divide_all_flat empty", || done(divide_all_flat(&empty())), "without faces"),
        ("inset none", || done(inset(&plate(), &[], Inset::Distance(1.0))), "no faces"),
        ("inset NaN", || done(inset(&plate(), &[0], Inset::Distance(NAN))), "inset"),
        ("inset share 1", || done(inset(&plate(), &[0], Inset::Share(1.0))), "inset"),
        ("inset huge", || done(inset(&plate(), &[0], Inset::Distance(1e300))), "too large"),
        ("inset all of a cube", || done(inset(&cube(), &[0, 1, 2, 3, 4, 5], Inset::Share(0.5))), "no border"),
        ("slide empty chain", || done(slide_edges(&plate(), &chain(&[]), 0.5)), "two points"),
        ("slide missing", || done(slide_edges(&plate(), &chain(&[0, NO]), 0.5)), "not in the cage"),
        ("slide share", || done(slide_edges(&plate(), &chain(&[1, 5]), NAN)), "share"),
        ("bevel missing", || done(bevel_edges(&plate(), &chain(&[NO, 0]), 0.5)), "not in the cage"),
        ("bevel width", || done(bevel_edges(&plate(), &chain(&[1, 5, 9, 13]), INF)), "width"),
        ("bevel one point", || done(bevel_edges(&plate(), &chain(&[5]), 0.2)), "two points"),
    ];
    run(rows);
}

#[test]
fn growing_and_thickness() {
    let rows: &[Row] = &[
        ("extrude none", || done(extrude_faces(&plate(), &[], UP, 1, plain())), "no faces"),
        ("extrude missing", || done(extrude_faces(&plate(), &[NO], UP, 1, plain())), "not in the cage"),
        ("extrude steps 0", || done(extrude_faces(&plate(), &[0], UP, 0, plain())), "step"),
        ("extrude steps 4e9", || done(extrude_faces(&plate(), &[0], UP, NO, plain())), "a limit"),
        ("extrude way 0", || done(extrude_faces(&plate(), &[0], Way::Normal(0.0), 1, plain())), "way"),
        ("extrude way NaN", || done(extrude_each(&plate(), &[0], Way::Along(v(NAN, 0.0, 0.0)), 1, plain())), "way"),
        ("extrude way huge", || done(extrude_faces(&plate(), &[0], Way::Normal(1e300), 1, plain())), "too far"),
        ("extrude_edges none", || done(extrude_edges(&plate(), &[], v(0.0, 0.0, 1.0), 1, plain())), "no edges"),
        ("extrude_edges missing", || done(extrude_edges(&plate(), &[[0, NO]], v(0.0, 0.0, 1.0), 1, plain())), "not in"),
        ("extrude_edges inner", || done(extrude_edges(&plate(), &[[5, 6]], v(0.0, 0.0, 1.0), 1, plain())), "rim"),
        ("thicken 0", || done(thicken(&cube(), 0.0, Wall::Sharp)), "thickness"),
        ("thicken NaN", || done(thicken(&plate(), NAN, Wall::Sharp)), "thickness"),
        ("thicken huge", || done(thicken(&plate(), 1e300, Wall::Sharp)), "too far"),
        ("thicken inwards too far", || done(thicken(&cube(), -20.0, Wall::Sharp)), "turns over"),
        ("thicken empty", || done(thicken(&empty(), 1.0, Wall::Open)), "without faces"),
        ("surface_offset NaN", || done(surface_offset(&cube(), NAN)), "offset"),
        ("surface_offset huge", || done(surface_offset(&cube(), 1e300)), ""),
    ];
    run(rows);
}

#[test]
fn joining_and_taking_away() {
    let rows: &[Row] = &[
        ("fill missing rim", || done(fill_hole(&cube(), 0, Fill::Face)), "rims"),
        ("fill rim huge", || done(fill_hole(&plate(), usize::MAX, Fill::Fan)), "rims"),
        ("bridge rows 0", || done(bridge(&plate(), End::Faces(&[0]), End::Faces(&[8]), 0, 0)), "rows"),
        ("bridge rows 4e9", || done(bridge(&plate(), End::Faces(&[0]), End::Faces(&[8]), NO, 0)), "rows"),
        ("bridge missing rim", || done(bridge(&plate(), End::Rim(7), End::Rim(0), 1, 0)), "rims"),
        ("bridge same face", || done(bridge(&plate(), End::Faces(&[0]), End::Faces(&[0]), 1, 0)), "share a face"),
        ("bridge no faces", || done(bridge(&plate(), End::Faces(&[]), End::Faces(&[0]), 1, 0)), "no faces"),
        ("delete all", || done(delete_faces(&cube(), &[0, 1, 2, 3, 4, 5])), "no face"),
        ("delete missing", || done(delete_faces(&cube(), &[NO])), "not in the cage"),
        ("weld none", || done(weld_points(&cube(), &[], WeldAt::First)), "no points"),
        ("weld empty group", || done(weld_points(&cube(), &[vec![]], WeldAt::First)), "empty"),
        ("weld missing", || done(weld_points(&cube(), &[vec![0, NO]], WeldAt::First)), "not in the cage"),
        ("weld twice", || done(weld_points(&cube(), &[vec![0, 0]], WeldAt::Middle)), "twice"),
        ("weld all", || done(weld_points(&cube(), &[(0..8).collect()], WeldAt::Middle)), ""),
        ("weld_near NaN", || done(weld_near(&cube(), NAN)), "distance"),
        ("weld_near huge", || done(weld_near(&cube(), 1e300)), ""),
        ("unweld none", || done(unweld_edges(&cube(), &[])), "no edges"),
        ("unweld rim", || done(unweld_edges(&plate(), &[[0, 1]])), "rim"),
        ("unweld missing", || done(unweld_edges(&cube(), &[[0, NO]])), "not in the cage"),
        ("merge_rims none", || done(merge_rims(&cube(), 0, 1, WeldAt::First)), "rims"),
        ("merge_rims same", || done(merge_rims(&plate(), 0, 0, WeldAt::First)), "itself"),
        ("merge_edges same", || done(merge_edges(&plate(), [0, 1], [1, 0], WeldAt::First)), "itself"),
        ("merge_edges missing", || done(merge_edges(&plate(), [0, 1], [2, NO], WeldAt::First)), "not in the cage"),
        ("erase_edges none", || done(erase_edges(&cube(), &[], false)), "no edges"),
        ("erase_edges rim", || done(erase_edges(&plate(), &[[0, 1]], false)), "rim"),
        ("erase_edges missing", || done(erase_edges(&plate(), &[[NO, 0]], true)), "not in the cage"),
        ("erase_points none", || done(erase_points(&plate(), &[])), "no points"),
        ("erase_points missing", || done(erase_points(&plate(), &[NO])), "not in the cage"),
    ];
    run(rows);
}
