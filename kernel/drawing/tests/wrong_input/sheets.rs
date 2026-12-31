// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Section signs and sheets with wrong numbers.

use crate::{Row, sound, table};
use body::Shapes;
use drawing::sheet::{Column, Paper, PartView, Sheet, Table};
use drawing::{Hatching, Ink, Pen, View, cut_sign, removed_section, title};
use geom::Frame;
use num::{Vec2, Vec3};

fn boxed() -> Ink {
    let mut ink = Ink::default();
    ink.line(Vec2::new(0.0, 0.0), Vec2::new(30.0, 20.0), Pen::Visible);
    ink
}

#[test]
fn signs_and_sheets() {
    let mut shapes = Shapes::default();
    let body = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(20.0, 30.0, 10.0)).unwrap();
    let nothing = Shapes::default();
    let nan = Vec3::X * f64::NAN;
    let sign = |path: Vec<Vec3>, letter: &'static str| {
        Box::new(move || cut_sign(&View::top(), &path, Vec3::Y, letter).map(|ink| sound(&ink)))
    };
    let place = |scale: f64, at: Vec2| {
        Box::new(move || {
            let view = PartView::new(boxed())?;
            Sheet::new(Paper::A(3))?.place(&view, scale, at).map(|_| ())
        })
    };
    let middle = Vec2::new(200.0, 150.0);
    let rows: Vec<Row> = vec![
        ("one place", sign(vec![Vec3::ZERO], "A"), "two places"),
        ("no letter", sign(vec![Vec3::ZERO, Vec3::X], ""), "letter"),
        ("the same place twice", sign(vec![Vec3::ZERO; 2], "A"), ""),
        ("a path of NaN", sign(vec![nan, nan], "A"), ""),
        ("a title over nothing", Box::new(|| title(&mut Ink::default(), "A")), "nothing"),
        ("a view of nothing", Box::new(|| PartView::new(Ink::default()).map(|_| ())), "nothing in it"),
        ("a scale of 0", place(0.0, middle), ""),
        ("a scale of NaN", place(f64::NAN, middle), ""),
        ("a scale of 1e300", place(1e300, middle), ""),
        ("a place of NaN", place(1.0, Vec2::new(f64::NAN, 0.0)), ""),
        (
            "a section of other shapes",
            Box::new(|| removed_section(&nothing, &[&body], &Frame::WORLD, false, &Hatching::default()).map(|_| ())),
            "surface",
        ),
        (
            "a section in a frame of NaN",
            Box::new(|| {
                let frame = Frame { origin: nan, ..Frame::WORLD };
                removed_section(&shapes, &[&body], &frame, false, &Hatching::default()).map(|_| ())
            }),
            "",
        ),
        ("a table without columns", Box::new(|| Table::new(Vec::new()).size().map(|_| ())), ""),
        (
            "a row that is too short",
            Box::new(|| {
                let mut table = Table::new(vec![Column::new("a", 0.0, drawing::sheet::Align::Left)]);
                table.rows.push(Vec::new());
                table.size().map(|_| ())
            }),
            "",
        ),
        (
            "a column of NaN",
            Box::new(|| Table::new(vec![Column::new("a", f64::NAN, drawing::sheet::Align::Left)]).size().map(|_| ())),
            "",
        ),
        (
            "an endless column",
            Box::new(|| {
                let column = Column::new("a", f64::INFINITY, drawing::sheet::Align::Left);
                Table::new(vec![column]).size().map(|_| ())
            }),
            "",
        ),
    ];
    table(rows);
}
