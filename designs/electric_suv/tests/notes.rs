// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which notes about the STEP file are faults.

use electric_suv::file::StepNote;

fn wrong(text: &str) -> bool {
    StepNote::new(text).wrong
}

#[test]
fn a_small_deviation_is_a_note_and_a_large_one_a_fault() {
    let face = |size: &str| format!("bonnet: an edge lies {size} mm beside a face at 1.0000, 2.0000, 3.0000");
    let corner = |size: &str| {
        format!("seal: an edge ended {size} mm beside its corner at 1.0000, 2.0000, 3.0000 and is bent to reach it")
    };
    for size in ["0.0001", "0.0022", "0.0050"] {
        assert!(!wrong(&face(size)) && !wrong(&corner(size)), "{size}");
        assert!(!wrong(&format!("{}; an edge lies {size} mm beside a face at 1.0000, 2.0000, 3.0000", corner(size))));
    }
    for size in ["0.0051", "0.2000", "12.0000"] {
        assert!(wrong(&face(size)) && wrong(&corner(size)), "{size}");
        assert!(wrong(&format!(
            "{}; an edge lies {size} mm beside a face at 1.0000, 2.0000, 3.0000",
            corner("0.0010")
        )));
    }
}

#[test]
fn a_face_that_is_read_as_another_region_and_an_unknown_note_are_faults() {
    for read in ["3469.8387", "3469.8315", "10.0000"] {
        assert!(wrong(&format!(
            "vent bar: other programs read 1 faces as another part of their surface, the first at 1.0000, 2.0000, 3.0000: \
             the body has {read} mm² for them instead of 3469.8387 mm²"
        )));
    }
    assert!(wrong("roof: something new at 1.0000, 2.0000, 3.0000"));
    assert!(wrong("roof: an edge lies 0.0010 mm beside a face at 1.0000, 2.0000, 3.0000; something new"));
}

#[test]
fn a_flat_face_an_edge_astray_and_a_size_that_cannot_be_read_are_faults() {
    assert!(wrong("roof: its curved faces are flat facets, because a face is a spline"));
    assert!(wrong(
        "roof: the way of 1 of its edges is not that of its triangles, so the file is wrong there, the first at 0"
    ));
    assert!(wrong("roof: an edge lies some mm beside a face at 1.0000, 2.0000, 3.0000"));
    assert!(!wrong(
        "roof: no place for a seam on 1 faces, the first at 1.0000, 2.0000, 3.0000; other programs can take them for \
         another part of their surface"
    ));
}
