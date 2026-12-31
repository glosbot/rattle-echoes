// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sizes, frame, grid and zones. The sizes are those of ISO 216, ISO 5457 and ASME Y14.1.

use super::helpers::{has_line, said};
use drawing::sheet::{Paper, drawing_space, frame, grid, row_letter, zone};
use num::{Fault, Vec2};

fn size(paper: Paper) -> (f64, f64) {
    let size = paper.size().unwrap();
    (size.x, size.y)
}

#[test]
fn a_sizes_lie_across_but_a4_stands() {
    assert_eq!(size(Paper::A(0)), (1189.0, 841.0));
    assert_eq!(size(Paper::A(1)), (841.0, 594.0));
    assert_eq!(size(Paper::A(2)), (594.0, 420.0));
    assert_eq!(size(Paper::A(3)), (420.0, 297.0));
    assert_eq!(size(Paper::A(4)), (210.0, 297.0));
}

#[test]
fn ansi_sizes_are_inches() {
    assert_eq!(size(Paper::Ansi('A')), (279.4, 215.9));
    assert_eq!(size(Paper::Ansi('B')), (431.8, 279.4));
    assert_eq!(size(Paper::Ansi('E')), (1117.6, 863.6));
}

#[test]
fn elongated_sizes_and_names() {
    assert_eq!(size(Paper::Long(3, 3)), (891.0, 420.0));
    assert_eq!(size(Paper::Long(4, 5)), (1051.0, 297.0));
    assert_eq!(size(Paper::Long(0, 2)), (1682.0, 1189.0));
    assert_eq!(Paper::Long(3, 4).name(), "A3×4");
    assert_eq!(Paper::Free(500.0, 300.0).name(), "500×300");
    assert_eq!(Paper::Ansi('C').name(), "ANSI C");
}

#[test]
fn wrong_sizes_are_refused() {
    for paper in [
        Paper::A(5),
        Paper::Long(3, 8),
        Paper::Long(4, 2),
        Paper::Ansi('F'),
        Paper::Free(10.0, 100.0),
        Paper::Free(f64::NAN, 100.0),
        Paper::Free(100.0, 30_000.0),
    ] {
        assert_eq!(paper.size().unwrap_err().fault, Fault::Argument, "{paper:?}");
    }
    assert_eq!(drawing_space(Paper::Free(50.0, 50.0)).map(|_| ()), Ok(()));
}

#[test]
fn frame_of_a3_is_390_by_277() {
    // ISO 5457: 20 mm on the filing side, 10 mm elsewhere
    let space = drawing_space(Paper::A(3)).unwrap();
    assert_eq!((space.low.x, space.low.y, space.high.x, space.high.y), (20.0, 10.0, 410.0, 287.0));
    assert_eq!((space.width(), space.height()), (390.0, 277.0));
    let ink = frame(Paper::A(3), false).unwrap();
    assert!(has_line(&ink, (20.0, 10.0), (410.0, 10.0)));
    assert!(has_line(&ink, (20.0, 10.0), (20.0, 287.0)));
    // Centring marks: from the grid border to 5 mm inside the frame, at the middle of each side
    assert!(has_line(&ink, (210.0, 5.0), (210.0, 15.0)));
    assert!(has_line(&ink, (210.0, 292.0), (210.0, 282.0)));
    assert!(has_line(&ink, (15.0, 148.5), (25.0, 148.5)));
    assert!(has_line(&ink, (415.0, 148.5), (405.0, 148.5)));
}

#[test]
fn a_centring_mark_stops_before_a_title_block() {
    let mut sheet = drawing::sheet::Sheet::new(Paper::A(4)).unwrap();
    sheet.title_block(super::title::filled()).unwrap();
    let ink = sheet.page().unwrap().ink;
    // On A4 the block spans the frame: the lower mark ends at the frame, the upper one reaches in
    assert!(has_line(&ink, (105.0, 5.0), (105.0, 10.0)));
    assert!(!has_line(&ink, (105.0, 5.0), (105.0, 15.0)));
    assert!(has_line(&ink, (105.0, 292.0), (105.0, 282.0)));
}

#[test]
fn grid_fields_of_the_a_sizes_match_iso_5457() {
    // Table of ISO 5457: A0 24×16, A1 16×12, A2 12×8, A3 8×6, A4 4×6
    for (paper, columns, rows) in [(0, 24, 16), (1, 16, 12), (2, 12, 8), (3, 8, 6), (4, 4, 6)] {
        let (x, y) = grid(Paper::A(paper)).unwrap();
        assert_eq!((x.len() - 1, y.len() - 1), (columns, rows), "A{paper}");
    }
    // Fields are 50 mm, counted from the middle: on A3 the end fields are 40 and 50 mm wide
    let (x, y) = grid(Paper::A(3)).unwrap();
    assert_eq!(x, vec![20.0, 60.0, 110.0, 160.0, 210.0, 260.0, 310.0, 360.0, 410.0]);
    assert_eq!(y, vec![10.0, 48.5, 98.5, 148.5, 198.5, 248.5, 287.0]);
}

#[test]
fn zones_count_rows_from_the_top_and_columns_from_the_left() {
    let a3 = Paper::A(3);
    assert_eq!(zone(a3, Vec2::new(21.0, 286.0)).unwrap(), concat!("A", "1"));
    assert_eq!(zone(a3, Vec2::new(409.0, 11.0)).unwrap(), concat!("F", "8"));
    assert_eq!(zone(a3, Vec2::new(70.0, 150.0)).unwrap(), concat!("C", "2"));
    // On a border: the right and the lower field
    assert_eq!(zone(a3, Vec2::new(60.0, 248.5)).unwrap(), "B2");
    assert_eq!(zone(a3, Vec2::new(20.0, 10.0)).unwrap(), concat!("F", "1"));
    assert_eq!(zone(a3, Vec2::new(410.0, 287.0)).unwrap(), concat!("A", "8"));
    assert_eq!(zone(a3, Vec2::new(19.0, 100.0)).unwrap_err().fault, Fault::Argument);
    assert_eq!(zone(a3, Vec2::new(100.0, 288.0)).unwrap_err().fault, Fault::Argument);
}

#[test]
fn rows_have_no_i_and_o() {
    let letters: String = (0..24).map(row_letter).collect();
    assert_eq!(letters, "ABCDEFGHJKLMNPQRSTUVWXYZ");
    assert_eq!(row_letter(24), "AA");
    assert_eq!(row_letter(25), "AB");
    assert_eq!(row_letter(48), "BA");
}

#[test]
fn a4_has_its_grid_at_top_and_right_only() {
    let ink = frame(Paper::A(4), false).unwrap();
    // 4 columns once, 6 rows once
    assert_eq!(said(&ink, "1").len(), 1);
    assert_eq!(said(&ink, "A").len(), 1);
    assert!(said(&ink, "A")[0].at.x > 195.0);
    assert!(said(&ink, "1")[0].at.y > 287.0);
    let a3 = frame(Paper::A(3), false).unwrap();
    assert_eq!(said(&a3, "1").len(), 2);
    assert_eq!(said(&a3, "F").len(), 2);
    assert!(said(&a3, "9").is_empty());
}

#[test]
fn trimming_marks_stand_in_the_four_corners() {
    assert_eq!(frame(Paper::A(3), false).unwrap().fills.len(), 0);
    let ink = frame(Paper::A(3), true).unwrap();
    // Two rectangles of 10 × 5 mm in each corner
    assert_eq!(ink.fills.len(), 8);
    let [low, high] = drawing::Ink { fills: ink.fills.clone(), ..Default::default() }.bounds().unwrap().unwrap();
    assert_eq!((low.x, low.y, high.x, high.y), (0.0, 0.0, 420.0, 297.0));
}

#[test]
fn every_paper_keeps_its_frame_inside() {
    let sizes = [Paper::A(0), Paper::A(4), Paper::Long(3, 7), Paper::Ansi('A'), Paper::Free(300.0, 200.0)];
    for paper in sizes {
        let size = paper.size().unwrap();
        let [low, high] = frame(paper, true).unwrap().bounds().unwrap().unwrap();
        assert!(low.x >= -1e-6 && low.y >= -1e-6, "{paper:?} {low:?}");
        assert!(high.x <= size.x + 1e-6 && high.y <= size.y + 1e-6, "{paper:?} {high:?}");
    }
}
