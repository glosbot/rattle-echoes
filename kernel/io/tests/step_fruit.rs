// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turned arcs around the tips of their surface, as `feature::revolve` makes them: a lemon (the centre of the arc lies
//! across the axis) and an apple (on this side of it), whole and in pieces. A whole one has no edges at all, so the file
//! has to say which part of the ring it is. The writer has nothing to note: other programs read the same body.

use body::{Body, Shapes, faces, measure};
use feature::{Axis, Revolve, revolve};
use geom::{Curve, Frame, Segment};
use io::step;
use io::{Item, Part, Scene};
use num::Vec3;
use std::f64::consts::{FRAC_PI_2, TAU};

/// The outline between an arc around (`centre`, 0) and the axis y, from the tip at its one end to the other.
fn outline(centre: f64, radius: f64) -> Vec<(u32, Segment)> {
    let turn = (-centre / radius).acos();
    let frame = Frame { origin: Vec3::X * centre, ..Frame::WORLD };
    let arc = Segment { curve: Curve::Circle { frame, radius }, start: -turn, end: turn };
    let high = (radius * radius - centre * centre).sqrt();
    let axis = Curve::Line { origin: Vec3::Y * high, direction: -Vec3::Y };
    vec![(0, arc), (1, Segment { curve: axis, start: 0.0, end: 2.0 * high })]
}

fn check(name: &str, shapes: &Shapes, body: &Body, [volume, area]: [f64; 2]) -> Vec<String> {
    let items = vec![Item { name, part: 0, place: None }];
    let parts = vec![Part { name, body, look: None, faces: Vec::new() }];
    let scene = Scene { name, program: "test", shapes, looks: Vec::new(), parts, items };
    let made = step::model(&scene).unwrap();
    if !made.notes.is_empty() {
        return vec![format!("{name}: {:?}", made.notes)];
    }
    let bytes = step::write(&made.model, &step::Header::default()).unwrap();
    // For another program to look at
    if let Ok(folder) = std::env::var("STEP_WRITTEN") {
        std::fs::write(format!("{folder}/{name}.step"), &bytes).unwrap();
    }
    // Our reader makes the same body of the file. OpenCascade 7.8.1 reads the files that `STEP_WRITTEN` keeps with the
    // volumes and areas of our bodies, to 1e-7
    let back = step::read(&bytes).unwrap();
    let mut again = Shapes::default();
    let read = match faces::body(&mut again, &back.model.products[0].bodies[0]) {
        Ok(read) => measure(&again, &read).unwrap(),
        Err(error) => return vec![format!("{name}: {error}")],
    };
    if (read.volume / volume - 1.0).abs() > 1e-6 || (read.area / area - 1.0).abs() > 1e-5 {
        return vec![format!("{name}: read with {} mm³ and {} mm², not {volume} and {area}", read.volume, read.area)];
    }
    Vec::new()
}

/// The volume and the area of a turned outline: r is `centre` + `radius` cos a, and dz is `radius` cos a da. A piece that is
/// not a whole turn has two flat sides more.
fn size(centre: f64, radius: f64, turn: f64) -> [f64; 2] {
    let end = (-centre / radius).acos();
    let (sin, cos) = end.sin_cos();
    let square = end + sin * cos;
    let cube = 2.0 * sin - 2.0 / 3.0 * sin * sin * sin;
    let volume =
        turn * radius / 2.0 * (centre * centre * 2.0 * sin + 2.0 * centre * radius * square + radius * radius * cube);
    let skin = turn * radius * 2.0 * (centre * end + radius * sin);
    let side = radius * (centre * 2.0 * sin + radius * square);
    [volume, skin + if turn < TAU { 2.0 * side } else { 0.0 }]
}

#[test]
fn lemons_and_apples() {
    // The plane of the outline as it is, and lying with the axis flat: its tips are then on another side
    let lying = Frame { origin: Vec3::new(55.0, -48.0, 53.0), x: -Vec3::Y, y: Vec3::X, z: Vec3::Z };
    let fruits = [("lemon", -5.0, 10.0), ("apple", 10.0, 24.0), ("design_apple", 14.0, 27.0)];
    let turns = [("whole", 0.0, TAU), ("half", 0.0, TAU / 2.0), ("fifth", 0.0, TAU / 5.0)];
    let turns = turns.into_iter().chain([("quarter", 0.0, FRAC_PI_2), ("behind", TAU / 2.0, TAU)]);
    let mut wrong = Vec::new();
    for (turn, start, end) in turns {
        for (fruit, centre, radius) in fruits {
            for (lie, place) in [("flat", Frame::WORLD), ("lying", lying)] {
                let mut shapes = Shapes::default();
                let border = outline(centre, radius);
                let axis = Axis { origin: place.origin, direction: place.y };
                let borders = std::slice::from_ref(&border);
                let step = Revolve { place, borders, axis, start, end, solid: true };
                let body = revolve(&mut shapes, &step).unwrap();
                wrong.extend(check(
                    &format!("{fruit}_{turn}_{lie}"),
                    &shapes,
                    &body,
                    size(centre, radius, end - start),
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}
