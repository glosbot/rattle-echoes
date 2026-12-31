// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::sheet::*;
use drawing::notes::*;
use num::Fault;

#[test]
fn numbers_without_trailing_zeros() {
    assert_eq!(number(12.5, 2, false), "12.5");
    assert_eq!(number(12.0, 2, false), "12");
    assert_eq!(number(12.0049, 2, false), "12");
    assert_eq!(number(-0.0001, 2, false), "0");
    assert_eq!(number(0.125, 3, true), "0,125");
    assert_eq!(number(100.0, 0, false), "100");
}

fn labelled(label: Label) -> Vec<String> {
    let style = Style::default();
    texts(&linear(v(0.0, 0.0), v(25.0, 0.0), Direction::Horizontal, v(0.0, 9.0), &label, &style).unwrap())
}

#[test]
fn the_parts_of_a_label() {
    let base = Label::default();
    assert_eq!(labelled(Label { count: 4, ..base.clone() }), ["4x 25"]);
    assert_eq!(labelled(Label { prefix: "□".into(), ..base.clone() }), ["□25"]);
    assert_eq!(labelled(Label { suffix: " TYP".into(), ..base.clone() }), ["25 TYP"]);
    assert_eq!(labelled(Label { reference: true, ..base.clone() }), ["(25", ")"]);
}

#[test]
fn tolerances_as_words() {
    let with = |tolerance| labelled(Label { tolerance, ..Label::default() });
    assert_eq!(with(Tolerance::Symmetric(0.1)), ["25 ±0.1"]);
    assert_eq!(with(Tolerance::Deviations(0.2, -0.1)), ["25", "+0.2", "-0.1"]);
    assert_eq!(with(Tolerance::Deviations(0.021, 0.0)), ["25", "+0.021", "0"]);
    // Both with as many places as the finer one
    assert_eq!(with(Tolerance::Deviations(-0.007, -0.02)), ["25", "-0.007", "-0.020"]);
    assert_eq!(with(Tolerance::Limits(0.021, 0.0)), ["25.021", "25.000"]);
    assert_eq!(with(Tolerance::Fit("H7".into())), ["25 H7"]);
    assert_eq!(with(Tolerance::FitDeviations("g6".into())), ["25 g6 (", "-0.007", "-0.020", ")"]);
}

#[test]
fn a_basic_size_in_a_box() {
    let style = Style::default();
    let label = Label { basic: true, ..Label::default() };
    let ink = linear(v(0.0, 0.0), v(25.0, 0.0), Direction::Horizontal, v(0.0, 9.0), &label, &style).unwrap();
    // Two extension lines, the dimension line and four sides of the box
    assert_eq!(ink.strokes.len(), 7);
    assert_eq!(super::sheet::crossed(&ink), None);
}

#[test]
fn tolerances_that_cannot_be() {
    let style = Style::default();
    for tolerance in [
        Tolerance::Symmetric(0.0),
        Tolerance::Symmetric(f64::NAN),
        Tolerance::Deviations(-0.1, 0.1),
        Tolerance::Limits(0.0, 0.0),
    ] {
        let label = Label { tolerance, ..Label::default() };
        let out = linear(v(0.0, 0.0), v(25.0, 0.0), Direction::Horizontal, v(0.0, 9.0), &label, &style);
        assert_eq!(out.unwrap_err().fault, Fault::Argument);
    }
}

/// The deviations of a class in micrometres.
fn um(size: f64, class: &str) -> (f64, f64) {
    let d = deviations(size, class).unwrap();
    (d.upper * 1000.0, d.lower * 1000.0)
}

#[track_caller]
fn check(size: f64, letters: &str, grade: u32, upper: f64, lower: f64) {
    let class = format!("{letters}{grade}");
    let (u, l) = um(size, &class);
    assert!((u - upper).abs() < 1e-9 && (l - lower).abs() < 1e-9, "{size} {class}: {u} {l}");
}

#[test]
fn holes_after_iso_286() {
    check(25.0, "H", 7, 21.0, 0.0);
    check(8.0, "H", 7, 15.0, 0.0);
    check(100.0, "H", 8, 54.0, 0.0);
    check(500.0, "H", 11, 400.0, 0.0);
    check(3.0, "H", 5, 4.0, 0.0);
    check(20.0, "JS", 7, 10.5, -10.5);
    check(20.0, "F", 8, 53.0, 20.0);
    check(25.0, "G", 7, 28.0, 7.0);
    check(40.0, "E", 8, 89.0, 50.0);
    check(25.0, "K", 7, 6.0, -15.0);
    check(25.0, "K", 6, 2.0, -11.0);
    check(25.0, "K", 5, 1.0, -8.0);
    check(5.0, "K", 8, 5.0, -13.0);
    check(2.0, "K", 7, 0.0, -10.0);
    check(25.0, "N", 7, -7.0, -28.0);
    check(25.0, "N", 9, 0.0, -52.0);
    check(2.0, "N", 9, -4.0, -29.0);
    check(25.0, "P", 7, -14.0, -35.0);
    check(25.0, "P", 9, -22.0, -74.0);
}

#[test]
fn shafts_after_iso_286() {
    check(25.0, "g", 6, -7.0, -20.0);
    check(50.0, "f", 7, -25.0, -50.0);
    check(25.0, "e", 8, -40.0, -73.0);
    check(25.0, "h", 6, 0.0, -13.0);
    check(25.0, "js", 6, 6.5, -6.5);
    check(10.0, "p", 6, 24.0, 15.0);
    check(25.0, "k", 6, 15.0, 2.0);
    check(25.0, "k", 9, 52.0, 0.0);
    check(25.0, "m", 6, 21.0, 8.0);
    check(25.0, "n", 6, 28.0, 15.0);
    check(25.0, "r", 6, 41.0, 28.0);
    check(25.0, "s", 6, 48.0, 35.0);
    check(65.0, "r", 6, 60.0, 41.0);
    check(70.0, "r", 6, 62.0, 43.0);
    check(200.0, "s", 6, 151.0, 122.0);
    check(450.0, "s", 7, 295.0, 232.0);
}

#[test]
fn borders_of_the_size_ranges() {
    // Each range holds its upper end
    check(30.0, "H", 7, 21.0, 0.0);
    check(30.001, "H", 7, 25.0, 0.0);
    check(30.0 + 1e-10, "H", 7, 21.0, 0.0);
    check(0.5, "H", 7, 10.0, 0.0);
    check(500.0, "H", 7, 63.0, 0.0);
}

#[test]
fn what_is_not_in_the_tables() {
    let fault = |size, class| deviations(size, class).unwrap_err().fault;
    let missing = |f: Fault| matches!(f, Fault::Missing);
    assert!(missing(fault(500.01, "H7")));
    assert!(missing(fault(25.0, "H4")));
    assert!(missing(fault(25.0, "H12")));
    assert!(missing(fault(25.0, "K09")));
    assert!(missing(fault(25.0, "M07")));
    assert!(missing(fault(25.0, "d9")));
    assert!(missing(fault(25.0, "za7")));
    assert_eq!(fault(0.0, "H7"), Fault::Argument);
    assert_eq!(fault(-3.0, "H7"), Fault::Argument);
    assert_eq!(fault(f64::NAN, "H7"), Fault::Argument);
    assert_eq!(fault(25.0, "H"), Fault::Argument);
    assert_eq!(fault(25.0, "7"), Fault::Argument);
    assert_eq!(fault(25.0, "H7x"), Fault::Argument);
}
