// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files that another program wrote. All expected numbers are those of `files/make.py`, or follow from them by hand.

use super::*;
use std::f64::consts::PI;

const ALL: [&str; 6] = [
    "everything_r12",
    "everything_r2000",
    "everything_r2010",
    "everything_r2018",
    "everything_binary",
    "everything_r12_binary",
];

fn all() -> impl Iterator<Item = (&'static str, Document)> {
    ALL.into_iter().map(|name| (name, read(&file(&format!("{name}.dxf"))).unwrap()))
}

fn curves(document: &Document) -> Vec<&Segment> {
    document
        .entities
        .iter()
        .filter_map(|entity| if let Shape::Curve(piece) = &entity.shape { Some(piece) } else { None })
        .collect()
}

fn has(document: &Document, piece: &Segment) {
    assert!(
        curves(document).iter().any(|other| same_way(other, piece, 1e-9)),
        "no curve is {piece:?} in {:#?}",
        curves(document)
    );
}

#[test]
fn layers_and_looks() {
    for (name, document) in all() {
        let layer = |name: &str| document.layer(name).unwrap();
        assert_eq!(layer("cut").colour, Colour::Index(1), "{name}");
        assert_eq!(["HIDDEN", "FROZEN", "LOCKED", "CUT"].map(|name| layer(name).shown), [false, false, true, true]);
        assert_eq!((layer("LOCKED").locked, layer("CUT").locked), (true, false));
        let gaps = document.linetypes.iter().find(|one| one.name == "GAPS").unwrap();
        assert_eq!((gaps.about.as_str(), &gaps.dashes[..]), ("dash and gap", &[3.0, -1.0][..]));
        let slanted = document.entities.iter().find(|entity| entity.layer == "HIDDEN").unwrap();
        assert_eq!((slanted.colour, slanted.linetype.as_str()), (Colour::Index(2), "GAPS"));
        let units = if name.contains("r12") { Units::None } else { Units::Millimetres };
        assert_eq!(document.units, units);
    }
}

#[test]
fn curves_of_all_kinds() {
    for (name, document) in all() {
        has(&document, &line(at(0.0, 0.0), at(10.0, 5.0)));
        has(&document, &line(Vec3::new(0.0, 0.0, 1.0), Vec3::new(10.0, 5.0, 7.0)));
        has(&document, &circle(at(20.0, 0.0), 4.0));
        has(&document, &arc(at(30.0, 0.0), 5.0, 350.0, 440.0));
        // Seen from the other side: x is mirrored, so 30 to 120 degrees around (40, 0) lie around (-40, 0) from 150 to 60
        has(&document, &arc(at(-40.0, 0.0), 5.0, 150.0, 60.0));
        if name.contains("r12") {
            assert_eq!(curves(&document).len(), 5);
            continue;
        }
        // Half axes 10 and 5 around (130, 0), x along (0.6, 0.8)
        let ellipse = |centre: Vec3, x: Vec3, sizes: [f64; 2], from: f64, to: f64| {
            let frame = Frame { origin: centre, x, y: Vec3::Z.cross(x), z: Vec3::Z };
            Segment { curve: Curve::Ellipse { frame, major: sizes[0], minor: sizes[1] }, start: from, end: to }
        };
        has(&document, &ellipse(at(130.0, 0.0), at(0.6, 0.8), [10.0, 5.0], 0.5, 4.0));
        has(&document, &ellipse(at(150.0, 0.0), at(0.0, 1.0), [7.0, 1.75], 0.0, TAU));
        let points = [at(0.0, 200.0), at(10.0, 220.0), at(20.0, 180.0), at(30.0, 200.0), at(40.0, 210.0)];
        has(&document, &spline(3, &[0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0, 2.0], &points, &[]));
        // A quarter of a circle as a spline with weights lies on the circle
        let quarter =
            curves(&document).into_iter().find(|piece| (piece.start_point() - at(50.0, 200.0)).length() < 1e-9);
        let quarter = quarter.unwrap();
        for i in 0..=20 {
            let p = quarter.curve.point(quarter.start + (quarter.end - quarter.start) * f64::from(i) / 20.0);
            assert!(((p - at(50.0, 210.0)).length() - 10.0).abs() < 1e-12);
        }
        assert_eq!(curves(&document).len(), if name.contains("r201") { 12 } else { 11 });
    }
}

/// The spline of three points alone: with equal steps and no bend at its ends it is at x = 105 as high as
/// 5 (3 t - t³) / 2 for t = 1/2, that is 3.4375.
#[test]
fn a_spline_with_nothing_but_points() {
    let document = read(&file("everything_r2000.dxf")).unwrap();
    let piece = curves(&document).into_iter().find(|piece| (piece.end_point() - at(120.0, 200.0)).length() < 1e-9);
    let piece = piece.unwrap();
    near(piece.curve.point(piece.start + (piece.end - piece.start) / 4.0), at(105.0, 203.4375), 1e-9);
    assert!(document.left_out.iter().any(|one| one.what == "SPLINE" && one.why.contains("points on it")));
}

#[test]
fn polylines_meshes_and_flat_pieces() {
    for (name, document) in all() {
        let shapes =
            |wanted: fn(&Shape) -> bool| document.entities.iter().map(|one| &one.shape).filter(move |s| wanted(s));
        let first = shapes(|shape| matches!(shape, Shape::Polyline(_))).next().unwrap();
        let Shape::Polyline(line) = first else { panic!() };
        let corners =
            [corner(50.0, 0.0, 0.0), corner(60.0, 0.0, 1.0), corner(60.0, 10.0, 0.0), corner(50.0, 10.0, -0.5)];
        assert_eq!((&line.corners[..], line.closed, line.place), (&corners[..], true, Frame::WORLD));
        let path = shapes(|shape| matches!(shape, Shape::Path { .. })).next().unwrap();
        let points = vec![at(70.0, 0.0), Vec3::new(80.0, 0.0, 5.0), Vec3::new(80.0, 10.0, 10.0)];
        assert_eq!(*path, Shape::Path { points, closed: false });
        let facets: Vec<(usize, usize)> = shapes(|shape| matches!(shape, Shape::Facets { .. }))
            .map(
                |shape| {
                    if let Shape::Facets { points, faces } = shape { (points.len(), faces.len()) } else { panic!() }
                },
            )
            .collect();
        // A solid, a face, the grid of 3 x 3 points and a cube; the newest file has a second cube
        let wanted = [(4, 1), (4, 1), (9, 4), (8, 6), (8, 6)];
        assert_eq!(facets, wanted[..if name.contains("r201") { 5 } else { 4 }], "{name}");
        // The corners of a SOLID are written in a zigzag, and go around here
        let solid = shapes(|shape| matches!(shape, Shape::Facets { .. })).next().unwrap();
        let Shape::Facets { points, faces } = solid else { panic!() };
        let around: Vec<Vec3> = faces[0].iter().map(|&i| points[i as usize]).collect();
        let area =
            around.iter().zip(around.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - a.y * b.x).sum::<f64>() / 2.0;
        assert!((area.abs() - 100.0).abs() < 1e-9);
    }
}

#[test]
fn a_light_polyline_with_a_height_and_a_width() {
    let document = read(&file("everything_binary.dxf")).unwrap();
    let found =
        document.entities.iter().filter_map(|one| if let Shape::Polyline(p) = &one.shape { Some(p) } else { None });
    let line = found.last().unwrap();
    assert_eq!((line.place.origin.z, line.width, line.closed), (4.0, 0.5, true));
    assert_eq!(line.corners, [corner(50.0, 20.0, 0.0), corner(60.0, 20.0, 1.0), corner(60.0, 30.0, 0.0)]);
}

#[test]
fn blocks_in_their_places() {
    for (name, document) in all() {
        let bolt = document.block("bolt").unwrap();
        assert_eq!((bolt.base, bolt.entities.len()), (at(1.0, 1.0), 2), "{name}");
        let placed = document.placed().unwrap();
        assert!(placed.iter().all(|entity| !matches!(entity.shape, Shape::Insert(_))));
        let has = |layer: &str, colour: Colour, piece: &Segment| {
            let fits = |one: &&Entity| matches!(&one.shape, Shape::Curve(other) if same_way(other, piece, 1e-9));
            let found = placed.iter().find(fits).unwrap_or_else(|| panic!("{name}: no curve is {piece:?}"));
            assert_eq!((found.layer.as_str(), found.colour), (layer, colour));
        };
        has("LOCKED", Colour::ByLayer, &circle(at(0.0, 100.0), 3.0));
        // Its own layer, and the colour of the insert
        has("CUT", Colour::Index(4), &line(at(0.0, 100.0), at(3.0, 100.0)));
        // Twice as long along its own x, and then turned by 90 degrees
        let frame = Frame { origin: at(20.0, 100.0), x: Vec3::Y, y: -Vec3::X, z: Vec3::Z };
        let ellipse = Segment { curve: Curve::Ellipse { frame, major: 6.0, minor: 3.0 }, start: 0.0, end: TAU };
        has("0", Colour::ByLayer, &ellipse);
        has("CUT", Colour::ByLayer, &line(at(20.0, 100.0), at(20.0, 106.0)));
        // Mirrored in three columns and two rows
        for (x, y) in [(40.0, 100.0), (50.0, 100.0), (60.0, 100.0), (40.0, 120.0), (50.0, 120.0), (60.0, 120.0)] {
            has("0", Colour::ByLayer, &circle(at(x, y), 3.0));
            has("CUT", Colour::ByLayer, &line(at(x, y), at(x - 3.0, y)));
        }
        // In a block in a block: half as large and turned by 45 degrees, then three and two times as large
        let half = 1.5 / 2f64.sqrt();
        has("CUT", Colour::ByLayer, &line(at(115.0, 100.0), at(115.0 + 3.0 * half, 100.0 + 2.0 * half)));
        let words = placed
            .iter()
            .filter_map(|one| if let Shape::Text(text) = &one.shape { Some(&text.words[..]) } else { None });
        assert!(words.collect::<Vec<_>>().contains(&"8 x 40"));
    }
}

#[test]
fn dimensions_measure_the_same() {
    for (name, document) in all() {
        let found: Vec<&Dimension> = document
            .entities
            .iter()
            .filter_map(|one| if let Shape::Dimension(one) = &one.shape { Some(one) } else { None })
            .collect();
        let sizes: Vec<f64> = found.iter().map(|one| one.size().unwrap()).collect();
        // The angle between the x axis and the line through (1, 1) and (5, 5) is 45 degrees
        let wanted = [10.0, 5.0, 125f64.sqrt(), 4.0, 8.0, PI / 2.0, PI / 4.0, 7.0];
        assert_eq!(sizes.len(), wanted.len(), "{name}");
        for (size, wanted) in sizes.iter().zip(wanted) {
            assert!((size - wanted).abs() < 1e-9, "{name}: {size}, and not {wanted}");
        }
        assert_eq!(found[1].shown(2, 1.0).unwrap(), "5 high");
        assert!(found.iter().all(|one| document.block(one.picture.as_ref().unwrap()).is_some()));
    }
}

#[test]
fn words_with_signs() {
    for (name, document) in all() {
        let texts: Vec<&Text> = document
            .entities
            .iter()
            .filter_map(|one| if let Shape::Text(text) = &one.shape { Some(text) } else { None })
            .collect();
        assert_eq!((texts[0].words.as_str(), texts[0].height), ("Width ⌀12 °", 2.5), "{name}");
        near(texts[0].place.origin, at(5.0, 60.0), 1e-12);
        near(texts[0].place.x, at(3f64.sqrt() / 2.0, 0.5), 1e-12);
        assert_eq!((texts[1].across, texts[1].up), (Across::Middle, Up::Middle));
        near(texts[1].place.origin, at(50.0, 60.0), 1e-12);
        if let Some(several) = texts.get(2) {
            assert_eq!(several.words, "One\ntwo 1/2 中°");
            assert_eq!(
                (several.box_width, several.height, several.across, several.up),
                (Some(40.0), 3.0, Across::Middle, Up::Middle)
            );
            near(several.place.x, Vec3::Y, 1e-12);
        }
    }
}

#[test]
fn hatches() {
    let document = read(&file("everything_r2000.dxf")).unwrap();
    let found: Vec<&Hatch> = document
        .entities
        .iter()
        .filter_map(|one| if let Shape::Hatch(one) = &one.shape { Some(one) } else { None })
        .collect();
    assert_eq!(found.len(), 3);
    let Fill::Lines { name, lines } = &found[1].fill else { panic!("a pattern") };
    assert_eq!((name.as_str(), lines.len()), ("ANSI31", 1));
    assert!((lines[0].angle - PI / 4.0).abs() < 1e-9);
    // Lines at 45 degrees lie 3.175 mm apart, and half as far at the scale 0.5
    assert!((lines[0].step.length() - 3.175 / 2.0).abs() < 1e-4, "{:?}", lines[0].step);
    // Rectangle and half circle; a round slot; half an ellipse
    let sizes = [100.0 + 12.5 * PI, 200.0 + 25.0 * PI, 16.0 * PI];
    for (hatch, wanted) in found.into_iter().zip(sizes) {
        let one = drawing(vec![on("0", Shape::Hatch(hatch.clone()))]);
        let sketch = one.sketch(&Choice { hatches: true, ..Choice::default() }).unwrap();
        let size = size(&sketch);
        assert!((size - wanted).abs() < 1e-3, "{size}, and not {wanted}");
        assert!(one.sketch(&Choice::default()).unwrap().drawing.curves.is_empty());
    }
}

#[test]
fn inches_become_millimetres() {
    let data = file("inches.dxf");
    let document = read(&data).unwrap();
    assert_eq!(document.units, Units::Inches);
    let sketch = document.sketch(&Choice::default()).unwrap();
    let wanted = 25.4 * 25.4 * (8.0 - 3.0 * PI / 16.0);
    assert!((size(&sketch) - wanted).abs() < 1e-8 * wanted);
    let small = read_in(&data, Units::Millimetres).unwrap().sketch(&Choice::default()).unwrap();
    assert!((size(&small) - (8.0 - 3.0 * PI / 16.0)).abs() < 1e-9);
}

/// What the writer makes of these files says the same as they do.
#[test]
fn there_and_back() {
    for (name, document) in all() {
        for binary in [false, true] {
            for version in [Version::R12, Version::R2000, Version::R2004] {
                let how = How { version, binary, ..How::default() };
                let fits = match name {
                    "everything_r2010" | "everything_r2018" => version == Version::R2004,
                    "everything_r2000" | "everything_binary" => version > Version::R12,
                    _ => true,
                };
                let data = document.write(&how);
                assert_eq!(data.is_ok(), fits, "{name} {version:?}");
                let Ok(data) = data else { continue };
                let again = read(&data).unwrap();
                assert_eq!(again.left_out, [], "{name} {version:?}");
                same_drawing(&document, &again);
                same_drawing(&again, &read(&again.write(&how).unwrap()).unwrap());
            }
        }
    }
}

/// All entities in their places, compared one by one; flat pieces come back one by one.
pub fn same_drawing(a: &Document, b: &Document) {
    let [a, b] = [a, b].map(|document| {
        let mut out = Vec::new();
        for entity in document.placed().unwrap() {
            if let Shape::Facets { points, faces } = &entity.shape {
                for face in faces {
                    let points: Vec<Vec3> = face.iter().map(|&i| points[i as usize]).collect();
                    let faces = vec![(0..points.len() as u32).collect()];
                    out.push(Entity { shape: Shape::Facets { points, faces }, ..entity.clone() });
                }
            } else {
                out.push(entity);
            }
        }
        out
    });
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert_eq!((&a.layer, a.colour, &a.linetype, a.shown), (&b.layer, b.colour, &b.linetype, b.shown));
        match (&a.shape, &b.shape) {
            (Shape::Curve(one), Shape::Curve(other)) => assert!(same_way(one, other, 1e-9), "{one:?} {other:?}"),
            (Shape::Hatch(one), Shape::Hatch(other)) => {
                let pieces = one.borders.iter().flatten().zip(other.borders.iter().flatten());
                assert!(pieces.into_iter().all(|(one, other)| one.start_point().is_finite()
                    && (one.start_point() - other.start_point()).length() < 1e-9));
            }
            (Shape::Dimension(one), Shape::Dimension(other)) => {
                assert!((one.size().unwrap() - other.size().unwrap()).abs() < 1e-9);
                assert_eq!(one.words, other.words);
            }
            (Shape::Text(one), Shape::Text(other)) => {
                assert_eq!(
                    (&one.words, one.height, one.across, one.up),
                    (&other.words, other.height, other.across, other.up)
                );
                near(one.place.origin, other.place.origin, 1e-9);
                near(one.place.x, other.place.x, 1e-9);
            }
            (one, other) => assert_eq!(one, other),
        }
    }
}
