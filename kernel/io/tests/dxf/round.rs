// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Documents that are written and read back. The first body and the second are compared with a formula, not only with each
//! other.

use super::*;
use std::f64::consts::PI;

const FORMS: [(Version, bool); 5] = [
    (Version::R2000, false),
    (Version::R2000, true),
    (Version::R2004, false),
    (Version::R2004, true),
    (Version::R12, false),
];

fn again(document: &Document, version: Version, binary: bool) -> Document {
    let again = read(&document.write(&How { version, binary, ..How::default() }).unwrap()).unwrap();
    assert_eq!(again.left_out, []);
    again
}

#[test]
fn every_look() {
    let mut document = drawing(Vec::new());
    let gaps = LineType { name: "GAPS".into(), about: "a dash, a dot".into(), dashes: vec![3.0, -1.0, 0.0, -1.0] };
    document.linetypes.push(gaps);
    document.styles.push(TextStyle { name: "NARROW".into(), font: "arial.ttf".into(), stretch: 0.5, lean: 0.25 });
    let first = LayerStyle {
        colour: Colour::Index(3),
        linetype: "GAPS".into(),
        width: Width::Of(0.5),
        ..LayerStyle::new("CUT")
    };
    let second = LayerStyle { shown: false, locked: true, printed: false, ..LayerStyle::new("Höhe ⌀ 中 😀") };
    document.layers = vec![LayerStyle::new("0"), first, second];
    let piece = Shape::Curve(line(at(0.0, 0.0), at(1.0, 2.0)));
    let looks = [
        Entity::new("CUT", piece.clone()),
        Entity { colour: Colour::Index(5), linetype: "GAPS".into(), width: Width::Of(1.0), ..on("CUT", piece.clone()) },
        Entity { shown: false, width: Width::Usual, thickness: 2.5, ..on("Höhe ⌀ 中 😀", piece.clone()) },
        Entity { colour: Colour::Rgb([1, 20, 255]), linetype: "Continuous".into(), ..on("0", piece.clone()) },
    ];
    document.entities = looks.to_vec();
    document.paper = looks[..2].to_vec();
    for binary in [false, true] {
        let back = again(&document, Version::R2004, binary);
        assert_eq!(back.layers, document.layers);
        assert_eq!(back.linetypes, document.linetypes);
        assert!(back.styles.contains(&document.styles[0]), "{:?}", back.styles);
        assert_eq!((&back.entities, &back.paper), (&document.entities, &document.paper));
    }
    let refused = document.write(&How::default()).unwrap_err().to_string();
    assert!(refused.contains("red, green and blue"), "{refused}");
}

/// Units change the numbers of the file and nothing else.
#[test]
fn every_unit() {
    let all = [Units::None, Units::Millimetres, Units::Centimetres, Units::Metres, Units::Inches, Units::Feet];
    let others = (1..=21).filter_map(Units::of_number);
    for units in all.into_iter().chain(others) {
        let shapes =
            vec![on("0", Shape::Curve(arc(at(3.0, 4.0), 5.0, 10.0, 200.0))), on("0", Shape::Point(at(7.0, 8.0)))];
        let document = Document { units, ..drawing(shapes) };
        let back = again(&document, Version::R2000, false);
        assert_eq!(back.units, units);
        let (Shape::Curve(one), Shape::Curve(other)) = (&document.entities[0].shape, &back.entities[0].shape) else {
            panic!()
        };
        assert!(same_way(one, other, 1e-12), "{units:?}");
    }
    assert_eq!([Units::Inches, Units::Feet, Units::Metres].map(Units::millimetres), [25.4, 304.8, 1000.0]);
    assert_eq!((Units::of_number(22), Units::of_number(-1)), (None, None));
    // One inch is the number 1 in the file
    let inch = Document { units: Units::Inches, ..drawing(vec![on("0", Shape::Curve(circle(at(0.0, 0.0), 25.4)))]) };
    let text = String::from_utf8(inch.write(&How::default()).unwrap()).unwrap();
    assert!(text.contains(" 40\n1.0\n") || text.contains(" 40\n1\n"), "{text}");
}

/// A curve in every plane: a circle that leans, one seen from below, and an ellipse that stands.
#[test]
fn curves_in_space() {
    let planes = [
        Frame::WORLD,
        Frame { origin: Vec3::new(1.0, 2.0, 3.0), x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z },
        Frame { origin: Vec3::new(-1.0, 2.0, 3.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X },
        Frame::new(at(5.0, 5.0), Vec3::new(1.0, 2.0, 3.0), Vec3::new(3.0, 0.0, -1.0)).unwrap(),
        Frame::new(at(5.0, 5.0), Vec3::new(0.01, 0.01, 1.0), Vec3::X).unwrap(),
    ];
    let mut entities = Vec::new();
    for frame in planes {
        for (start, end) in [(0.0, TAU), (0.5, 2.0), (3.0, 7.0), (2.0, 0.5)] {
            entities.push(on("0", Shape::Curve(Segment { curve: Curve::Circle { frame, radius: 4.0 }, start, end })));
            let curve = Curve::Ellipse { frame, major: 6.0, minor: 1.5 };
            entities.push(on("0", Shape::Curve(Segment { curve, start, end })));
        }
        let corners = vec![corner(0.0, 0.0, 0.5), corner(3.0, 0.0, -2.0), corner(3.0, 3.0, 0.0)];
        entities.push(on("0", Shape::Polyline(Polyline { place: frame, corners, closed: true, width: 0.0 })));
        entities.push(on("0", Shape::Text(Text { lean: 0.2, stretch: 0.8, ..Text::new(frame, "standing", 2.0) })));
    }
    let document = drawing(entities);
    for (version, binary) in &FORMS[..4] {
        let back = again(&document, *version, *binary);
        let pieces = |document: &Document| document.curves(&Choice::default()).unwrap();
        let (one, other) = (pieces(&document), pieces(&back));
        assert_eq!(one.len(), other.len());
        for ((_, one), (_, other)) in one.iter().zip(&other) {
            assert!(same_way(one, other, 1e-9), "{one:?}\n{other:?}");
        }
        let words = |document: &Document| -> Vec<Text> {
            document
                .entities
                .iter()
                .filter_map(|one| if let Shape::Text(t) = &one.shape { Some(t.clone()) } else { None })
                .collect()
        };
        for (one, other) in words(&document).iter().zip(words(&back)) {
            near(one.place.origin, other.place.origin, 1e-9);
            near(one.place.x, other.place.x, 1e-9);
            near(one.place.y, other.place.y, 1e-9);
            assert!((one.lean - other.lean).abs() < 1e-12 && (one.stretch - other.stretch).abs() < 1e-12);
        }
    }
}

#[test]
fn hatches_with_every_border() {
    let round = Curve::Ellipse { frame: turned(at(30.0, 0.0), 30.0), major: 8.0, minor: 4.0 };
    let borders = [
        vec![circle(at(0.0, 0.0), 10.0)],
        vec![circle(at(0.0, 0.0), 5.0)],
        vec![Segment { curve: round, start: 0.0, end: TAU }],
    ];
    // 75π + 32π
    let lines = vec![HatchLine {
        angle: 0.3,
        origin: Vec2::new(1.0, 2.0),
        step: Vec2::new(-0.5, 2.0),
        dashes: vec![1.0, -2.0],
    }];
    let fills = [Fill::Solid, Fill::Lines { name: "OWN".into(), lines }];
    for fill in fills {
        let hatch = Hatch { place: Frame::WORLD, borders: borders.to_vec(), fill: fill.clone() };
        let document = drawing(vec![on("0", Shape::Hatch(hatch))]);
        for (version, binary) in &FORMS[..4] {
            let back = again(&document, *version, *binary);
            let Shape::Hatch(other) = &back.entities[0].shape else { panic!() };
            match (&other.fill, &fill) {
                (Fill::Lines { name, lines }, Fill::Lines { name: wanted, lines: from }) => {
                    assert_eq!(name, wanted);
                    assert!((lines[0].angle - from[0].angle).abs() < 1e-12);
                    assert!((lines[0].step - from[0].step).length() < 1e-12);
                    assert!((lines[0].origin - from[0].origin).length() < 1e-12);
                    assert_eq!(lines[0].dashes, from[0].dashes);
                }
                (one, other) => assert_eq!(one, other),
            }
            let sketch = back.sketch(&Choice { hatches: true, ..Choice::default() }).unwrap();
            assert!((size(&sketch) - 107.0 * PI).abs() < 1e-3);
        }
        assert!(document.write(&How { version: Version::R12, ..How::default() }).is_err());
    }
}

/// A border whose first edge is shorter than what is taken for one point is closed at its end, not at once.
#[test]
fn a_hatch_that_begins_with_a_tiny_edge() {
    let corners = [at(0.0, 0.0), at(0.0005, 0.0), at(10.0, 0.0), at(10.0, 10.0), at(0.0, 10.0)];
    let border = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(&a, &b)| line(a, b)).collect();
    let hatch = Hatch { place: Frame::WORLD, borders: vec![border], fill: Fill::Solid };
    let back = again(&drawing(vec![on("0", Shape::Hatch(hatch))]), Version::R2000, false);
    let Shape::Hatch(other) = &back.entities[0].shape else { panic!() };
    assert_eq!(other.borders.iter().map(Vec::len).collect::<Vec<_>>(), [5]);
}

/// Old programs get ellipses and splines as lines that stay near.
#[test]
fn curves_as_lines() {
    let frame = Frame::WORLD;
    let ellipse = Segment { curve: Curve::Ellipse { frame, major: 20.0, minor: 10.0 }, start: 0.0, end: TAU };
    let document = drawing(vec![on("CUT", Shape::Curve(ellipse))]);
    let refused = document.write(&How { version: Version::R12, ..How::default() }).unwrap_err().to_string();
    assert!(refused.contains("lines"), "{refused}");
    for within in [0.1, 0.001] {
        let how = How { version: Version::R12, lines: Some(within), ..How::default() };
        let back = read(&document.write(&how).unwrap()).unwrap();
        let curves = back.curves(&Choice::default()).unwrap();
        assert!(curves.iter().all(|(layer, piece)| layer == "CUT" && matches!(piece.curve, Curve::Line { .. })));
        for (_, piece) in &curves {
            let p = piece.curve.point((piece.start + piece.end) / 2.0);
            // Near an ellipse its distance is the value of its equation by the length of its gradient
            let (value, slope) = ((p.x / 20.0).powi(2) + (p.y / 10.0).powi(2) - 1.0, at(p.x / 200.0, p.y / 50.0));
            assert!(value.abs() / slope.length() < within * 1.01);
        }
        let gone = size(&back.sketch(&Choice::default()).unwrap()) - 200.0 * PI;
        assert!(gone <= 0.0 && gone.abs() < 97.0 * within, "{gone}");
    }
}

#[test]
fn dimensions_with_pictures() {
    let (from, to, up) = (at(0.0, 0.0), at(30.0, 40.0), at(-10.0, 50.0));
    let kinds = [
        Measured::Linear { from, to, line: up, angle: 0.0 },
        Measured::Linear { from, to, line: up, angle: 1.0 },
        Measured::Aligned { from, to, line: up },
        Measured::Angle { corner: from, from: at(20.0, 0.0), to: at(0.0, 20.0), arc: at(10.0, 10.0) },
        Measured::Between {
            first: [at(5.0, 0.0), at(9.0, 0.0)],
            second: [at(0.0, 5.0), at(0.0, 9.0)],
            arc: at(-9.0, 9.0),
        },
        Measured::Radius { centre: from, on: to },
        Measured::Diameter { ends: [from, to] },
        Measured::Ordinate { zero: from, point: to, end: at(30.0, 60.0), along_x: true },
        Measured::Ordinate { zero: from, point: to, end: at(50.0, 40.0), along_x: false },
    ];
    let mut entities: Vec<Entity> =
        kinds.iter().map(|kind| on("SIZES", Shape::Dimension(dimension(kind.clone())))).collect();
    let words = Dimension { words: "2x <>".into(), words_at: Some(at(1.0, 2.0)), ..dimension(kinds[0].clone()) };
    entities.push(on("SIZES", Shape::Dimension(words)));
    let document = drawing(entities);
    for (version, binary) in FORMS {
        let back = again(&document, version, binary);
        assert_eq!(back.blocks.iter().filter(|block| block.name.starts_with("*D")).count(), 10);
        for (one, other) in document.entities.iter().zip(&back.entities) {
            let (Shape::Dimension(one), Shape::Dimension(other)) = (&one.shape, &other.shape) else { panic!() };
            assert!(
                (one.size().unwrap() - other.size().unwrap()).abs() < 1e-12,
                "{version:?} {:?} {:?}",
                one.kind,
                other.kind
            );
            assert_eq!(one.words, other.words);
            assert_eq!(one.shown(2, 1.0).unwrap(), other.shown(2, 1.0).unwrap());
            // Its picture shows the size: words, and arrows for all but a height above zero
            let picture = back.block(other.picture.as_ref().unwrap()).unwrap();
            let shown = one.shown(2, 1.0).unwrap();
            assert!(
                picture.entities.iter().any(|entity| matches!(&entity.shape, Shape::Text(text) if text.words == shown))
            );
        }
    }
}

/// Everything else that has an entity of its own.
#[test]
fn leaders_endless_lines_and_facets() {
    let points = vec![at(0.0, 0.0), at(5.0, 5.0), at(10.0, 5.0)];
    let faces = vec![vec![0, 1, 2]];
    let mut document = drawing(vec![
        on("0", Shape::Leader { points: points.clone(), curved: false }),
        on("0", Shape::Leader { points: points.clone(), curved: true }),
        on("0", Shape::Endless { origin: at(1.0, 1.0), direction: Vec3::Y, both: true }),
        on("0", Shape::Endless { origin: at(1.0, 1.0), direction: Vec3::X, both: false }),
        on("0", Shape::Path { points: points.clone(), closed: true }),
        on("0", Shape::Facets { points, faces }),
        on("0", Shape::Point(Vec3::new(1.0, 2.0, 3.0))),
    ]);
    for binary in [false, true] {
        assert_eq!(again(&document, Version::R2000, binary).entities, document.entities);
    }
    document.entities.drain(..4);
    assert_eq!(again(&document, Version::R12, false).entities, document.entities);
}

#[test]
fn blocks_with_notes() {
    let mut document = drawing(Vec::new());
    let circle = on("0", Shape::Curve(circle(at(2.0, 0.0), 1.0)));
    document.blocks.push(Block { name: "HOLE".into(), base: at(2.0, 0.0), entities: vec![circle] });
    let place = turned(at(10.0, 20.0), 30.0);
    let note = ("SIZE".to_string(), Text::new(turned(at(11.0, 22.0), 0.0), "M6 ⌀", 1.5));
    document.entities.push(on(
        "0",
        Shape::Insert(Insert {
            scale: Vec3::new(2.0, -3.0, 1.0),
            count: [3, 2],
            step: [5.0, 7.0],
            notes: vec![note],
            ..Insert::new("hole", place)
        }),
    ));
    for (version, binary) in FORMS {
        let back = again(&document, version, binary);
        let (Shape::Insert(one), Shape::Insert(other)) = (&document.entities[0].shape, &back.entities[0].shape) else {
            panic!()
        };
        assert_eq!((one.scale, one.count, one.step), (other.scale, other.count, other.step));
        near(one.place.x, other.place.x, 1e-12);
        assert_eq!((&other.notes[0].0[..], &other.notes[0].1.words[..]), ("SIZE", "M6 ⌀"));
        let sketch = back.sketch(&Choice::default()).unwrap();
        assert_eq!(sketch.drawing.curves.len(), 6);
        // Six ellipses with half axes 2 and 3, which lie over each other: 5 and 7 apart
        let centres: Vec<Vec3> = back
            .placed()
            .unwrap()
            .iter()
            .filter_map(|one| match &one.shape {
                Shape::Curve(Segment { curve: Curve::Ellipse { frame, major, minor }, .. }) => {
                    assert!((major - 3.0).abs() < 1e-12 && (minor - 2.0).abs() < 1e-12);
                    Some(frame.origin)
                }
                _ => None,
            })
            .collect();
        near(centres[0], place.origin, 1e-9);
        near(centres[1], place.origin + place.x * 5.0, 1e-9);
        near(centres[3], place.origin + place.y * 7.0, 1e-9);
    }
}

/// A file of ours, by hand: nothing in it but what has to be there for release 12.
#[test]
fn the_text_of_a_small_file() {
    let document = drawing(vec![on("CUT", Shape::Curve(line(at(1.0, 2.0), at(4.0, 6.0))))]);
    let how = How { program: "test".into(), version: Version::R12, ..How::default() };
    let text = String::from_utf8(document.write(&how).unwrap()).unwrap();
    let pairs: Vec<&str> = text.lines().map(str::trim).collect();
    let entities = pairs.iter().position(|&word| word == "ENTITIES").unwrap();
    let wanted = [
        "ENTITIES", "0", "LINE", "8", "CUT", "10", "1.0", "20", "2.0", "30", "0.0", "11", "4.0", "21", "6.0", "31",
        "0.0",
    ];
    assert_eq!(pairs[entities..entities + wanted.len()], wanted);
    assert_eq!(pairs[pairs.len() - 4..], ["0", "ENDSEC", "0", "EOF"]);
}
