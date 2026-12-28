// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The roundings against OpenCascade, OpenSCAD and the formulas: the cases of `kernel/cases/judged/roundings.txt`,
//! made by `kernel/cases/judges/ops/roundings.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Edge, Shapes, Topology, topology};
use feature::{Axis, Extrude, Radius, Revolve, Rounding, extrude, fillet, moved, revolve, turn};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: v(x, y, 0.0), ..Frame::WORLD }, radius }, start, end }
}

fn border(pieces: Vec<Segment>) -> Border {
    pieces.into_iter().enumerate().map(|(i, piece)| (i as u32, piece)).collect()
}

fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    border((0..corners.len()).map(|i| line(at(i), at(i + 1))).collect())
}

/// A rectangle from (0, 0) with a radius at each corner: (0, 0), (x, 0), (x, y), (0, y). A radius of 0 is sharp.
fn outline(x: f64, y: f64, r: [f64; 4]) -> Border {
    let at = |x, y| v(x, y, 0.0);
    let mut pieces = vec![line(at(r[0], 0.0), at(x - r[1], 0.0))];
    let turns = [(x - r[1], r[1], r[1], 1.5 * PI), (x - r[2], y - r[2], r[2], 0.0)];
    let sides = [(at(x, r[1]), at(x, y - r[2])), (at(x - r[2], y), at(r[3], y))];
    for ((a, b, radius, from), (start, end)) in turns.into_iter().zip(sides) {
        if radius > 0.0 {
            pieces.push(arc(a, b, radius, from, from + FRAC_PI_2));
        }
        pieces.push(line(start, end));
    }
    if r[3] > 0.0 {
        pieces.push(arc(r[3], y - r[3], r[3], FRAC_PI_2, PI));
    }
    pieces.push(line(at(0.0, y - r[3]), at(0.0, r[0])));
    if r[0] > 0.0 {
        pieces.push(arc(r[0], r[0], r[0], PI, 1.5 * PI));
    }
    border(pieces)
}

/// Borders raised along the z axis of a place, from `start` to `end`.
fn raised(shapes: &mut Shapes, place: Frame, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place, borders, start, end, taper: [0.0; 2], solid: true })
}

fn block(shapes: &mut Shapes, [x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> Result<Body> {
    let place = Frame { origin: v(a, b, c), ..Frame::WORLD };
    raised(shapes, place, &[polygon(&[(0.0, 0.0), (x, 0.0), (x, y), (0.0, y)])], 0.0, z)
}

/// The plane y = 0 with x along x and y along z.
fn upright() -> Frame {
    Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

fn middle(edge: &Edge) -> Vec3 {
    edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0)
}

fn spots(edge: &Edge) -> [Vec3; 5] {
    let Segment { ref curve, start, end } = edge.curve;
    [0.0, 0.25, 0.5, 0.75, 1.0].map(|share| curve.point(start + (end - start) * share))
}

/// The numbers of the edges whose middle passes a test.
fn edges(parts: &Topology, choose: impl Fn(Vec3) -> bool) -> Vec<u32> {
    let all = parts.edges.iter().enumerate();
    all.filter(|(_, edge)| choose(middle(edge))).map(|(number, _)| number as u32).collect()
}

fn one(parts: &Topology, place: Vec3) -> u32 {
    let found = edges(parts, |p| (p - place).length() < 1e-6);
    assert_eq!(found.len(), 1, "one edge with its middle at {place:?}");
    found[0]
}

fn constant(edges: Vec<u32>, radius: f64) -> Rounding {
    Rounding { edges, radius: Radius::Constant(radius), smooth: false }
}

fn along(edges: Vec<u32>, places: Vec<(f64, f64)>) -> Rounding {
    Rounding { edges, radius: Radius::Along(places), smooth: false }
}

fn places(case: &Case) -> Vec<(f64, f64)> {
    case.rows("places").iter().map(|row| (row[0], row[1])).collect()
}

/// The same law walked from the other end.
fn other_way(places: &[(f64, f64)]) -> Vec<(f64, f64)> {
    places.iter().rev().map(|&(share, radius)| (1.0 - share, radius)).collect()
}

fn done(shapes: &mut Shapes, body: &Body, parts: &Topology, roundings: &[Rounding]) -> Result<Ours> {
    let body = fillet(shapes, body, parts, roundings, true)?;
    ours::body(shapes, &body)
}

/// The turn of a case, when it has one: the matrix and the one that goes back.
fn turns(case: &Case) -> Result<(Matrix, Matrix)> {
    if !case.name.ends_with("turned") {
        return Ok((Matrix::IDENTITY, Matrix::IDENTITY));
    }
    let [x, y, z] = case.three("axis");
    let axis = Axis { origin: Vec3::ZERO, direction: v(x, y, z) * (1.0 / v(x, y, z).length()) };
    let angle = case.number("angle").to_radians();
    Ok((turn(&axis, angle)?, turn(&axis, -angle)?))
}

// ---- a) a chain that is inner in one part and outer in another ----

/// A plate whose upper edge at x = 0 is round from the start, and a block that stands out over it.
fn plate_block(shapes: &mut Shapes) -> Result<Body> {
    let at = |x, z| v(x, z, 0.0);
    let side = border(vec![
        line(at(-20.0, 0.0), at(0.0, 0.0)),
        line(at(0.0, 0.0), at(0.0, 7.0)),
        arc(-3.0, 7.0, 3.0, 0.0, FRAC_PI_2),
        line(at(-3.0, 10.0), at(-20.0, 10.0)),
        line(at(-20.0, 10.0), at(-20.0, 0.0)),
    ]);
    let plate = raised(shapes, upright(), &[side], -15.0, 15.0)?;
    let block = block(shapes, [30.0, 8.0, 12.0], [-20.0, -8.0, 4.0])?;
    body::join(shapes, &[&plate, &block])
}

fn mixed_block(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = plate_block(&mut shapes)?;
    let (there, back) = turns(case)?;
    let body = moved(&mut shapes, &body, &there)?;
    let parts = topology(&shapes, &body)?;
    let sides: &[f64] = if case.name == "mixed_both_sides" { &[0.0, -8.0] } else { &[0.0] };
    let chosen = edges(&parts, |p| {
        let p = back.point(p);
        let top = near(p.z, 10.0) && p.x < -3.0;
        let bend = p.x > -3.0 && p.x < -1e-6 && p.z > 7.0;
        let down = near(p.x, 0.0) && p.z > 4.0 && p.z < 7.0;
        let under = near(p.z, 4.0) && p.x > 0.1;
        let inner = (top || bend || down) && case.name != "mixed_outer_part";
        let outer = under && case.name != "mixed_inner_part";
        sides.iter().any(|&side| near(p.y, side)) && (inner || outer)
    });
    done(&mut shapes, &body, &parts, &[constant(chosen, case.number("r"))])
}

/// A disc whose upper edge at the height 4 runs up a cone, and a tab whose upper side is level with that edge.
fn mixed_tab(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let high = 4.0 + 4.0 * (PI / 6.0).tan();
    let side = polygon(&[(0.0, 0.0), (10.0, 0.0), (10.0, 4.0), (6.0, high), (0.0, high)]);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turned = Revolve { place: upright(), borders: &[side], axis, start: 0.0, end: TAU, solid: true };
    let disc = revolve(&mut shapes, &turned)?;
    let tab = block(&mut shapes, [4.0, 6.0, 4.0], [-2.0, 7.0, 0.0])?;
    let body = body::join(&shapes, &[&disc, &tab])?;
    let parts = topology(&shapes, &body)?;
    let chosen = edges(&parts, |p| near(p.z, 4.0) && near(p.x.hypot(p.y), 10.0));
    done(&mut shapes, &body, &parts, &[constant(chosen, case.number("r"))])
}

/// A disc with a rounded rim, and a ring that hangs over it.
fn mixed_ring(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let disc = raised(&mut shapes, Frame::WORLD, &[border(vec![arc(0.0, 0.0, 20.0, 0.0, TAU)])], 0.0, 10.0)?;
    let parts = topology(&shapes, &disc)?;
    let rim = edges(&parts, |p| near(p.z, 10.0));
    let disc = fillet(&mut shapes, &disc, &parts, &[constant(rim, 3.0)], true)?;
    let hole = border(vec![arc(17.0, 0.0, 4.0, 0.0, TAU).reversed()]);
    let ring = [border(vec![arc(17.0, 0.0, 6.0, 0.0, TAU)]), hole];
    let ring = raised(&mut shapes, Frame::WORLD, &ring, 4.0, 14.0)?;
    let body = body::join(&shapes, &[&disc, &ring])?;
    let parts = topology(&shapes, &body)?;
    let mut chosen = Vec::new();
    for (number, edge) in parts.edges.iter().enumerate() {
        let all = spots(edge);
        if !all.iter().all(|p| ((p.x - 17.0).hypot(p.y) - 6.0).abs() < 1e-3) {
            continue;
        }
        let under = all.iter().all(|p| near(p.z, 4.0));
        let foot = !under && all.iter().all(|p| p.x.hypot(p.y) <= 20.0001 && p.z > 3.99 && p.z < 10.01);
        if foot || (under && case.name == "mixed_ring") {
            chosen.push(number as u32);
        }
    }
    done(&mut shapes, &body, &parts, &[constant(chosen, case.number("r"))])
}

// ---- b) a radius larger than that of the corner ----

fn corners(case: &Case) -> [f64; 4] {
    case.list("corners").try_into().expect("four radii")
}

fn wide_plate(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let [x, y, z] = case.three("size");
    // The refused case has no corners of its own.
    let radii = if case.name == "wide_too_large" { [3.0; 4] } else { corners(case) };
    let body = raised(&mut shapes, Frame::WORLD, &[outline(x, y, radii)], 0.0, z)?;
    let (there, back) = turns(case)?;
    let body = moved(&mut shapes, &body, &there)?;
    let parts = topology(&shapes, &body)?;
    let rim = edges(&parts, |p| near(back.point(p).z, z));
    done(&mut shapes, &body, &parts, &[constant(rim, case.number("r"))])
}

fn wide_pocket(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let [x, y, z] = case.three("size");
    let [a, b, c] = case.three("at");
    let outer = block(&mut shapes, case.three("block"), [0.0; 3])?;
    let place = Frame { origin: v(a, b, c), ..Frame::WORLD };
    // The tool stands out above the block.
    let hole = raised(&mut shapes, place, &[outline(x, y, corners(case))], 0.0, z)?;
    let body = body::cut(&shapes, &outer, &[&hole])?;
    let parts = topology(&shapes, &body)?;
    let floor = edges(&parts, |p| near(p.z, c));
    done(&mut shapes, &body, &parts, &[constant(floor, case.number("r"))])
}

// ---- c) three radii in one corner ----

/// The radii along the upper edge on the side x and on the side y.
fn pair(case: &Case) -> (f64, f64) {
    match case.name.starts_with("unequal_three") {
        true => (case.number("a"), case.number("b")),
        false => (case.number("r2"), case.number("r2")),
    }
}

fn unequal_box(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let size @ [x, y, z] = case.three("size");
    let body = block(&mut shapes, size, [0.0; 3])?;
    let (there, _) = turns(case)?;
    let body = moved(&mut shapes, &body, &there)?;
    let parts = topology(&shapes, &body)?;
    let at = |p: Vec3| one(&parts, there.point(p));
    let (a, b) = pair(case);
    let upright = constant(vec![at(v(x, y, z / 2.0))], case.number("r1"));
    let (side, back) = (at(v(x, y / 2.0, z)), at(v(x / 2.0, y, z)));
    let top = match a == b {
        true => vec![constant(vec![side, back], a)],
        false => vec![constant(vec![side], a), constant(vec![back], b)],
    };
    done(&mut shapes, &body, &parts, &[vec![upright], top].concat())
}

fn unequal_pocket(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let [x, y, z] = case.three("size");
    let [a, b, c] = case.three("at");
    let outer = block(&mut shapes, case.three("block"), [0.0; 3])?;
    let hole = block(&mut shapes, [x, y, z + 1.0], [a, b, c])?;
    let body = body::cut(&shapes, &outer, &[&hole])?;
    let parts = topology(&shapes, &body)?;
    let upright = constant(vec![one(&parts, v(a + x, b + y, c + z / 2.0))], case.number("r1"));
    let floor = vec![one(&parts, v(a + x, b + y / 2.0, c)), one(&parts, v(a + x / 2.0, b + y, c))];
    done(&mut shapes, &body, &parts, &[upright, constant(floor, case.number("r2"))])
}

fn all_edges(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let size @ [_, _, z] = case.three("size");
    let body = block(&mut shapes, size, [0.0; 3])?;
    let parts = topology(&shapes, &body)?;
    let uprights = edges(&parts, |p| near(p.z, z / 2.0));
    let loops = edges(&parts, |p| near(p.z, 0.0) || near(p.z, z));
    let roundings = [constant(uprights, case.number("r1")), constant(loops, case.number("r2"))];
    done(&mut shapes, &body, &parts, &roundings)
}

// ---- d) a radius that changes ----

/// A single straight edge, its law walked from x = 0.
fn changing_edge(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let [x, y, z] = case.three("size");
    let (body, at) = if case.name == "changing_inner_edge" {
        // An L in y and z, raised along x.
        let [cy, cz] = case.two("step");
        let across = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let side = polygon(&[(0.0, 0.0), (y, 0.0), (y, cz), (cy, cz), (cy, z), (0.0, z)]);
        (raised(&mut shapes, across, &[side], 0.0, x)?, v(x / 2.0, cy, cz))
    } else {
        (block(&mut shapes, [x, y, z], [0.0; 3])?, v(x / 2.0, y, z))
    };
    let parts = topology(&shapes, &body)?;
    let edge = one(&parts, at);
    let curve = &parts.edges[edge as usize].curve;
    let law = places(case);
    let law = if curve.curve.point(curve.start).x < x / 2.0 { law } else { other_way(&law) };
    done(&mut shapes, &body, &parts, &[along(vec![edge], law)])
}

/// A radius that changes around a full circle, from the angle 0 against the clock, as the case counts.
///
/// The curve of a full circle begins somewhere. So the body is made turned about the middle of the circle until the
/// angle 0 of the case lies there, and the result is turned back.
fn around(
    centre: Vec3,
    make: impl Fn(&mut Shapes, f64) -> Result<Body>,
    circle: impl Fn(Vec3) -> bool,
    law: Vec<(f64, f64)>,
) -> Result<Ours> {
    let mut turned = 0.0;
    for _ in 0..3 {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes, turned)?;
        let parts = topology(&shapes, &body)?;
        let found = edges(&parts, &circle);
        assert_eq!(found.len(), 1, "one full circle");
        let Segment { ref curve, start, end } = parts.edges[found[0] as usize].curve;
        let angle = |t: f64| (curve.point(t).y - centre.y).atan2(curve.point(t).x - centre.x);
        if (angle(start) - turned).abs() > 1e-9 {
            turned = angle(start);
            continue;
        }
        let against_the_clock = (angle(start + (end - start) * 1e-3) - turned).sin() > 0.0;
        let law = if against_the_clock { law } else { other_way(&law) };
        let body = fillet(&mut shapes, &body, &parts, &[along(found, law)], true)?;
        let axis = Axis { origin: centre, direction: Vec3::Z };
        let body = moved(&mut shapes, &body, &turn(&axis, -turned)?)?;
        return ours::body(&shapes, &body);
    }
    panic!("the curve of the circle begins at another angle each time");
}

fn changing_disc(case: &Case) -> Result<Ours> {
    let (radius, height) = (case.number("radius"), case.number("height"));
    let make = |shapes: &mut Shapes, _: f64| {
        raised(shapes, Frame::WORLD, &[border(vec![arc(0.0, 0.0, radius, 0.0, TAU)])], 0.0, height)
    };
    around(Vec3::ZERO, make, |p| near(p.z, height), places(case))
}

fn changing_pin(case: &Case) -> Result<Ours> {
    let size @ [_, _, z] = case.three("size");
    let [a, b] = case.two("at");
    let (radius, pin) = (case.number("radius"), case.number("pin"));
    let make = |shapes: &mut Shapes, turned: f64| {
        let plate = block(shapes, size, [0.0; 3])?;
        let axis = Axis { origin: v(a, b, z), direction: Vec3::Z };
        let plate = moved(shapes, &plate, &turn(&axis, turned)?)?;
        let pin = raised(shapes, Frame::WORLD, &[border(vec![arc(a, b, radius, 0.0, TAU)])], z - 1.0, z + pin)?;
        body::join(shapes, &[&plate, &pin])
    };
    let foot = |p: Vec3| near(p.z, z) && near((p.x - a).hypot(p.y - b), radius);
    around(v(a, b, z), make, foot, places(case))
}

/// Line, arc and line along a plate with one round upright, walked from (x, 0).
fn changing_chain(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let [x, y, z] = case.three("size");
    let r = case.number("radius");
    let body = raised(&mut shapes, Frame::WORLD, &[outline(x, y, [0.0, 0.0, r, 0.0])], 0.0, z)?;
    let parts = topology(&shapes, &body)?;
    let slant = r * (PI / 4.0).cos();
    let chain = vec![
        one(&parts, v(x, (y - r) / 2.0, z)),
        one(&parts, v(x - r + slant, y - r + slant, z)),
        one(&parts, v((x - r) / 2.0, y, z)),
    ];
    done(&mut shapes, &body, &parts, &[along(chain, places(case))])
}

fn rounded(case: &Case) -> Result<Ours> {
    let name = case.name.as_str();
    match name {
        "mixed_tab" | "mixed_tab_small" => mixed_tab(case),
        "mixed_ring" | "mixed_ring_inner" => mixed_ring(case),
        "unequal_pocket" => unequal_pocket(case),
        "unequal_all_edges" => all_edges(case),
        "changing_disc_rim" | "changing_disc_uneven" => changing_disc(case),
        "changing_pin_foot" => changing_pin(case),
        "changing_chain" => changing_chain(case),
        _ if name.starts_with("mixed_") => mixed_block(case),
        _ if name.starts_with("wide_pocket") => wide_pocket(case),
        _ if name.starts_with("wide_") => wide_plate(case),
        _ if name.starts_with("unequal_") => unequal_box(case),
        _ if name.starts_with("changing_") => changing_edge(case),
        _ => panic!("a case that this test does not know: {name}"),
    }
}

#[test]
fn roundings() {
    compare("roundings", rounded);
}
