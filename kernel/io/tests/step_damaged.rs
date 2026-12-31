// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files with damaged bodies: `read` refuses them, `read_damaged` hands them on, and `body::heal` makes them whole.

use body::exact::{Model, Product};
use body::heal::{Kind, Limits, heal};
use body::{Shapes, cut, measure};
use geom::Frame;
use io::{Part, step};
use num::Vec3;

/// A plate of 40 x 30 x 10 with a hole of radius 5, as a file.
fn plate() -> String {
    let mut shapes = Shapes::default();
    let plate = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(40.0, 30.0, 10.0)).unwrap();
    let end = |z: f64| feature::End { centre: Vec3::new(0.0, 0.0, z), radius: 5.0 };
    let rod = feature::cone(&mut shapes, end(-9.0), end(9.0)).unwrap();
    let body = cut(&shapes, &plate, &[&rod]).unwrap();
    let part = Part { name: "plate", body: &body, look: None, faces: Vec::new() };
    let bodies = step::bodies(&shapes, &part, &[]).unwrap().0;
    let model = Model { products: vec![Product { name: "plate".into(), bodies, parts: Vec::new() }], roots: vec![0] };
    String::from_utf8(step::write(&model, &step::Header::default()).unwrap()).unwrap()
}

/// Changes the record of a kind that comes as the `number`-th one.
fn change(file: &str, kind: &str, number: usize, by: impl Fn(&str) -> String) -> String {
    let mark = format!("={kind}(");
    let (start, _) = file.match_indices(&mark).nth(number).expect(kind);
    let start = file[..start].rfind('#').unwrap();
    let end = start + file[start..].find(';').unwrap();
    format!("{}{}{}", &file[..start], by(&file[start..end]), &file[end..])
}

/// The names in the last pair of brackets that has any, in another order or number.
fn list(record: &str, by: impl Fn(&mut Vec<&str>)) -> String {
    let start = record.find("(#").unwrap() + 1;
    let end = start + record[start..].find(')').unwrap();
    let mut names: Vec<&str> = record[start..end].split(',').collect();
    by(&mut names);
    format!("{}{}{}", &record[..start], names.join(","), &record[end..])
}

fn turn(record: &str) -> String {
    let (at, old) = record.rmatch_indices('.').nth(1).map(|(i, _)| (i, &record[i..i + 3])).unwrap();
    let new = if old == ".T." { ".F." } else { ".T." };
    format!("{}{new}{}", &record[..at], &record[at + 3..])
}

#[test]
fn damaged_files_become_whole() {
    let good = plate().replace(" ", "").replace("\n", "");
    let volume = 12_000.0 - std::f64::consts::PI * 250.0;
    let cases: [(&str, String, Kind); 6] = [
        ("sides in another order", change(&good, "EDGE_LOOP", 0, |r| list(r, |n| n.swap(0, 1))), Kind::Order),
        ("a side backwards", change(&good, "ORIENTED_EDGE", 1, turn), Kind::Order),
        ("a face inside out", change(&good, "FACE_OUTER_BOUND", 2, turn), Kind::Direction),
        ("a face named twice", change(&good, "CLOSED_SHELL", 0, |r| list(r, |n| n.push(n[0]))), Kind::Doubled),
        ("a side is missing", change(&good, "EDGE_LOOP", 0, |r| list(r, |n| n.truncate(n.len() - 1))), Kind::Open),
        (
            "a face is missing",
            change(&good, "CLOSED_SHELL", 0, |r| list(r, |n| *n = n[1..].to_vec())),
            Kind::MissingFace,
        ),
    ];
    for (name, file, kind) in cases {
        assert!(file != good, "{name}");
        if kind != Kind::Direction {
            assert!(step::read(file.as_bytes()).is_err(), "{name} is no damage");
        }
        let damaged = step::read_damaged(file.as_bytes()).unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut shapes = Shapes::default();
        let limits = Limits { fill: true, ..Limits::car_industry(0.01) };
        let healed = heal(&mut shapes, &damaged.model.products[0].bodies[0], &limits).unwrap();
        assert!(healed.changes.iter().any(|change| change.finding.kind == kind), "{name}: {:?}", healed.changes);
        let mut parts = healed.solids().unwrap_or_else(|error| panic!("{name}: {error}"));
        let part = parts.remove(0);
        assert!(parts.is_empty());
        let own = measure(&shapes, &part.body).unwrap().volume;
        assert!((own - volume).abs() < 1e-6, "{name}: {own}");
        // Out again: now the strict reader takes it
        let mut model = damaged.model.clone();
        model.products[0].bodies = vec![part.faces];
        let file = step::write(&model, &step::Header::default()).unwrap();
        let again = step::read(&file).unwrap();
        assert!(again.repairs.is_empty() && again.model.products[0].bodies[0].faces.len() == 7, "{name}");
    }
}

/// A file without damage gives the same either way.
#[test]
fn a_good_file_stays() {
    let good = plate();
    assert_eq!(step::read(good.as_bytes()).unwrap(), step::read_damaged(good.as_bytes()).unwrap());
}
