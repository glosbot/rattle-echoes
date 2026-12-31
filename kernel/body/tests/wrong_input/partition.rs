// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies divided by each other.

use crate::{Call, broken, check, cube, error};
use body::partition::{
    Choice, Partition, Shared, common_face, common_sheet, crossings, cut_sheet, divide, divide_curves, faces_alone,
    from_heap, join_sheets, select, split_extended, split_faces, split_sheet, split_solid, together, with_common_faces,
};
use body::{Body, Shapes, topology};
use feature::{End, cone, sphere};
use geom::{Curve, Segment};
use num::Vec3;

#[test]
fn broken_bodies_are_not_divided() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let mut table: Vec<Call> = Vec::new();
    for (name, bad) in broken(&mut shapes) {
        let word = match name {
            "foreign" => "another table",
            "corner" => "not there",
            "surface" => "not there",
            "fewer" => "surfaces for them",
            "huge" => "another table",
            _ => "point",
        };
        let sheet = Body { solid: false, ..bad.clone() };
        let mut own = shapes.clone();
        let found = divide(&mut own, &[&bad, &good]);
        table.push((format!("divide, {name}"), error(found), word));
        table.push((format!("Partition, {name}"), error(Partition::new(&shapes, &[&good, &bad])), word));
        table.push((format!("split_solid, {name}"), error(split_solid(&shapes, &bad, &[&good])), word));
        table.push((format!("select, {name}"), error(select(&shapes, &[&bad], &[])), word));
        if ["corner", "fewer", "nan"].contains(&name) {
            table.push((format!("cut_sheet, {name}"), error(cut_sheet(&mut own, &sheet, &[&good])), word));
            table.push((format!("join_sheets, {name}"), error(join_sheets(&mut own, &[&sheet])), word));
            table.push((format!("common_sheet, {name}"), error(common_sheet(&mut own, &sheet, &good)), word));
            table.push((format!("split_sheet, {name}"), error(split_sheet(&mut own, &sheet, &good, true)), word));
            table.push((format!("crossings, {name}"), error(crossings(&shapes, &bad, &good)), word));
            let found = split_faces(&mut own, &bad, &parts, &[0], &[&good], &[]);
            table.push((format!("split_faces, {name}"), error(found), word));
            table.push((format!("faces_alone, {name}"), error(faces_alone(&mut own, &bad, &parts, &[0])), word));
        }
    }
    check(&table);
}

#[test]
fn numbers_that_lead_nowhere_and_empty_lists() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let parts = topology(&shapes, &good).unwrap();
    let sheet = Body { solid: false, ..good.clone() };
    let empty = Body { mesh: Default::default(), solid: true };
    let mut own = shapes.clone();
    let cells = Partition::new(&shapes, &[&good]).unwrap();
    // Pieces of another partition, with more triangles
    let ball = sphere(&mut own, Vec3::ZERO, 3.0).unwrap();
    let foreign = Partition::new(&own, &[&ball]).unwrap().pieces();
    let line = |end| Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end };
    let choice = Choice { take: vec![5], avoid: vec![] };
    let shared = Shared { bodies: [0, 1], surface: u32::MAX };
    let table: Vec<Call> = vec![
        ("solids of room 99".into(), error(cells.solids(&own, &[vec![99]])), "no room"),
        ("solids of room max".into(), error(cells.solids(&own, &[vec![u32::MAX]])), "no room"),
        ("a room twice".into(), error(cells.solids(&own, &[vec![0], vec![0]])), "twice"),
        ("pieces of another".into(), error(cells.sheets(&mut own, &foreign.iter().collect::<Vec<_>>())), "another"),
        ("select solid 5".into(), error(select(&shapes, &[&good], &[vec![choice]])), "no solid 5"),
        ("split_faces 99".into(), error(split_faces(&mut own, &good, &parts, &[99], &[], &[])), "no face 99"),
        ("split_faces, no knife".into(), error(split_faces(&mut own, &good, &parts, &[], &[], &[])), "goes all"),
        ("faces_alone 99".into(), error(faces_alone(&mut own, &good, &parts, &[99])), "no such face"),
        ("faces_alone, empty body".into(), error(faces_alone(&mut own, &empty, &parts, &[0])), "does not belong"),
        ("split_solid of a sheet".into(), error(split_solid(&shapes, &sheet, &[])), "surface body"),
        ("split_solid of nothing".into(), error(split_solid(&shapes, &empty, &[])), "empty"),
        ("split_sheet of a solid".into(), error(split_sheet(&mut own, &good, &good, false)), "solid"),
        ("split_extended by a solid".into(), error(split_extended(&mut own, &good, &good)), "knife"),
        ("join_sheets of a solid".into(), error(join_sheets(&mut own, &[&good])), "solid"),
        ("cut_sheet of a solid".into(), error(cut_sheet(&mut own, &good, &[])), "solid"),
        ("with_common_faces of a sheet".into(), error(with_common_faces(&mut own, &[&sheet])), "surface body"),
        ("divide_curves of no length".into(), error(divide_curves(&shapes, &[line(0.0)], &[&good])), "no length"),
        ("divide_curves, no number".into(), error(divide_curves(&shapes, &[line(f64::NAN)], &[&good])), "no length"),
        ("divide_curves, endless".into(), error(divide_curves(&shapes, &[line(f64::INFINITY)], &[&good])), "no length"),
        ("divide_curves, empty body".into(), error(divide_curves(&shapes, &[line(1.0)], &[&empty])), "empty"),
        ("from_heap of nothing".into(), error(from_heap(&mut own, &[], 0.01)), "no faces"),
    ];
    check(&table);
    assert!(cells.area(&foreign[0]).is_nan());
    // A body without faces has none to share
    assert!(common_face(&mut own, &empty, &shared).unwrap().mesh.triangles.is_empty());
    assert!(join_sheets(&mut own, &[]).unwrap().is_empty());
    assert!(with_common_faces(&mut own, &[]).unwrap().0.is_empty());
    assert!(divide_curves(&shapes, &[], &[&good]).unwrap().is_empty());
    assert!(together(&[]).mesh.triangles.is_empty());
    // A cone to show that its own numbers still work
    let tip = cone(&mut own, End { centre: Vec3::ZERO, radius: 1.0 }, End { centre: Vec3::Z, radius: 0.0 });
    assert!(divide(&mut own, &[&tip.unwrap()]).is_ok());
}
