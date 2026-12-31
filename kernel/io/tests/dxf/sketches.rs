// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From a file to a sketch and its areas, and back.

use super::*;
use std::f64::consts::PI;

fn sketch(document: &Document) -> Sketch {
    document.sketch(&Choice::default()).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a}, and not {b}");
}

/// Outlines in outlines are holes and islands in turn.
#[test]
fn an_odd_number_of_outlines_is_filled() {
    let mut entities = outline_of(&[[-30.0, -30.0], [30.0, -30.0], [30.0, 30.0], [-30.0, 30.0]]);
    entities.extend([20.0, 10.0, 5.0].map(|radius| on("0", Shape::Curve(circle(at(0.0, 0.0), radius)))));
    let sketch = sketch(&drawing(entities));
    let areas = sketch.filled().unwrap();
    assert_eq!((areas.len(), sketch.loose.len()), (2, 0));
    close(size(&sketch), 3600.0 - 400.0 * PI + 100.0 * PI - 25.0 * PI);
}

/// Ends that are not quite one point: within the gap they become one, beyond it the outline stays open.
#[test]
fn gaps() {
    for (gap, joined) in [(0.0009, true), (0.0011, false)] {
        let mut entities = outline_of(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]]);
        entities[1] = on("0", Shape::Curve(line(at(20.0 + gap, 0.0), at(20.0, 10.0))));
        let document = drawing(entities);
        let found = sketch(&document);
        assert_eq!(found.loose.len(), if joined { 0 } else { 2 }, "{gap}");
        assert_eq!(found.filled().unwrap().len(), usize::from(joined));
        let wide = document.sketch(&Choice { gap: 0.01, ..Choice::default() }).unwrap();
        assert!((size(&wide) - 200.0).abs() < 0.02 && wide.loose.is_empty());
        let none = document.sketch(&Choice { gap: 0.0, ..Choice::default() }).unwrap();
        assert_eq!(none.loose.len(), 2);
    }
    // Arcs with a gap stay round, and their ends meet
    let half = |shift: f64, from: f64| on("0", Shape::Curve(arc(at(shift, 0.0), 10.0, from, from + 180.0)));
    let found = sketch(&drawing(vec![half(0.0, 0.0), half(0.0005, 180.0)]));
    assert!(found.loose.is_empty());
    for number in 0..2 {
        let piece = found.drawing.segment(number).unwrap();
        assert!(matches!(piece.curve, Curve::Circle { .. }));
    }
    let ends: Vec<Vec3> = (0..2)
        .flat_map(|i| {
            let s = found.drawing.segment(i).unwrap();
            [s.start_point(), s.end_point()]
        })
        .collect();
    assert!((ends[1] - ends[2]).length() < 1e-9 && (ends[3] - ends[0]).length() < 1e-9);
    assert!((size(&found) - 100.0 * PI).abs() < 0.02);
}

/// Curves that were drawn twice, also the other way around, come once.
#[test]
fn drawn_twice() {
    let mut entities = outline_of(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]]);
    entities.push(on("0", Shape::Curve(line(at(20.0, 0.0), at(0.0, 0.0)))));
    entities.push(on("0", Shape::Curve(circle(at(5.0, 5.0), 2.0))));
    entities.push(on("0", Shape::Curve(circle(at(5.0, 5.0), 2.0))));
    let found = sketch(&drawing(entities));
    assert_eq!((found.twice, found.drawing.curves.len()), (2, 5));
    close(size(&found), 200.0 - 4.0 * PI);
}

/// A loose line hangs on a closed outline and does not disturb it; three curves at one point do.
#[test]
fn loose_and_branching() {
    let square = outline_of(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]]);
    let mut entities = square.clone();
    entities.push(on("0", Shape::Curve(line(at(20.0, 10.0), at(30.0, 20.0)))));
    let found = sketch(&drawing(entities.clone()));
    assert_eq!(found.loose, [at(30.0, 20.0)]);
    close(size(&found), 200.0);
    entities[4] = on("0", Shape::Curve(line(at(0.0, 0.0), at(20.0, 10.0))));
    let refused = sketch(&drawing(entities)).filled().unwrap_err().to_string();
    assert!(refused.contains("more than two curves meet"), "{refused}");
}

#[test]
fn a_choice_of_layers_and_place() {
    let mut document = drawing(vec![
        on("PLATE", Shape::Curve(circle(at(100.0, 50.0), 10.0))),
        on("Hole", Shape::Curve(circle(at(100.0, 50.0), 4.0))),
        on("OFF", Shape::Curve(circle(at(100.0, 50.0), 2.0))),
        Entity { shown: false, ..on("PLATE", Shape::Curve(circle(at(100.0, 50.0), 1.0))) },
        on("PLATE", Shape::Text(Text::new(Frame::WORLD, "no curve", 5.0))),
        on("PLATE", Shape::Point(at(110.0, 60.0))),
    ]);
    document.layers.push(LayerStyle { shown: false, ..LayerStyle::new("OFF") });
    close(size(&sketch(&document)), 84.0 * PI);
    let choice = Choice { layers: Some(&["plate"]), origin: Vec2::new(100.0, 50.0), scale: 0.5, ..Choice::default() };
    let found = document.sketch(&choice).unwrap();
    close(size(&found), 25.0 * PI);
    assert_eq!(found.layers, ["PLATE"]);
    let area = &found.filled().unwrap()[0];
    near(area.centre, at(0.0, 0.0), 1e-9);
    assert!(found.drawing.points.contains(&at(5.0, 5.0)));
    // With what is hidden: rings of 10, 4, 2 and 1
    let all = document.sketch(&Choice { hidden: true, ..Choice::default() }).unwrap();
    close(size(&all), (100.0 - 16.0 + 4.0 - 1.0) * PI);
    let wrong = [
        Choice { layers: Some(&["PLATTE"]), ..Choice::default() },
        Choice { scale: 0.0, ..Choice::default() },
        Choice { scale: f64::NAN, ..Choice::default() },
        Choice { gap: -1.0, ..Choice::default() },
        Choice { origin: Vec2::new(f64::INFINITY, 0.0), ..Choice::default() },
    ];
    for choice in wrong {
        assert!(document.sketch(&choice).is_err(), "{choice:?}");
    }
}

/// Curves above the plane are laid into it, and one that climbs is refused.
#[test]
fn heights() {
    let high = Frame { origin: Vec3::new(0.0, 0.0, 7.0), ..Frame::WORLD };
    let round = Segment { curve: Curve::Circle { frame: high, radius: 3.0 }, start: 0.0, end: TAU };
    let below = Frame { origin: at(20.0, 0.0), x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z };
    let other = Segment { curve: Curve::Circle { frame: below, radius: 1.0 }, start: 0.0, end: TAU };
    let mut document = drawing(vec![on("0", Shape::Curve(round)), on("0", Shape::Curve(other))]);
    close(size(&sketch(&document)), 10.0 * PI);
    document.entities.push(on("0", Shape::Curve(line(at(0.0, 0.0), Vec3::new(1.0, 0.0, 1.0)))));
    let refused = document.sketch(&Choice::default()).unwrap_err().to_string();
    assert!(refused.contains("does not run level"), "{refused}");
}

/// A sketch of our own becomes a file and comes back as the same sketch.
#[test]
fn a_sketch_there_and_back() {
    let control = [at(0.0, 0.0), at(5.0, 9.0), at(12.0, -4.0), at(20.0, 0.0)];
    let curves = [
        line(at(0.0, 0.0), at(0.0, -10.0)),
        arc(at(10.0, -10.0), 10.0, 180.0, 360.0),
        line(at(20.0, -10.0), at(20.0, 0.0)),
        spline(3, &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], &control, &[]),
        circle(at(10.0, -10.0), 3.0),
    ];
    let first = sketch(&drawing(curves.iter().map(|piece| on("0", Shape::Curve(piece.clone()))).collect()));
    // Under the curve: a quarter of the length times the sum of the heights, for even x; here by Green's rule on the curve
    let whole = size(&first);
    let file = Document::of_sketch(&first.drawing, "CUT").unwrap().write(&How::default()).unwrap();
    let back = sketch(&read(&file).unwrap());
    assert_eq!(back.drawing.curves.len(), 5);
    assert!((size(&back) - whole).abs() < 1e-9);
    // x' y integrated over the Bernstein polynomials by hand: 15 + 18/20 ... is left to Simpson with 1000 steps
    let piece = &curves[3];
    let step = 1.0 / 1000.0;
    let part = |t: f64| {
        let Curve::Spline(spline) = &piece.curve else { panic!() };
        spline.point(t).y * spline.derivatives(t)[1].x
    };
    let under: f64 = (0..1000)
        .map(|i| {
            let t = f64::from(i) * step;
            step / 6.0 * (part(t) + 4.0 * part(t + step / 2.0) + part(t + step))
        })
        .sum();
    close(whole, under + 200.0 + 50.0 * PI - 9.0 * PI);
    // The borders of the areas are written as well
    let area = &first.filled().unwrap()[0];
    let borders = Document::of_borders(&area.borders, "FACE").unwrap();
    assert_eq!(borders.entities.len(), 5);
    let back = sketch(&read(&borders.write(&How::default()).unwrap()).unwrap());
    assert!((size(&back) - whole).abs() < 1e-9);
    let mut construction = sketch(&drawing(vec![on("0", Shape::Curve(curves[0].clone()))])).drawing;
    construction.curves[0].construction = true;
    let document = Document::of_sketch(&construction, "CUT").unwrap();
    assert_eq!(document.entities[0].layer, "CONSTRUCTION");
    let open = vec![vec![(0, line(at(0.0, 0.0), at(1.0, 0.0)))]];
    assert!(Document::of_borders(&open, "CUT").is_err());
}

/// A bulge is the tangent of a quarter of the angle: half a turn, three quarters, and a slice.
#[test]
fn bulges() {
    let slice = |angle: f64, radius: f64| radius * radius / 2.0 * (angle - angle.sin());
    for degrees in [1.0f64, 90.0, 180.0, 270.0, 359.0, -90.0, -270.0] {
        let angle = degrees.to_radians();
        let bulge = (angle / 4.0).tan();
        let pieces = pieces(&[corner(0.0, 0.0, bulge), corner(10.0, 0.0, 0.0)], true);
        let radius = 5.0 / (angle.abs() / 2.0).sin();
        let Curve::Circle { radius: made, .. } = pieces[0].curve else { panic!() };
        assert!((made - radius).abs() < 1e-9 * radius);
        near(pieces[0].start_point(), at(0.0, 0.0), 1e-9 * radius);
        near(pieces[0].end_point(), at(10.0, 0.0), 1e-9 * radius);
        let corners = vec![corner(0.0, 0.0, bulge), corner(10.0, 0.0, 0.0)];
        let polyline = Polyline { place: Frame::WORLD, corners, closed: true, width: 0.0 };
        let whole = size(&sketch(&drawing(vec![on("0", Shape::Polyline(polyline))])));
        assert!((whole - slice(angle.abs(), radius)).abs() < 1e-9 * radius * radius, "{degrees}: {whole}");
    }
    assert_eq!(pieces(&[corner(1.0, 1.0, 1.0), corner(1.0, 1.0, 0.0)], false), []);
    assert_eq!(pieces(&[], true), []);
}

#[test]
fn sizes_by_name_and_places_by_a_cross() {
    let wide = Measured::Linear { from: at(0.0, 0.0), to: at(30.0, 5.0), line: at(0.0, 20.0), angle: 0.0 };
    let angle = Measured::Angle { corner: at(0.0, 0.0), from: at(1.0, 0.0), to: at(1.0, 1.0), arc: at(2.0, 0.5) };
    let named =
        |words: &str, kind: &Measured| Shape::Dimension(Dimension { words: words.into(), ..dimension(kind.clone()) });
    let mut document = drawing(vec![
        on("A", named("width", &wide)),
        on("B", named("lean", &angle)),
        on("CROSS", Shape::Curve(line(at(0.0, 0.0), at(1.0, 1.0)))),
        on("CROSS", Shape::Curve(line(at(10.0, 0.0), at(10.0, 1.0)))),
        on("CROSS", Shape::Curve(circle(at(0.0, 0.0), 1.0))),
    ]);
    let all = Choice::default();
    let half = Choice { scale: 0.5, origin: Vec2::new(4.0, 0.0), ..Choice::default() };
    close(document.measured("width", &all).unwrap(), 30.0);
    close(document.measured("width", &half).unwrap(), 15.0);
    close(document.measured("lean", &half).unwrap(), PI / 4.0);
    assert!(document.measured("width", &Choice { layers: Some(&["B"]), ..Choice::default() }).is_err());
    assert!(document.measured("height", &all).is_err());
    let cross = document.cross(&all).unwrap();
    assert!((cross - Vec2::new(10.0, 10.0)).length() < 1e-12);
    let cross = document.cross(&half).unwrap();
    assert!((cross - Vec2::new(3.0, 5.0)).length() < 1e-12);
    let other = Measured::Linear { from: at(0.0, 0.0), to: at(31.0, 5.0), line: at(0.0, 20.0), angle: 0.0 };
    document.entities.push(on("A", named("width", &other)));
    assert!(document.measured("width", &all).unwrap_err().to_string().contains("several"));
    document.entities.push(on("CROSS", Shape::Curve(line(at(10.0, 5.0), at(11.0, 5.0)))));
    assert!(document.cross(&all).unwrap_err().to_string().contains("there are 3"));
    let level = |y: f64| on("0", Shape::Curve(line(at(0.0, y), at(1.0, y))));
    assert!(drawing(vec![level(0.0), level(1.0)]).cross(&all).unwrap_err().to_string().contains("parallel"));
}

/// A perforated sheet: many curves are still a matter of a second. The limit is far above what it takes, so that a slow
/// computer passes and a search over all pairs of curves does not.
#[test]
fn many_holes() {
    let mut entities = outline_of(&[[-5.0, -5.0], [505.0, -5.0], [505.0, 205.0], [-5.0, 205.0]]);
    for i in 0..50 {
        for j in 0..20 {
            let (x, y) = (f64::from(i) * 10.0, f64::from(j) * 10.0);
            let corners = [[x, y], [x + 5.0, y], [x + 5.0, y + 5.0], [x, y + 5.0]];
            entities.extend(outline_of(&corners));
        }
    }
    let began = std::time::Instant::now();
    let data = drawing(entities).write(&How::default()).unwrap();
    let written = began.elapsed();
    let document = read(&data).unwrap();
    let read = began.elapsed();
    let sketch = sketch(&document);
    let drawn = began.elapsed();
    close(size(&sketch), 510.0 * 210.0 - 1000.0 * 25.0);
    println!("written {written:?}, read {read:?}, drawn {drawn:?}, filled {:?}", began.elapsed());
    assert!(began.elapsed().as_secs() < 20);
}
