// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The table.

use crate::cube;
use body::{Mesh, Shapes};
use mesh::repair::{Holes, Repair, faults, repair, reversed};
use mesh::to_body::{Rest, ToBody, body, flat, free};
use mesh::unclean::{self, Arranged, Inside};
use num::Result;

type Call = (String, Option<num::Error>, &'static str);

fn check(table: &[Call]) {
    for (name, found, word) in table {
        match found {
            None => panic!("{name}: an answer instead of an error"),
            Some(error) => assert!(error.text.contains(word), "{name}: `{error}` says nothing about `{word}`"),
        }
    }
}

fn error<T>(result: Result<T>) -> Option<num::Error> {
    result.err()
}

#[test]
fn meshes_whose_numbers_cannot_be_followed() {
    let good = cube();
    let broken: [(&str, &str, fn(&mut Mesh)); 6] = [
        ("corner", "not there", |m| m.triangles[0][0] = 4_000_000_000),
        ("surface", "surfaces for them", |m| {
            m.surfaces.pop();
        }),
        ("nan", "no place", |m| m.points[0].x = f64::NAN),
        ("endless", "no place", |m| m.points[0].x = f64::INFINITY),
        ("huge", "no place", |m| m.points.iter_mut().for_each(|p| *p = *p * 1e300)),
        ("negative and huge", "no place", |m| m.points[0].x = -1e200),
    ];
    let mut table: Vec<Call> = Vec::new();
    for (name, word, change) in broken {
        let mut bad = cube();
        change(&mut bad);
        let mut shapes = Shapes::default();
        let calls = [
            ("faults", error(faults(&bad))),
            ("repair", error(repair(&bad, &Repair::default()))),
            ("join", error(unclean::join(&[&good, &bad], Inside::Positive))),
            ("cut", error(unclean::cut(&good, &[&bad], Inside::Positive))),
            ("common", error(unclean::common(&[&bad], Inside::Positive))),
            ("touches", error(unclean::touches(&bad))),
            ("Arranged::new", error(Arranged::new(&[&bad]))),
            ("flat", error(flat(&mut shapes, &bad, 0.001))),
            ("body", error(body(&mut shapes, &bad, &ToBody::default()))),
            ("free", error(free(&mut shapes, &bad, 0.01, 0.5))),
        ];
        table.extend(calls.map(|(call, error)| (format!("{call}, {name}"), error, word)));
        // Turning the inside out asks for nothing
        assert_eq!(reversed(&bad).triangles.len(), bad.triangles.len());
    }
    check(&table);
}

#[test]
fn sizes_out_of_range_and_empty_meshes() {
    let good = cube();
    let empty = Mesh::default();
    let mut shapes = Shapes::default();
    let mut table: Vec<Call> = Vec::new();
    for x in [-1.0, f64::NAN, f64::NEG_INFINITY] {
        let how = |change: fn(&mut Repair, f64)| {
            let mut how = Repair { holes: Holes::Smooth, ..Repair::default() };
            change(&mut how, x);
            error(repair(&good, &how))
        };
        let calls = [
            ("near", how(|h, x| h.near = x)),
            ("gap", how(|h, x| h.gap = x)),
            ("longest", how(|h, x| h.longest = x)),
            ("thin", how(|h, x| h.thin = x)),
            ("crumbs", how(|h, x| h.crumbs = x)),
        ];
        table.extend(calls.map(|(call, error)| (format!("repair, {call} {x}"), error, "from 0 on")));
        table.push((format!("flat {x}"), error(flat(&mut shapes, &good, x)), "0 or more"));
    }
    for x in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let near = ToBody { near: x, ..ToBody::default() };
        let bend = ToBody { bend: x, ..ToBody::default() };
        let laid = ToBody { rest: Rest::Laid(x), ..ToBody::default() };
        let calls = [
            ("near", error(body(&mut shapes, &good, &near)), "above 0"),
            ("bend", error(body(&mut shapes, &good, &bend)), "angle"),
            ("laid", error(body(&mut shapes, &good, &laid)), "above 0"),
            ("free within", error(free(&mut shapes, &good, x, 0.5)), "above 0"),
            ("free bend", error(free(&mut shapes, &good, 0.01, x)), "angle"),
        ];
        table.extend(calls.map(|(call, error, word)| (format!("{call} {x}"), error, word)));
    }
    table.push(("common of nothing".into(), error(unclean::common(&[], Inside::Positive)), "no mesh"));
    table.push(("flat of nothing".into(), error(flat(&mut shapes, &empty, 0.001)), "without triangles"));
    table.push(("body of nothing".into(), error(body(&mut shapes, &empty, &ToBody::default())), "without triangles"));
    table.push(("free of nothing".into(), error(free(&mut shapes, &empty, 0.01, 0.5)), "without triangles"));
    let mut open = cube();
    open.triangles.pop();
    open.surfaces.pop();
    table.push(("join of an open mesh".into(), error(unclean::join(&[&open], Inside::Positive)), "not closed"));
    let arranged = Arranged::new(&[&good]).unwrap();
    table.push(("a solid without end".into(), error(arranged.solid(|_| true)), "no end"));
    check(&table);
    assert!(unclean::join(&[], Inside::Positive).unwrap().triangles.is_empty());
    assert!(repair(&empty, &Repair::default()).unwrap().0.triangles.is_empty());
    assert!(faults(&empty).unwrap().is_clean());
}

/// A mesh of 1e-299 mm has no size that a number of the grid could hold: it counts as nothing, and does not stop the
/// program.
#[test]
fn a_tiny_mesh_is_nothing() {
    let mut tiny = cube();
    tiny.points.iter_mut().for_each(|p| *p = *p * 1e-300);
    assert!(unclean::touches(&tiny).is_ok());
    assert!(faults(&tiny).is_ok());
    assert!(unclean::common(&[&tiny], Inside::Positive).unwrap().triangles.is_empty());
    assert!(Arranged::new(&[&tiny]).unwrap().solid(|turns| turns[0] > 0).unwrap().triangles.is_empty());
}
