// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cut faces of sections, their hatching and signs: areas worked out by hand.

use body::{Body, Shapes, cut, measure};
use drawing::{Along, Cut, Hatching, Pen, Section, View, cut_faces, cut_sign, removed_section, section_view, title};
use feature::{End, cone, cuboid};
use geom::{Frame, Segment};
use num::{Fault, Vec2, Vec3};
use std::f64::consts::PI;

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} instead of {b}");
}

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: low + size / 2.0, ..Frame::WORLD }, size).unwrap()
}

fn rod(shapes: &mut Shapes, at: (f64, f64), radius: f64, from: f64, to: f64) -> Body {
    let end = |z| End { centre: Vec3::new(at.0, at.1, z), radius };
    cone(shapes, end(from), end(to)).unwrap()
}

/// A block of 40 x 30 x 20 from the origin, with a hole of radius 5 along z in its middle.
fn drilled(shapes: &mut Shapes) -> Body {
    let whole = block(shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0));
    let hole = rod(shapes, (20.0, 15.0), 5.0, -5.0, 25.0);
    cut(shapes, &whole, &[&hole]).unwrap()
}

fn area(faces: &[drawing::CutFace]) -> f64 {
    faces.iter().flat_map(|f| f.areas.iter()).map(|a| a.size).sum()
}

fn volume(shapes: &Shapes, body: &Body) -> f64 {
    measure(shapes, body).unwrap().volume
}

#[test]
fn whole() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    // Seen from above, cut at z = 12
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &Cut::Whole { depth: 12.0 }, &[]).unwrap();
    close(area(&made.faces), 1200.0 - 25.0 * PI, 1e-6);
    close(volume(&shapes, &made.bodies[0]), 12.0 * (1200.0 - 25.0 * PI), 1e-3);
    // Seen from the front, the view's z is the -y of space: cut at y = 15, through the hole
    let front = cut_faces(&mut shapes, &[&body], &View::front(), &Cut::Whole { depth: -15.0 }, &[]).unwrap();
    close(area(&front.faces), 30.0 * 20.0, 1e-6);
    assert_eq!(front.faces[0].areas.len(), 2);
}

#[test]
fn a_plane_that_touches_or_misses() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    for depth in [20.0, 25.0] {
        let made = cut_faces(&mut shapes, &[&body], &View::top(), &Cut::Whole { depth }, &[]).unwrap();
        assert!(made.faces.is_empty());
        close(volume(&shapes, &made.bodies[0]), volume(&shapes, &body), 1e-6);
    }
    // Below the body everything is taken away
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &Cut::Whole { depth: -5.0 }, &[]).unwrap();
    assert!(made.faces.is_empty() && made.bodies[0].mesh.triangles.is_empty());
}

#[test]
fn half_and_stepped() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let half = Cut::Half { along: Along::X, middle: 20.0, depth: 12.0, upper: true };
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &half, &[]).unwrap();
    close(area(&made.faces), (1200.0 - 25.0 * PI) / 2.0, 1e-6);
    close(volume(&shapes, &made.bodies[0]), 20.0 * (1200.0 - 25.0 * PI) - 4.0 * (1200.0 - 25.0 * PI), 1e-3);
    // Three planes along x: z = 5 below x = 10, z = 12 up to x = 30, z = 8 beyond
    let stepped = Cut::Stepped { along: Along::X, jogs: vec![10.0, 30.0], depths: vec![5.0, 12.0, 8.0] };
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &stepped, &[]).unwrap();
    // The middle one holds the whole hole
    let areas: Vec<f64> = made.faces.iter().map(|f| f.areas.iter().map(|a| a.size).sum()).collect();
    close(areas[0], 300.0, 1e-6);
    close(areas[1], 600.0 - 25.0 * PI, 1e-6);
    close(areas[2], 300.0, 1e-6);
    let want = 5.0 * 300.0 + 12.0 * (600.0 - 25.0 * PI) + 8.0 * 300.0;
    close(volume(&shapes, &made.bodies[0]), want, 1e-3);
    // Jogs along y
    let stepped = Cut::Stepped { along: Along::Y, jogs: vec![15.0], depths: vec![5.0, 12.0] };
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &stepped, &[]).unwrap();
    close(area(&made.faces), 1200.0 - 25.0 * PI, 1e-6);
    let want = (5.0 + 12.0) * (600.0 - 12.5 * PI);
    close(volume(&shapes, &made.bodies[0]), want, 1e-3);
}

#[test]
fn turned_through_a_hole() {
    let mut shapes = Shapes::default();
    // A block of 60 x 40 x 20 about the y axis at x = 0, z = 0 (z from -10 to 10), with a hole of radius 3 along y
    // through (15, 0, z=15 cos..): the hole sits on the half plane at 30 degrees, 15 from the axis
    let angle = PI / 6.0;
    let whole = block(&mut shapes, Vec3::new(-30.0, -20.0, -20.0), Vec3::new(60.0, 40.0, 40.0));
    let (x, z) = (15.0 * angle.cos(), 15.0 * angle.sin());
    let end = |y| End { centre: Vec3::new(x, y, z), radius: 3.0 };
    let hole = cone(&mut shapes, end(-25.0), end(25.0)).unwrap();
    let body = cut(&shapes, &whole, &[&hole]).unwrap();
    // In the view from above, x right, y up, z towards the viewer: the cut plane z = 0 up to x = 0, then the half plane
    // at 30 degrees from the y axis of the view
    let how = Cut::Turned { axis: 0.0, depth: 0.0, angle };
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &how, &[]).unwrap();
    // The half plane at 30 degrees crosses the block from the axis until x = 30 (length 30 / cos 30 = 34.64, below the
    // top at z = 20: 34.64 sin 30 = 17.3), 40 long in y: the left part is 30 x 40, the turned one 34.64 x 40 less the
    // strip of 6 x 40 where the plane holds the axis of the hole
    let right = (30.0 / angle.cos()) * 40.0 - 6.0 * 40.0;
    close(area(&made.faces), 30.0 * 40.0 + right, 1e-6);
    let bounds = made.faces[0].areas.iter().flat_map(|a| a.borders.iter().flatten());
    let far = bounds.map(|(_, s)| s.start_point().x).fold(0.0, f64::max);
    close(far, 30.0 / angle.cos(), 1e-6);
}

#[test]
fn broken_out_and_whole_parts() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let pin = rod(&mut shapes, (20.0, 15.0), 5.0, -5.0, 25.0);
    // Cut at z = 10 seen from above, the pin stays whole
    let made = cut_faces(&mut shapes, &[&body, &pin], &View::top(), &Cut::Whole { depth: 10.0 }, &[1]).unwrap();
    assert!(made.faces.iter().all(|f| f.body == 0));
    close(volume(&shapes, &made.bodies[1]), volume(&shapes, &pin), 1e-9);
    // Broken out: a square of 8 x 8 at a corner, down to z = 15
    let outline: Vec<Segment> = {
        let c = [Vec2::new(-2.0, -2.0), Vec2::new(8.0, -2.0), Vec2::new(8.0, 8.0), Vec2::new(-2.0, 8.0)];
        (0..4).filter_map(|i| drawing::line(c[i], c[(i + 1) % 4])).collect()
    };
    let how = Cut::BrokenOut { outline: outline.clone(), depth: 15.0 };
    let made = cut_faces(&mut shapes, &[&body], &View::top(), &how, &[]).unwrap();
    close(area(&made.faces), 64.0, 1e-6);
    close(volume(&shapes, &made.bodies[0]), volume(&shapes, &body) - 64.0 * 5.0, 1e-3);
}

#[test]
fn wrong_input() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let fault = |shapes: &mut Shapes, view: View, how: Cut, whole: &[usize]| {
        cut_faces(shapes, &[&body], &view, &how, whole).unwrap_err().fault
    };
    let top = View::top();
    let eye = View::from_eye(Vec3::new(0.0, 0.0, 500.0), Vec3::ZERO, Vec3::Y).unwrap();
    assert_eq!(fault(&mut shapes, eye, Cut::Whole { depth: 1.0 }, &[]), Fault::Argument);
    assert_eq!(fault(&mut shapes, top, Cut::Whole { depth: f64::NAN }, &[]), Fault::Argument);
    assert_eq!(fault(&mut shapes, top, Cut::Whole { depth: 1.0 }, &[3]), Fault::Argument);
    let bad = Cut::Stepped { along: Along::X, jogs: vec![5.0, 5.0], depths: vec![1.0, 2.0, 3.0] };
    assert_eq!(fault(&mut shapes, top, bad, &[]), Fault::Argument);
    let bad = Cut::Turned { axis: 0.0, depth: 0.0, angle: 2.0 };
    assert_eq!(fault(&mut shapes, top, bad, &[]), Fault::Argument);
    let open = vec![drawing::line(Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0)).unwrap()];
    assert_eq!(fault(&mut shapes, top, Cut::BrokenOut { outline: open, depth: 1.0 }, &[]), Fault::Argument);
}

#[test]
fn removed_and_revolved() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let level = Frame { origin: Vec3::Z * 10.0, ..Frame::WORLD };
    let removed = removed_section(&shapes, &[&body], &level, false, &Hatching::default()).unwrap();
    let lines = |pen: Pen| removed.strokes.iter().filter(|s| s.pen == pen).map(|s| s.curve.length()).sum::<f64>();
    close(lines(Pen::Visible), 140.0 + 10.0 * PI, 1e-6);
    // Hatch lines times the spacing is about the area; the spacing for 1121 mm² is 3.5
    close(lines(Pen::Hatch) * 3.5, 1200.0 - 25.0 * PI, 30.0);
    let revolved = removed_section(&shapes, &[&body], &level, true, &Hatching::default()).unwrap();
    assert!(revolved.strokes.iter().all(|s| s.pen != Pen::Visible));
    let miss = Frame { origin: Vec3::Z * 50.0, ..Frame::WORLD };
    assert!(removed_section(&shapes, &[&body], &miss, false, &Hatching::default()).unwrap().is_empty());
}

#[test]
fn the_sign_of_a_cut() {
    // The section seen from the front, cut at y = 15, shown on the view from above
    let path = [Vec3::new(-5.0, 15.0, 20.0), Vec3::new(45.0, 15.0, 20.0)];
    let ink = cut_sign(&View::top(), &path, Vec3::Y, "A").unwrap();
    let length = |pen: Pen| ink.strokes.iter().filter(|s| s.pen == pen).map(|s| s.curve.length()).sum::<f64>();
    close(length(Pen::Cut), 50.0, 1e-9);
    // Thick pieces of 8 at both ends
    close(length(Pen::Visible), 16.0, 1e-9);
    assert_eq!(ink.words.len(), 2);
    assert!(ink.words.iter().all(|w| w.text == "A"));
    // The arrows look upwards on the sheet, with their heads on the line
    assert_eq!(ink.fills.len(), 2);
    for fill in &ink.fills {
        let tip = fill.borders[0].iter().map(|s| s.start_point().y).fold(f64::MIN, f64::max);
        close(tip, 15.0, 1e-9);
    }
    // Looking along the line of sight of the parent cannot be shown
    assert_eq!(cut_sign(&View::top(), &path, -Vec3::Z, "A").unwrap_err().fault, Fault::Refused);
    assert_eq!(cut_sign(&View::top(), &path[..1], Vec3::Y, "A").unwrap_err().fault, Fault::Argument);
    let mut over = ink.clone();
    title(&mut over, "A").unwrap();
    assert_eq!(over.words[2].text, "A-A");
    assert!(title(&mut drawing::Ink::default(), "A").is_err());
}

#[test]
fn a_view_of_a_whole_section() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let mut how = drawing::Section::new(Cut::Whole { depth: -15.0 });
    how.letter = "A".into();
    let made = drawing::section_view(&mut shapes, &[&body], &View::front(), &how).unwrap();
    let length = |pen: Pen| made.ink.strokes.iter().filter(|s| s.pen == pen).map(|s| s.curve.length()).sum::<f64>();
    // Seen on the cut at y = 15: the outline 40 x 20, and the two sides of the hole over the whole height; the top and
    // bottom edges are split by the hole into pieces of 15, between them the far half of the rim is seen edge-on: 10.
    close(length(Pen::Visible), 2.0 * 40.0 + 2.0 * 20.0 + 2.0 * 20.0, 1e-6);
    assert_eq!(length(Pen::Hidden), 0.0);
    // 600 mm² of cut faces: a spacing of 2.5
    close(length(Pen::Hatch) * 2.5, 30.0 * 20.0, 40.0);
    assert_eq!(made.ink.words[0].text, "A-A");
}

#[test]
fn a_half_section_has_a_centre_line_and_no_edge_there() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let how = drawing::Section::new(Cut::Half { along: Along::X, middle: 20.0, depth: -15.0, upper: true });
    let made = drawing::section_view(&mut shapes, &[&body], &View::front(), &how).unwrap();
    let length = |pen: Pen| made.ink.strokes.iter().filter(|s| s.pen == pen).map(|s| s.curve.length()).sum::<f64>();
    // The centre line runs 3 mm past the view at both ends
    close(length(Pen::Centre), 26.0, 1e-6);
    let at_middle = made.ink.strokes.iter().filter(|s| {
        s.pen == Pen::Visible
            && (s.curve.start_point().x - 20.0).abs() < 1e-6
            && (s.curve.end_point().x - 20.0).abs() < 1e-6
    });
    assert_eq!(at_middle.count(), 0);
}

#[test]
fn a_stepped_section_has_no_line_at_its_steps() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    let how = drawing::Section::new(Cut::Stepped { along: Along::X, jogs: vec![10.0], depths: vec![-22.0, -15.0] });
    let made = drawing::section_view(&mut shapes, &[&body], &View::front(), &how).unwrap();
    let at_step = made
        .ink
        .strokes
        .iter()
        .filter(|s| (s.curve.start_point().x - 10.0).abs() < 1e-6 && (s.curve.end_point().x - 10.0).abs() < 1e-6);
    assert_eq!(at_step.count(), 0);
}

#[test]
fn a_broken_out_place_is_bordered_by_a_break_line() {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes);
    // Seen from the front, a circle of radius 6 around the middle of the face, cut to the middle of the hole
    let outline = vec![drawing::arc(Vec2::new(20.0, 10.0), 6.0, 0.0, std::f64::consts::TAU)];
    let how = drawing::Section::new(Cut::BrokenOut { outline, depth: -15.0 });
    let made = drawing::section_view(&mut shapes, &[&body], &View::front(), &how).unwrap();
    let length = |pen: Pen| made.ink.strokes.iter().filter(|s| s.pen == pen).map(|s| s.curve.length()).sum::<f64>();
    close(length(Pen::Break), 12.0 * PI, 1e-6);
    // Visible: the outline of the block, 120, and the two sides of the hole inside of the circle: the circle cuts x = 15
    // and 25 at 5 from its middle, so each is 2 sqrt(36 - 25) long
    close(length(Pen::Visible), 120.0 + 4.0 * 11f64.sqrt(), 1e-6);
}

/// A flanged housing turned about its axis, cut by two planes that bend there: behind the cut the bore is one round wall,
/// so nothing is drawn along the axis, where the halves meet.
#[test]
fn no_line_where_a_turned_cut_bends() {
    let mut shapes = Shapes::default();
    let mut bar = |radius, from, to| rod(&mut shapes, (0.0, 0.0), radius, from, to);
    let solid = [bar(24.0, -5.0, 70.0), bar(64.0, 0.0, 14.0), bar(26.0, 5.0, 70.0)];
    let tools = [bar(13.0, -10.0, 75.0), bar(19.0, -10.0, 14.0), bar(19.0, 54.0, 75.0)];
    let body = body::join(&shapes, &solid.each_ref()).unwrap();
    let body = cut(&shapes, &body, &tools.each_ref()).unwrap();
    let mut length = |how: Cut| {
        let made = section_view(&mut shapes, &[&body], &View::front(), &Section::new(how)).unwrap();
        let edges = made.ink.strokes.iter().filter(|s| s.pen == Pen::Visible);
        edges.map(|s| s.curve.length()).sum::<f64>()
    };
    // Around each cut face, from its lower inner corner; and across the bore its two mouths and two shoulders
    let face = 5.0 + 5.0 + 40.0 + 14.0 + 38.0 + 56.0 + 7.0 + 16.0 + 6.0 + 40.0 + 6.0 + 19.0;
    let all = 2.0 * face + 2.0 * 38.0 + 2.0 * 26.0;
    close(length(Cut::Whole { depth: 0.0 }), all, 1e-6);
    close(length(Cut::Turned { axis: 0.0, depth: 0.0, angle: 0.3 }), all, 1e-6);
}
