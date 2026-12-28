// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round bodies that touch a wall or each other along a line, a thousandth of a millimetre apart, or as deep in each
//! other. The exact volumes and areas come from the formulas for pieces of a circle.

use crate::grid::Maker;
use crate::shapes::v;
use body::{Body, Mesh, cut, intersect, join, measure, pieces};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// How long all bodies are.
const LONG: f64 = 40.0;

fn placed(x: f64, tilted: bool) -> Frame {
    if !tilted {
        return Frame { origin: v(x, 0.0, 0.0), ..Frame::WORLD };
    }
    let frame = Frame::new(v(3.0, -7.0, 11.0), v(0.3, -0.5, 0.8), v(1.0, 0.2, 0.1)).unwrap();
    Frame { origin: frame.point(v(x, 0.0, 0.0)), ..frame }
}

/// What two bodies have in common: its volume, how much of the surface of either one is around it, and how much of the
/// surface they share, looking the same way.
#[derive(Clone, Copy, Debug)]
struct Common {
    volume: f64,
    sides: [f64; 2],
    ends: f64,
}

const NOTHING: Common = Common { volume: 0.0, sides: [0.0; 2], ends: 0.0 };

/// The same for two straight bodies between the same two planes, from what they have in common seen along the axis: its
/// size and the lengths of its border on either body.
fn straight(size: f64, sides: [f64; 2]) -> Common {
    Common { volume: size * LONG, sides: sides.map(|side| side * LONG), ends: 2.0 * size }
}

/// The piece of a circle beyond a chord at this distance from its middle: its size and the length of its arc.
fn piece(radius: f64, distance: f64) -> (f64, f64) {
    let half = (distance / radius).clamp(-1.0, 1.0).acos();
    (radius * radius * (half - half.sin() * half.cos()), 2.0 * half * radius)
}

/// Joins, cuts both ways and intersects, and compares volume and area.
fn compare(name: &str, make: &Maker, bodies: [&Body; 2], shared: Common) -> Vec<String> {
    let of = |body: &Body| match measure(&make.shapes, body) {
        Ok(found) => (found.volume, found.area),
        // Nothing is left.
        Err(_) if body.mesh.triangles.is_empty() => (0.0, 0.0),
        Err(error) => panic!("{name}: {error}"),
    };
    let [a, b] = bodies.map(of);
    let Common { volume, sides: [own, other], ends } = shared;
    let shapes = &make.shapes;
    let cases = [
        ("join", join(shapes, &bodies), a.0 + b.0 - volume, a.1 + b.1 - own - other - ends),
        ("cut", cut(shapes, bodies[0], &[bodies[1]]), a.0 - volume, a.1 - own + other - ends),
        ("cut back", cut(shapes, bodies[1], &[bodies[0]]), b.0 - volume, b.1 - other + own - ends),
        ("common", intersect(shapes, bodies[0], bodies[1]), volume, own + other + ends),
    ];
    let mut wrong = Vec::new();
    for (operation, result, volume, area) in cases {
        match result {
            Err(error) => wrong.push(format!("{name}, {operation}: {error}")),
            Ok(result) => {
                let found = of(&result);
                if (found.0 - volume).abs() > 1e-3 || (found.1 - area).abs() > 0.02 {
                    wrong.push(format!("{name}, {operation}: {found:.5?} instead of {:.5?}", (volume, area)));
                }
            }
        }
    }
    wrong
}

const GAPS: [f64; 3] = [0.0, 0.001, -0.001];

#[test]
fn a_rod_beside_a_wall() {
    let mut wrong = Vec::new();
    // The last one has a corner so close beside the line of touch that it seems to lie in the wall.
    let rods = [(96, 0.0, false), (96, 0.02, true), (140, 0.013, false), (211, 0.4, true), (96, 0.0003, false)];
    for (sides, turn, tilted) in rods {
        for gap in GAPS {
            // The rod stands beside the block, or in it at its side.
            for inside in [false, true] {
                let mut make = Maker::new(placed(0.0, tilted), 9.0, 0.0);
                let rod = make.rod(sides, turn, 0.0, LONG);
                let wall = 9.0 + gap;
                let [low, high] = if inside { [-30.0, wall] } else { [wall, 30.0] };
                let base = [(low, -20.0), (high, -20.0), (high, 20.0), (low, 20.0)];
                let block = make.body(&base, 0.0, LONG);
                // The piece of the rod beyond the wall, if there is one.
                let (size, arc) = piece(9.0, wall);
                let chord = 2.0 * (81.0 - wall * wall).max(0.0).sqrt();
                let lens = match inside {
                    false if gap < 0.0 => straight(size, [chord, arc]),
                    false => NOTHING,
                    true => straight(81.0 * PI - size, [chord, 9.0 * TAU - arc]),
                };
                let name = format!("{sides} sides from {turn}, gap {gap}, inside {inside}, tilted {tilted}");
                wrong.extend(compare(&name, &make, [&block, &rod], lens));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_rod_beside_a_rod() {
    let mut wrong = Vec::new();
    for (second, inside) in [(16.5, false), (16.5, true), (9.3, true), (2.0, false), (2.0, true)] {
        for (sides, other, turn, tilted) in [(96, 90, 0.0, false), (100, 211, 0.4, true)] {
            for gap in GAPS {
                let first = 9.0;
                let distance = if inside { f64::abs(first - second) - gap } else { first + second + gap };
                let mut make = Maker::new(placed(0.0, tilted), first, 0.0);
                let a = make.rod(sides, turn, 0.0, LONG);
                (make.frame, make.radius) = (placed(distance, tilted), second);
                let b = make.rod(other, 0.1, 0.0, LONG);
                let small = first.min(second);
                // The line through both crossings, seen from either axis.
                let from_a = (distance * distance + first * first - second * second) / (2.0 * distance);
                let (over_a, arc_a) = piece(first, from_a);
                let (over_b, arc_b) = piece(second, distance - from_a);
                let whole = if first < second { [first * TAU, 0.0] } else { [0.0, second * TAU] };
                let lens = match inside {
                    _ if gap < 0.0 => straight(over_a + over_b, [arc_a, arc_b]),
                    true => straight(PI * small * small, whole),
                    false => NOTHING,
                };
                let name = format!(
                    "9 with {sides} sides from {turn} and {second} with {other}, gap {gap}, inside {inside}, tilted {tilted}"
                );
                wrong.extend(compare(&name, &make, [&a, &b], lens));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

/// The integral of a function, by Simpson's rule.
fn sum(from: f64, to: f64, value: impl Fn(f64) -> f64) -> f64 {
    const STEPS: u32 = 2_000;
    let step = (to - from) / STEPS as f64;
    let weight = |i: u32| if i == 0 || i == STEPS { 1.0 } else { 2.0 + 2.0 * (i % 2) as f64 };
    (0..=STEPS).map(|i| weight(i) * value(from + step * i as f64)).sum::<f64>() * step / 3.0
}

/// A block whose lower side goes through a point with this outer normal of the other body there; `inside` turns it to
/// the other side.
fn block_at(make: &mut Maker, touch: Vec3, along: Vec3, out: Vec3, inside: bool) -> Body {
    let world = make.frame;
    let place =
        Frame::new(world.point(touch), world.vector(along).cross(world.vector(out)), world.vector(along)).unwrap();
    make.frame = place;
    // Its y axis is `out` now, its x axis `along`.
    let [low, high] = if inside { [-30.0, 0.0] } else { [0.0, 30.0] };
    let side = place.y.dot(world.vector(out)).signum();
    let [low, high] = if side > 0.0 { [low, high] } else { [-high, -low] };
    let block = make.body(&[(-40.0, low), (40.0, low), (40.0, high), (-40.0, high)], -30.0, 30.0);
    make.frame = world;
    block
}

#[test]
fn a_cone_that_lies_on_a_wall() {
    let mut wrong = Vec::new();
    for (sides, turn, tilted) in [(96, 0.0, false), (140, 0.013, true)] {
        for (slope, gap) in [(0.5, 0.0), (0.5, 0.001), (0.5, -0.001), (1.4, 0.0), (1.4, 0.001), (1.4, -0.001)] {
            for inside in [false, true] {
                let radius = 4.0;
                let mut make = Maker::new(placed(0.0, tilted), radius, slope);
                let cone = make.tip(sides, turn);
                let (sine, cosine) = f64::atan(slope).sin_cos();
                let (along, out) = (v(sine, 0.0, cosine), v(cosine, 0.0, -sine));
                let block = block_at(&mut make, v(radius, 0.0, 0.0) + out * gap, along, out, inside);
                // Across the axis: a circle that grows with the height, and beyond the wall a piece of it.
                let deep = (-gap).max(0.0) / cosine;
                let from = deep / 2.0;
                let beyond = |r: f64| if deep > 0.0 { piece(r, r - deep) } else { (0.0, 0.0) };
                let size = (sum(from, radius, |r| beyond(r).0) + PI * from * from * from / 3.0) / slope;
                let round = (sum(from, radius, |r| beyond(r).1) + PI * from * from) / sine;
                let flat = if deep > 0.0 {
                    2.0 / (3.0 * deep) * (2.0 * radius * deep - deep * deep).powf(1.5) / sine
                } else {
                    0.0
                };
                let whole = [PI * radius * radius, PI * radius * radius * radius / slope / 3.0];
                let end = beyond(radius).0;
                let lens = if inside {
                    let ends = whole[0] - end;
                    Common { volume: whole[1] - size, sides: [flat, whole[0] / sine - round + ends], ends: 0.0 }
                } else {
                    Common { volume: size, sides: [flat, round + end], ends: 0.0 }
                };
                let name =
                    format!("{sides} sides from {turn}, slope {slope}, gap {gap}, inside {inside}, tilted {tilted}");
                wrong.extend(compare(&name, &make, [&block, &cone], lens));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_ball_on_a_wall() {
    let mut wrong = Vec::new();
    for (sides, turn, tilted) in [(96, 0.0, false), (90, 0.02, true)] {
        // How far the place of touch is away from the pole of the facets.
        for place in [0.0, 0.3, 0.8] {
            for gap in GAPS {
                for inside in [false, true] {
                    let radius = 9.0;
                    let mut make = Maker::new(placed(0.0, tilted), radius, 0.0);
                    let ball = make.bowl(sides, turn, sides);
                    let (sine, cosine) = f64::sin_cos(place);
                    let (along, out) = (v(cosine, 0.0, sine), v(sine, 0.0, -cosine));
                    let block = block_at(&mut make, out * (radius + gap), along, out, inside);
                    let deep = (-gap).max(0.0);
                    let size = PI * deep * deep * (radius - deep / 3.0);
                    let (round, flat) = (TAU * radius * deep, PI * deep * (2.0 * radius - deep));
                    let half = TAU * radius * radius;
                    let lens = if inside {
                        Common { volume: half * radius / 3.0 - size, sides: [flat, half * 1.5 - round], ends: 0.0 }
                    } else {
                        Common { volume: size, sides: [flat, round], ends: 0.0 }
                    };
                    let name =
                        format!("{sides} sides from {turn}, {place} off, gap {gap}, inside {inside}, tilted {tilted}");
                    wrong.extend(compare(&name, &make, [&block, &ball], lens));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_rod_where_a_wall_becomes_round() {
    // A hollow with a flat side that goes on as an arc; the rod touches both in the line where they meet.
    let mut wrong = Vec::new();
    for (sides, other, turn, tilted) in [(96, 116, 0.0, false), (140, 96, 0.013, true), (118, 160, 0.4, false)] {
        let mut make = Maker::new(placed(0.0, tilted), 16.5, 0.0);
        let block = make.block(30.0, 0.0, LONG);
        let drill = make.rod(other, 0.1, 0.0, LONG);
        let flat = make.body(&[(0.0, -16.5), (20.0, -16.5), (20.0, 16.5), (0.0, 16.5)], 0.0, LONG);
        let ring = cut(&make.shapes, &block, &[&drill, &flat]).unwrap();
        let y = make.frame.y;
        make.frame.origin = make.frame.origin + y * 7.5;
        make.radius = 9.0;
        let rod = make.rod(sides, turn, 0.0, LONG);
        let name = format!("{sides} and {other} sides from {turn}, tilted {tilted}");
        wrong.extend(compare(&name, &make, [&ring, &rod], NOTHING));
        // Assumed: what touches in a line only stays two bodies, and all faces stay as they are.
        let whole = join(&make.shapes, &[&ring, &rod]).unwrap();
        let number = pieces(&whole).unwrap().len();
        if number != 2 {
            wrong.push(format!("{name}: {number} pieces"));
        }
        let [a, b, all] = [&ring, &rod, &whole].map(|body| make.count(body));
        if all != [a[0] + b[0], a[1] + b[1]] {
            wrong.push(format!("{name}: {all:?} faces of {a:?} and {b:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

/// Fills the corner between a rod of 3 mm and a wall with a round of 4 mm that touches the rod. Its inner side follows the
/// facets of the rod, so the end at the line of touch lies a little inside of both rounds. The rod has a corner `beside`
/// that line. The ends lie in the ends of the rod. With the volume between the exact surfaces.
fn filling(make: &mut Maker, sides: u32, beside: f64) -> ([Body; 2], f64) {
    const TOUCH: f64 = 1.86;
    const STEPS: u32 = 12;
    let step = TAU / sides as f64;
    let first = TOUCH - beside / 3.0;
    let rod = make.rod(sides, first, 0.0, LONG);
    let on = |centre: (f64, f64), radius: f64, angle: f64| {
        (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin())
    };
    let end = on((0.0, 0.0), 3.0 * (step / 2.0).cos() / (TOUCH - first - step / 2.0).cos(), TOUCH);
    let mut lower = vec![end];
    lower.extend((0..STEPS).map(|i| on((0.0, 0.0), 3.0, first - i as f64 * step)));
    // The round goes on until it is above the last point.
    let centre = on((0.0, 0.0), 7.0, TOUCH);
    let last = -((lower[STEPS as usize].0 - centre.0) / 4.0).acos();
    let from = TOUCH - PI;
    let mut upper = vec![end];
    upper.extend((1..=STEPS).map(|i| on(centre, 4.0, from + (last - from) * i as f64 / STEPS as f64)));

    // Once around the exact outline: twice the area is the integral of x dy - y dx.
    let bend = |centre: (f64, f64), radius: f64, from: f64, to: f64| {
        let ends = centre.0 * (to.sin() - from.sin()) - centre.1 * (to.cos() - from.cos());
        radius * (radius * (to - from) + ends)
    };
    let (low, high) = (lower[STEPS as usize], upper[STEPS as usize]);
    let along = bend((0.0, 0.0), 3.0, TOUCH, first - (STEPS - 1) as f64 * step);
    let exact = (along + low.0 * high.1 - low.1 * high.0 + bend(centre, 4.0, last, from)).abs() / 2.0 * LONG;

    let (frame, count) = (make.frame, 2 * STEPS + 1);
    let mut mesh = Mesh::default();
    for z in [0.0, LONG] {
        mesh.points.extend(lower.iter().chain(&upper[1..]).map(|p| frame.point(v(p.0, p.1, z))));
    }
    let plane = |origin: Vec3, z: Vec3| Surface::Plane { frame: Frame::around(origin, z).unwrap() };
    let middle = Frame { origin: frame.point(v(centre.0, centre.1, 0.0)), ..frame };
    let numbers = [
        plane(frame.origin, frame.z),
        plane(frame.point(v(0.0, 0.0, LONG)), frame.z),
        Surface::Cylinder { frame, radius: 3.0 },
        plane(mesh.points[STEPS as usize], frame.x),
        Surface::Cylinder { frame: middle, radius: 4.0 },
    ]
    .map(|surface| make.shapes.number(surface));
    let mut add = |corners: [u32; 3], surface: usize| {
        mesh.triangles.push(corners);
        mesh.surfaces.push(numbers[surface]);
    };
    // Below and above, between point `i` of the lower line and point `i` of the round
    let over = |i: u32| if i == 0 { 0 } else { STEPS + i };
    for i in 0..STEPS {
        for [a, b, c] in [[i, i + 1, over(i + 1)], [i, over(i + 1), over(i)]] {
            if b != c && a != c {
                add([a, c, b], 0);
                add([a + count, b + count, c + count], 1);
            }
        }
    }
    // Around it: along the rod, up the wall, back along the round
    let around: Vec<u32> = (0..=STEPS).chain((1..=STEPS).rev().map(over)).collect();
    for (i, &a) in around.iter().enumerate() {
        let b = around[(i + 1) % around.len()];
        let surface = 2 + (i as u32 >= STEPS) as usize + (i as u32 > STEPS) as usize;
        add([a, b, b + count], surface);
        add([a, b + count, a + count], surface);
    }
    ([rod, Body { mesh, solid: true }], exact)
}

fn join_a_filling(sides: u32, beside: f64, tilted: bool) {
    let mut make = Maker::new(placed(0.0, tilted), 3.0, 0.0);
    let (bodies, exact) = filling(&mut make, sides, beside);
    let name = format!("{sides} sides, a corner {beside} beside the line of touch, tilted {tilted}");
    let whole = join(&make.shapes, &[&bodies[0], &bodies[1]]).unwrap();
    // The ends, the wall and the two rounds.
    assert_eq!(make.count(&whole), [3, 2], "{name}");
    // Not that of the mesh: a skin between the two is thinner than what a new line on the round takes away from it.
    let more = measure(&make.shapes, &whole).unwrap().volume - PI * 9.0 * LONG - exact;
    assert!(more.abs() < 1e-3, "{name}: {more} mm3 too many");
}

#[test]
fn a_filling_along_the_facets_of_a_rod() {
    join_a_filling(96, 0.001, false);
    join_a_filling(192, 0.001, true);
    join_a_filling(96, 0.02, false);
}

#[test]
fn a_filling_whose_facets_cross_the_rod() {
    join_a_filling(96, 0.003, true);
}

#[test]
fn a_filling_that_is_cut_out_again() {
    let mut make = Maker::new(placed(0.0, false), 3.0, 0.0);
    let ([rod, filling], _) = filling(&mut make, 96, 0.001);
    let whole = join(&make.shapes, &[&rod, &filling]).unwrap();
    let rest = cut(&make.shapes, &whole, &[&filling]).unwrap();
    assert_eq!(make.count(&rest), [2, 1]);
}
