// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! SVG: files written by hand after the standard, with sizes that follow from formulas, and outlines that go out and back.

use crate::help::says;
use geom::Curve;
use io::svg::{Drawn, Rule, Svg, Way, read, write};
use num::{Vec2, Vec3};
use std::f64::consts::PI;

/// A drawing of 100 x 50 mm in millimetres.
fn drawn(inside: &str) -> Svg {
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"100mm\" \
         height=\"50mm\" viewBox=\"0 0 100 50\">{inside}</svg>"
    );
    read(text.as_bytes(), &Way::default()).unwrap()
}

fn size(inside: &str) -> f64 {
    drawn(inside).shapes.iter().flat_map(|shape| shape.areas().unwrap()).map(|area| area.size).sum()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{a} instead of {b}");
}

#[test]
fn areas_follow_their_formulas() {
    near(size("<rect x='10' y='5' width='30' height='20'/>"), 600.0);
    // Four quarters of an ellipse in the corners: each takes (1 - pi/4) rx ry away
    near(size("<rect width='30' height='20' rx='4' ry='3'/>"), 600.0 - (4.0 - PI) * 12.0);
    near(size("<rect width='30' height='20' rx='50'/>"), PI * 150.0);
    near(size("<circle cx='20' cy='20' r='7'/>"), PI * 49.0);
    near(size("<ellipse cx='20' cy='20' rx='7' ry='3' transform='rotate(30 20 20)'/>"), PI * 21.0);
    // A shear keeps the area; it makes an ellipse of a circle
    near(size("<circle cx='20' cy='20' r='7' transform='skewX(40)'/>"), PI * 49.0);
    near(size("<polygon points='0,0 10,0 10,10'/>"), 50.0);
    // Half a disc of radius 5, and three quarters of one with its corner in the middle
    near(size("<path d='M10 10a5 5 0 0 1 10 0z'/>"), 12.5 * PI);
    near(size("<path d='M20 20V15A5 5 0 1 1 15 20z'/>"), 18.75 * PI);
    // Radii that are too small grow until the arc is half a circle
    near(size("<path d='M10,10A1,1,0,0,1,20,10Z'/>"), 12.5 * PI);
    // Under a parabola with the corners (0,0), (5,10), (10,0): two thirds of the triangle of 50
    near(size("<path d='M0 0Q5 10 10 0'/>"), 100.0 / 3.0);
    // Under a cubic of a square of 10 mm: 60
    near(size("<path d='m0 0c0 10 10 10 10 0'/>"), 60.0);
}

#[test]
fn path_data_in_all_its_forms() {
    // The same corner in ways that the grammar allows: no spaces, signs and points that begin a number, further pairs
    for data in [
        "M10 10h10v10z",
        "m10,10 10,0 0,10z",
        "M1e1,10L20 10 20-0 20 20Z",
        "M10 10H20V20L10 10",
        "m10.0.0m0 10.0l10 0l0 10z",
    ] {
        near(size(&format!("<path d='{data}'/>")), 50.0);
    }
    // ".5.5" is two numbers, and flags need no spaces
    let svg = drawn("<path d='M.5.5a5 5 0 0110 0'/>");
    let path = &svg.shapes[0].paths[0];
    assert!((path.pieces[0].end_point() - Vec3::new(10.5, 49.5, 0.0)).length() < 1e-9);
    assert!(!path.closed);
    // Behind "z" the next outline begins at the start of the last one
    let svg = drawn("<path d='M10 10h5v5zl-5 0v-5z'/>");
    assert_eq!(svg.shapes[0].paths.len(), 2);
    assert_eq!(svg.shapes[0].paths[1].pieces[0].start_point(), Vec3::new(10.0, 40.0, 0.0));
    // The smooth commands mirror the last point that pulled: a wave of two equal arches, one up and one down
    let svg = drawn("<path d='M0 10q5 10 10 0t10 0'/><path d='M0 10c0 5 10 5 10 0s10-5 10 0'/>");
    for shape in &svg.shapes {
        let points: Vec<Vec<Vec3>> = shape.paths[0].pieces.iter().map(|piece| piece.to_spline().points).collect();
        assert_eq!(points[0][1].y - 40.0, 40.0 - points[1][1].y);
    }
    // A Bézier curve on a line is a line, and one without a size is nothing
    let svg = drawn("<path d='M0 0C1 1 2 2 3 3zM5 5c0 0 0 0 0 0'/>");
    let pieces = &svg.shapes[0].paths[0].pieces;
    assert_eq!(svg.shapes[0].paths.len(), 1);
    assert!(pieces.iter().all(|piece| matches!(piece.curve, Curve::Line { .. })));
}

#[test]
fn circles_stay_circles() {
    let svg = drawn("<g transform='translate(50 25) scale(2) rotate(33)'><circle r='5'/><ellipse rx='6' ry='3'/></g>");
    let of = |i: usize| &svg.shapes[i].paths[0].pieces[0].curve;
    let Curve::Circle { frame, radius } = of(0) else { panic!("{:?}", of(0)) };
    near(*radius, 10.0);
    assert!((frame.origin - Vec3::new(50.0, 25.0, 0.0)).length() < 1e-9);
    let Curve::Ellipse { frame, major, minor } = of(1) else { panic!("{:?}", of(1)) };
    near(*major, 12.0);
    near(*minor, 6.0);
    // 33 degrees clockwise in a file are 33 clockwise seen from above
    let angle = frame.x.y.atan2(frame.x.x).to_degrees().rem_euclid(180.0);
    near(angle, 147.0);
    // A circle that is drawn out along x
    let svg = drawn("<circle r='5' cx='10' cy='10' transform='scale(2 1)'/>");
    let Curve::Ellipse { major, minor, .. } = &svg.shapes[0].paths[0].pieces[0].curve else { panic!() };
    near(*major, 10.0);
    near(*minor, 5.0);
}

#[test]
fn rules_of_filling() {
    // Two squares of 10 mm in each other, the inner one of 4 mm, both drawn the same way round
    let two = |more: &str| size(&format!("<path {more} d='M0 0h10v10h-10zM3 3h4v4h-4z'/>"));
    near(two(""), 100.0);
    near(two("fill-rule='evenodd'"), 84.0);
    near(two("style='fill-rule: evenodd'"), 84.0);
    near(size("<path d='M0 0h10v10h-10zM3 3v4h4v-4z'/>"), 84.0);
    // A star with five points that crosses itself: the five-sided middle is painted by one rule only. With the radius
    // 10 the whole star has 10 R² sin 36° / (φ² (1 + ...)): both from the corners by the formula of a polygon
    let corner = |i: usize| {
        let angle = 2.0 * PI * (2 * i) as f64 / 5.0;
        (20.0 + 10.0 * angle.sin(), 20.0 - 10.0 * angle.cos())
    };
    let points: Vec<String> = (0..5).map(corner).map(|(x, y)| format!("{x},{y}")).collect();
    let star = |rule: &str| size(&format!("<polygon fill-rule='{rule}' points='{}'/>", points.join(" ")));
    // The corners inside lie at the radius R sin 18° / sin 54°
    let inner = 10.0 * (PI / 10.0).sin() / (3.0 * PI / 10.0).sin();
    let whole = 5.0 * 10.0 * inner * (PI / 5.0).sin();
    let middle = 2.5 * inner * inner * (2.0 * PI / 5.0).sin();
    near(star("nonzero"), whole);
    near(star("evenodd"), whole - middle);
    assert!(drawn("<path fill='none' d='M0 0h10v10z'/>").shapes[0].fill.is_none());
}

#[test]
fn units_and_pages() {
    let read = |head: &str, way: &Way| {
        let text = format!("<svg {head}><rect id='a' x='10' y='10' width='20' height='10'/></svg>");
        read(text.as_bytes(), way).unwrap()
    };
    let corner = |svg: &Svg| {
        let points = svg.shapes[0].paths[0].pieces.iter().map(|piece| piece.start_point());
        points.fold([f64::INFINITY; 2], |[x, y], p| [x.min(p.x), y.min(p.y)])
    };
    let way = Way::default();
    let is = |svg: &Svg, x: f64, y: f64, area: f64| {
        let [a, b] = corner(svg);
        assert!((a - x).abs() < 1e-9 && (b - y).abs() < 1e-9, "{a} {b}");
        near(svg.shapes[0].areas().unwrap()[0].size, area);
    };
    // 96 dots make an inch; the rectangle ends 20 dots below the top of a page of 100
    let dot = 25.4 / 96.0;
    is(&read("width='200' height='100'", &way), 10.0 * dot, 80.0 * dot, 200.0 * dot * dot);
    is(&read("viewBox='0 0 200 100'", &way), 10.0 * dot, 80.0 * dot, 200.0 * dot * dot);
    is(&read("viewBox='0 0 200 100'", &Way { dpi: 25.4, ..Way::default() }), 10.0, 80.0, 200.0);
    is(&read("", &way), 10.0 * dot, -20.0 * dot, 200.0 * dot * dot);
    // 2 inches for 200 units
    is(&read("width='2in' height='1in' viewBox='0 0 200 100'", &way), 2.54, 20.32, 200.0 * 0.254 * 0.254);
    // A page that is too high: the drawing lies in its middle, 50 mm lower than the top, or right at the top
    let tall = "width='20cm' height='200mm' viewBox='0 0 200 100'";
    is(&read(tall, &way), 10.0, 130.0, 200.0);
    is(&read(&format!("{tall} preserveAspectRatio='xMinYMin'"), &way), 10.0, 180.0, 200.0);
    is(&read(&format!("{tall} preserveAspectRatio='none'"), &way), 10.0, 160.0, 400.0);
    let centred = Way { centre: true, ..Way::default() };
    is(&read("width='200mm' height='100mm' viewBox='0 0 200 100'", &centred), -90.0, 30.0, 200.0);
    // Mirrored, and twice as large
    let place = [Vec2::new(-2.0, 0.0), Vec2::new(0.0, 2.0), Vec2::new(5.0, 0.0)];
    let other = Way { place, ..Way::default() };
    is(&read("width='200mm' height='100mm' viewBox='0 0 200 100'", &other), -55.0, 160.0, 800.0);
}

#[test]
fn groups_uses_and_styles() {
    let inside = "<style>.cut, #x { fill: none; stroke: #f00 } /* a note */ rect { fill: blue }</style>
      <defs><rect id='tile' width='4' height='2'/><symbol id='sign' viewBox='0 0 10 10'><circle cx='5' cy='5' r='5'/></symbol></defs>
      <g label='outer' transform='translate(10,10)' stroke-width='0.5' opacity='0.5'>
        <use xlink:href='#tile' x='1'/><use href='#tile' transform='scale(3)' class='cut'/>
        <use href='#sign' width='20' height='20'/>
      </g>
      <path id='x' d='M0 0h1'/><g display='none'><rect width='9' height='9'/></g><rect visibility='hidden' width='9' height='9'/>
      <text>word</text><image/>";
    let svg = drawn(inside);
    assert_eq!(svg.shapes.len(), 4);
    let half = Some([0, 0, 255, 128]);
    assert_eq!(
        (svg.shapes[0].fill, svg.shapes[0].layer.as_str(), svg.shapes[0].name.as_str()),
        (half, "outer", "tile")
    );
    assert_eq!(svg.shapes[0].paths[0].pieces[0].start_point(), Vec3::new(11.0, 40.0, 0.0));
    // The rule for the element itself beats what comes from the one that uses it; the line has no rule of its own
    assert_eq!((svg.shapes[1].fill, svg.shapes[1].stroke), (half, Some([255, 0, 0, 128])));
    near(svg.shapes[1].width, 1.5);
    near(svg.shapes[2].areas().unwrap()[0].size, 100.0 * PI);
    assert_eq!((svg.shapes[3].fill, svg.shapes[3].stroke), (None, Some([255, 0, 0, 255])));
    assert_eq!(svg.left_out.len(), 2);
    let only = Way { only: Some("sign".into()), ..Way::default() };
    let text = |inside: &str| format!("<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='x'>{inside}</svg>");
    says(read(text(inside).as_bytes(), &only), "no element and no layer \"sign\"");
    let only = Way { only: Some("outer".into()), ..Way::default() };
    assert_eq!(read(text(inside).as_bytes(), &only).unwrap().shapes.len(), 3);
}

#[test]
fn sketches_have_curves_of_their_kind() {
    let svg = drawn("<path d='M10 10h20a5 5 0 0 1 0 10h-20z'/><circle cx='15' cy='15' r='2'/>");
    let drawing = svg.drawing();
    let areas = sketch::areas(&drawing).unwrap();
    // The plate with its round end, and the disc in its hole
    assert_eq!(areas.len(), 2);
    let whole: f64 = areas.iter().map(|area| area.size).sum();
    near(whole, 200.0 + 12.5 * PI);
    let kind = |i: usize| format!("{:?}", drawing.curves[i].kind);
    assert!(kind(0).starts_with("Line") && kind(1).starts_with("Arc") && kind(4).starts_with("Circle"));
    assert_eq!(sketch::paths(&drawing, &[0, 1, 2, 3]).unwrap().len(), 1);
}

#[test]
fn outlines_come_back() {
    let inside = "<path fill='#102030' fill-rule='evenodd' d='M10 10h20a5 7 20 0 1 0 10q-10 5 -20 0zM20 13a1 1 0 1 0 2 0 1 1 0 1 0 -2 0z'/>
        <g id='lines'><path fill='none' stroke='red' stroke-width='0.7' d='M1 1C5 9 9 9 12 1L14 3'/><circle cx='60' cy='20' r='12.5'/></g>";
    let svg = Svg { name: "a <b>".into(), ..drawn(inside) };
    let bytes = write(&svg).unwrap();
    let back = read(&bytes, &Way::default()).unwrap();
    assert_eq!((back.name.as_str(), back.size, back.shapes.len()), ("a <b>", svg.size, 3));
    for (a, b) in svg.shapes.iter().zip(&back.shapes) {
        assert_eq!((a.fill, a.stroke, a.rule, &a.layer), (b.fill, b.stroke, b.rule, &b.layer));
        for (a, b) in a.paths.iter().zip(&b.paths) {
            assert_eq!(a.closed, b.closed);
            for piece in &a.pieces {
                // Every point of the first drawing lies on the second one
                for i in 0..=8 {
                    let p = piece.curve.point(piece.start + (piece.end - piece.start) * f64::from(i) / 8.0);
                    let away = |other: &geom::Segment| (other.curve.point(other.nearest(p)) - p).length();
                    let nearest = b.pieces.iter().map(away).fold(f64::INFINITY, f64::min);
                    assert!(nearest < 1e-7, "{nearest}");
                }
            }
        }
    }
    // A page as large as what is on it: a disc with a line of 1 mm around it
    let mut disc = Svg { shapes: vec![svg.shapes[2].clone()], ..Svg::default() };
    (disc.shapes[0].stroke, disc.shapes[0].width) = (Some([0, 0, 0, 255]), 1.0);
    let size = read(&write(&disc).unwrap(), &Way::default()).unwrap().size.unwrap();
    assert!((size - Vec2::new(26.0, 26.0)).length() < 1e-6, "{size:?}");
    let areas = svg.shapes[0].areas().unwrap();
    let plate = Svg { shapes: vec![Drawn::of("plate", &areas)], ..Svg::default() };
    let back = read(&write(&plate).unwrap(), &Way::default()).unwrap();
    assert_eq!(back.shapes[0].rule, Rule::EvenOdd);
    near(back.shapes[0].areas().unwrap()[0].size, areas[0].size);
    says(write(&Svg::default()), "there is nothing to write");
}

#[test]
fn broken_files_say_where() {
    let read = |text: &str| read(text.as_bytes(), &Way::default());
    let inside = |inside: &str| read(&format!("<svg xmlns='http://www.w3.org/2000/svg'>\n{inside}</svg>"));
    says(read(""), "it is empty");
    says(read("<html/>"), "<html> stands where <svg> should be");
    says(read("<svg><g>\n</svg>"), "line 2: </svg> stands where </g> should be");
    says(read("<svg viewBox='0 0 0 5'/>"), "viewBox has not four numbers, or no size");
    says(read("<svg width='5parsec'/>"), "\"5parsec\" is no length");
    says(inside("<path d='h5'/>"), "line 2: letter 1 of a path: it does not begin with \"M\"");
    says(inside("<path d='M5 5h'/>"), "letter 6 of a path: a number is missing");
    says(inside("<path d='M5 5 6'/>"), "a number is missing");
    says(inside("<path d='M5 5a1 1 0 2 1 5 5'/>"), "a number is missing or wrong");
    says(inside("<path d='M5 5y4'/>"), "letter 5 of a path: there is no such command");
    says(inside("<path d='M5 5 , , 4'/>"), "a command should stand here");
    says(inside("<polygon points='1 2 3'/>"), "of a list of points: a number is missing");
    says(inside("<polygon points='1 2 x'/>"), "of a list of points: a number should stand here");
    says(inside("<rect transform='turn(3)' width='1' height='1'/>"), "the transform \"turn(3)\" is not known");
    says(inside("<use href='#none'/>"), "it uses \"#none\", which is not in the file");
    says(inside("<g id='a'><use href='#a'/></g>"), "too often or in circles");
    says(inside("<path d='M0 0L1e300 5'/>"), "farther away than ten kilometres");
    // Each group uses the one before it ten times: 10^12 shapes
    let many: String =
        (1..13).map(|i| format!("<g id='g{i}'>{}</g>", format!("<use href='#g{}'/>", i - 1).repeat(10))).collect();
    says(inside(&format!("<rect id='g0' width='1' height='1'/>{many}")), "too often or in circles");
    let mut way = Way { dpi: 0.0, ..Way::default() };
    says(io::svg::read(b"<svg/>", &way), "make nothing of the drawing");
    way = Way { place: [Vec2::ZERO; 3], ..Way::default() };
    says(io::svg::read(b"<svg/>", &way), "make nothing of the drawing");
}
