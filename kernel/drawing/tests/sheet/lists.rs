// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Tables, CSV, the parts list and the other lists.

use super::helpers::{has_line, said, words_box};
use drawing::sheet::{
    Align, Bend, Column, Hole, Paper, PartsList, Piece, Reading, Revision, Sheet, Table, bend_table, hole_table, notes,
    revision_table, scale_bar,
};
use num::{Fault, Vec2};

fn small() -> Table {
    let mut table = Table::new(vec![Column::new("Name", 40.0, Align::Left), Column::new("No", 20.0, Align::Right)]);
    table.rows = vec![vec!["bolt".into(), "4".into()], vec!["nut".into(), "4".into()]];
    table
}

#[test]
fn a_table_has_its_header_on_top_or_at_the_bottom() {
    let table = small();
    assert_eq!(table.size().unwrap(), Vec2::new(60.0, 20.0));
    let down = table.ink(Vec2::new(0.0, 0.0), Reading::Down).unwrap();
    assert!(said(&down, "Name")[0].at.y > said(&down, "bolt")[0].at.y);
    assert!(said(&down, "bolt")[0].at.y > said(&down, "nut")[0].at.y);
    let up = table.ink(Vec2::new(0.0, 0.0), Reading::Up).unwrap();
    assert!(said(&up, "Name")[0].at.y < said(&up, "bolt")[0].at.y);
    assert!(said(&up, "bolt")[0].at.y < said(&up, "nut")[0].at.y);
    assert!(has_line(&up, (0.0, 8.0), (60.0, 8.0)));
}

#[test]
fn cells_keep_their_words() {
    let mut table = small();
    table.rows[0][0] = "a very long name of a part that must be made smaller".into();
    table.columns[0].width = 95.0;
    let ink = table.ink(Vec2::ZERO, Reading::Down).unwrap();
    let words = said(&ink, &table.rows[0][0])[0];
    assert!(words.height < 3.5);
    assert!(words_box(words).high.x <= 95.0 - 1.5 + 1e-9);
    table.rows[0][0] = "x".repeat(200);
    let error = table.ink(Vec2::ZERO, Reading::Down).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("row 1, column \"Name\""), "{}", error.text);
}

#[test]
fn widths_of_zero_come_from_the_words() {
    let mut table = small();
    table.columns[0].width = 0.0;
    let widths = table.widths().unwrap();
    let widest = drawing::sheet::width("Name", 3.5).unwrap().max(drawing::sheet::width("bolt", 3.5).unwrap());
    assert!((widths[0] - widest - 3.0).abs() < 1e-9);
}

#[test]
fn wrong_tables() {
    let mut table = small();
    table.rows[0].pop();
    assert_eq!(table.size().unwrap_err().fault, Fault::Argument);
    assert_eq!(Table::new(Vec::new()).size().unwrap_err().fault, Fault::Argument);
    let mut table = small();
    table.row = 1.0;
    assert_eq!(table.ink(Vec2::ZERO, Reading::Down).unwrap_err().fault, Fault::Argument);
    let mut table = small();
    table.columns[1].width = -3.0;
    assert_eq!(table.csv().unwrap_err().fault, Fault::Argument);
}

#[test]
fn csv_after_rfc_4180() {
    let mut table = small();
    table.rows = vec![vec!["a, b".into(), "say \"x\"".into()], vec!["two\nlines".into(), String::new()]];
    assert_eq!(table.csv().unwrap(), "Name,No\r\n\"a, b\",\"say \"\"x\"\"\"\r\n\"two\nlines\",\r\n");
}

fn piece(name: &str, material: &str) -> Piece {
    Piece { name: name.into(), material: material.into(), ..Piece::default() }
}

#[test]
fn equal_pieces_are_counted() {
    let pieces = [
        piece("Plate", "S235"),
        piece("Screw", "8.8"),
        piece("Plate", "S235"),
        piece("Screw", "8.8"),
        piece("Screw", "8.8"),
    ];
    let list = PartsList::collect(&pieces).unwrap();
    let found: Vec<(u32, u32, &str)> = list.items.iter().map(|i| (i.item, i.pieces, i.name.as_str())).collect();
    assert_eq!(found, vec![(1, 2, "Plate"), (2, 3, "Screw")]);
    // A key joins pieces of different keys apart and equal ones together
    let keyed = |key: &str| Piece { key: Some(key.into()), ..piece("Pin", "C45") };
    let list = PartsList::collect(&[keyed("a"), keyed("b"), keyed("a")]).unwrap();
    assert_eq!(list.items.iter().map(|i| i.pieces).collect::<Vec<_>>(), vec![2, 1]);
    assert!(PartsList::collect(&[]).unwrap().items.is_empty());
}

#[test]
fn pieces_that_only_seem_equal_are_refused() {
    let error = PartsList::collect(&[piece("Plate", "S235"), piece("Plate", "S355")]).unwrap_err();
    assert_eq!(error.fault, Fault::Argument);
    assert_eq!(PartsList::collect(&[piece(" ", "")]).unwrap_err().fault, Fault::Argument);
}

pub fn many(count: u32) -> PartsList {
    let pieces: Vec<Piece> = (1..=count).map(|i| piece(&format!("Part {i}"), "Steel")).collect();
    PartsList::collect(&pieces).unwrap()
}

#[test]
fn a_parts_list_reads_up_from_the_title_block() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(super::title::filled()).unwrap();
    let placed = sheet.parts_list(&many(5), Reading::Up).unwrap();
    assert!(placed.left.is_none());
    let column = placed.columns[0];
    // 8 mm of header and 5 rows of 7 mm on top of the title block of 57 mm
    assert_eq!((column.low.x, column.low.y, column.high.x, column.high.y), (230.0, 67.0, 410.0, 110.0));
    let ink = sheet.page().unwrap().ink;
    assert!(said(&ink, "Part 1")[0].at.y < said(&ink, "Part 5")[0].at.y);
}

#[test]
fn a_parts_list_down_from_the_top() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let placed = sheet.parts_list(&many(3), Reading::Down).unwrap();
    assert_eq!(placed.columns[0].high.y, 287.0);
    let ink = sheet.page().unwrap().ink;
    assert!(said(&ink, "Part 1")[0].at.y > said(&ink, "Part 3")[0].at.y);
}

#[test]
fn a_long_list_goes_on_beside_and_on_another_sheet() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(super::title::filled()).unwrap();
    let placed = sheet.parts_list(&many(200), Reading::Up).unwrap();
    assert_eq!(placed.columns.len(), 2);
    // First column: (287 - 67 - 8) / 7 = 30 rows; second, beside the title block: (287 - 10 - 8) / 7 = 38
    assert_eq!(placed.columns[0].height(), 8.0 + 30.0 * 7.0);
    assert_eq!(placed.columns[1].height(), 8.0 + 38.0 * 7.0);
    assert_eq!(placed.columns[1].low.x, 50.0);
    assert!(!placed.columns[0].overlaps(&placed.columns[1]));
    let left = placed.left.unwrap();
    assert_eq!(left.items.len(), 200 - 68);
    assert_eq!(left.items[0].item, 69);
    // All 200 go onto three sheets
    let mut rest = Some(many(200));
    let mut sheets = 0;
    while let Some(list) = rest {
        let mut sheet = Sheet::new(Paper::A(3)).unwrap();
        rest = sheet.parts_list(&list, Reading::Up).unwrap().left;
        sheets += 1;
    }
    assert_eq!(sheets, 3);
}

#[test]
fn a_list_needs_parts_and_room() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    assert_eq!(sheet.parts_list(&PartsList::default(), Reading::Up).unwrap_err().fault, Fault::Argument);
    let mut narrow = Sheet::new(Paper::Free(150.0, 150.0)).unwrap();
    assert_eq!(narrow.parts_list(&many(1), Reading::Up).unwrap_err().fault, Fault::Refused);
    // With a long list, the drawing space beside stays for the views
    sheet.parts_list(&many(30), Reading::Up).unwrap();
    let placed =
        sheet.arranged(&drawing::sheet::Arranged::new(super::helpers::view((0.0, 0.0), (90.0, 90.0)))).unwrap();
    assert!(placed.front.rect.high.x < 230.0);
}

#[test]
fn holes_get_a_letter_for_their_size_and_a_number() {
    let hole = |x: f64, y: f64, size: &str| Hole { at: Vec2::new(x, y), size: size.into() };
    let holes = [
        hole(40.0, 10.0, "⌀6.6"),
        hole(10.0, 30.0, "M8 thread"),
        hole(10.0, 10.0, "⌀6.6"),
        hole(40.0, 30.5, "M8 thread"),
    ];
    let found = hole_table(&holes).unwrap();
    assert_eq!(found.labels, [concat!("A", "2"), "B1", concat!("A", "1"), "B2"]);
    assert_eq!(found.table.rows[0], [concat!("A", "1"), "10", "10", "⌀6.6"]);
    assert_eq!(found.table.rows[3], ["B2", "40", "30.5", "M8 thread"]);
    assert_eq!(hole_table(&[]).unwrap_err().fault, Fault::Argument);
    assert_eq!(hole_table(&[hole(f64::NAN, 0.0, "a")]).unwrap_err().fault, Fault::Argument);
}

#[test]
fn revisions_and_bends() {
    let revision =
        |index: &str| Revision { index: index.into(), description: "Hole added".into(), ..Revision::default() };
    let table = revision_table(&[revision("A"), revision("B")]).unwrap();
    assert_eq!(table.rows.len(), 2);
    assert_eq!(revision_table(&[revision("A"), revision("A")]).unwrap_err().fault, Fault::Argument);
    let quarter = std::f64::consts::FRAC_PI_2;
    let bends = [Bend { up: true, angle: quarter, radius: 1.5 }, Bend { up: false, angle: quarter / 2.0, radius: 0.0 }];
    let table = bend_table(&bends).unwrap();
    assert_eq!(table.rows[0], ["1", "UP", "90°", "R1.5"]);
    assert_eq!(table.rows[1], ["2", "DOWN", "45°", "R0"]);
    for bad in [
        Bend { up: true, angle: 0.0, radius: 1.0 },
        Bend { up: true, angle: 4.0, radius: 1.0 },
        Bend { up: true, angle: 1.0, radius: -1.0 },
    ] {
        assert_eq!(bend_table(&[bad]).unwrap_err().fault, Fault::Argument);
    }
}

#[test]
fn a_table_finds_a_free_place() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let first = sheet.table(&small(), Reading::Down, Vec2::new(20.0, 287.0)).unwrap();
    assert_eq!((first.low.x, first.high.y), (20.0, 287.0));
    let second = sheet.table(&small(), Reading::Down, Vec2::new(20.0, 287.0)).unwrap();
    assert!(!first.overlaps(&second));
}

#[test]
fn notes_are_numbered_and_broken_into_lines() {
    let list = vec![
        "Remove all burrs.".to_string(),
        "Paint all faces except the bores and the threads with two layers of grey paint.".to_string(),
    ];
    let (ink, height) = notes("General notes", &list, 80.0).unwrap();
    assert_eq!(said(&ink, "1.").len(), 1);
    assert_eq!(said(&ink, "2.").len(), 1);
    assert!(ink.words.len() > 5);
    for words in &ink.words {
        let area = words_box(words);
        assert!(area.low.x >= 0.0 && area.high.x <= 80.0 + 1e-9, "{}", words.text);
        assert!(area.low.y >= -height && area.high.y <= 1e-9, "{}", words.text);
    }
    assert_eq!(notes("x", &[], 80.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(notes("x", &list, 2.0).unwrap_err().fault, Fault::Argument);
    assert_eq!(notes("x", &["y".repeat(100)], 40.0).unwrap_err().fault, Fault::Refused);
}

#[test]
fn a_scale_bar_shows_a_round_length() {
    // 1:5: 80 mm of paper hold 400 mm of the part: the round length is 200, on paper 40 mm
    let (ink, area) = scale_bar(0.2, Vec2::ZERO).unwrap();
    assert_eq!(said(&ink, "200 mm").len(), 1);
    assert_eq!(said(&ink, "SCALE 1:5").len(), 1);
    assert!(has_line(&ink, (3.0, 5.0), (43.0, 5.0)));
    let [low, high] = ink.bounds().unwrap().unwrap();
    assert!(low.x >= area.low.x - 1e-6 && high.x <= area.high.x + 1e-6);
    assert!(low.y >= area.low.y - 1e-6 && high.y <= area.high.y + 1e-6);
    // 1:1: 50 mm; 2:1: 20 mm of the part as 40 mm
    assert_eq!(said(&scale_bar(1.0, Vec2::ZERO).unwrap().0, "50 mm").len(), 1);
    assert_eq!(said(&scale_bar(2.0, Vec2::ZERO).unwrap().0, "20 mm").len(), 1);
    assert_eq!(scale_bar(0.0, Vec2::ZERO).unwrap_err().fault, Fault::Argument);
}

#[test]
fn a_table_without_rows_is_its_header() {
    let table = Table::new(vec![Column::new("A", 30.0, Align::Middle)]);
    assert_eq!(table.size().unwrap(), Vec2::new(30.0, 8.0));
    assert_eq!(table.csv().unwrap(), "A\r\n");
    assert_eq!(said(&table.ink(Vec2::ZERO, Reading::Up).unwrap(), "A").len(), 1);
}

#[test]
fn words_stand_left_middle_or_right() {
    let mut table = Table::new(vec![
        Column::new("l", 20.0, Align::Left),
        Column::new("m", 20.0, Align::Middle),
        Column::new("r", 20.0, Align::Right),
    ]);
    table.rows = vec![vec!["1".into(), "2".into(), "3".into()]];
    let ink = table.ink(Vec2::ZERO, Reading::Down).unwrap();
    // 1.5 mm from the border on the left and the right, in the middle of 20 to 40 otherwise
    assert_eq!(said(&ink, "1")[0].at.x, 1.5);
    assert_eq!(said(&ink, "2")[0].at.x, 30.0);
    assert_eq!(said(&ink, "3")[0].at.x, 58.5);
    // Letters of 3.5 in a row of 6: 1.25 above and below
    assert_eq!(said(&ink, "1")[0].at.y, 1.25);
}

#[test]
fn a_character_that_the_letters_lack_is_refused() {
    let mut table = small();
    table.rows[0][0] = "\u{4e2d}".into();
    assert_eq!(table.ink(Vec2::ZERO, Reading::Down).unwrap_err().fault, Fault::Argument);
}

#[test]
fn a_table_larger_than_the_sheet() {
    let mut sheet = Sheet::new(Paper::A(4)).unwrap();
    let wide = Table::new(vec![Column::new("A", 181.0, Align::Left)]);
    assert_eq!(sheet.table(&wide, Reading::Down, Vec2::ZERO).unwrap_err().fault, Fault::Refused);
    assert!(sheet.taken().is_empty());
}

#[test]
fn the_table_of_a_parts_list_is_180_wide() {
    let table = many(2).table();
    // ISO 7573: item, quantity, designation, material, standard or note
    let titles: Vec<&str> = table.columns.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Item", "Qty", "Designation", "Material", "Standard / note"]);
    assert_eq!(table.size().unwrap(), Vec2::new(180.0, 22.0));
    assert_eq!(table.csv().unwrap().lines().nth(1), Some("1,1,Part 1,Steel,"));
}

#[test]
fn two_hundred_equal_pieces_are_one_line() {
    let pieces = vec![piece("Rivet", "Al"); 200];
    let list = PartsList::collect(&pieces).unwrap();
    assert_eq!((list.items.len(), list.items[0].pieces), (1, 200));
}

#[test]
fn a_long_name_in_a_parts_list() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let list = PartsList::collect(&[piece(&"long ".repeat(40), "Steel")]).unwrap();
    let error = sheet.parts_list(&list, Reading::Up).unwrap_err();
    assert!(error.text.contains("Designation"), "{}", error.text);
    assert!(sheet.taken().is_empty());
}

#[test]
fn a_list_stops_below_what_is_there() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.reserve(drawing::sheet::Rect::new(230.0, 100.0, 410.0, 287.0)).unwrap();
    let placed = sheet.parts_list(&many(20), Reading::Up).unwrap();
    // From the frame at 10 mm up to 100: 8 of header and 11 rows of 7
    assert_eq!(placed.columns[0].height(), 8.0 + 11.0 * 7.0);
    assert_eq!(placed.columns.len(), 2);
}

#[test]
fn holes_of_many_sizes() {
    // 26 sizes use the letters of the rows: no I and no O, then AA, AB, AC
    let holes: Vec<Hole> = (0..26).map(|i| Hole { at: Vec2::new(f64::from(i), 0.0), size: format!("d{i}") }).collect();
    let found = hole_table(&holes).unwrap();
    assert_eq!(found.labels[8], concat!("J", "1"));
    assert_eq!(found.labels[24], "AA1");
    assert_eq!(found.labels[25], "AB1");
}

#[test]
fn holes_in_one_column_are_counted_upwards() {
    let hole = |y: f64| Hole { at: Vec2::new(5.0, y), size: "4".into() };
    let found = hole_table(&[hole(30.0), hole(10.0), hole(20.0)]).unwrap();
    assert_eq!(found.labels, [concat!("A", "3"), concat!("A", "1"), concat!("A", "2")]);
}

#[test]
fn places_are_written_with_at_most_three_decimals() {
    let found = hole_table(&[Hole { at: Vec2::new(1.0 / 3.0, -0.000_01), size: "4".into() }]).unwrap();
    assert_eq!(found.table.rows[0][1..3], ["0.333".to_string(), "0".to_string()]);
}

#[test]
fn a_revision_needs_an_index() {
    assert_eq!(revision_table(&[Revision::default()]).unwrap_err().fault, Fault::Argument);
    assert!(revision_table(&[]).unwrap().rows.is_empty());
    assert_eq!(bend_table(&[]).unwrap_err().fault, Fault::Argument);
}

#[test]
fn notes_without_a_heading_and_with_their_own_breaks() {
    let (ink, _) = notes("", &["one\ntwo".to_string()], 60.0).unwrap();
    assert_eq!(ink.words.len(), 3);
    assert!(said(&ink, "one")[0].at.y > said(&ink, "two")[0].at.y);
}

#[test]
fn many_notes_line_up_behind_their_numbers() {
    let list: Vec<String> = (0..12).map(|i| format!("Note {i}")).collect();
    let (ink, height) = notes("Notes", &list, 60.0).unwrap();
    let x = said(&ink, "Note 0")[0].at.x;
    assert!(list.iter().all(|t| said(&ink, t)[0].at.x == x));
    assert_eq!(said(&ink, "12.").len(), 1);
    // Heading, then 12 lines that are 2 letters of 3.5 mm apart
    assert!((height - (5.0 + 7.0 + 11.0 * 7.0 + 1.05)).abs() < 1e-9, "{height}");
}

#[test]
fn notes_find_the_upper_left_corner() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let area = sheet.notes("Notes", &["a".to_string()], 60.0).unwrap();
    assert_eq!((area.low.x, area.high.y), (25.0, 282.0));
    let next = sheet.notes("Notes", &["a".to_string()], 60.0).unwrap();
    assert!(!next.overlaps(&area));
    let mut small = Sheet::new(Paper::Free(60.0, 60.0)).unwrap();
    assert_eq!(small.notes("Notes", &["a".to_string()], 60.0).unwrap_err().fault, Fault::Refused);
}

#[test]
fn scale_bars_over_many_scales() {
    // The round length is 1, 2 or 5 times a power of ten and at most 80 mm on the paper
    for (scale, length) in [(50.0, "1 mm"), (10.0, "5 mm"), (5.0, "10 mm"), (0.5, "100 mm"), (0.001, "50000 mm")] {
        let (ink, _) = scale_bar(scale, Vec2::ZERO).unwrap();
        assert_eq!(said(&ink, length).len(), 1, "{scale}");
    }
}
