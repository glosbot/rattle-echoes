// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Join, cut, common part, contact, split and their relatives; measures of one body.

use crate::{Call, NO_NUMBERS, broken, check, cube, error};
use body::{
    Body, Mesh, Shapes, astray, common, common_near, contact, cut, cut_each, cut_near, examine, intersect, join,
    join_near, lines, measure, origins, pieces, rough, split, topology, topology_and_astray,
};

#[test]
fn operations_refuse_what_is_no_body() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let mut table: Vec<Call> = Vec::new();
    for (name, bad) in broken(&mut shapes) {
        let word = match name {
            "foreign" => "another table",
            "corner" => "not there",
            "surface" => "not there",
            "fewer" => "surfaces for them",
            "huge" => "another table",
            _ => "no place",
        };
        let s = &shapes;
        let calls = [
            ("cut the target", error(cut(s, &bad, &[&good]))),
            ("cut with a tool", error(cut(s, &good, &[&bad]))),
            ("cut_near", error(cut_near(s, &bad, &[&good], 0.001))),
            ("cut_each", error(cut_each(s, &[&bad], &[&good]))),
            ("join", error(join(s, &[&good, &bad]))),
            ("join_near", error(join_near(s, &[&good, &bad], 0.001))),
            ("intersect", error(intersect(s, &bad, &good))),
            ("common", error(common(s, &[&bad]))),
            ("common_near", error(common_near(s, &[&good, &bad], 0.001))),
            ("contact", error(contact(s, &good, &bad))),
            ("split", error(split(s, &bad, &good))),
        ];
        table.extend(calls.map(|(call, error)| (format!("{call}, {name}"), error, word)));
        assert_eq!(rough(s, &[&good], &bad), None, "rough, {name}");
        assert_eq!(rough(s, &[&bad], &good), None, "rough, {name}");
    }
    check(&table);
}

#[test]
fn measures_of_a_body_refuse_what_cannot_be_followed() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let mut table: Vec<Call> = Vec::new();
    for (name, bad) in broken(&mut shapes) {
        let word = match name {
            "foreign" => "away from the surface",
            "corner" => "does not exist",
            "surface" => "does not have",
            "fewer" => "one surface number",
            "huge" => "",
            _ => "not a finite",
        };
        let s = &shapes;
        let calls = [("measure", error(measure(s, &bad))), ("origins", error(origins(s, &[&good], &bad)))];
        table.extend(calls.map(|(call, error)| (format!("{call}, {name}"), error, word)));
        if !["huge", "foreign"].contains(&name) {
            let calls = [
                ("topology", error(topology(s, &bad))),
                ("examine", error(examine(s, &bad))),
                ("astray", error(astray(s, &bad))),
                ("topology_and_astray", error(topology_and_astray(s, &bad))),
                ("lines", error(lines(s, &bad, &parts))),
            ];
            table.extend(calls.map(|(call, error)| (format!("{call}, {name}"), error, word)));
        }
    }
    check(&table);
}

#[test]
fn a_nearness_out_of_range_and_empty_lists() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let mut table: Vec<Call> = Vec::new();
    for near in [0.0, -1.0, 1e-300, 0.006, 1e300].into_iter().chain(NO_NUMBERS) {
        let calls = [
            ("cut_near", error(cut_near(&shapes, &good, &[&good], near))),
            ("join_near", error(join_near(&shapes, &[&good], near))),
            ("common_near", error(common_near(&shapes, &[&good], near))),
        ];
        table.extend(calls.map(|(call, error)| (format!("{call} {near}"), error, "nearness")));
    }
    table.push(("common of nothing".into(), error(common(&shapes, &[])), "no body"));
    let sheet = Body { solid: false, ..good.clone() };
    table.push(("cut a sheet".into(), error(cut(&shapes, &sheet, &[&good])), "surface body"));
    table.push(("join a sheet".into(), error(join(&shapes, &[&sheet])), "surface body"));
    table.push(("contact of a sheet".into(), error(contact(&shapes, &sheet, &good)), "surface body"));
    table.push(("split by a solid".into(), error(split(&shapes, &good, &good)), "knife is a solid"));
    let empty = Body { mesh: Mesh::default(), solid: true };
    table.push(("measure nothing".into(), error(measure(&shapes, &empty)), "empty"));
    table.push(("astray of nothing".into(), error(astray(&shapes, &empty)), "empty"));
    check(&table);
    // Nothing in, nothing out
    assert!(join(&shapes, &[]).unwrap().mesh.triangles.is_empty());
    assert!(cut_each(&shapes, &[], &[]).unwrap().is_empty());
    assert!(pieces(&empty).unwrap().is_empty());
    assert!(cut(&shapes, &empty, &[&good]).unwrap().mesh.triangles.is_empty());
    let mut bad = good;
    bad.mesh.triangles[0][0] = 77;
    check(&[("pieces".into(), error(pieces(&bad)), "not there")]);
}
