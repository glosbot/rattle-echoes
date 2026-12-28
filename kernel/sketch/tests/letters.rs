// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters with shapes that are worked out by hand.

use geom::{Curve, Frame, Segment};
use num::{Error, Fault, Result, Vec2, Vec3};
use sketch::Area;
use sketch::letters::{
    Align, Contour, Curves, Font, Measures, Outline, Piece, Place, Spot, Style, Text, TextBox, TextPath, areas,
    areas_in, draw, draw_in, spots,
};
use std::f64::consts::{FRAC_PI_2, PI};

const HERE: Spot = Spot { origin: Vec2::ZERO, right: Vec2 { x: 1.0, y: 0.0 }, up: Vec2 { x: 0.0, y: 1.0 } };

fn p(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn polygon(points: &[(f64, f64)]) -> Contour {
    let mut pieces: Vec<Piece> = points[1..].iter().map(|&(x, y)| Piece::Line(p(x, y))).collect();
    pieces.push(Piece::Line(p(points[0].0, points[0].1)));
    Contour { start: p(points[0].0, points[0].1), pieces }
}

/// Counter-clockwise from its lower left corner.
fn square(low: f64, high: f64) -> Contour {
    polygon(&[(low, low), (high, low), (high, high), (low, high)])
}

fn made(contours: &[Contour], spot: Spot) -> Result<Vec<Area>> {
    areas(&Outline { contours: contours.to_vec() }, spot, &mut 0)
}

/// The size of each area and the number of its borders, from large to small.
fn sizes(contours: &[Contour]) -> Vec<(f64, usize)> {
    let mut out: Vec<_> = made(contours, HERE).unwrap().iter().map(|area| (area.size, area.borders.len())).collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out
}

#[test]
fn holes_are_found_whatever_way_the_font_turns() {
    let (outer, hole, island) = (square(0.0, 10.0), square(2.0, 8.0), square(4.0, 6.0));
    // TrueType has outer borders clockwise, PostScript the other way.
    assert_eq!(sizes(&[outer.clone(), hole.reversed(), island.clone()]), [(64.0, 2), (4.0, 1)]);
    assert_eq!(sizes(&[island.reversed(), hole.clone(), outer.reversed()]), [(64.0, 2), (4.0, 1)]);
    // A contour inside another one of the same direction is no hole.
    assert_eq!(sizes(&[outer.clone(), hole.clone()]), [(100.0, 1)]);
    assert_eq!(sizes(&[]), []);

    // The hole belongs to the inner one of two parts around it.
    let inner = [square(3.0, 7.0), square(4.0, 5.0).reversed()];
    let both = made(&[outer, hole.reversed(), inner[0].clone(), inner[1].clone()], HERE).unwrap();
    assert_eq!(both.iter().map(|area| area.size).collect::<Vec<_>>(), [64.0, 15.0]);
}

#[test]
fn pieces_become_lines_and_splines() {
    // A D: a line, a parabola and a cubic curve, clockwise.
    let d = Contour {
        start: p(0.0, 0.0),
        pieces: vec![
            Piece::Line(p(0.0, 6.0)),
            Piece::Quadratic(p(3.0, 6.0), p(3.0, 3.0)),
            Piece::Cubic(p(3.0, 1.0), p(2.0, 0.0), p(0.0, 0.0)),
        ],
    };
    let mut next = 7;
    let spot = Spot { origin: p(10.0, 20.0), right: p(0.0, 2.0), up: p(-2.0, 0.0) };
    let area = areas(&Outline { contours: vec![d.clone()] }, spot, &mut next).unwrap().remove(0);
    assert_eq!(next, 10);
    // The triangle between the ends: 9. Two thirds of the triangle around the parabola: 3. And for the cubic curve, with
    // a, b and c from its start: 0.15 (a x b + a x c + 2 b x c) = 0.15 (2 + 6 + 12) = 3.
    assert!((d.area() + 15.0).abs() < 1e-12, "{}", d.area());
    assert!((area.size + 4.0 * d.area()).abs() < 1e-12);
    // Now counter-clockwise: the cubic curve comes first.
    let border = &area.borders[0];
    assert_eq!(border.iter().map(|&(number, _)| number).collect::<Vec<_>>(), [7, 8, 9]);
    let Curve::Spline(cubic) = &border[0].1.curve else { panic!("{border:?}") };
    let points = [(10.0, 20.0), (10.0, 24.0), (8.0, 26.0), (4.0, 26.0)].map(|(x, y)| Vec3::new(x, y, 0.0));
    assert_eq!((cubic.degree, &cubic.points[..], &cubic.weights[..]), (3, &points[..], &[][..]));
    assert_eq!(cubic.knots, [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
    let Curve::Spline(parabola) = &border[1].1.curve else { panic!("{border:?}") };
    assert_eq!((parabola.degree, &parabola.knots[..]), (2, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0][..]));
    let line = &border[2].1;
    assert_eq!((line.start_point(), line.end_point()), (Vec3::new(-2.0, 20.0, 0.0), Vec3::new(10.0, 20.0, 0.0)));

    // A mirrored letter still has its outer border counter-clockwise.
    let mirrored = made(&[d], Spot { right: p(-1.0, 0.0), ..HERE }).unwrap().remove(0);
    assert!((mirrored.size - 15.0).abs() < 1e-12);
}

#[test]
fn an_area_knows_its_centre() {
    let near = |area: &Area, x: f64, y: f64| {
        assert!((area.centre - Vec3::new(x, y, 0.0)).length() < 1e-12, "{:?}, by hand {x} {y}", area.centre);
    };
    // The square around (5, 5) without the one around (2, 2): (100 x 5 - 4 x 2) / 96.
    near(&made(&[square(0.0, 10.0), square(1.0, 3.0).reversed()], HERE).unwrap()[0], 5.125, 5.125);
    // Under a parabola the centre lies at two fifths of the height, here 1. The cubic curve is the same parabola.
    let parabola = Piece::Quadratic(p(1.0, 2.0), p(2.0, 0.0));
    let cubic = Piece::Cubic(p(2.0 / 3.0, 4.0 / 3.0), p(4.0 / 3.0, 4.0 / 3.0), p(2.0, 0.0));
    for arch in [parabola, cubic] {
        let arch = Contour { start: Vec2::ZERO, pieces: vec![arch, Piece::Line(Vec2::ZERO)] };
        near(&made(&[arch.clone()], HERE).unwrap()[0], 1.0, 0.4);
        let turned = Spot { origin: p(10.0, 20.0), right: p(0.0, 2.0), up: p(-2.0, 0.0) };
        near(&made(&[arch], turned).unwrap()[0], 9.2, 22.0);
    }
}

#[test]
fn outlines_that_meet_are_joined() {
    // The size of each area and the number of its borders, both known by hand.
    let gives = |contours: &[Contour], told: &[(f64, usize)]| {
        let ours = sizes(contours);
        let near = |(ours, told): (&(f64, usize), &(f64, usize))| (ours.0 - told.0).abs() < 1e-9 && ours.1 == told.1;
        assert!(ours.len() == told.len() && ours.iter().zip(told).all(near), "{ours:?}, by hand {told:?}");
    };
    let ten = square(0.0, 10.0);
    gives(&[ten.clone(), square(5.0, 15.0)], &[(175.0, 1)]);
    // The hole of a ring is covered in part.
    gives(&[ten.clone(), square(2.0, 8.0).reversed(), square(5.0, 15.0)], &[(175.0 - 36.0 + 9.0, 2)]);
    // A common corner, and a common side.
    gives(&[ten.clone(), square(10.0, 15.0)], &[(100.0, 1), (25.0, 1)]);
    gives(&[ten.clone(), polygon(&[(10.0, 2.0), (12.0, 2.0), (12.0, 4.0), (10.0, 4.0)])], &[(104.0, 1)]);
    gives(&[ten.clone(), square(10.0 + 1e-6, 15.0)], &[(100.0, 1), ((5.0f64 - 1e-6).powi(2), 1)]);
    // A contour that is a single point, beside others that cross.
    gives(&[ten.clone(), polygon(&[(3.0, 3.0)]), square(5.0, 15.0)], &[(175.0, 1)]);
    // An eight, and a line that goes back on itself.
    gives(&[polygon(&[(0.0, 0.0), (4.0, 4.0), (4.0, 0.0), (0.0, 4.0)])], &[(4.0, 1), (4.0, 1)]);
    gives(&[polygon(&[(0.0, 0.0), (9.0, 0.0), (9.0, 5.0), (9.0, 2.0), (0.0, 2.0)])], &[(18.0, 1)]);
    // A corner on a straight side is no meeting.
    gives(&[polygon(&[(0.0, 0.0), (4.0, 0.0), (9.0, 0.0), (9.0, 5.0)])], &[(22.5, 1)]);

    // A cubic curve with a loop, and one without.
    let bow = |a: f64, b: f64| Contour {
        start: p(0.0, 0.0),
        pieces: vec![Piece::Cubic(p(a, 6.0), p(b, 6.0), p(4.0, 0.0)), Piece::Line(p(0.0, 0.0))],
    };
    // x = 27t - 69t² + 46t³ and y = 18t - 18t² cross themselves where 23t² - 23t + 2 = 0. Twice the area that they
    // have gone around since t = 0 is 252t³ - 414t⁴ + 165.6t⁵. The loop runs counter-clockwise, the rest clockwise.
    let around = |t: f64| (252.0 * t.powi(3) - 414.0 * t.powi(4) + 165.6 * t.powi(5)) / 2.0;
    let turn = around((23.0 + 345.0f64.sqrt()) / 46.0) - around((23.0 - 345.0f64.sqrt()) / 46.0);
    gives(&[bow(9.0, -5.0)], &[(turn, 1), (turn - around(1.0), 1)]);
    gives(&[bow(0.0, 4.0)], &[(14.4, 1)]);
    // A parabola that touches a side from below, and one that nearly does.
    let arch = |top: f64| Contour {
        start: p(0.0, top - 5.0),
        pieces: vec![Piece::Quadratic(p(5.0, top + 5.0), p(10.0, top - 5.0)), Piece::Line(p(0.0, top - 5.0))],
    };
    let bowl = polygon(&[(0.0, 8.0), (10.0, 8.0), (10.0, 9.0), (0.0, 9.0)]);
    gives(&[arch(8.0), bowl.clone()], &[(100.0 / 3.0, 1), (10.0, 1)]);
    gives(&[arch(8.0 - 1e-5), bowl], &[(100.0 / 3.0, 1), (10.0, 1)]);
}

#[test]
fn a_joined_letter_keeps_the_numbers_of_its_curves() {
    let mut next = 3;
    let contours = vec![square(0.0, 10.0), square(5.0, 15.0)];
    let area = areas(&Outline { contours }, HERE, &mut next).unwrap().remove(0);
    let mut numbers: Vec<u32> = area.borders[0].iter().map(|&(number, _)| number).collect();
    numbers.sort_unstable();
    // Of each of the eight sides something is left.
    assert_eq!((next, numbers), (11, (3..11).collect()));
    // Both are the same around the middle between their middles.
    assert!((area.centre - Vec3::new(7.5, 7.5, 0.0)).length() < 1e-9, "{:?}", area.centre);
}

/// A font of rectangles. A reaches from 100 to 900 and 1000 up, with a width of 1000. l reaches from 100 to 200 and 1200
/// up, with a width of 300. p reaches from 50 to 450 and from -200 to 600, with a width of 500. A space has a width of
/// 400. _ reaches from -20 to 610 and from -300 to -200, with a width of 600: out of it on both sides. c is a bow from
/// (100, 0) to (100, 1000) with a width of 200: it is drawn from 50 on, and the point that pulls it is at 0.
struct Blocks;

impl Font for Blocks {
    fn glyph(&self, character: char) -> Option<u16> {
        "Alp _c".chars().zip(1..).find(|&(c, _)| c == character).map(|(_, glyph)| glyph)
    }

    fn advance(&self, glyph: u16) -> Result<f64> {
        [0.0, 1000.0, 300.0, 500.0, 400.0, 600.0, 200.0]
            .get(usize::from(glyph))
            .copied()
            .ok_or(Error::refused("no such letter"))
    }

    fn kerning(&self, left: u16, right: u16) -> f64 {
        if (left, right) == (1, 2) { -50.0 } else { 0.0 }
    }

    fn outline(&self, glyph: u16) -> Result<Outline> {
        let block = |x0, y0, x1, y1| vec![polygon(&[(x0, y0), (x0, y1), (x1, y1), (x1, y0)])];
        let contours = match glyph {
            1 => block(100.0, 0.0, 900.0, 1000.0),
            2 => block(100.0, 0.0, 200.0, 1200.0),
            3 => block(50.0, -200.0, 450.0, 600.0),
            5 => block(-20.0, -300.0, 610.0, -200.0),
            6 => vec![Contour {
                start: p(100.0, 0.0),
                pieces: vec![Piece::Quadratic(p(0.0, 500.0), p(100.0, 1000.0)), Piece::Line(p(100.0, 0.0))],
            }],
            _ => Vec::new(),
        };
        Ok(Outline { contours })
    }

    fn measures(&self) -> Measures {
        Measures { ascent: 1300.0, descent: 300.0, line_gap: 100.0, average_width: 600.0 }
    }
}

const BOX: TextBox = TextBox {
    low: Vec2 { x: 10.0, y: 20.0 },
    high: Vec2 { x: 110.0, y: 60.0 },
    across: Align::Start,
    down: Align::Start,
    mirrored: false,
    upside_down: false,
    angle: 0.0,
};

/// A text whose A is 10 mm high, so 100 units are 1 mm.
fn text(words: &str, spacing: f64, place: Place) -> Text {
    Text { text: words.to_string(), height: 10.0, spacing, place }
}

/// The corners of the box around each letter.
fn boxes(text: &Text) -> Vec<[f64; 4]> {
    let mut out = Vec::new();
    for area in draw(text, &Blocks).unwrap().areas {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for (_, side) in &area.borders[0] {
            let p = side.start_point();
            b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
        }
        out.push(b);
    }
    out
}

fn same(ours: &[[f64; 4]], by_hand: &[[f64; 4]]) {
    assert_eq!(ours.len(), by_hand.len(), "{ours:?}");
    for (a, b) in ours.iter().flatten().zip(by_hand.iter().flatten()) {
        assert!((a - b).abs() < 1e-9, "\n{ours:?}, by hand\n{by_hand:?}");
    }
}

#[test]
fn a_text_in_a_box() {
    let make = |words: &str, spacing: f64, place: TextBox| boxes(&text(words, spacing, Place::Box(place)));
    // The A touches the top, the l is higher. It stands 9.5 behind the A, not 10.
    same(&make("Al", 0.0, BOX), &[[11.0, 50.0, 19.0, 60.0], [20.5, 50.0, 21.5, 62.0]]);
    // 50 % of the average width are 3 after every letter, the space too: 10 + 3 + 4 + 3.
    same(&make("A l", 50.0, BOX), &[[11.0, 50.0, 19.0, 60.0], [31.0, 50.0, 32.0, 62.0]]);
    // At the right, the width of the letters touches the edge, without the spacing after the last one.
    same(&make("l", 50.0, TextBox { across: Align::End, ..BOX }), &[[108.0, 50.0, 109.0, 62.0]]);
    // What is drawn is in the middle: 11.5 from the left side of A to the right side of l, spaces around it or not.
    let middle = TextBox { across: Align::Middle, ..BOX };
    same(&make("Al", 0.0, middle), &[[54.75, 50.0, 62.75, 60.0], [64.25, 50.0, 65.25, 62.0]]);
    same(&make(" Al  ", 50.0, middle), &[[53.25, 50.0, 61.25, 60.0], [65.75, 50.0, 66.75, 62.0]]);
    // Lines are 16 apart, and the empty one counts. From the top of the A to the last baseline it is 10 + 32 = 42.
    let bottom = TextBox { down: Align::End, ..BOX };
    same(&make("A\n\nl", 0.0, bottom), &[[11.0, 52.0, 19.0, 62.0], [11.0, 20.0, 12.0, 32.0]]);
    let level = TextBox { down: Align::Middle, ..BOX };
    same(&make("A\n\nl", 0.0, level), &[[11.0, 51.0, 19.0, 61.0], [11.0, 19.0, 12.0, 31.0]]);
    // The corners of the box may come in any order.
    same(&make("A", 0.0, TextBox { low: BOX.high, high: BOX.low, ..BOX }), &[[11.0, 50.0, 19.0, 60.0]]);

    // Turned and mirrored about (60, 40): (11, 50) lies 49 to the left and 10 above.
    same(&make("A", 0.0, TextBox { mirrored: true, ..BOX }), &[[101.0, 50.0, 109.0, 60.0]]);
    same(&make("A", 0.0, TextBox { upside_down: true, ..BOX }), &[[11.0, 20.0, 19.0, 30.0]]);
    same(&make("A", 0.0, TextBox { angle: FRAC_PI_2, ..BOX }), &[[40.0, -9.0, 50.0, -1.0]]);
    same(&make("A", 0.0, TextBox { angle: FRAC_PI_2, mirrored: true, ..BOX }), &[[40.0, 81.0, 50.0, 89.0]]);
}

#[test]
fn a_text_wider_than_its_box_is_broken() {
    let make = |words: &str, spacing: f64, place: TextBox| boxes(&text(words, spacing, Place::Box(place)));
    let to = |width: f64| TextBox { high: p(10.0 + width, 60.0), ..BOX };
    // The first A of a line begins 1 behind the edge, the next word 14 later: 10 for the A, 4 for the space.
    let a = |x: f64, line: f64| [x, 50.0 - 16.0 * line, x + 8.0, 60.0 - 16.0 * line];
    // Three words are 38 wide. As many as fit stay, and the lowest line runs out of the box, which is 40 high.
    same(&make("A A A", 0.0, to(38.0)), &[a(11.0, 0.0), a(25.0, 0.0), a(39.0, 0.0)]);
    same(&make("A A A", 0.0, to(37.9)), &[a(11.0, 0.0), a(25.0, 0.0), a(11.0, 1.0)]);
    same(&make("A A A A", 0.0, to(13.0)), &[a(11.0, 0.0), a(11.0, 1.0), a(11.0, 2.0), a(11.0, 3.0)]);
    // Two spaces stay two on a line, and no line begins with one. Those that hang over at the end make no line.
    same(&make("A  A  A", 0.0, to(30.0)), &[a(11.0, 0.0), a(29.0, 0.0), a(11.0, 1.0)]);
    same(&make("A      ", 0.0, TextBox { down: Align::End, ..to(30.0) }), &[[11.0, 20.0, 19.0, 30.0]]);
    // Two words with a spacing of 6 are 10 + 6 + 4 + 6 + 10 = 36 wide. The spacing after the last letter needs no room.
    same(&make("A A", 100.0, to(36.0)), &[a(11.0, 0.0), a(37.0, 0.0)]);
    same(&make("A A", 100.0, to(35.9)), &[a(11.0, 0.0), a(11.0, 1.0)]);
    // A line of the text itself and one that was broken count alike: 10 + 2 x 16 = 42 around the middle, 40.
    let level = TextBox { down: Align::Middle, across: Align::End, ..to(30.0) };
    let b = |x: f64, low: f64| [x, low, x + 8.0, low + 10.0];
    same(&make("A A A\nA", 0.0, level), &[b(17.0, 51.0), b(31.0, 51.0), b(31.0, 35.0), b(31.0, 19.0)]);
}

#[test]
fn a_space_counts_in_the_box_around_the_letters() {
    let bounds = |words: &str, place: TextBox| draw(&text(words, 0.0, Place::Box(place)), &Blocks).unwrap().bounds;
    let near = |ours: Option<(Vec2, Vec2)>, (low, high): (Vec2, Vec2)| {
        let ours = ours.unwrap();
        assert!(
            (ours.0 - low).length() < 1e-9 && (ours.1 - high).length() < 1e-9,
            "{ours:?}, by hand {low:?} {high:?}"
        );
    };
    // One unit of this font is 0.01 mm. The space begins at the baseline, and reaches down from it.
    near(bounds("A", BOX), (p(11.0, 50.0), p(19.0, 60.0)));
    near(bounds("A A", BOX), (p(11.0, 49.99), p(33.0, 60.0)));
    near(bounds("A ", BOX), (p(11.0, 49.99), p(20.01, 60.0)));
    near(bounds("A ", TextBox { upside_down: true, ..BOX }), (p(11.0, 20.0), p(20.01, 30.01)));
}

#[test]
fn a_point_that_pulls_a_curve_counts_in_the_box_around_the_letters() {
    let bow = Blocks.outline(6).unwrap();
    assert_eq!(bow.bounds(), Some((p(50.0, 0.0), p(100.0, 1000.0))));
    assert_eq!(bow.frame(), Some((p(0.0, 0.0), p(100.0, 1000.0))));
    assert_eq!(Outline::default().frame(), None);
    let (low, high) = draw(&text("c", 0.0, Place::Box(BOX)), &Blocks).unwrap().bounds.unwrap();
    assert!((low - p(10.0, 50.0)).length() < 1e-9 && (high - p(11.0, 60.0)).length() < 1e-9, "{low:?} {high:?}");
}

#[test]
fn a_cubic_spline_can_stand_in_the_place_of_a_parabola() {
    let bow = |start: Vec2, pull: Vec2, end: Vec2, curves: Curves| {
        let contour = Contour { start, pieces: vec![Piece::Quadratic(pull, end), Piece::Line(start)] };
        areas_in(&Outline { contours: vec![contour] }, HERE, curves, &mut 0).unwrap().remove(0)
    };
    let at = |area: &Area, t: f64| area.borders[0][0].1.curve.derivatives(t);
    let knots = |area: &Area| match &area.borders[0][0].1.curve {
        Curve::Spline(spline) => (spline.degree, spline.knots.clone()),
        other => panic!("{other:?}"),
    };
    // A bow of 4 x 1. The middle lies halfway, so x goes evenly with t on both curves, and the distance goes straight up.
    let [parabola, cubic] =
        [Curves::Font, Curves::Cubic].map(|curves| bow(p(4.0, 0.0), p(2.0, 2.0), p(0.0, 0.0), curves));
    assert_eq!(knots(&parabola), (2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]));
    assert_eq!(knots(&cubic), (3, vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0]));
    let apart = |t: f64| (at(&parabola, t)[0] - at(&cubic, t)[0]).length();
    assert!([0.0, 0.5, 1.0].iter().all(|&t| apart(t) < 1e-15), "the corners and the middle are the same");
    // With u from 0 at an end to 1 in the middle, one is 2u - u² high and the other 1.5u - 0.5u³. Between them lies
    // 0.5u(1 - u)², which is largest at u = 1/3: 2/27.
    let most = (0..=600).map(|i| apart(f64::from(i) / 600.0)).fold(0.0, f64::max);
    assert!((most - 2.0 / 27.0).abs() < 1e-12, "{most}");
    // Below one lies 4 x 2/3, below the other 4 x (0.75 - 0.125). Its centre lies at half of 4 x 17/35, as a part of that.
    assert!((parabola.size - 8.0 / 3.0).abs() < 1e-12 && (cubic.size - 2.5).abs() < 1e-12, "{}", cubic.size);
    assert!((cubic.centre - Vec3::new(2.0, 34.0 / 87.5, 0.0)).length() < 1e-12, "{:?}", cubic.centre);

    // Halves of different lengths: from (15, 9) to the middle (3, 4) it is 13, from there to (0, 0) 5.
    let cubic = bow(p(15.0, 9.0), p(-1.5, 3.5), p(0.0, 0.0), Curves::Cubic);
    assert!((knots(&cubic).1[4] - 13.0 / 18.0).abs() < 1e-15);
    assert!((at(&cubic, 13.0 / 18.0)[0] - Vec3::new(3.0, 4.0, 0.0)).length() < 1e-14);
    assert!([0.0, 1.0].iter().all(|&t| at(&cubic, t)[2].length() < 1e-12), "no curvature at the ends");

    // A text has the curves of the font unless its style says otherwise.
    let words = text("c", 0.0, Place::Box(BOX));
    let style = Style { curves: Curves::Cubic, ..Style::default() };
    let degrees = [draw(&words, &Blocks), draw_in(&words, &style, &Blocks)].map(|drawn| {
        let border = &drawn.unwrap().areas[0].borders[0];
        let splines = border.iter().filter_map(|(_, segment)| match &segment.curve {
            Curve::Spline(spline) => Some((spline.degree, spline.points.len())),
            _ => None,
        });
        splines.collect::<Vec<_>>()
    });
    assert_eq!(degrees, [vec![(2, 3)], vec![(3, 5)]]);
}

fn on(path: Vec<Segment>, above: bool, across: Align) -> Place {
    Place::Path(TextPath { path, above, across })
}

/// A line of 40 mm at a height of 5 mm.
fn level() -> Vec<Segment> {
    vec![line((0.0, 5.0), (40.0, 5.0))]
}

/// Along a path the box of every letter but the first is 0.01 mm larger on each side.
#[test]
fn letters_after_the_first_have_a_margin_along_a_path() {
    let bounds = |words: &str| {
        let (low, high) = draw(&text(words, 0.0, on(level(), true, Align::Start)), &Blocks).unwrap().bounds.unwrap();
        [low.x, low.y, high.x, high.y]
    };
    let near = |ours: [f64; 4], by_hand: [f64; 4]| {
        assert!(ours.iter().zip(by_hand).all(|(a, b)| (a - b).abs() < 1e-9), "{ours:?}, by hand {by_hand:?}");
    };
    near(bounds("l"), [1.0, 5.0, 2.0, 17.0]);
    near(bounds("lA"), [1.0, 4.99, 12.01, 17.0]);
    near(bounds("Al"), [1.0, 4.99, 12.01, 17.01]);
    near(bounds("Ap"), [1.0, 2.99, 14.51, 15.0]);
}

/// Around (0, 0), from one angle to another, in degrees.
fn arc(radius: f64, from: f64, to: f64) -> Segment {
    let curve = Curve::Circle { frame: Frame::WORLD, radius };
    Segment { curve, start: from.to_radians(), end: to.to_radians() }
}

fn line(from: (f64, f64), to: (f64, f64)) -> Segment {
    let way = Vec3::new(to.0 - from.0, to.1 - from.1, 0.0);
    let curve = Curve::Line { origin: Vec3::new(from.0, from.1, 0.0), direction: way.unit().unwrap() };
    Segment { curve, start: 0.0, end: way.length() }
}

#[test]
fn a_text_along_a_path() {
    // On a line it is an ordinary text, but pairs have no spacing of their own.
    same(&boxes(&text("Al", 0.0, on(level(), true, Align::Start))), &[[1.0, 5.0, 9.0, 15.0], [11.0, 5.0, 12.0, 17.0]]);
    // In the middle by the widths, 13 of 40, not by what is drawn.
    same(&boxes(&text("l", 0.0, on(level(), true, Align::Middle))), &[[19.5, 5.0, 20.5, 17.0]]);
    same(&boxes(&text("lA", 50.0, on(level(), true, Align::End))), &[[25.0, 5.0, 26.0, 17.0], [31.0, 5.0, 39.0, 15.0]]);
    // A letter that reaches out of its width gets as much more: the _ takes 6.3 instead of 6, from its origin on. In a
    // box it does not.
    let under = |from: f64| [from, 2.0, from + 6.3, 3.0];
    let on_line = [[1.0, 5.0, 2.0, 17.0], under(2.8), [10.3, 5.0, 11.3, 17.0]];
    same(&boxes(&text("l_l", 0.0, on(level(), true, Align::Start))), &on_line);
    same(&boxes(&text("_", 0.0, on(level(), true, Align::Middle))), &[under(16.65)]);
    let boxed = [[11.0, 50.0, 12.0, 62.0], [12.8, 47.0, 19.1, 48.0], [20.0, 50.0, 21.0, 62.0]];
    same(&boxes(&text("l_l", 0.0, Place::Box(BOX))), &boxed);
    // Below it the A hangs from the line.
    same(&boxes(&text("A", 0.0, on(level(), false, Align::Start))), &[[1.0, -5.0, 9.0, 5.0]]);
    // The other way: from the right to the left, upside down.
    let back = vec![line((40.0, 5.0), (0.0, 5.0))];
    same(&boxes(&text("A", 0.0, on(back, true, Align::Start))), &[[31.0, -5.0, 39.0, 5.0]]);

    // Around a corner: the first A ends at the corner, the l stands on the second line.
    let corner = vec![line((0.0, 0.0), (10.0, 0.0)), line((10.0, 0.0), (10.0, 20.0))];
    same(&boxes(&text("Al", 0.0, on(corner, true, Align::Start))), &[[1.0, 0.0, 9.0, 10.0], [-2.0, 1.0, 10.0, 2.0]]);

    // Half a circle with a radius of 60 / pi is 60 long. The middles of l, A and p lie 9, -2 and -9.5 before its middle:
    // the text is 3 + 10 + 5 = 18 long, so they are 1.5, 8 and 15.5 behind its start at 21. 60 are 180 degrees.
    let radius = 60.0 / PI;
    let check = |place: Place, turns: [f64; 3], outwards: f64| {
        let found = spots(&text("lAp", 0.0, place), &Blocks).unwrap();
        for ((glyph, spot), (turn, half)) in found.into_iter().zip(turns.into_iter().zip([1.5, 5.0, 2.5])) {
            let (sin, cos) = f64::to_radians(turn).sin_cos();
            // Outwards from the centre, and the way in which the text runs at a right angle to it.
            let out = p(cos, sin);
            let way = p(sin, -cos) * outwards;
            let near = |a: Vec2, b: Vec2| assert!((a - b).length() < 1e-9, "{glyph}: {a:?}, by hand {b:?}");
            near(spot.origin, out * radius - way * half);
            near(spot.right * 100.0, way);
            near(spot.up * 100.0, out * outwards);
        }
    };
    // Clockwise over the top: heads outwards.
    check(on(vec![arc(radius, 180.0, 0.0)], true, Align::Middle), [112.5, 93.0, 70.5], 1.0);
    // Counter-clockwise through the bottom: heads inwards.
    check(on(vec![arc(radius, 180.0, 360.0)], true, Align::Middle), [247.5, 267.0, 289.5], -1.0);
    // The same arc in two parts, from its start.
    let halves = vec![arc(radius, 180.0, 160.0), arc(radius, 160.0, 0.0)];
    check(on(halves, true, Align::Start), [175.5, 156.0, 133.5], 1.0);
}

#[test]
fn what_cannot_be_drawn_is_an_error() {
    let fault = |text: &Text| {
        let error = draw(text, &Blocks).unwrap_err();
        (error.fault, error.text)
    };
    let on = |path: Vec<Segment>| Place::Path(TextPath { path, above: true, across: Align::Start });
    let refused = |words: &str| (Fault::Refused, words.to_string());
    assert_eq!(fault(&text("A?", 0.0, Place::Box(BOX))), refused("the font has no letter for '?'"));
    assert_eq!(fault(&text("A\tA", 0.0, Place::Box(BOX))), refused("the font has no letter for '\\t'"));
    let flat = Text { height: 0.0, ..text("A", 0.0, Place::Box(BOX)) };
    assert_eq!(fault(&flat), refused("a text cannot have the height 0 mm and the spacing 0 %"));
    assert_eq!(fault(&text("A", 0.0, on(vec![]))), refused("the path of the text is empty"));
    let gap = vec![line((0.0, 0.0), (10.0, 0.0)), line((10.0, 1.0), (30.0, 1.0))];
    assert_eq!(fault(&text("A", 0.0, on(gap))), refused("the path of the text has a gap"));
    // What Fusion does here is not known, so nothing is drawn.
    let word = "the word \"AAAAAAAAAAA\" is wider than its box, and where Fusion breaks it is not known yet";
    assert_eq!(fault(&text("A AAAAAAAAAAA A", 0.0, Place::Box(BOX))), (Fault::Missing, word.to_string()));
    assert_eq!(fault(&text("AA", 0.0, on(vec![line((0.0, 0.0), (19.0, 0.0))]))).0, Fault::Missing);

    // Nothing to draw is no error.
    for words in ["", " ", "\n \n", &" ".repeat(99)] {
        let drawn = draw(&text(words, 0.0, Place::Box(BOX)), &Blocks).unwrap();
        assert_eq!((drawn.areas.len(), drawn.bounds), (0, None));
    }
}
