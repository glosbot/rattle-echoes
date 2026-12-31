// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Contours, hems, folds, corners, rips and joined sheets against closed formulas.

mod common;
use body::{Shapes, measure, topology};
use common::{close, flat_size, polygon, rectangle, size};
use geom::Frame;
use num::{Vec2, Vec3};
use sheet::*;
use std::f64::consts::PI;

fn rule() -> Rule {
    Rule { radius: 3.0, ..Rule::new(2.0) }
}

fn plate(x: f64, y: f64) -> Sheet {
    Sheet::flat(&rule(), &Frame::WORLD, &[rectangle(0.0, 0.0, x, y)]).unwrap()
}

/// The area of a bend seen from its side.
fn bow(angle: f64, r: f64, t: f64) -> f64 {
    angle.abs() / 2.0 * ((r + t).powi(2) - r * r)
}

#[test]
fn a_contour_has_the_area_of_its_line() {
    let mut shapes = Shapes::default();
    // A Z: 40 along, 30 up, 40 along, on both sides of its line
    let line = polygon(&[(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (80.0, 30.0)]);
    let line: Vec<_> = line.into_iter().take(3).map(|(_, piece)| piece).collect();
    for left in [true, false] {
        let contour = Contour { line: &line, left, reach: [-5.0, 20.0], radius: None };
        let sheet = Sheet::contour(&rule(), &Frame::WORLD, &contour).unwrap();
        // One corner has the line on its outer side, the other one on its inner side
        let straight = 40.0 + 30.0 + 40.0 - 2.0 * 5.0 - 2.0 * 3.0;
        let whole = size(&mut shapes, &sheet);
        close(whole.volume, 25.0 * (2.0 * straight + 2.0 * bow(PI / 2.0, 3.0, 2.0)));
        close(whole.low.z, -5.0);
        close(whole.high.z, 20.0);
        close(whole.low.y, if left { 0.0 } else { -2.0 });
        close(whole.high.y, if left { 32.0 } else { 30.0 });
        close(flat_size(&mut shapes, &sheet).volume, 25.0 * 2.0 * (straight + 2.0 * PI / 2.0 * 3.88));
    }
}

#[test]
fn hems_have_the_section_of_their_parts() {
    let mut shapes = Shapes::default();
    let sheet = plate(50.0, 30.0);
    let edge = sheet.edge_near(Vec3::new(50.0, 15.0, 1.0)).unwrap();
    let place = HemPlace { position: Position::Adjacent, ..HemPlace::default() };
    let base = 50.0 * 2.0;
    let hems = [
        (Hem::Flat { length: 12.0, gap: 0.5 }, bow(PI, 0.25, 2.0) + 24.0),
        (Hem::Flat { length: 12.0, gap: 0.0 }, bow(PI, 0.0, 2.0) + 24.0),
        (Hem::Open { radius: 3.0, length: 12.0 }, bow(PI, 3.0, 2.0) + 24.0),
        (Hem::Rolled { radius: 3.0, angle: 5.0 }, bow(5.0, 3.0, 2.0)),
        (Hem::Double { length: 12.0, inner: 9.0, gap: 0.5 }, bow(PI, 1.5, 2.0) + bow(PI, 0.25, 2.0) + 42.0),
    ];
    for (hem, section) in hems {
        for up in [true, false] {
            let bent = sheet.hem(&edge, &hem, &HemPlace { up, ..place }).unwrap();
            let whole = size(&mut shapes, &bent);
            assert!((whole.volume - 30.0 * (base + section)).abs() < 1e-3, "{hem:?} {whole:?} {section}");
        }
    }
    for hem in [
        Hem::Teardrop { radius: 3.0, length: 12.0, gap: 0.5 },
        Hem::Rope { radius: 4.0, length: 8.0, foot: 6.0, gap: 0.5 },
    ] {
        let bent = sheet.hem(&edge, &hem, &place).unwrap();
        let sum: f64 = bent.bends().iter().map(|bend| bow(bend.angle, bend.radius, 2.0)).sum();
        let legs = if bent.bends().len() == 1 { 12.0 } else { 14.0 };
        close(size(&mut shapes, &bent).volume, 30.0 * (base + sum + 2.0 * legs));
        // The end of the hem keeps its gap: the lowest point of the last panel above the upper side
        let frame = bent.panel_frame(bent.panels().len() - 1).unwrap();
        let ends = bent.panels()[bent.panels().len() - 1].areas[0][0].iter();
        let low =
            ends.map(|(_, piece)| frame.point(piece.start_point() + Vec3::Z * 2.0).z).fold(f64::INFINITY, f64::min);
        close(low, 2.5);
    }
}

#[test]
fn a_fold_keeps_the_flat_sheet() {
    let mut shapes = Shapes::default();
    let sheet = plate(60.0, 40.0);
    let fold = Fold {
        panel: 0,
        at: Vec2::new(30.0, 0.0),
        along: Vec2::new(0.0, -1.0),
        angle: PI / 2.0,
        radius: None,
        line: FoldLine::Middle,
    };
    let width = PI / 2.0 * 3.88;
    for angle in [PI / 2.0, -PI / 3.0] {
        let bent = sheet.fold(&Fold { angle, ..fold }).unwrap();
        close(flat_size(&mut shapes, &bent).volume, 60.0 * 40.0 * 2.0);
        let strip = angle.abs() * 3.88;
        close(size(&mut shapes, &bent).volume, 40.0 * (2.0 * (60.0 - strip) + bow(angle, 3.0, 2.0)));
    }
    // Aslant, over a hole, and the same with the other side standing
    let aslant = Fold { along: Vec2::new(0.4, -1.0), ..fold };
    let holed = sheet.cut(&[common::round_hole(Vec2::new(37.0, 20.0), 6.0)]).unwrap();
    let bent = holed.fold(&aslant).unwrap();
    let body = bent.body(&mut shapes).unwrap();
    body.mesh.check().unwrap();
    close(flat_size(&mut shapes, &bent).volume, 2.0 * (2400.0 - PI * 36.0));
    let turned = bent.stand_on(1).unwrap();
    let (a, b) = (size(&mut shapes, &bent), size(&mut shapes, &turned));
    close(a.volume, b.volume);
    assert!((a.centre - b.centre).length() < 1e-6);
    // A jog of 9 mm
    let jog = Jog {
        panel: 0,
        at: Vec2::new(25.0, 0.0),
        along: Vec2::new(0.0, -1.0),
        height: 9.0,
        angle: PI / 2.0,
        radius: None,
    };
    for height in [9.0, -9.0] {
        let bent = sheet.jog(&Jog { height, ..jog }).unwrap();
        let whole = size(&mut shapes, &bent);
        close(whole.high.z - whole.low.z, 11.0);
        close(whole.volume, 40.0 * (2.0 * (60.0 - 2.0 * width) + 2.0 * bow(PI / 2.0, 3.0, 2.0)));
        close(flat_size(&mut shapes, &bent).volume, 4800.0);
    }
}

#[test]
fn a_tray_with_closed_corners() {
    let mut shapes = Shapes::default();
    let sheet = plate(60.0, 40.0);
    let edges = sheet.edges().unwrap();
    assert_eq!(edges.len(), 4);
    let flange = Flange::new(20.0);
    let open = sheet.flanges(&edges, &flange, None, CornerRelief::Plain).unwrap();
    let whole = size(&mut shapes, &open);
    let (s, c) = (5.0, 1.0); // the bend begins 5 mm before the edge, and each end keeps half a gap
    let around = 2.0 * (60.0 - 2.0 * (s + c)) + 2.0 * (40.0 - 2.0 * (s + c));
    let base = 50.0 * 30.0 * 2.0;
    close(whole.volume, base + around * (bow(PI / 2.0, 3.0, 2.0) + 15.0 * 2.0));
    close(whole.high.x, 60.0);
    close(whole.low.y, 0.0);
    for (corner, more) in [
        // Each side from the clear end to the inner corner, 3 mm behind the bend, less the gap
        (Corner::Meet { gap: 1.0 }, 2.0 * (3.0 + c - 1.0 / 2f64.sqrt())),
        (Corner::Overlap { gap: 0.5, share: 1.0 }, (3.0 + 2.0 + c) + (3.0 + c - 0.5)),
    ] {
        let closed = sheet.flanges(&edges, &flange, Some(corner), CornerRelief::Round(4.0)).unwrap();
        let bare = sheet.flanges(&edges, &flange, None, CornerRelief::Round(4.0)).unwrap();
        let (one, two) = (size(&mut shapes, &closed), size(&mut shapes, &bare));
        close(one.volume - two.volume, 4.0 * more * 15.0 * 2.0);
    }
    // A relief so large that it reaches the walls: the whole circle is missing in the flat pattern, but for the gaps in it
    let large =
        |relief| sheet.flanges(&edges, &flange, Some(Corner::Overlap { gap: 0.5, share: 1.0 }), relief).unwrap();
    let body = large(CornerRelief::Round(16.0)).body(&mut shapes).unwrap();
    body.mesh.check().unwrap();
    let areas =
        [CornerRelief::Plain, CornerRelief::Round(16.0)].map(|relief| large(relief).flat_pattern().unwrap().area);
    assert!(areas[0] - areas[1] > 4.0 * 0.5 * PI * 64.0 && areas[0] - areas[1] < 4.0 * PI * 64.0, "{areas:?}");
    // Leaning walls: the sides of the legs lean too
    let leaning = Flange { angle: 1.0, ..flange };
    let closed = sheet.flanges(&edges, &leaning, Some(Corner::Meet { gap: 0.5 }), CornerRelief::Plain).unwrap();
    let body = closed.body(&mut shapes).unwrap();
    // The floor has two sides and eight short walls at its corners. Each side of the tray has four faces around its bend, and
    // on its leg two sides, the rim, two ends and two ledges beside the bend.
    assert_eq!(topology(&shapes, &body).unwrap().faces.len(), 2 + 8 + 4 * (4 + 2 + 1 + 2 + 2));
}

#[test]
fn corners_of_the_outline() {
    let mut shapes = Shapes::default();
    let sheet = plate(60.0, 40.0);
    let corners = sheet.corners().unwrap();
    assert_eq!(corners.len(), 4);
    let round = sheet.round_corners(&corners, 5.0).unwrap();
    close(size(&mut shapes, &round).volume, 2.0 * (2400.0 - (4.0 - PI) * 25.0));
    let bevel = sheet.bevel_corners(&corners[..2], [4.0, 6.0]).unwrap();
    close(size(&mut shapes, &bevel).volume, 2.0 * (2400.0 - 24.0));
}

#[test]
fn two_sheets_become_one() {
    let mut shapes = Shapes::default();
    let one = plate(60.0, 40.0);
    // A wall beside it, upright, 10 mm above and 20 mm beyond its edge, with either side in front
    for turned in [false, true] {
        let x = if turned { -Vec3::Y } else { Vec3::Y };
        let z = x.cross(Vec3::Z);
        let place = Frame { origin: Vec3::new(80.0, if turned { 40.0 } else { 0.0 }, 10.0), x, y: Vec3::Z, z };
        let two = Sheet::flat(&rule(), &place, &[rectangle(0.0, 0.0, 40.0, 30.0)]).unwrap();
        let a = one.edge_near(Vec3::new(60.0, 20.0, 1.0)).unwrap();
        let b = two.edge_near(Vec3::new(80.0, 20.0, 10.0)).unwrap();
        let both = one.joined_by_bend(&a, &two, &b, None).unwrap();
        let whole = size(&mut shapes, &both);
        let outer = if turned { 80.0 } else { 82.0 };
        close(whole.high.x, outer);
        close(whole.high.z, 40.0);
        close(whole.volume, 40.0 * (2.0 * (outer - 5.0) + 2.0 * (40.0 - 5.0) + bow(PI / 2.0, 3.0, 2.0)));
    }
}

#[test]
fn rips_open_a_box() {
    let mut shapes = Shapes::default();
    let outer = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(60.0, 40.0, 30.0)).unwrap();
    let low = outer.mesh.points.iter().fold(Vec3::ZERO, |a, p| Vec3::new(a.x.min(p.x), a.y.min(p.y), a.z.min(p.z)));
    let place = Frame { origin: low + Vec3::new(2.0, 2.0, 2.0) + Vec3::new(28.0, 18.0, 15.0), ..Frame::WORLD };
    let inner = feature::cuboid(&mut shapes, &place, Vec3::new(56.0, 36.0, 30.0)).unwrap();
    println!("{:?} {:?}", measure(&shapes, &outer).unwrap(), measure(&shapes, &inner).unwrap());
    let tray = body::cut(&shapes, &outer, &[&inner]).unwrap();
    let whole = measure(&shapes, &tray).unwrap();
    close(whole.volume, 60.0 * 40.0 * 30.0 - 56.0 * 36.0 * 28.0);
    let own = topology(&shapes, &tray).unwrap();
    let (x, y) = (whole.high.x, whole.high.y);
    let corner = own.edges.iter().position(|edge| {
        let (a, b) = (edge.curve.start_point(), edge.curve.end_point());
        (a.x - x).abs() + (a.y - y).abs() + (b.x - x).abs() + (b.y - y).abs() < 1e-6
    });
    let face = |centre: Vec3| own.faces.iter().position(|face| (face.centre - centre).length() < 1e-6).unwrap() as u32;
    let end = face(Vec3::new(x, whole.low.y + 20.0, whole.low.z + 15.0));
    let ripped = rip_edge(&mut shapes, &tray, corner.unwrap() as u32, end, 2.0, 0.5).unwrap();
    close(measure(&shapes, &ripped).unwrap().volume, whole.volume - 0.5 * 2.0 * 30.0);
    let gone = rip_face(&mut shapes, &tray, end, 2.0).unwrap();
    close(measure(&shapes, &gone).unwrap().volume, whole.volume - 36.0 * 28.0 * 2.0);
    let floor = whole.low.z;
    let ends = [Vec3::new(x, whole.low.y + 10.0, floor), Vec3::new(x, whole.low.y + 10.0, whole.high.z)];
    let slit = rip_between(&mut shapes, &tray, end, ends, 2.0, 0.5).unwrap();
    close(measure(&shapes, &slit).unwrap().volume, whole.volume - 0.5 * 2.0 * 30.0);
}

#[test]
fn the_flat_pattern_as_a_file() {
    let sheet = plate(60.0, 40.0);
    let bent = sheet.flange(&sheet.edges().unwrap()[1], &Flange::new(20.0)).unwrap();
    let pattern = bent.flat_pattern().unwrap();
    close(pattern.area, 40.0 * (55.0 + 15.0 + PI / 2.0 * 3.88));
    close(pattern.high.x - pattern.low.x, 70.0 + PI / 2.0 * 3.88);
    assert_eq!(pattern.lines.len(), 1);
    close((pattern.lines[0].middle[0].end_point() - pattern.lines[0].middle[0].start_point()).length(), 40.0);
    let text = String::from_utf8(pattern.dxf("test").unwrap()).unwrap();
    assert_eq!(text.matches("\nLINE\n").count(), 3);
    assert!(text.contains("UP 90.0 R 3.00") && text.ends_with("  0\nENDSEC\n  0\nEOF\n"));
    let marks = pattern.marks(Mark::Across(4.0)).unwrap();
    assert_eq!(marks[0].len(), 2);
    let notched = bent.notched(2.0, 3.0).unwrap();
    close(notched.flat_pattern().unwrap().area, pattern.area - 6.0);
    let mut shapes = Shapes::default();
    size(&mut shapes, &notched);
}

#[test]
fn what_cannot_be_is_refused() {
    let sheet = plate(60.0, 40.0);
    let edge = sheet.edges().unwrap()[1];
    let refused = |result: num::Result<Sheet>| assert_eq!(result.unwrap_err().fault, num::Fault::Refused);
    refused(sheet.flange(&edge, &Flange::new(4.0)));
    refused(sheet.flange(&edge, &Flange { angle: PI, ..Flange::new(20.0) }));
    refused(sheet.flange(&edge, &Flange { angle: 0.0, ..Flange::new(20.0) }));
    refused(sheet.cut(&[rectangle(20.0, -1.0, 21.0, 41.0)]));
    refused(sheet.tab(0, &[rectangle(70.0, 0.0, 80.0, 10.0)]));
    let hole = Flange { extent: Extent::Offsets(50.0, 50.0), ..Flange::new(20.0) };
    refused(sheet.flange(&edge, &hole));
    let mut shapes = Shapes::default();
    // A box whose last wall would go through the first one
    let one =
        sheet.flange(&edge, &Flange { angle: PI, datum: Datum::Leg, position: Position::Tangent, ..Flange::new(50.0) });
    let one = one.unwrap();
    let edge = one.edge_near(Vec3::new(5.0, 20.0, 9.0)).unwrap();
    let two = one.flange(&edge, &Flange::new(20.0)).unwrap();
    let error = two.body(&mut shapes).unwrap_err();
    assert!(error.text.contains("runs into itself"), "{error}");
}
