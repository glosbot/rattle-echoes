// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::{circle, near, push, rectangle, v};
use body::{Body, Shapes, Topology, measure, topology};
use feature::{
    Axis, End, Operation, Radius, Rounding, Row, Step, circle as around, cone, feature_of, fillet, mirror, repeated,
    repeated_faces, rows, sphere,
};
use geom::{Frame, Surface};
use num::{Fault, Matrix, Result, Vec3};
use std::f64::consts::{PI, TAU};

fn block(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Body {
    push(shapes, Frame::WORLD, &[rectangle(v(low[0], low[1]), v(high[0], high[1]))], low[2], high[2]).unwrap()
}

/// The faces of a body that lie on no surface of another one.
fn new_faces(old: &Body, parts: &Topology) -> Vec<u32> {
    (0..parts.faces.len() as u32).filter(|f| !old.mesh.surfaces.contains(&parts.faces[*f as usize].surface)).collect()
}

fn shift(x: f64, y: f64, z: f64) -> Vec<Matrix> {
    vec![Matrix::IDENTITY, Matrix { origin: Vec3::new(x, y, z), ..Matrix::IDENTITY }]
}

/// Joins or cuts a tool, forgets it, and takes its faces to other places. Compares the volume that each copy adds, and
/// how many faces it brings.
fn again(shapes: &mut Shapes, base: &Body, tool: &Body, operation: Operation, places: &[Matrix], faces: usize) {
    let one = match operation {
        Operation::Join => body::join(shapes, &[base, tool]).unwrap(),
        _ => body::cut(shapes, base, &[tool]).unwrap(),
    };
    let parts = topology(shapes, &one).unwrap();
    let chosen = new_faces(base, &parts);
    assert_eq!(chosen.len(), faces);
    let features = feature_of(shapes, &one, &parts, &chosen).unwrap();
    assert_eq!((features.len(), features[0].operation), (1, operation));
    let all = repeated_faces(shapes, &one, &parts, &chosen, places).unwrap();
    assert_eq!(all.mesh.check(), Ok(()));
    // The same with the tool itself.
    let step = Step { tool, operation };
    let drawn = repeated(shapes, &one, &[step], places).unwrap();
    let [counted, by_hand] = [&all, &drawn].map(|body| topology(shapes, body).unwrap().faces.len());
    assert_eq!(counted, by_hand);
    let [base, one, all] = [base, &one, &all].map(|body| measure(shapes, body).unwrap().volume);
    near(all - base, (one - base) * places.len() as f64, 2e-5 * (one - base).abs());
}

#[test]
fn holes_pockets_and_bosses_on_flat_faces() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let pocket = block(&mut shapes, [3.0, 3.0, 6.0], [9.0, 12.0, 12.0]);
    again(&mut shapes, &plate, &pocket, Operation::Cut, &shift(20.0, 0.0, 0.0), 5);
    let end = |z: f64, radius: f64| End { centre: Vec3::new(8.0, 8.0, z), radius };
    let through = cone(&mut shapes, end(-1.0, 3.0), end(11.0, 3.0)).unwrap();
    again(&mut shapes, &plate, &through, Operation::Cut, &shift(20.0, 0.0, 0.0), 1);
    let boss = cone(&mut shapes, end(10.0, 5.0), end(14.0, 3.0)).unwrap();
    again(&mut shapes, &plate, &boss, Operation::Join, &shift(20.0, 0.0, 0.0), 2);
    // A blind hole of a drill with its tip.
    let (shaft, tip) = (
        cone(&mut shapes, end(5.0, 3.0), end(11.0, 3.0)).unwrap(),
        cone(&mut shapes, end(3.0, 0.0), end(5.0, 3.0)).unwrap(),
    );
    let drill = body::join(&shapes, &[&shaft, &tip]).unwrap();
    again(&mut shapes, &plate, &drill, Operation::Cut, &shift(20.0, 0.0, 0.0), 2);
    // A groove around an island: the cap has a hole.
    let (wide, inner) = (
        cone(&mut shapes, end(7.0, 6.0), end(12.0, 6.0)).unwrap(),
        cone(&mut shapes, end(6.0, 4.0), end(13.0, 4.0)).unwrap(),
    );
    let groove = body::cut(&shapes, &wide, &[&inner]).unwrap();
    again(&mut shapes, &plate, &groove, Operation::Cut, &shift(20.0, 0.0, 0.0), 3);
}

#[test]
fn slots_notches_and_steps_that_are_open_at_the_side() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let places = shift(20.0, 0.0, 0.0);
    // Open at the top and on one side, on both sides, and right through.
    for (low, high, faces) in [
        ([3.0, -1.0, 6.0], [9.0, 12.0, 12.0], 4),
        ([3.0, -1.0, 6.0], [9.0, 21.0, 12.0], 3),
        ([3.0, -1.0, -1.0], [9.0, 12.0, 12.0], 3),
    ] {
        let tool = block(&mut shapes, low, high);
        again(&mut shapes, &plate, &tool, Operation::Cut, &places, faces);
    }
    // A corner of the plate: its three old faces meet in the corner that is gone.
    let corner = block(&mut shapes, [-1.0, -1.0, 6.0], [4.0, 5.0, 11.0]);
    let place = mirror(&Frame { origin: v(30.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X }).unwrap();
    again(&mut shapes, &plate, &corner, Operation::Cut, &[Matrix::IDENTITY, place], 3);
}

/// The gap between two teeth of a gear: it ends in the round rim.
#[test]
fn gaps_around_a_round_disc() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let disc = cone(&mut shapes, end(0.0, 30.0), end(8.0, 30.0)).unwrap();
    let gap = block(&mut shapes, [24.0, -2.0, -1.0], [40.0, 2.0, 9.0]);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    again(&mut shapes, &disc, &gap, Operation::Cut, &around(&axis, 24, TAU, false).unwrap(), 3);
}

#[test]
fn features_on_round_faces() {
    let mut shapes = Shapes::default();
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let shaft = cone(&mut shapes, end(0.0, 10.0), end(80.0, 10.0)).unwrap();
    let across = |x: f64, z: f64| End { centre: Vec3::new(x, 0.0, z), radius: 3.0 };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turns = around(&axis, 3, TAU, false).unwrap();
    // A blind hole from the side, one right through, and a pin that stands on the shaft.
    let blind = cone(&mut shapes, across(5.5, 10.0), across(12.0, 10.0)).unwrap();
    again(&mut shapes, &shaft, &blind, Operation::Cut, &turns, 2);
    let through = cone(&mut shapes, across(-12.0, 10.0), across(12.0, 10.0)).unwrap();
    again(&mut shapes, &shaft, &through, Operation::Cut, &shift(0.0, 0.0, 20.0), 1);
    let pin = cone(&mut shapes, across(5.0, 10.0), across(15.0, 10.0)).unwrap();
    again(&mut shapes, &shaft, &pin, Operation::Join, &turns, 2);
    // A collar and a groove end twice around the shaft.
    let collar = cone(&mut shapes, end(10.0, 14.0), end(15.0, 14.0)).unwrap();
    again(&mut shapes, &shaft, &collar, Operation::Join, &shift(0.0, 0.0, 20.0), 3);
    let core = cone(&mut shapes, end(9.0, 7.0), end(16.0, 7.0)).unwrap();
    let ring = body::cut(&shapes, &collar, &[&core]).unwrap();
    again(&mut shapes, &shaft, &ring, Operation::Cut, &shift(0.0, 0.0, 20.0), 3);
    // Through a ball: both ends lie on the same face.
    let ball = sphere(&mut shapes, Vec3::Z * 10.0, 12.0).unwrap();
    let through = cone(&mut shapes, across(-13.0, 10.0), across(13.0, 10.0)).unwrap();
    let one = body::cut(&shapes, &ball, &[&through]).unwrap();
    let parts = topology(&shapes, &one).unwrap();
    let chosen = new_faces(&ball, &parts);
    let found = feature_of(&mut shapes, &one, &parts, &chosen).unwrap();
    let removed = 4.0 / 3.0 * PI * (12f64.powi(3) - (144.0f64 - 9.0).powf(1.5));
    near(measure(&shapes, &found[0].tool).unwrap().volume, removed, 2e-5 * removed);
}

#[test]
fn several_groups_and_what_is_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let pocket = block(&mut shapes, [3.0, 3.0, 6.0], [9.0, 9.0, 12.0]);
    let boss = push(&mut shapes, Frame::WORLD, &[circle(v(6.0, 15.0), 2.0)], 10.0, 13.0)?;
    let one = body::cut(&shapes, &plate, &[&pocket])?;
    let one = body::join(&shapes, &[&one, &boss])?;
    let parts = topology(&shapes, &one)?;
    let chosen = new_faces(&plate, &parts);
    let found = feature_of(&mut shapes, &one, &parts, &chosen)?;
    let mut operations: Vec<bool> = found.iter().map(|f| f.operation == Operation::Cut).collect();
    operations.sort();
    assert_eq!(operations, [false, true]);
    let places = rows(&Row { direction: Vec3::X, count: 4, spacing: 14.0, symmetric: false }, None)?;
    let all = repeated_faces(&mut shapes, &one, &parts, &chosen, &places)?;
    near(measure(&shapes, &all)?.volume, 12000.0 - 4.0 * 144.0 + 4.0 * 12.0 * PI, 0.05);
    // Only the floor of the pocket, only a wall, a whole side of the plate.
    let floor = |z: f64, f: &u32| parts.faces[*f as usize].centre.z == z && parts.faces[*f as usize].area < 1000.0;
    for wanted in [6.0, 8.0] {
        let some = chosen.iter().copied().find(|f| floor(wanted, f)).expect("a face");
        let error = feature_of(&mut shapes, &one, &parts, &[some]).unwrap_err();
        assert!(error.fault != Fault::Broken, "{wanted}: {error}");
    }
    let is_flat = |f: &u32| matches!(shapes.surfaces[parts.faces[*f as usize].surface as usize], Surface::Plane { .. });
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    assert!(all.iter().any(is_flat));
    assert_eq!(feature_of(&mut shapes, &one, &parts, &[]).unwrap_err().fault, Fault::Argument);
    assert_eq!(feature_of(&mut shapes, &one, &parts, &[99]).unwrap_err().fault, Fault::Argument);
    Ok(())
}

/// The walls alone say enough, as long as they hang together: the floor goes on under all of the pocket.
#[test]
fn a_pocket_is_known_by_its_walls() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let end = |y: f64, z: f64| End { centre: Vec3::new(8.0, y, z), radius: 4.0 };
    // Right through the side of the plate, and in the middle of it with an island.
    let half = cone(&mut shapes, end(0.0, 6.0), end(0.0, 14.0)).unwrap();
    let whole = cone(&mut shapes, end(10.0, 6.0), end(10.0, 14.0)).unwrap();
    let island = block(&mut shapes, [7.0, 9.0, 0.0], [9.0, 11.0, 20.0]);
    let ring = body::cut(&shapes, &whole, &[&island]).unwrap();
    for (tool, area) in [(&half, 8.0 * PI), (&whole, 16.0 * PI), (&ring, 0.0)] {
        let one = body::cut(&shapes, &plate, &[tool]).unwrap();
        let parts = topology(&shapes, &one).unwrap();
        let floor = |f: &u32| (parts.faces[*f as usize].centre.z - 6.0).abs() < 1e-9;
        let walls: Vec<u32> = new_faces(&plate, &parts).into_iter().filter(|f| !floor(f)).collect();
        let all = repeated_faces(&mut shapes, &one, &parts, &walls, &shift(20.0, 0.0, 0.0));
        if area == 0.0 {
            // Without the floor the walls around the island are a group of their own.
            assert_eq!(all.unwrap_err().fault, Fault::Refused);
            continue;
        }
        let all = all.unwrap();
        near(measure(&shapes, &all).unwrap().volume, 12000.0 - 8.0 * area, 1e-3);
        // Without the wall nothing says where the pocket ends.
        let floor: Vec<u32> = new_faces(&plate, &parts).into_iter().filter(floor).collect();
        let error = feature_of(&mut shapes, &one, &parts, &floor).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
}

/// A boss in one plane with one, two and three sides of its plate, and one as wide as the plate.
#[test]
fn bosses_flush_with_the_sides() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let places = shift(20.0, 0.0, 0.0);
    for (low, high, faces) in [([3.0, 0.0, 10.0], [9.0, 12.0, 15.0], 4), ([3.0, 0.0, 10.0], [9.0, 20.0, 15.0], 3)] {
        let tool = block(&mut shapes, low, high);
        again(&mut shapes, &plate, &tool, Operation::Join, &places, faces);
    }
    let place = mirror(&Frame { origin: v(30.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X }).unwrap();
    for (high, faces) in [([9.0, 12.0, 15.0], 3), ([9.0, 20.0, 15.0], 2)] {
        let tool = block(&mut shapes, [0.0, 0.0, 10.0], high);
        again(&mut shapes, &plate, &tool, Operation::Join, &[Matrix::IDENTITY, place], faces);
    }
}

/// A step across the whole end of a plate, and the corner of a plate with slanted ends: more than three planes around.
#[test]
fn steps_across_an_end() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let place = mirror(&Frame { origin: v(30.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X }).unwrap();
    let step = block(&mut shapes, [-1.0, -1.0, 6.0], [5.0, 21.0, 11.0]);
    again(&mut shapes, &plate, &step, Operation::Cut, &[Matrix::IDENTITY, place], 2);
    let border = crate::outlines::polygon(&[
        v(8.0, 0.0),
        v(52.0, 0.0),
        v(60.0, 10.0),
        v(52.0, 20.0),
        v(8.0, 20.0),
        v(0.0, 10.0),
    ]);
    let plate = push(&mut shapes, Frame::WORLD, &[border], 0.0, 10.0).unwrap();
    let step = block(&mut shapes, [-1.0, -1.0, 6.0], [12.0, 21.0, 11.0]);
    again(&mut shapes, &plate, &step, Operation::Cut, &[Matrix::IDENTITY, place], 2);
}

/// Notches, holes and pins that end in round faces, at angles that do not fit the facets: no thin film stays behind.
#[test]
fn no_film_stays_on_a_round_face() {
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let end = |x: f64, y: f64, z: f64, radius: f64| End { centre: Vec3::new(x, y, z), radius };
    let mut shapes = Shapes::default();
    let s = &mut shapes;
    let shaft = cone(s, end(0.0, 0.0, 0.0, 20.0), end(0.0, 0.0, 40.0, 20.0)).unwrap();
    let bore = cone(s, end(0.0, 0.0, -1.0, 15.0), end(0.0, 0.0, 41.0, 15.0)).unwrap();
    let pipe = body::cut(s, &shaft, &[&bore]).unwrap();
    let taper = cone(s, end(0.0, 0.0, 0.0, 15.0), end(0.0, 0.0, 40.0, 25.0)).unwrap();
    let ball = sphere(s, Vec3::Z * 20.0, 20.0).unwrap();
    let ring = feature::torus(s, &Axis { origin: Vec3::Z * 20.0, direction: Vec3::Z }, 20.0, 6.0).unwrap();
    let hole = cone(s, end(12.0, 1.0, 20.0, 2.0), end(40.0, 1.0, 20.0, 2.0)).unwrap();
    let deep = cone(s, end(20.0, 1.0, 20.0, 2.0), end(40.0, 1.0, 20.0, 2.0)).unwrap();
    let pin = cone(s, end(12.0, 1.0, 20.0, 2.0), end(30.0, 4.0, 25.0, 2.0)).unwrap();
    let groove = block(s, [15.0, -2.0, 30.0], [30.0, 2.0, 50.0]);
    let bite = cone(s, end(18.0, 0.0, 30.0, 3.0), end(18.0, 0.0, 50.0, 3.0)).unwrap();
    let rib = block(s, [15.0, -2.0, 10.0], [24.0, 2.0, 50.0]);
    for (base, tool, operation, count) in [
        (&shaft, &hole, Operation::Cut, 12),
        (&shaft, &groove, Operation::Cut, 7),
        (&shaft, &bite, Operation::Cut, 7),
        (&pipe, &hole, Operation::Cut, 12),
        (&taper, &hole, Operation::Cut, 7),
        (&ball, &hole, Operation::Cut, 5),
        (&ring, &deep, Operation::Cut, 5),
        (&shaft, &pin, Operation::Join, 5),
        (&shaft, &bite, Operation::Join, 7),
        (&shaft, &rib, Operation::Join, 7),
    ] {
        let one = match operation {
            Operation::Join => body::join(s, &[base, tool]).unwrap(),
            _ => body::cut(s, base, &[tool]).unwrap(),
        };
        let parts = topology(s, &one).unwrap();
        let places = around(&axis, count, TAU, false).unwrap();
        let all = repeated_faces(s, &one, &parts, &new_faces(base, &parts), &places).unwrap();
        let drawn = repeated(s, &one, &[Step { tool, operation }], &places).unwrap();
        let [a, b] = [&all, &drawn].map(|body| {
            let faces = topology(s, body).unwrap().faces.len();
            (measure(s, body).unwrap().volume, faces, body::pieces(body).unwrap().len())
        });
        near(a.0, b.0, 1e-2);
        assert_eq!((a.1, a.2), (b.1, 1));
    }
}

/// Bosses with holes that go on into the plate: through it, blind, and under a side with which the boss is flush.
#[test]
fn a_boss_with_its_hole() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let end = |x: f64, y: f64, z: f64, radius: f64| End { centre: Vec3::new(x, y, z), radius };
    let round = cone(&mut shapes, end(8.0, 10.0, 10.0, 6.0), end(8.0, 10.0, 16.0, 5.0)).unwrap();
    let flush = block(&mut shapes, [3.0, 0.0, 10.0], [13.0, 12.0, 16.0]);
    let through = cone(&mut shapes, end(8.0, 9.0, -1.0, 2.0), end(8.0, 9.0, 17.0, 2.0)).unwrap();
    let blind = cone(&mut shapes, end(8.0, 9.0, 4.0, 2.0), end(8.0, 9.0, 17.0, 2.0)).unwrap();
    for (boss, hole, faces) in [(&round, &through, 3), (&round, &blind, 4), (&flush, &blind, 6)] {
        let one = body::join(&shapes, &[&plate, boss]).unwrap();
        let one = body::cut(&shapes, &one, &[hole]).unwrap();
        let parts = topology(&shapes, &one).unwrap();
        let chosen = new_faces(&plate, &parts);
        assert_eq!(chosen.len(), faces);
        let found = feature_of(&mut shapes, &one, &parts, &chosen).unwrap();
        assert_eq!(found.iter().map(|f| f.operation).collect::<Vec<_>>(), [Operation::Join, Operation::Cut]);
        let places = [shift(18.0, 0.0, 0.0), shift(36.0, 0.0, 0.0)[1..].to_vec()].concat();
        let all = repeated_faces(&mut shapes, &one, &parts, &chosen, &places).unwrap();
        let steps = [Step { tool: boss, operation: Operation::Join }, Step { tool: hole, operation: Operation::Cut }];
        let drawn = repeated(&mut shapes, &one, &steps, &places).unwrap();
        let [a, b] =
            [&all, &drawn].map(|body| (measure(&shapes, body).unwrap().volume, topology(&shapes, body).unwrap()));
        near(a.0, b.0, 1e-3);
        assert_eq!((a.1.faces.len(), a.1.edges.len()), (b.1.faces.len(), b.1.edges.len()));
    }
}

/// Pockets and bosses whose edges are rounded, also where they pass smoothly into the faces around them.
#[test]
fn rounded_pockets_and_bosses() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [0.0; 3], [60.0, 20.0, 10.0]);
    let disc =
        cone(&mut shapes, End { centre: Vec3::ZERO, radius: 25.0 }, End { centre: Vec3::Z * 10.0, radius: 25.0 });
    let disc = disc.unwrap();
    let end = |x: f64, z: f64| End { centre: Vec3::new(x, 10.0, z), radius: 5.0 };
    let square = block(&mut shapes, [3.0, 4.0, 5.0], [13.0, 16.0, 12.0]);
    let round = cone(&mut shapes, end(8.0, 5.0), end(8.0, 14.0)).unwrap();
    let raised = cone(&mut shapes, end(8.0, 8.0), end(8.0, 14.0)).unwrap();
    let turns = around(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 5, TAU, false).unwrap();
    let row = rows(&Row { direction: Vec3::X, count: 3, spacing: 20.0, symmetric: false }, None).unwrap();
    for (base, tool, operation, places) in [
        (&plate, &square, Operation::Cut, &row),
        (&plate, &raised, Operation::Join, &row),
        (&plate, &round, Operation::Cut, &row),
        (&disc, &raised, Operation::Join, &turns),
    ] {
        let one = match operation {
            Operation::Join => body::join(&shapes, &[base, tool]).unwrap(),
            _ => body::cut(&shapes, base, &[tool]).unwrap(),
        };
        let parts = topology(&shapes, &one).unwrap();
        let new = new_faces(base, &parts);
        // Around the square pocket the rim stays sharp: inner and outer roundings in one corner are not written yet.
        let most = if std::ptr::eq(tool, &square) { 2 } else { 1 };
        let chosen = |e: &u32| parts.edges[*e as usize].faces.iter().filter(|f| new.contains(f)).count() >= most;
        let edges = (0..parts.edges.len() as u32).filter(chosen);
        let rounding = Rounding { edges: edges.collect(), radius: Radius::Constant(1.0), smooth: false };
        let one = fillet(&mut shapes, &one, &parts, &[rounding], true).unwrap();
        let parts = topology(&shapes, &one).unwrap();
        let chosen = new_faces(base, &parts);
        let all = repeated_faces(&mut shapes, &one, &parts, &chosen, places).unwrap();
        let [before, after, all_faces] = [base, &one, &all].map(|b| topology(&shapes, b).unwrap().faces.len());
        assert_eq!(all_faces - before, places.len() * (after - before));
        let [before, one, all] = [base, &one, &all].map(|b| measure(&shapes, b).unwrap().volume);
        near(all - before, places.len() as f64 * (one - before), 2e-3);
    }
}
