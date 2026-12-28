// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Texts in a style of their own: bold, leaning, underlined, fitted to a path, from a point, from right to left. All
//! numbers are worked out by hand.

use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Fault, Result, Vec2, Vec3};
use sketch::letters::bidi::Base;
use sketch::letters::{
    Align, Band, Contour, Fit, Flow, Font, Lettering, Level, Measures, Outline, Piece, Place, Setting, Shaping, Side,
    Size, Style, Text, TextAlong, TextBox, TextPath, TextPoint, Words, draw, draw_in, spots_in,
};
use std::f64::consts::PI;
use std::sync::Arc;

fn p(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

/// A font of rectangles, as wide as the numbers say, on an em of 1000 units: A from 100 to 900 and 1000 up, wide 1000. l
/// from 100 to 200 and 1200 up, wide 300. p from 50 to 450 and from -200 to 600, wide 500. A space, wide 400. The Hebrew
/// alef and bet are blocks from 0 to 200 and 0 to 400, 500 up, wide 250 and 450. O is a ring from 0 to 800 with a hole
/// from 100 to 700, o one with a hole from 380 to 420, both 800 wide. ( and ) reach from 0 to 100 and from 100 to 200,
/// wide 200. D is a bow: a parabola from (0, 1000) over (600, 500) to (0, 0), wide 400.
struct Blocks {
    bands: bool,
}

const SIGNS: &str = "Alp אבOo()D";

impl Font for Blocks {
    fn glyph(&self, character: char) -> Option<u16> {
        SIGNS.chars().zip(1..).find(|&(c, _)| c == character).map(|(_, glyph)| glyph)
    }

    fn advance(&self, glyph: u16) -> Result<f64> {
        let widths = [1000.0, 300.0, 500.0, 400.0, 250.0, 450.0, 800.0, 800.0, 200.0, 200.0, 400.0];
        widths.get(usize::from(glyph) - 1).copied().ok_or(Error::refused("no such letter"))
    }

    fn kerning(&self, _: u16, _: u16) -> f64 {
        0.0
    }

    fn outline(&self, glyph: u16) -> Result<Outline> {
        let block = |x0: f64, y0: f64, x1: f64, y1: f64| Contour {
            start: p(x0, y0),
            pieces: [p(x0, y1), p(x1, y1), p(x1, y0), p(x0, y0)].map(Piece::Line).to_vec(),
        };
        let contours = match glyph {
            1 => vec![block(100.0, 0.0, 900.0, 1000.0)],
            2 => vec![block(100.0, 0.0, 200.0, 1200.0)],
            3 => vec![block(50.0, -200.0, 450.0, 600.0)],
            5 => vec![block(0.0, 0.0, 200.0, 500.0)],
            6 => vec![block(0.0, 0.0, 400.0, 500.0)],
            7 => vec![block(0.0, 0.0, 800.0, 800.0), block(100.0, 100.0, 700.0, 700.0).reversed()],
            8 => vec![block(0.0, 0.0, 800.0, 800.0), block(380.0, 380.0, 420.0, 420.0).reversed()],
            9 => vec![block(0.0, 0.0, 100.0, 1000.0)],
            10 => vec![block(100.0, 0.0, 200.0, 1000.0)],
            11 => vec![Contour {
                start: p(0.0, 1000.0),
                pieces: vec![Piece::Quadratic(p(600.0, 500.0), p(0.0, 0.0)), Piece::Line(p(0.0, 1000.0))],
            }],
            _ => Vec::new(),
        };
        Ok(Outline { contours })
    }

    fn measures(&self) -> Measures {
        Measures { ascent: 1300.0, descent: 300.0, line_gap: 100.0, average_width: 600.0 }
    }

    fn bands(&self) -> [Option<Band>; 2] {
        if self.bands { [Some(Band { middle: -150.0, thickness: 100.0 }), None] } else { [None; 2] }
    }
}

const FONT: Blocks = Blocks { bands: true };

/// A text whose A is 10 mm high, so 100 units are 1 mm.
fn text(words: &str, place: Place) -> Text {
    Text { text: words.to_string(), height: 10.0, spacing: 0.0, place }
}

const POINT: TextPoint = TextPoint {
    at: Vec2 { x: 0.0, y: 0.0 },
    across: Side::Left,
    down: Level::Baseline,
    mirrored: false,
    upside_down: false,
    angle: 0.0,
};

fn by_font(flow: Flow) -> Style {
    Style { setting: Setting::Font { shaping: Shaping::default(), flow }, ..Style::default() }
}

fn drawn(words: &str, place: Place, style: &Style) -> Lettering {
    draw_in(&text(words, place), style, &FONT).unwrap()
}

/// The corners of the box around each area.
fn boxes(drawn: &Lettering) -> Vec<[f64; 4]> {
    let mut out = Vec::new();
    for area in &drawn.areas {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for (_, side) in &area.borders[0] {
            let (low, high) = side.bounds();
            b = [b[0].min(low.x), b[1].min(low.y), b[2].max(high.x), b[3].max(high.y)];
        }
        out.push(b);
    }
    out
}

fn same(ours: &Lettering, by_hand: &[[f64; 4]]) {
    let ours = boxes(ours);
    assert_eq!(ours.len(), by_hand.len(), "{ours:?}");
    for (a, b) in ours.iter().flatten().zip(by_hand.iter().flatten()) {
        assert!((a - b).abs() < 1e-9, "\n{ours:?}, by hand\n{by_hand:?}");
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * (1.0 + b.abs()), "{a}, by hand {b}");
}

fn line(from: (f64, f64), to: (f64, f64)) -> Segment {
    let way = Vec3::new(to.0 - from.0, to.1 - from.1, 0.0);
    let curve = Curve::Line { origin: Vec3::new(from.0, from.1, 0.0), direction: way.unit().unwrap() };
    Segment { curve, start: 0.0, end: way.length() }
}

fn along(path: Vec<Segment>, across: Align, fit: Fit) -> TextAlong {
    TextAlong { on: TextPath { path, above: true, across }, fit, mirrored: false, upside_down: false }
}

fn missing(text: &Text, style: &Style) -> (Fault, String) {
    let error = draw_in(text, style, &FONT).unwrap_err();
    (error.fault, error.text)
}

#[test]
fn bold_letters_are_the_sum_with_a_square() {
    let style = Style { bold: 0.04, ..Style::default() };
    // 40 units more to the right, 20 up and 20 down. The width grows by 40 too.
    let found = drawn("Al", Place::Point(POINT), &style);
    same(&found, &[[1.0, -0.2, 9.4, 10.2], [11.4, -0.2, 12.8, 12.2]]);
    // The hole of the O loses as much as the ring gains.
    let ring = drawn("O", Place::Point(POINT), &style);
    assert_eq!(ring.areas[0].borders.len(), 2);
    near(ring.areas[0].size, 8.4 * 8.4 - 5.6 * 5.6);
    // The hole of the o is just as large as the square, so nothing of it stays.
    let full = drawn("o", Place::Point(POINT), &style);
    assert_eq!(full.areas[0].borders.len(), 1);
    near(full.areas[0].size, 8.4 * 8.4);
    // A convex area K grows by b times its height, b times its width and b² (Steiner). The parabola covers 2/3 of its
    // box of 3 by 10 mm.
    let bow = drawn("D", Place::Point(POINT), &style);
    near(bow.areas[0].size, 20.0 + 0.4 * 10.0 + 0.4 * 3.0 + 0.16);
    // And its curves are those of the font, cut where they are highest or farthest out.
    assert!(bow.areas[0].borders[0].iter().all(|(_, side)| match &side.curve {
        Curve::Spline(spline) => spline.points.len() == 3,
        Curve::Line { .. } => true,
        _ => false,
    }));
}

#[test]
fn letters_lean_and_get_narrow() {
    let style = Style { slant: 0.25f64.atan(), width: 0.5, ..Style::default() };
    // Half as wide; the top of the l, 12 mm up, goes 12 / 4 / 2 to the right.
    same(&drawn("lA", Place::Point(POINT), &style), &[[0.5, 0.0, 2.5, 12.0], [2.0, 0.0, 7.25, 10.0]]);
    near(drawn("A", Place::Point(POINT), &style).areas[0].size, 40.0);
}

#[test]
fn lines_run_under_and_through() {
    let place = TextBox {
        low: p(0.0, 0.0),
        high: p(100.0, 40.0),
        across: Align::Start,
        down: Align::Start,
        mirrored: false,
        upside_down: false,
        angle: 0.0,
    };
    let style = Style { underlined: true, struck: true, ..Style::default() };
    // The font says where the line under the text is: from 100 to 200 below the baseline. It doesn't say where the one
    // through it is, so that comes from 225 to 275 above. Both are as long as the widths, spaces too.
    let found = drawn("l p", Place::Box(place), &style);
    let letters = [[1.0, 30.0, 2.0, 42.0], [7.5, 28.0, 11.5, 36.0]];
    same(&found, &[letters[0], letters[1], [0.0, 28.0, 12.0, 29.0], [0.0, 32.25, 12.0, 32.75]]);
    let (low, high) = found.bounds.unwrap();
    assert_eq!([low.x, high.x], [0.0, 12.0]);
    // Every piece of a border has a number of its own.
    let mut numbers: Vec<u32> = found.areas.iter().flat_map(|a| a.borders.iter().flatten().map(|(n, _)| *n)).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), 16);
    // Joined: the lines and the two letters hang together. 1 x 12 + 4 x 8, two lines of
    // 12 x 1 and 12 x 0.5, less where they cross: 4 x 1 with the p, 0.5 and 2 with the line through both.
    let joined = found.joined().unwrap();
    assert_eq!(joined.len(), 1);
    near(joined.iter().map(|area| area.size).sum(), 12.0 + 32.0 + 12.0 + 6.0 - 4.0 - 0.5 - 2.0);
    // A font that says nothing gets the line under it from 75 to 125 below.
    let plain = draw_in(&text("A", Place::Point(POINT)), &Style { struck: false, ..style }, &Blocks { bands: false });
    same(&plain.unwrap(), &[[1.0, 0.0, 9.0, 10.0], [0.0, -1.25, 10.0, -0.75]]);
}

#[test]
fn a_text_beside_a_point() {
    let at = |words: &str, across, down| {
        drawn(words, Place::Point(TextPoint { across, down, ..POINT }), &by_font(Flow::LeftToRight))
    };
    // l is 3 wide and drawn from 1 to 2, up to 12.
    let up = |x: f64, y: f64| [[x, y, x + 1.0, y + 12.0]];
    same(&at("l", Side::Left, Level::Baseline), &up(1.0, 0.0));
    same(&at("l", Side::Middle, Level::Top), &up(-0.5, -13.0));
    same(&at("l", Side::Right, Level::Bottom), &up(-2.0, 3.0));
    same(&at("l", Side::DrawnLeft, Level::DrawnTop), &up(0.0, -12.0));
    same(&at("l", Side::DrawnMiddle, Level::DrawnMiddle), &up(-0.5, -6.0));
    same(&at("l", Side::DrawnRight, Level::DrawnBottom), &up(-1.0, 0.0));
    same(&at("l", Side::Left, Level::Capitals), &up(1.0, -10.0));
    // Two lines are 16 apart. Ascent, 16 and descent are 32, the middle lies 3 below the first baseline.
    same(&at("l\nl", Side::Left, Level::Middle), &[up(1.0, 3.0)[0], up(1.0, -13.0)[0]]);
    same(&at("l\nl", Side::Left, Level::LastBaseline), &[up(1.0, 16.0)[0], up(1.0, 0.0)[0]]);
    // With the gap of the font, twice as far.
    let wide = Style { pitch: 2.0, gap: true, ..by_font(Flow::LeftToRight) };
    same(&drawn("l\nl", Place::Point(POINT), &wide), &[up(1.0, 0.0)[0], up(1.0, -34.0)[0]]);
    // Turned by a quarter about the point, and mirrored before.
    let turned = TextPoint { angle: PI / 2.0, at: p(5.0, 6.0), ..POINT };
    same(&drawn("l", Place::Point(turned), &Style::default()), &[[-7.0, 7.0, 5.0, 8.0]]);
    let mirrored = TextPoint { mirrored: true, upside_down: true, ..POINT };
    same(&drawn("l", Place::Point(mirrored), &Style::default()), &[[-2.0, -12.0, -1.0, 0.0]]);
    // The em of 1000 units is 10 mm high.
    let em = Style { size: Size::Em, ..Style::default() };
    same(&drawn("p", Place::Point(POINT), &em), &[[0.5, -2.0, 4.5, 6.0]]);
}

#[test]
fn a_text_gets_the_length_of_its_path() {
    // "lAp" is 3 + 10 + 5 = 18 long, and the path 30.
    let path = || vec![line((0.0, 0.0), (30.0, 0.0))];
    let fitted =
        |words: &str, fit| drawn(words, Place::Along(along(path(), Align::Start, fit)), &by_font(Flow::LeftToRight));
    // Two rooms of 6.
    same(&fitted("lAp", Fit::Spaces), &[[1.0, 0.0, 2.0, 12.0], [10.0, 0.0, 18.0, 10.0], [25.5, -2.0, 29.5, 6.0]]);
    // The letters 30 / 18 times as wide.
    let k = 30.0 / 18.0;
    let wide = [[k, 0.0, 2.0 * k, 12.0], [4.0 * k, 0.0, 12.0 * k, 10.0], [13.5 * k, -2.0, 17.5 * k, 6.0]];
    same(&fitted("lAp", Fit::Letters), &wide);
    same(&fitted("lAp", Fit::Size), &wide.map(|[a, b, c, d]| [a, b * k, c, d * k]));
    // A text of 40 on 30 runs on by 5 at both ends, and by 10 at the one that isn't held.
    let long = |across| drawn("AAAA", Place::Along(along(path(), across, Fit::RunOn)), &by_font(Flow::LeftToRight));
    same(&long(Align::Middle), &[-5.0, 5.0, 15.0, 25.0].map(|x| [x + 1.0, 0.0, x + 9.0, 10.0]));
    same(&long(Align::End), &[-10.0, 0.0, 10.0, 20.0].map(|x| [x + 1.0, 0.0, x + 9.0, 10.0]));
    // Pressed together: rooms of -10 / 3.
    same(&fitted("AAAA", Fit::Spaces), &[0.0, 20.0 / 3.0, 40.0 / 3.0, 20.0].map(|x| [x + 1.0, 0.0, x + 9.0, 10.0]));
    // A circle of 60: three rooms of 14, the last one between the p and the l. The middles are at 1.5, 22 and 43.5.
    let radius = 60.0 / 2.0 / PI;
    let ring = vec![Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start: 0.0, end: -2.0 * PI }];
    let around = text("lAp", Place::Along(along(ring, Align::Start, Fit::Spaces)));
    let found = spots_in(&around, &by_font(Flow::LeftToRight), &FONT).unwrap();
    for ((_, spot), (at, half)) in found.into_iter().zip([(1.5, 1.5), (22.0, 5.0), (43.5, 2.5)]) {
        let (sin, cos) = (-at / radius).sin_cos();
        let by_hand = p(cos, sin) * radius - p(sin, -cos) * half;
        assert!((spot.origin - by_hand).length() < 1e-9, "{:?}, by hand {by_hand:?}", spot.origin);
    }
}

#[test]
fn a_text_along_a_path_is_mirrored() {
    let make = |mirrored, upside_down, above| {
        let mut place = along(vec![line((0.0, 0.0), (30.0, 0.0))], Align::Start, Fit::Refuse);
        (place.mirrored, place.upside_down, place.on.above) = (mirrored, upside_down, above);
        drawn("lp", Place::Along(place), &Style { underlined: true, ..by_font(Flow::LeftToRight) })
    };
    // The text is 8 long. The line under it lies from 1 to 2 below.
    same(&make(false, false, true), &[[1.0, 0.0, 2.0, 12.0], [3.5, -2.0, 7.5, 6.0], [0.0, -2.0, 8.0, -1.0]]);
    same(&make(true, false, true), &[[6.0, 0.0, 7.0, 12.0], [0.5, -2.0, 4.5, 6.0], [0.0, -2.0, 8.0, -1.0]]);
    // About the middle of the A, 5 up.
    same(&make(false, true, true), &[[1.0, -2.0, 2.0, 10.0], [3.5, 4.0, 7.5, 12.0], [0.0, 11.0, 8.0, 12.0]]);
    same(&make(false, true, false), &[[1.0, -12.0, 2.0, 0.0], [3.5, -6.0, 7.5, 2.0], [0.0, 1.0, 8.0, 2.0]]);
}

/// An ellipse as a path, and a parabola as a spline.
fn curved() -> [Segment; 2] {
    let ellipse = Curve::Ellipse { frame: Frame::WORLD, major: 40.0, minor: 25.0 };
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let points = vec![v(0.0, 0.0), v(30.0, 50.0), v(70.0, 0.0)];
    let spline = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    [
        Segment { curve: ellipse, start: 3.0, end: 0.2 },
        Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 },
    ]
}

/// The length of a curve by many short chords, with their error taken off (Richardson).
fn length(segment: &Segment, to: f64) -> f64 {
    let chords = |n: u32| -> f64 {
        let at = |i: u32| segment.curve.point(segment.start + (to - segment.start) * f64::from(i) / f64::from(n));
        (0..n).map(|i| (at(i + 1) - at(i)).length()).sum()
    };
    (4.0 * chords(20000) - chords(10000)) / 3.0
}

#[test]
fn a_text_along_ellipses_and_splines() {
    for path in curved() {
        let whole = length(&path, path.end);
        for (across, start) in [(Align::Start, 0.0), (Align::Middle, (whole - 18.0) / 2.0), (Align::End, whole - 18.0)]
        {
            let words = text("lAp", Place::Path(TextPath { path: vec![path.clone()], above: true, across }));
            let found = spots_in(&words, &Style::default(), &FONT).unwrap();
            for ((_, spot), (middle, half)) in found.into_iter().zip([(1.5, 1.5), (8.0, 5.0), (15.5, 2.5)]) {
                // The middle of the letter lies on the path, as far along it as in a straight line.
                let on_path = spot.origin + spot.right * (half * 100.0);
                let flat = Vec3::new(on_path.x, on_path.y, 0.0);
                let t = path.nearest(flat);
                assert!((path.curve.point(t) - flat).length() < 1e-9);
                assert!((length(&path, t) - start - middle).abs() < 1e-7, "{} at {middle}", length(&path, t) - start);
                // It has the direction of the path there, and its size.
                let slope = path.curve.derivatives(t)[1] * (path.end - path.start);
                let slope = p(slope.x, slope.y).unit().unwrap();
                assert!((spot.right * 100.0 - slope).length() < 1e-7);
                assert!((spot.up * 100.0 - p(-slope.y, slope.x)).length() < 1e-7);
            }
        }
    }
}

#[test]
fn a_line_beside_a_curved_path() {
    // Between two distances to the left of a curve lies its length times their difference, less its whole turn times half
    // the difference of their squares. The line under the text lies 1 to 2 to the right, and the text is as long as the path.
    let style = Style { underlined: true, ..by_font(Flow::LeftToRight) };
    let tail = |path: Vec<Segment>| {
        let mut found = drawn("lAp", Place::Along(along(path, Align::Start, Fit::Letters)), &style);
        found.areas.split_off(3)
    };
    let turn = |path: &Segment| {
        let way = |t| path.curve.derivatives(t)[1] * (path.end - path.start).signum();
        let (a, b) = (way(path.start), way(path.end));
        let turned = b.y.atan2(b.x) - a.y.atan2(a.x);
        // Neither turns by more than one round, both to the right.
        if turned > 0.0 { turned - 2.0 * PI } else { turned }
    };
    for path in curved() {
        let found = tail(vec![path.clone()]);
        assert_eq!(found.len(), 1);
        let by_hand = length(&path, path.end) + turn(&path) * 1.5;
        assert!((found[0].size - by_hand).abs() < 1e-5, "{}, by hand {by_hand}", found[0].size);
    }
    // Around a corner to the left, the line outside goes on to the corner: 20 + 10 long on the path, 1 to 2 outside.
    // To the right it lies inside and is shorter by as much.
    let left = tail(vec![line((0.0, 0.0), (20.0, 0.0)), line((20.0, 0.0), (20.0, 10.0))]);
    assert_eq!(left.len(), 1);
    near(left[0].size, 30.0 + 2.0 * 1.5);
    assert_eq!(left[0].borders[0].len(), 6);
    let right = tail(vec![line((0.0, 0.0), (20.0, 0.0)), line((20.0, 0.0), (20.0, -10.0))]);
    assert_eq!(right.len(), 1);
    near(right[0].size, 30.0 - 2.0 * 1.5);
    assert_eq!(right[0].borders[0].len(), 6);
    // A small ring that turns to the right has no room for a line 2 inside of it.
    let ring = |start, end| vec![Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 1.5 }, start, end }];
    let place = Place::Along(along(ring(3.0, 0.0), Align::Start, Fit::Letters));
    assert_eq!(missing(&text("l", place), &style).0, Fault::Refused);
    assert_eq!(tail(vec![line((0.0, 0.0), (20.0, 0.0))]).len(), 1);
}

#[test]
fn letters_from_right_to_left() {
    // alef and bet are 2.5 and 4.5 wide. The first one stands on the right.
    let mixed = by_font(Flow::Mixed(Base::Auto));
    let make = |words: &str, style: &Style| drawn(words, Place::Point(POINT), style);
    same(&make("אב", &mixed), &[[0.0, 0.0, 4.0, 5.0], [4.5, 0.0, 6.5, 5.0]]);
    // In a line that runs to the right, only they turn round.
    same(&make("lאב", &mixed), &[[1.0, 0.0, 2.0, 12.0], [3.0, 0.0, 7.0, 5.0], [7.5, 0.0, 9.5, 5.0]]);
    // In one that runs to the left, the l stands behind them, on the left.
    same(&make("אבl", &mixed), &[[1.0, 0.0, 2.0, 12.0], [3.0, 0.0, 7.0, 5.0], [7.5, 0.0, 9.5, 5.0]]);
    // A bracket that opens there is drawn as the other one: ( from 0 to 1, ) from 1 to 2.
    same(&make("(א", &mixed), &[[0.0, 0.0, 2.0, 5.0], [3.5, 0.0, 4.5, 10.0]]);
    // Forced to the left, Latin letters turn round too.
    let left = by_font(Flow::RightToLeft);
    same(&make("Al", &left), &[[1.0, 0.0, 2.0, 12.0], [4.0, 0.0, 12.0, 10.0]]);
    // Fusion's way was not measured.
    assert_eq!(missing(&text("א", Place::Point(POINT)), &Style::default()).0, Fault::Missing);
    // The font has no letter for alif, but before that, joined letters cannot be moved apart.
    let apart = Text { spacing: 10.0, ..text("\u{627}", Place::Point(POINT)) };
    assert_eq!(missing(&apart, &mixed).0, Fault::Missing);
}

#[test]
fn words_that_are_too_wide_and_tabs() {
    let frame = |width: f64| TextBox {
        low: p(0.0, 0.0),
        high: p(width, 10.0),
        across: Align::Start,
        down: Align::Start,
        mirrored: false,
        upside_down: false,
        angle: 0.0,
    };
    let make = |words, broken| drawn(words, Place::Box(frame(12.0)), &Style { words: broken, ..Style::default() });
    let a = |x: f64, line: f64| [x + 1.0, -16.0 * line, x + 9.0, 10.0 - 16.0 * line];
    let l = |x: f64, line: f64| [x + 1.0, -16.0 * line, x + 2.0, 12.0 - 16.0 * line];
    same(&make("AA l", Words::RunOut), &[a(0.0, 0.0), a(10.0, 0.0), l(0.0, 1.0)]);
    // The second A has no room beside the first, nor has the l beside the second. Four l just fit.
    same(&make("AA l", Words::Break), &[a(0.0, 0.0), a(0.0, 1.0), l(0.0, 2.0)]);
    same(
        &make("lllllA", Words::Break),
        &[l(0.0, 0.0), l(3.0, 0.0), l(6.0, 0.0), l(9.0, 0.0), l(0.0, 1.0), a(0.0, 2.0)],
    );
    // Two spaces are 8 long: from 3 the tab leads to 8, from 11 to 16.
    let tabs = Style { tab: Some(2), ..Style::default() };
    let found = drawn("l\tl\tl", Place::Point(POINT), &tabs);
    same(&found, &[l(0.0, 0.0), l(8.0, 0.0), l(16.0, 0.0)]);
    let tabs = Style { tab: Some(2), ..by_font(Flow::Mixed(Base::RightToLeft)) };
    // Seen from the right: l from 0 to 3, then a stop at 8 and l up to 11.
    same(
        &drawn("l\tl", Place::Point(TextPoint { across: Side::Right, ..POINT }), &tabs),
        &[l(-11.0, 0.0), l(-3.0, 0.0)],
    );
}

#[test]
fn what_a_style_cannot_do_is_an_error() {
    let refused = |text: &Text, style: &Style| assert_eq!(missing(text, style).0, Fault::Refused);
    let one = text("A", Place::Point(POINT));
    refused(&one, &Style { bold: -0.1, ..Style::default() });
    refused(&one, &Style { slant: PI / 2.0, ..Style::default() });
    refused(&one, &Style { width: 0.0, ..Style::default() });
    refused(&one, &Style { spread: f64::NAN, ..Style::default() });
    refused(&text("A\tA", Place::Point(POINT)), &Style { tab: Some(0), ..Style::default() });
    let path = |length: f64, fit| Place::Along(along(vec![line((0.0, 0.0), (length, 0.0))], Align::Start, fit));
    // No letter may overtake the next: the middles of A and l are 6.5 apart, and the rooms would be -13 + 5.
    refused(&text("Al", path(5.0, Fit::Spaces)), &by_font(Flow::LeftToRight));
    refused(&text("A\nA", path(50.0, Fit::Refuse)), &by_font(Flow::LeftToRight));
    let down = by_font(Flow::Down);
    assert_eq!(missing(&text("A", path(50.0, Fit::Refuse)), &down).0, Fault::Missing);
    // Nothing to fit is no error.
    assert!(draw_in(&text("", path(5.0, Fit::Letters)), &by_font(Flow::LeftToRight), &FONT).unwrap().areas.is_empty());
    assert!(draw(&text("", Place::Point(POINT)), &FONT).unwrap().bounds.is_none());
}
