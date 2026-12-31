// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that cross themselves, and sound ones that only touch themselves or nearly do.

mod ends;
mod shapes;

use body::{Body, SelfCrossing, Shapes, crosses_itself, cut, join, topology, uncrossed};
use feature::{Axis, End, cone, moved, sphere, torus};
use geom::crossing::{Area, surfaces};
use num::{Fault, Vec3};
use shapes::{block, heap, places, triangles, v};
use std::time::Instant;

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

fn ring(shapes: &mut Shapes, origin: Vec3, direction: Vec3, major: f64, minor: f64) -> Body {
    torus(shapes, &Axis { origin, direction }, major, minor).unwrap()
}

fn total(found: &[SelfCrossing]) -> f64 {
    found.iter().map(|line| line.length).sum()
}

fn sound(shapes: &Shapes, body: &Body, name: &str) {
    let found = crosses_itself(shapes, body).unwrap();
    assert!(found.is_empty(), "{name}: {found:?}");
    uncrossed(shapes, body).unwrap();
}

/// A block of 10 mm whose corner at 10, 10, 10 went to `tip`, with its flat faces divided from there.
fn pulled(shapes: &mut Shapes, tip: Vec3) -> Body {
    let mut points: Vec<Vec3> =
        (0..8).map(|i| v(f64::from(i & 1), f64::from(i >> 1 & 1), f64::from(i >> 2)) * 10.0).collect();
    points[7] = tip;
    let list = [
        [0, 2, 3],
        [0, 3, 1],
        [0, 1, 5],
        [0, 5, 4],
        [0, 4, 6],
        [0, 6, 2],
        [7, 6, 4],
        [7, 4, 5],
        [7, 5, 1],
        [7, 1, 3],
        [7, 3, 2],
        [7, 2, 6],
    ];
    triangles(shapes, &points, &list)
}

#[test]
fn a_corner_pulled_through_the_opposite_face() {
    let mut shapes = Shapes::default();
    let tip = v(4.0, 5.0, -3.0);
    let body = pulled(&mut shapes, tip);
    let found = crosses_itself(&shapes, &body).unwrap();
    // The six ways from the tip to its neighbours pass z = 0 in the corners of a polygon, which is the crossing line
    let ring = [(0, 1, 1), (0, 0, 1), (1, 0, 1), (1, 0, 0), (1, 1, 0), (0, 1, 0)];
    let at = |(x, y, z): (i32, i32, i32)| {
        let end = v(f64::from(x), f64::from(y), f64::from(z)) * 10.0;
        tip + (end - tip) * (3.0 / (end.z + 3.0))
    };
    // The third and the fourth of its sides are edges of the bottom itself, and there nothing crosses
    let wanted: f64 = [0, 1, 2, 5].map(|i| (at(ring[(i + 1) % 6]) - at(ring[i])).length()).iter().sum();
    let own: f64 = found.iter().filter(|line| line.at.z.abs() < 1e-9).map(|line| line.length).sum();
    assert!((own - wanted).abs() < 1e-6, "{own} {wanted}: {found:#?}");
    let text = uncrossed(&shapes, &body).unwrap_err();
    assert_eq!(text.fault, Fault::Refused);
    assert!(text.text.contains("goes through itself"), "{}", text.text);
    let faces = topology(&shapes, &body).unwrap().faces.len() as u32;
    assert!(found.iter().all(|line| line.faces[0] <= line.faces[1] && line.faces[1] < faces));
    // Pulled less far it is sound, up to a hair above the bottom
    for z in [5.0, 0.1, 1e-4] {
        let body = pulled(&mut shapes, v(4.0, 5.0, z));
        sound(&shapes, &body, "above the bottom");
    }
}

/// Over the outline 0,0 - 10,10 - 10,0 - 0,10, which crosses itself in the middle.
#[test]
fn a_prism_over_an_eight() {
    let mut shapes = Shapes::default();
    let outline = [(0.0, 0.0), (10.0, 10.0), (10.0, 0.0), (0.0, 10.0)];
    let points: Vec<Vec3> = [0.0, 7.0].iter().flat_map(|z| outline.map(|(x, y)| v(x, y, *z))).collect();
    let mut list = vec![[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]];
    for i in 0..4 {
        let k = (i + 1) % 4;
        list.extend([[i, k, k + 4], [i, k + 4, i + 4]]);
    }
    let body = triangles(&mut shapes, &points, &list);
    let found = crosses_itself(&shapes, &body).unwrap();
    println!("{found:#?}");
    let upright: Vec<_> = found.iter().filter(|line| (line.at - v(5.0, 5.0, line.at.z)).length() < 1e-9).collect();
    assert!(upright.iter().any(|line| (line.length - 7.0).abs() < 1e-9), "{found:?}");
}

#[test]
fn two_rings_in_one_mesh() {
    let mut shapes = Shapes::default();
    let one = ring(&mut shapes, Vec3::ZERO, Vec3::Z, 10.0, 2.0);
    let two = ring(&mut shapes, v(19.5, 0.0, 1.0), Vec3::Y, 9.0, 1.5);
    let found = crosses_itself(&shapes, &heap(&[&one, &two])).unwrap();
    // The curves of the exact rings
    let [a, b] = [&one, &two].map(|body| Area::whole(shapes.surfaces[body.mesh.surfaces[0] as usize].clone()));
    let curves = surfaces(&a, &b, 1e-6).unwrap();
    let wanted: f64 = curves.lines.iter().map(|line| line.segment.length()).sum();
    assert_eq!(found.len(), curves.lines.len());
    assert!((total(&found) - wanted).abs() < 2e-3 * wanted, "{} {wanted}", total(&found));
    for line in &found {
        assert_eq!(line.faces, [0, 1]);
        let far = |line: &geom::crossing::Line| {
            let t = line.segment.nearest(found[0].at);
            (line.segment.curve.point(t) - found[0].at).length()
        };
        assert!(curves.lines.iter().map(far).fold(f64::INFINITY, f64::min) < 1e-5);
    }
    // Linked like a chain they are sound
    let two = ring(&mut shapes, v(10.0, 0.0, 0.0), Vec3::Y, 10.0, 2.0);
    sound(&shapes, &heap(&[&one, &two]), "linked rings");
}

#[test]
fn two_blocks_that_overlap_and_end_in_one_plane() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    // No side of the one goes through the inside of a side of the other: all of them only meet at edges
    let two = block(&mut shapes, v(5.0, 0.0, 0.0), v(15.0, 10.0, 10.0));
    let found = crosses_itself(&shapes, &heap(&[&one, &two])).unwrap();
    println!("{found:#?}");
    assert!(!found.is_empty());
    // Twice the same body lies on itself everywhere
    assert!(!crosses_itself(&shapes, &heap(&[&one, &one])).unwrap().is_empty());
    // By less than a face can be off nothing is found, by a little more it is
    for (by, count) in [(1e-7, false), (1e-5, true), (1e-3, true)] {
        let two = block(&mut shapes, v(10.0 - by, 2.0, 2.0), v(20.0, 8.0, 8.0));
        let found = crosses_itself(&shapes, &heap(&[&one, &two])).unwrap();
        assert_eq!(!found.is_empty(), count, "{by}: {found:?}");
    }
}

#[test]
fn what_only_touches_is_sound() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    sound(&shapes, &one, "a block");
    for (name, low, high) in [
        ("an edge", v(10.0, 10.0, 0.0), v(20.0, 20.0, 10.0)),
        ("a part of an edge", v(10.0, 10.0, 3.0), v(20.0, 20.0, 15.0)),
        ("a corner", v(10.0, 10.0, 10.0), v(20.0, 20.0, 20.0)),
        ("a whole face", v(10.0, 0.0, 0.0), v(20.0, 10.0, 10.0)),
        ("a part of a face", v(10.0, 2.0, 3.0), v(20.0, 7.0, 12.0)),
        ("an edge in a face", v(3.0, 2.0, 10.0), v(6.0, 7.0, 12.0)),
        ("a gap", v(10.0001, 0.0, 0.0), v(20.0, 10.0, 10.0)),
        ("a corner in a gap", v(10.0001, 9.0, 9.0), v(20.0, 20.0, 20.0)),
    ] {
        let two = block(&mut shapes, low, high);
        sound(&shapes, &heap(&[&one, &two]), name);
        let joined = join(&shapes, &[&one, &two]).unwrap();
        sound(&shapes, &joined, name);
    }
    // A corner in the middle of a face, and one a hair too deep
    let tent = |shapes: &mut Shapes, low: f64| {
        let points = [v(4.0, 5.0, low), v(9.0, 5.0, 20.0), v(1.0, 9.0, 20.0), v(2.0, 1.0, 20.0)];
        triangles(shapes, &points, &[[0, 2, 1], [0, 3, 2], [0, 1, 3], [1, 2, 3]])
    };
    let standing = tent(&mut shapes, 10.0);
    sound(&shapes, &heap(&[&one, &standing]), "a corner in a face");
    let deep = tent(&mut shapes, 9.999);
    assert!(!crosses_itself(&shapes, &heap(&[&one, &deep])).unwrap().is_empty());
}

#[test]
fn round_bodies_that_touch_are_sound() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-20.0, -20.0, 0.0), v(20.0, 20.0, 8.0));
    let hole = |shapes: &mut Shapes, radius: f64| {
        let tool = rod(shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 9.0), radius);
        cut(shapes, &plate, &[&tool]).unwrap()
    };
    let standing = rod(&mut shapes, v(0.0, 0.0, 8.0), v(0.0, 0.0, 20.0), 5.0);
    sound(&shapes, &heap(&[&plate, &standing]), "a rod on a plate");
    let lying = rod(&mut shapes, v(-15.0, 0.0, 13.0), v(15.0, 0.0, 13.0), 5.0);
    sound(&shapes, &heap(&[&plate, &lying]), "a rod that lies on a plate");
    let ball = sphere(&mut shapes, v(0.0, 0.0, 14.0), 6.0).unwrap();
    sound(&shapes, &heap(&[&plate, &ball]), "a ball on a plate");
    let pin = rod(&mut shapes, v(0.0, 0.0, -3.0), v(0.0, 0.0, 11.0), 5.0);
    for gap in [0.0, 1e-4, 1e-3] {
        let around = hole(&mut shapes, 5.0 + gap);
        sound(&shapes, &heap(&[&around, &pin]), &format!("a pin in its hole with a gap of {gap}"));
    }
    let across = rod(&mut shapes, v(0.0, -15.0, 23.0), v(0.0, 15.0, 23.0), 5.0);
    sound(&shapes, &heap(&[&lying, &across]), "two rods across each other");
    let beside = rod(&mut shapes, v(-12.0, 10.0, 13.0), v(12.0, 10.0, 13.0), 5.0);
    sound(&shapes, &heap(&[&lying, &beside]), "two rods beside each other");
}

/// By less than the facets of the walls lie beside them.
#[test]
fn round_bodies_that_overlap_by_a_hair() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, v(-20.0, -20.0, 0.0), v(20.0, 20.0, 8.0));
    for by in [1e-4, 5e-4, 0.01] {
        let lying = rod(&mut shapes, v(-15.0, 0.0, 13.0 - by), v(15.0, 0.0, 13.0 - by), 5.0);
        let found = crosses_itself(&shapes, &heap(&[&plate, &lying])).unwrap();
        assert!(!found.is_empty(), "a rod {by} mm deep in a plate");
        let above = rod(&mut shapes, v(-15.0, 0.0, 13.0), v(15.0, 0.0, 13.0), 5.0);
        let beside = rod(&mut shapes, v(-12.0, 10.0 - by, 13.0), v(12.0, 10.0 - by, 13.0), 5.0);
        let found = crosses_itself(&shapes, &heap(&[&above, &beside])).unwrap();
        assert!(!found.is_empty(), "two rods that overlap by {by} mm");
        let ball = sphere(&mut shapes, v(1.0, 2.0, 14.0 - by), 6.0).unwrap();
        let found = crosses_itself(&shapes, &heap(&[&plate, &ball])).unwrap();
        assert!(!found.is_empty(), "a ball {by} mm deep in a plate");
        let tool = rod(&mut shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 9.0), 5.0);
        let around = cut(&shapes, &plate, &[&tool]).unwrap();
        let pin = rod(&mut shapes, v(0.0, 0.0, -3.0), v(0.0, 0.0, 11.0), 5.0 + by);
        let found = crosses_itself(&shapes, &heap(&[&around, &pin])).unwrap();
        assert!(!found.is_empty(), "a pin {by} mm too thick");
    }
}

#[test]
fn the_same_answer_in_ten_places() {
    let mut shapes = Shapes::default();
    let one = ring(&mut shapes, Vec3::ZERO, Vec3::Z, 10.0, 2.0);
    let two = ring(&mut shapes, v(19.5, 0.0, 1.0), Vec3::Y, 9.0, 1.5);
    let plate = block(&mut shapes, v(-20.0, -20.0, 0.0), v(20.0, 20.0, 8.0));
    let lying = rod(&mut shapes, v(-15.0, 0.0, 13.0), v(15.0, 0.0, 13.0), 5.0);
    let flush = block(&mut shapes, v(0.0, -20.0, 0.0), v(30.0, 20.0, 8.0));
    let edge = block(&mut shapes, v(20.0, 20.0, 0.0), v(30.0, 30.0, 8.0));
    let bodies = [
        ("rings", heap(&[&one, &two])),
        ("a pulled corner", pulled(&mut shapes, v(4.0, 5.0, -3.0))),
        ("blocks", heap(&[&plate, &flush])),
        ("a rod on a plate", heap(&[&plate, &lying])),
        ("an edge", heap(&[&plate, &edge])),
    ];
    for (name, body) in &bodies {
        let here = crosses_itself(&shapes, body).unwrap();
        for place in places() {
            let mut table = shapes.clone();
            let there = moved(&mut table, body, &place).unwrap();
            let there = crosses_itself(&table, &there).unwrap();
            let faces = |found: &[SelfCrossing]| found.iter().map(|line| line.faces).collect::<Vec<_>>();
            assert_eq!(faces(&here), faces(&there), "{name}");
            let (a, b) = (total(&here), total(&there));
            assert!((a - b).abs() <= 1e-6 * a, "{name}: {a} {b}");
        }
    }
}

#[test]
fn wrong_input_is_an_error() {
    let mut shapes = Shapes::default();
    let mut body = block(&mut shapes, Vec3::ZERO, v(10.0, 10.0, 10.0));
    assert!(crosses_itself(&shapes, &Body { mesh: body::Mesh::default(), solid: true }).unwrap().is_empty());
    assert_eq!(crosses_itself(&Shapes::default(), &body).unwrap_err().fault, Fault::Broken);
    body.mesh.triangles.pop();
    body.mesh.surfaces.pop();
    assert_eq!(crosses_itself(&shapes, &body).unwrap_err().fault, Fault::Broken);
    // Open as a surface body it is sound
    body.solid = false;
    assert!(crosses_itself(&shapes, &body).unwrap().is_empty());
}

/// Two sheets as one surface body: across each other, and one that ends on the other.
#[test]
fn surface_bodies() {
    let mut shapes = Shapes::default();
    let sheet = |shapes: &mut Shapes, corners: [Vec3; 4]| {
        let body = triangles(shapes, &corners, &[[0, 1, 2], [0, 2, 3]]);
        Body { solid: false, ..body }
    };
    let level = sheet(&mut shapes, [v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0), v(10.0, 10.0, 0.0), v(0.0, 10.0, 0.0)]);
    let upright = |shapes: &mut Shapes, low: f64| {
        sheet(shapes, [v(2.0, 3.0, low), v(8.0, 3.0, low), v(8.0, 3.0, 5.0), v(2.0, 3.0, 5.0)])
    };
    let through = upright(&mut shapes, -4.0);
    let found = crosses_itself(&shapes, &heap(&[&level, &through])).unwrap();
    assert!(found.len() == 1 && (found[0].length - 6.0).abs() < 1e-9, "{found:?}");
    let standing = upright(&mut shapes, 0.0);
    sound(&shapes, &heap(&[&level, &standing]), "a sheet that stands on another one");
    let above = sheet(&mut shapes, [v(5.0, 5.0, 0.0), v(15.0, 5.0, 0.0), v(15.0, 15.0, 0.0), v(5.0, 15.0, 0.0)]);
    sound(&shapes, &heap(&[&level, &above]), "a sheet that lies on another one");
}

#[test]
fn a_large_body_takes_a_few_seconds() {
    let mut shapes = Shapes::default();
    let one = sphere(&mut shapes, Vec3::ZERO, 105.0).unwrap();
    let two = sphere(&mut shapes, v(0.0, 0.0, 1.0), 103.5).unwrap();
    let both = heap(&[&one, &two]);
    for (name, body, count) in [("sound", &both, 0), ("cut", &heap(&[&one, &moved_up(&mut shapes, &two)]), 1)] {
        let start = Instant::now();
        let found = crosses_itself(&shapes, body).unwrap();
        println!("{name}: {} triangles in {:.2} s", body.mesh.triangles.len(), start.elapsed().as_secs_f64());
        assert_eq!(found.len(), count);
        // The spheres x² + y² + z² = 105² and x² + y² + (z - 4)² = 103.5² cross in a circle
        for line in found {
            let z = (105.0_f64.powi(2) - 103.5_f64.powi(2) + 16.0) / 8.0;
            let wanted = std::f64::consts::TAU * (105.0_f64.powi(2) - z * z).sqrt();
            assert!((line.length - wanted).abs() < 1e-2 * wanted, "{} {wanted}", line.length);
            assert!((line.at.z - z).abs() < 1e-6);
        }
    }
}

fn moved_up(shapes: &mut Shapes, body: &Body) -> Body {
    let place = num::Matrix { origin: v(0.0, 0.0, 3.0), ..num::Matrix::IDENTITY };
    moved(shapes, body, &place).unwrap()
}
