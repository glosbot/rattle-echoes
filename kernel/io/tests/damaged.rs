// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Random damage: each reader gets some thousands of files that are whole but for a few places. Whatever it answers, it
//! answers: no panic, no endless search, no number without an end. What it did read without a
//! repair can be written and read again.
//!
//! The cases are the same every time. `DAMAGED_FILES=100000 cargo test --release -p io --test damaged` tries more of them.

mod damage;

use damage::{LONGEST, damage, hurt_bytes, hurt_text};
use io::font::Face;
use io::json::Json;
use io::{Item, Part, Scene, Sha256, png, step, stl, store, threemf, zip};
use num::{Error, Vec3};
use sketch::letters::Font;
use std::time::Instant;

fn file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

#[test]
fn step_files() {
    let files = ["parts", "shapes", "surface"].map(|name| file(&format!("data/{name}.step")));
    damage("STEP", &files, hurt_text, |data| {
        let Ok(found) = step::read(&data) else { return false };
        for body in found.model.products.iter().flat_map(|product| &product.bodies) {
            let corners = body.corners.iter().all(|corner| corner.length().is_finite());
            let edges = body.edges.iter().all(|edge| edge.curve.length().is_finite());
            assert!(corners && edges && body.gap.is_finite(), "{}: a number without an end", body.name);
        }
        if let Ok(written) = step::write(&found.model, &found.header) {
            let again = step::read(&written);
            // An edge that is a metre beside its corner has got a line in `repairs`, and its next reading can be another one
            assert!(again.is_ok() || !found.repairs.is_empty(), "{:?}", again.err());
        }
        true
    });
}

/// The same files, and some with layers, materials and curves, read with `keep_going`: whatever is damaged, the reading
/// comes to an end, what it gives has numbers, and where the default reading ends with an error it says why.
#[test]
fn step_files_as_far_as_they_go() {
    let files = [
        "data/parts",
        "data/shapes",
        "data/surface",
        "step/ours_all",
        "step/theirs_checked_inch",
        "step/theirs_material",
        "step/theirs_hidden",
        "step/theirs_wires",
    ]
    .map(|name| file(&format!("{name}.step")));
    damage("STEP as far as it goes", &files, hurt_text, |data| as_far(&data));
    damage("STEP with bytes changed", &files, hurt_bytes, |data| as_far(&data));
}

/// Reads with `keep_going` and by default. False where even the first gives nothing.
fn as_far(data: &[u8]) -> bool {
    let want = step::Reading { keep_going: true, ..step::Reading::default() };
    let strict = step::read(data);
    let Ok(found) = step::read_with(data, &want) else {
        assert!(strict.is_err());
        return false;
    };
    assert!(strict.is_ok() || !found.repairs.is_empty(), "{:?}", strict.err());
    for body in found.model.products.iter().flat_map(|product| &product.bodies) {
        let corners = body.corners.iter().all(|corner| corner.length().is_finite());
        let edges = body.edges.iter().all(|edge| edge.curve.length().is_finite());
        assert!(corners && edges && body.gap.is_finite(), "{}: a number without an end", body.name);
        let faces = body.faces.len();
        assert!(body.shells.iter().flat_map(|shell| &shell.faces).all(|&face| (face as usize) < faces));
    }
    assert!(found.model.placed(100_000).is_none() || found.model.roots.len() <= found.model.products.len());
    // What it names is there
    let spots = found.extra.layers.iter().flat_map(|layer| &layer.on).chain(&found.extra.hidden);
    assert!(spots.into_iter().all(|spot| spot.product < found.model.products.len()));
    true
}

/// How many products, bodies and faces a file has that was read behind its faults, and the faults.
fn counted(text: &str) -> ([usize; 3], Vec<String>) {
    let want = step::Reading { keep_going: true, ..step::Reading::default() };
    let found = step::read_with(text.as_bytes(), &want).unwrap_or_else(|error| panic!("{error}"));
    let products = &found.model.products;
    let bodies = products.iter().flat_map(|product| &product.bodies);
    let count = [products.len(), bodies.clone().count(), bodies.map(|body| body.faces.len()).sum()];
    let repairs = found.repairs.iter().map(ToString::to_string).collect();
    // The default reading of the same file ends with the first of them
    match step::read(text.as_bytes()) {
        Ok(_) => assert!(found.repairs.is_empty(), "{:?}", found.repairs),
        Err(error) => {
            let first = found.repairs.first().map_or(String::new(), ToString::to_string);
            assert!(first.starts_with(&error.to_string()), "{error} / {first}");
        }
    }
    (count, repairs)
}

/// Kinds of damage one by one, on a file of four parts with two bodies and ten faces.
#[test]
fn step_files_with_one_fault() {
    let text = String::from_utf8(file("data/parts.step")).unwrap();
    assert_eq!(counted(&text), ([4, 2, 10], Vec::new()));
    let line = |kind: &str| text.lines().find(|line| line.contains(kind)).unwrap_or_else(|| panic!("no {kind}"));
    let without = |kind: &str| counted(&text.replacen(line(kind), "", 1)).0;
    // A lost record takes with it what is made of it, and no more
    assert_eq!(without("MANIFOLD_SOLID_BREP"), [4, 1, 7]);
    assert_eq!(without("ADVANCED_FACE"), [4, 3, 9]);
    assert_eq!(without("CLOSED_SHELL"), [4, 1, 3]);
    for kind in [
        "PRODUCT(",
        "PRODUCT_DEFINITION(",
        "PRODUCT_DEFINITION_SHAPE(",
        "PRODUCT_DEFINITION_FORMATION",
        "ITEM_DEFINED_TRANSFORMATION",
        "REPRESENTATION_RELATIONSHIP",
        "CARTESIAN_POINT",
        "AXIS2_PLACEMENT_3D",
        "LENGTH_UNIT",
        "GLOBAL_UNIT",
    ] {
        assert_eq!(without(kind), [4, 2, 10], "{kind}");
    }
    // The bodies of a part whose representation is lost stand in a part of their own
    assert_eq!(without("ADVANCED_BREP"), [5, 2, 10]);
    // A surface that is not known takes its face, and the body is open
    let odd = counted(&text.replacen("PLANE(", "ODD_SURFACE(", 1));
    assert_eq!(odd.0, [4, 3, 9]);
    assert!(odd.1[0].contains("ODD_SURFACE"), "{:?}", odd.1);
    // A number twice, no header
    let face = line("ADVANCED_FACE");
    let twice = counted(&text.replacen(face, &format!("{face}\n{face}"), 1));
    assert!(twice.0 == [4, 2, 10] && twice.1[0].contains("twice"), "{twice:?}");
    let header = &text[text.find("HEADER;").unwrap()..text.find("DATA;").unwrap()];
    assert_eq!(counted(&text.replace(header, "")).0, [4, 2, 10]);
    // Units that cannot be read: those of another part are taken, or millimetres
    for (from, to) in [("SI_UNIT(.MILLI.,.METRE.)", "SI_UNIT(.ODD.,.METRE.)"), ("LENGTH_UNIT()", "MASS_UNIT()")] {
        let found = counted(&text.replace(from, to));
        assert!(found.0 == [4, 2, 10] && found.1[0].contains("are taken"), "{found:?}");
    }
}

/// A file that ends anywhere behind its first line gives what is whole.
#[test]
fn step_files_cut_off() {
    for name in ["data/parts.step", "step/theirs_material.step", "step/ours_all.step"] {
        let data = file(name);
        let mut most = 0;
        let mut at = 14;
        while at < data.len() {
            let text = String::from_utf8_lossy(&data[..at]).into_owned();
            let start = Instant::now();
            let (count, _) = counted(&text);
            assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
            most = most.max(count[2]);
            at += 37;
        }
        assert!(most > 0, "{name}");
    }
}

/// Each record of a file taken away in turn, also those of layers, materials, properties and documents.
#[test]
fn step_files_without_a_record() {
    for name in ["step/ours_all.step", "step/theirs_material.step", "step/theirs_hidden.step"] {
        let text = String::from_utf8(file(name)).unwrap();
        for line in text.lines().filter(|line| line.starts_with('#')) {
            let start = Instant::now();
            let (count, _) = counted(&text.replacen(line, "", 1));
            assert!(start.elapsed() < LONGEST && count[2] <= 12, "{name}: {line}: {count:?}");
        }
    }
}

/// A product that is inside itself loses the use that closes the circle.
#[test]
fn step_files_with_a_circle_of_parts() {
    let text = String::from_utf8(file("data/parts.step")).unwrap();
    let line = text.lines().find(|line| line.contains("NEXT_ASSEMBLY_USAGE_OCCURRENCE")).unwrap();
    let values: Vec<&str> = line.split(',').collect();
    let turned = line.replace(&format!("{},{}", values[3], values[4]), &format!("{},{}", values[3], values[3]));
    assert_ne!(turned, line, "{line}");
    let file = text.replace(line, &turned);
    assert!(step::read(file.as_bytes()).is_err());
    let want = step::Reading { keep_going: true, ..step::Reading::default() };
    let found = step::read_with(file.as_bytes(), &want).unwrap();
    assert!(found.repairs.iter().any(|error| error.message.contains("inside itself")), "{:?}", found.repairs);
    assert!(found.model.placed(100).is_some());
}

#[test]
fn json_texts() {
    damage("JSON", &[file("data/topology.json")], hurt_text, |data| {
        let Ok(found) = Json::read(&data) else { return false };
        assert_eq!(Json::read(found.write().unwrap().as_bytes()).unwrap(), found);
        true
    });
}

#[test]
fn zip_archives() {
    damage("zip", &[file("data/python.zip")], hurt_bytes, |data| {
        let Ok(archive) = zip::Archive::open(&data) else { return false };
        let names: Vec<&str> = archive.names().collect();
        names.into_iter().filter(|name| archive.read(name, 1 << 24).is_ok()).count() > 0
    });
}

#[test]
fn png_pictures() {
    let files =
        ["colours", "colours_cover", "grey", "grey_cover", "ways"].map(|name| file(&format!("data/{name}.png")));
    damage("PNG", &files, hurt_bytes, |mut data| {
        // With right checksums, or nothing behind them would ever be tested
        let mut at = 8;
        while let Some(length) = data.get(at..).and_then(|rest| rest.first_chunk()) {
            let end = at + 8 + u32::from_be_bytes(*length) as usize;
            let Some(sum) = data.get(at + 4..end).map(zip::checksum) else { break };
            data.iter_mut().skip(end).zip(sum.to_be_bytes()).for_each(|(old, new)| *old = new);
            at = end + 4;
        }
        png::read_up_to(&data, 1 << 24).is_ok_and(|picture| picture.dots.len() == picture.width * picture.height)
    });
}

/// A block and a cone as a file of the store.
fn stored() -> Result<Vec<u8>, Error> {
    let mut shapes = body::Shapes::default();
    let block = feature::cuboid(&mut shapes, &geom::Frame::WORLD, Vec3::new(3.0, 4.0, 5.0))?;
    let [bottom, top] = [(0.0, 3.0), (5.0, 1.0)].map(|(z, radius)| feature::End { centre: Vec3::Z * z, radius });
    let cone = feature::cone(&mut shapes, bottom, top)?;
    let part = |name, body| Part { name, body, look: None, faces: Vec::new() };
    let item = |name, part| Item { name, part, place: None };
    let scene = Scene {
        name: "two",
        program: "test",
        shapes: &shapes,
        looks: Vec::new(),
        parts: vec![part("block", &block), part("cone", &cone)],
        items: vec![item("block", 0), item("cone", 1)],
    };
    let topologies = [body::topology(&shapes, &block)?, body::topology(&shapes, &cone)?];
    Ok(store::write(&scene, &[Some(&topologies[0]), Some(&topologies[1])], None)?)
}

#[test]
fn stored_scenes() {
    damage("the store", &[stored().unwrap()], hurt_bytes, |mut data| {
        // The checksum at the end is put right as well
        if let Some((whole, sum)) = data.split_last_chunk_mut::<32>() {
            let mut hash = Sha256::new();
            hash.update(whole);
            *sum = hash.digest();
        }
        let Ok(found) = store::read(&data) else { return false };
        let scene = found.scene();
        // They may refuse it, but have to come back
        _ = step::model(&scene).and_then(|made| step::write(&made.model, &step::Header::default()));
        _ = (threemf::write(&scene, &[]), stl::write(&scene));
        true
    });
}

#[test]
fn fonts() {
    let files =
        ["bold.ttf", "both.ttc", "curves.otf", "lines.ttf", "moved.ttf"].map(|name| file(&format!("font/{name}")));
    damage("a font", &files, hurt_bytes, |data| {
        let Ok(face) = Face::read(data, 0) else { return false };
        let place: Vec<(String, f64)> = face.axes().iter().map(|axis| (axis.tag.to_string(), axis.most)).collect();
        let place: Vec<(&str, f64)> = place.iter().map(|(tag, value)| (tag.as_str(), *value)).collect();
        let varied = if place.is_empty() { None } else { face.varied(&place).ok() };
        for face in [Some(&face), varied.as_ref()].into_iter().flatten() {
            _ = (face.extras(), face.family(), face.bold(), face.italic(), face.measures());
            for glyph in (0..face.glyphs()).step_by(usize::from(face.glyphs() / 40).max(1)) {
                _ = (face.advance(glyph), face.advance_down(glyph), face.top_origin(glyph), face.left_bearing(glyph));
                _ = (face.outline(glyph).map(|outline| outline.area()), face.plain_outline(glyph));
                _ = face.kerning(glyph, glyph);
            }
            _ = ['A', 'g', '\u{e4}', '\u{5b57}'].map(|c| (face.glyph(c), face.glyph_variant(c, '\u{fe0f}')));
        }
        true
    });
}
