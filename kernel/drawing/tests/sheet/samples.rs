// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whole sheets, to be looked at: with `SHEET_OUT=folder` they are written there as SVG.

use super::helpers::{picture, said};
use super::title::filled;
use drawing::sheet::{
    Angle, Arranged, Balloon, Balloons, Bend, Hole, Mark, Paper, PartView, Reading, Revision, Sheet, Side, TitleBlock,
    bend_table, hole_table, north_arrow, revision_table, scale_bar,
};
use drawing::{Ink, Pen, View, line};
use num::{Vec2, Vec3};

/// An angle bracket: a foot of 100 × 60 × 10 and a wall of 100 × 10 × 50 at its back, two holes in the foot and one in
/// the wall, seen by a view: the edges of its boxes, the holes as circles where one looks along them, else dashed.
fn bracket(view: View, title: &str) -> PartView {
    let mut ink = Ink::default();
    let flat = |p: Vec3| {
        let q = view.point(p);
        Vec2::new(q.x, q.y)
    };
    let profile = [(0.0, 0.0), (60.0, 0.0), (60.0, 60.0), (50.0, 60.0), (50.0, 10.0), (0.0, 10.0)];
    for i in 0..profile.len() {
        let (a, b) = (profile[i], profile[(i + 1) % profile.len()]);
        for x in [0.0, 100.0] {
            ink.line(flat(Vec3::new(x, a.0, a.1)), flat(Vec3::new(x, b.0, b.1)), Pen::Visible);
        }
        ink.line(flat(Vec3::new(0.0, a.0, a.1)), flat(Vec3::new(100.0, a.0, a.1)), Pen::Visible);
    }
    let holes = [
        (Vec3::new(20.0, 25.0, 10.0), Vec3::Z, 8.0, 10.0),
        (Vec3::new(80.0, 25.0, 10.0), Vec3::Z, 8.0, 10.0),
        (Vec3::new(50.0, 50.0, 38.0), Vec3::Y, 10.0, -10.0),
    ];
    for (centre, axis, radius, depth) in holes {
        let along = view.place.z.dot(axis).abs();
        if along > 0.99 {
            ink.circle(flat(centre), radius, Pen::Visible);
            for way in [view.place.x, view.place.y] {
                ink.line(flat(centre - way * (radius + 3.0)), flat(centre + way * (radius + 3.0)), Pen::Centre);
            }
        } else if along < 0.01 {
            let side = view.place.z.cross(axis);
            for s in [-1.0, 1.0] {
                let top = centre + side * (s * radius);
                ink.line(flat(top), flat(top - axis * depth), Pen::Hidden);
            }
            ink.line(flat(centre + axis * 3.0), flat(centre - axis * (depth + 3.0)), Pen::Centre);
        }
    }
    PartView::new(ink).unwrap().titled(title)
}

#[test]
fn a3_first_angle_with_parts_list_and_balloons() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(TitleBlock { scale: String::new(), ..filled() }).unwrap();
    let pieces = ["Angle bracket", "Hex screw M8×25", "Hex screw M8×25", "Washer 8", "Washer 8"].map(|name| {
        drawing::sheet::Piece {
            name: name.to_string(),
            material: if name.starts_with("Angle") { "S235JR" } else { "8.8" }.to_string(),
            note: if name.starts_with("Hex") {
                "ISO 4017"
            } else if name.starts_with("Washer") {
                "ISO 7089"
            } else {
                ""
            }
            .to_string(),
            ..drawing::sheet::Piece::default()
        }
    });
    let list = drawing::sheet::PartsList::collect(&pieces).unwrap();
    assert!(sheet.parts_list(&list, Reading::Up).unwrap().left.is_none());
    let mut request = Arranged::new(bracket(View::front(), ""))
        .with(Side::Top, bracket(View::top(), ""))
        .with(Side::Left, bracket(View::left(), ""));
    request.isometric = Some(bracket(View::isometric(), ""));
    request.gap = 30.0;
    let placed = sheet.arranged(&request).unwrap();
    let front = placed.front;
    let balloons = [
        Balloon::new(1, front.point(Vec2::new(10.0, 45.0)), Mark::Dot),
        Balloon { items: vec![2, 3], pieces: None, at: front.point(Vec2::new(58.0, 38.0)), mark: Mark::Arrow },
    ];
    sheet.balloons(&balloons, front.rect, &Balloons { away: 6.0, ..Balloons::default() }).unwrap();
    sheet
        .notes(
            "General notes",
            &[
                "Remove all burrs and break sharp edges.".to_string(),
                "Paint grey, all faces but the bores.".to_string(),
            ],
            90.0,
        )
        .unwrap();
    let (bar, area) = scale_bar(placed.scale, Vec2::new(25.0, 15.0)).unwrap();
    sheet.reserve(area).unwrap();
    sheet.add(bar);
    let page = sheet.page().unwrap();
    assert_eq!(said(&page.ink, "General notes").len(), 1);
    picture("a3_first", &page);
}

#[test]
fn a2_third_angle_all_views() {
    let mut sheet = Sheet::new(Paper::A(2)).unwrap();
    sheet
        .title_block(TitleBlock { angle: Angle::Third, scale: String::new(), paper: String::new(), ..filled() })
        .unwrap();
    let mut request = Arranged::new(bracket(View::front(), "FRONT"))
        .with(Side::Top, bracket(View::top(), "TOP"))
        .with(Side::Bottom, bracket(View::bottom(), "BOTTOM"))
        .with(Side::Left, bracket(View::left(), "LEFT"))
        .with(Side::Right, bracket(View::right(), "RIGHT"))
        .with(Side::Back, bracket(View::back(), "BACK"));
    request.angle = Angle::Third;
    request.isometric = Some(bracket(View::isometric(), "ISOMETRIC"));
    sheet.arranged(&request).unwrap();
    sheet.add(north_arrow(Vec2::new(40.0, 350.0), 25.0, 0.3).unwrap());
    picture("a2_third", &sheet.page().unwrap());
}

#[test]
fn a4_upright_with_tables() {
    let mut sheet = Sheet::new(Paper::A(4)).unwrap();
    sheet.title_block(TitleBlock { scale: String::new(), paper: String::new(), ..filled() }).unwrap();
    let hole = |x: f64, y: f64, size: &str| Hole { at: Vec2::new(x, y), size: size.to_string() };
    let holes =
        hole_table(&[hole(20.0, 25.0, "⌀16 through"), hole(80.0, 25.0, "⌀16 through"), hole(50.0, 38.0, "M20")])
            .unwrap();
    sheet.table(&holes.table, Reading::Down, Vec2::new(20.0, 287.0)).unwrap();
    let revision = |i: &str, d: &str| Revision {
        index: i.to_string(),
        description: d.to_string(),
        date: "2026-03-14".to_string(),
        approved: "LS".to_string(),
    };
    let revisions = revision_table(&[revision("A", "First issue"), revision("B", "Holes moved by 5 mm")]).unwrap();
    sheet.table(&revisions, Reading::Up, Vec2::new(200.0, 67.0)).unwrap();
    let bends = bend_table(&[Bend { up: true, angle: 1.570_796_326_794_896_6, radius: 2.0 }]).unwrap();
    sheet.table(&bends, Reading::Down, Vec2::new(200.0, 287.0)).unwrap();
    let placed = sheet.arranged(&Arranged::new(bracket(View::top(), "FLAT VIEW"))).unwrap();
    for (label, at) in holes.labels.iter().zip([(20.0, 25.0), (80.0, 25.0)]) {
        let p = placed.front.point(Vec2::new(at.0, at.1)) + Vec2::new(7.0, 7.0);
        let mut ink = Ink::default();
        ink.write(p, 3.5, drawing::Anchor::Left, label.clone());
        sheet.add(ink);
    }
    picture("a4_tables", &sheet.page().unwrap());
}

#[test]
fn a3_long_parts_list_with_leaders() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(filled()).unwrap();
    let list = super::lists::many(45);
    sheet.parts_list(&list, Reading::Up).unwrap();
    let mut ink = Ink::default();
    ink.circle(Vec2::ZERO, 40.0, Pen::Visible);
    for k in 0..8 {
        let a = f64::from(k) * std::f64::consts::TAU / 8.0;
        ink.circle(Vec2::new(30.0 * a.cos(), 30.0 * a.sin()), 4.0, Pen::Visible);
    }
    ink.strokes.extend(
        line(Vec2::new(-45.0, 0.0), Vec2::new(45.0, 0.0)).map(|curve| drawing::Stroke { curve, pen: Pen::Centre }),
    );
    let view = PartView::new(ink).unwrap();
    let placed = sheet.place(&view, 1.0, Vec2::new(125.0, 210.0)).unwrap();
    let balloons: Vec<Balloon> = (0..8u32)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 8.0;
            let at = placed.point(Vec2::new(34.0 * a.cos(), 34.0 * a.sin()));
            Balloon { items: vec![k + 1], pieces: (k % 2 == 0).then_some(2), at, mark: Mark::Arrow }
        })
        .collect();
    let style = Balloons { all_sides: true, ..Balloons::default() };
    sheet.balloons(&balloons, placed.rect, &style).unwrap();
    picture("a3_list", &sheet.page().unwrap());
}

#[test]
fn small_free_and_ansi_sheets() {
    let mut sheet = Sheet::new(Paper::Ansi('A')).unwrap();
    let block = TitleBlock {
        title: "Housing of the gear stage with the cover of the second bearing seat".to_string(),
        owner: "Example Works".to_string(),
        angle: Angle::Third,
        paper: String::new(),
        scale: String::new(),
        ..filled()
    };
    sheet.title_block(block).unwrap();
    sheet.arranged(&Arranged::new(bracket(View::front(), ""))).unwrap();
    picture("ansi_a", &sheet.page().unwrap());
    let mut long = Sheet::new(Paper::Long(3, 3)).unwrap();
    long.title_block(TitleBlock { scale: String::new(), paper: String::new(), ..filled() }).unwrap();
    long.arranged(&Arranged::new(bracket(View::front(), ""))).unwrap();
    picture("a3x3", &long.page().unwrap());
}
