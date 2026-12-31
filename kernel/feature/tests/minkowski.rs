// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Minkowski sums against formulas and against bodies that are built another way.

use body::{Body, Shapes, join, measure, topology};
use feature::{Axis, End, Hulled, cone, cuboid, hull, minkowski, sphere, torus};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::PI;

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A box around a centre.
fn block(shapes: &mut Shapes, centre: Vec3, size: Vec3) -> Body {
    cuboid(shapes, &Frame { origin: centre, ..Frame::WORLD }, size).unwrap()
}

fn cylinder(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

/// Volume, area and the kinds of the faces in alphabetical order, as in the tests of the hull.
fn look(shapes: &Shapes, body: &Body) -> (f64, f64, String) {
    body.mesh.check().unwrap();
    let size = measure(shapes, body).unwrap();
    let kind = |surface: u32| match &shapes.surfaces[surface as usize] {
        Surface::Plane { .. } => 'p',
        Surface::Cylinder { .. } => 'c',
        Surface::Cone { .. } => 'k',
        Surface::Sphere { .. } => 's',
        Surface::Torus { .. } => 't',
        Surface::Spline(_) => 'n',
    };
    let mut kinds: Vec<char> = topology(shapes, body).unwrap().faces.iter().map(|face| kind(face.surface)).collect();
    kinds.sort_unstable();
    (size.volume, size.area, kinds.into_iter().collect())
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1e-3), "{a} is not {b}");
}

#[test]
fn a_box_and_a_box_ball_and_cylinder() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, at(1.0, 2.0, 3.0), at(10.0, 20.0, 30.0));
    let two = block(&mut shapes, at(5.0, 0.0, 0.0), at(1.0, 2.0, 3.0));
    let body = minkowski(&mut shapes, &one, &two).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 11.0 * 22.0 * 33.0);
    assert_eq!(faces, "pppppp");
    let size = measure(&shapes, &body).unwrap();
    near(size.centre.x, 6.0);
    let ball = sphere(&mut shapes, Vec3::ZERO, 2.0).unwrap();
    let body = minkowski(&mut shapes, &one, &ball).unwrap();
    let (volume, area, faces) = look(&shapes, &body);
    let sides = 2.0 * (200.0 + 300.0 + 600.0);
    near(volume, 6000.0 + sides * 2.0 + PI * 4.0 * 60.0 + 4.0 / 3.0 * PI * 8.0);
    near(area, sides + 2.0 * PI * 2.0 * 60.0 + 4.0 * PI * 4.0);
    assert_eq!(faces, "ccccccccccccppppppssssssss");
    let pin = cylinder(&mut shapes, at(0.0, 0.0, -1.0), at(0.0, 0.0, 1.0), 3.0);
    let body = minkowski(&mut shapes, &pin, &one).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 32.0 * (200.0 + 60.0 * 3.0 + PI * 9.0));
    assert_eq!(faces, "ccccpppppp");
}

#[test]
fn round_bodies_with_a_ball() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, at(1.0, 0.0, 0.0), 2.0).unwrap();
    // Two balls make a ball
    let other = sphere(&mut shapes, Vec3::ZERO, 3.0).unwrap();
    let body = minkowski(&mut shapes, &ball, &other).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 4.0 / 3.0 * PI * 125.0);
    assert_eq!(faces, "s");
    // A cylinder of the radius r and the height h: V + A s + (mean width part) s² + ball
    let (r, h, s) = (5.0, 8.0, 2.0);
    let bar = cylinder(&mut shapes, Vec3::ZERO, at(0.0, 0.0, h), r);
    let body = minkowski(&mut shapes, &bar, &ball).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    let steiner = PI * r * r * h + (2.0 * PI * r * r + 2.0 * PI * r * h) * s + (PI * h + PI * PI * r) * s * s;
    near(volume, steiner + 4.0 / 3.0 * PI * s * s * s);
    assert_eq!(faces, "cpptt");
    // Two cylinders around parallel axes
    let pin = cylinder(&mut shapes, at(3.0, 0.0, 0.0), at(3.0, 0.0, 1.0), 1.0);
    let body = minkowski(&mut shapes, &bar, &pin).unwrap();
    near(look(&shapes, &body).0, PI * 36.0 * 9.0);
}

#[test]
fn an_l_with_a_box_and_a_ball() {
    let mut shapes = Shapes::default();
    let one = block(&mut shapes, at(10.0, 2.0, 5.0), at(20.0, 4.0, 10.0));
    let two = block(&mut shapes, at(2.0, 8.0, 5.0), at(4.0, 16.0, 10.0));
    let angle = body::join(&shapes, &[&one, &two]).unwrap();
    let cube = block(&mut shapes, at(1.0, 1.0, 1.0), at(2.0, 2.0, 2.0));
    let body = minkowski(&mut shapes, &angle, &cube).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 12.0 * (22.0 * 6.0 + 6.0 * 12.0));
    assert_eq!(faces, "pppppppp");
    let ball = sphere(&mut shapes, Vec3::ZERO, 1.0).unwrap();
    let body = minkowski(&mut shapes, &angle, &ball).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    // The flat L grown by s has the area A + P s + (pi - (1 - pi / 4) + ... ) s²: five outer corners give a quarter disc
    // each, the inner one takes a square away; and the section at the height z over the top is grown by sqrt(1 - z²)
    let (area, border) = (20.0 * 4.0 + 4.0 * 12.0, 2.0 * (20.0 + 16.0));
    let corners = 5.0 * PI / 4.0 - 1.0;
    // Integrals of sqrt(1 - z²) and of 1 - z² over -1..1
    near(volume, 10.0 * (area + border + corners) + 2.0 * area + border * PI / 2.0 + corners * 4.0 / 3.0);
    // Of the 18 edges and 12 corners the inner one and its two ends leave no trace
    assert_eq!(faces, ["c".repeat(17), "p".repeat(8), "s".repeat(10)].concat());
}

#[test]
fn a_plate_with_a_hole_and_a_ball() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, at(0.0, 0.0, 2.0), at(30.0, 20.0, 4.0));
    let pin = cylinder(&mut shapes, at(3.0, 1.0, -1.0), at(3.0, 1.0, 5.0), 5.0);
    let plate = body::cut(&shapes, &plate, &[&pin]).unwrap();
    let ball = sphere(&mut shapes, Vec3::ZERO, 1.5).unwrap();
    let body = minkowski(&mut shapes, &plate, &ball).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    // Section at the distance z over the plate: grown by sqrt(s² - z²) outside and in the hole
    let s: f64 = 1.5;
    let area = 600.0 - PI * 25.0;
    let border = 100.0 + 10.0 * PI;
    // The hole gives - pi s², the four corners + pi s²: nothing is left of the square term
    near(volume, 4.0 * (area + border * s) + 2.0 * s * area + border * PI * s * s / 2.0);
    assert_eq!(faces, ["c".repeat(13), "p".repeat(6), "s".repeat(8), "tt".to_string()].concat());
    // A ball that does not fit into the hole
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    assert_eq!(minkowski(&mut shapes, &plate, &ball).unwrap_err().fault, Fault::Missing);
    let cube = block(&mut shapes, Vec3::ZERO, at(1.0, 1.0, 1.0));
    assert_eq!(minkowski(&mut shapes, &plate, &cube).unwrap_err().fault, Fault::Missing);
}

#[test]
fn a_blind_hole_a_boss_and_a_ring() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 1.0).unwrap();
    let base = cylinder(&mut shapes, Vec3::ZERO, at(0.0, 0.0, 5.0), 20.0);
    let boss = cylinder(&mut shapes, at(0.0, 0.0, 4.0), at(0.0, 0.0, 15.0), 8.0);
    let hole = cylinder(&mut shapes, at(0.0, 0.0, 3.0), at(0.0, 0.0, 16.0), 4.0);
    let part = body::join(&shapes, &[&base, &boss]).unwrap();
    let part = body::cut(&shapes, &part, &[&hole]).unwrap();
    let body = minkowski(&mut shapes, &part, &ball).unwrap();
    let (volume, _, _) = look(&shapes, &body);
    // Turned bodies by Pappus: the disc with its round rim, the boss above it, less the hole
    let rim = |r: f64| PI * r * r + PI / 2.0 * r * PI + 4.0 / 3.0 * PI / 2.0 * 1.0;
    // The upper or lower half of a disc of the radius r with a round rim of 1: integral of pi (r + sqrt(1 - z²))²
    let cap = |r: f64| rim(r) - PI / 2.0 * r * PI + PI * r * PI / 2.0;
    // The hole narrows by the ball: its upper end is as wide as pi (r - sqrt(1 - z²))²
    let mouth = |r: f64| PI * r * r - PI * r * PI / 2.0 + PI * 2.0 / 3.0;
    let base = cap(20.0) * 2.0 + PI * 441.0 * 5.0;
    let boss = PI * 81.0 * (15.0 - 6.0) + cap(8.0);
    let hole = PI * 9.0 * (15.0 - 4.0) + mouth(4.0);
    near(volume, base + boss - hole);
    // A ring grows into a thicker ring
    let ring = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 2.0).unwrap();
    let body = minkowski(&mut shapes, &ring, &ball).unwrap();
    near(look(&shapes, &body).0, 2.0 * PI * PI * 10.0 * 9.0);
}

/// The place of a frame that leans in all directions.
fn aslant() -> Frame {
    Frame::new(at(3.0, -2.0, 1.0), at(1.0, 2.0, 5.0), at(4.0, 1.0, 0.3)).unwrap()
}

#[test]
fn leaning_bodies_with_many_inner_edges() {
    let mut shapes = Shapes::default();
    // A cross of three bars, straight and turned: its sums have the same volume
    let mut volumes = Vec::new();
    for place in [Frame::WORLD, aslant()] {
        let bars = [at(30.0, 4.0, 5.0), at(5.0, 24.0, 4.0), at(4.0, 5.0, 20.0)];
        let bars = bars.map(|size| cuboid(&mut shapes, &place, size).unwrap());
        let cross = body::join(&shapes, &bars.iter().collect::<Vec<_>>()).unwrap();
        let ball = sphere(&mut shapes, Vec3::ZERO, 1.0).unwrap();
        let cube = cuboid(&mut shapes, &Frame { origin: Vec3::ZERO, ..place }, at(2.0, 2.0, 2.0)).unwrap();
        let round = minkowski(&mut shapes, &cross, &ball).unwrap();
        let square = minkowski(&mut shapes, &cross, &cube).unwrap();
        let both = minkowski(&mut shapes, &cross, &cross).unwrap();
        volumes.push([&round, &square, &both].map(|body| look(&shapes, body).0));
        // Every point of the ball around a corner, and nothing farther away
        let far = |p: &Vec3| cross.mesh.points.iter().map(|q| (*q - *p).length()).fold(f64::INFINITY, f64::min);
        assert!(round.mesh.points.iter().all(|p| far(p) > 0.999));
    }
    for (a, b) in volumes[0].iter().zip(&volumes[1]) {
        near(*a, *b);
    }
    // Bars 2 mm larger to all sides: three boxes less what two of them share, and all three together
    let grown = [[32.0, 6.0, 7.0], [7.0, 26.0, 6.0], [6.0, 7.0, 22.0]];
    let shared = |list: &[[f64; 3]]| {
        (0..3).map(|i| list.iter().map(|size| size[i]).fold(f64::INFINITY, f64::min)).product::<f64>()
    };
    let one: f64 = grown.iter().map(|size| shared(&[*size])).sum();
    let two = shared(&grown[..2]) + shared(&grown[1..]) + shared(&[grown[0], grown[2]]);
    near(volumes[0][1], one - two + shared(&grown));
}

#[test]
fn turned_parts_and_slots_with_a_ball() {
    let mut shapes = Shapes::default();
    let place = aslant();
    let along = |z: f64| place.point(at(0.0, 0.0, z));
    // A shaft with three steps, a groove and a cone at its end
    let steps = [(0.0, 10.0, 8.0), (10.0, 14.0, 6.0), (14.0, 30.0, 8.0), (30.0, 45.0, 5.0)];
    let mut parts: Vec<Body> =
        steps.iter().map(|(from, to, r)| cylinder(&mut shapes, along(*from), along(*to), *r)).collect();
    let tip = cone(&mut shapes, End { centre: along(45.0), radius: 5.0 }, End { centre: along(50.0), radius: 2.0 });
    parts.push(tip.unwrap());
    let shaft = body::join(&shapes, &parts.iter().collect::<Vec<_>>()).unwrap();
    let ball = sphere(&mut shapes, at(1.0, 1.0, 1.0), 0.8).unwrap();
    let body = minkowski(&mut shapes, &shaft, &ball).unwrap();
    // Turned bodies: the volume is pi times the integral of the square of the outline
    let s = 0.8_f64;
    let lift = |r: f64, d: f64| if d.abs() < s { r + (s * s - d * d).sqrt() } else { 0.0 };
    let outline = |z: f64| {
        let mut most = 0.0_f64;
        for (from, to, r) in steps {
            most = most.max(if z < from {
                lift(r, from - z)
            } else if z > to {
                lift(r, z - to)
            } else {
                r + s
            });
        }
        for (r, end) in [(5.0, 45.0), (2.0, 50.0)] {
            most = most.max(lift(r, z - end));
        }
        // The cone falls by 3 on 5
        let (long, share) = (34.0_f64.sqrt(), 3.0 / 34.0_f64.sqrt());
        if (45.0 + s * share..50.0 + s * share).contains(&z) {
            most = most.max(5.0 - 0.6 * (z - 45.0) + s * long / 5.0);
        }
        most
    };
    let count = 2_000_000;
    let width = (50.0 + 2.0 * s) / f64::from(count);
    let volume: f64 = (0..count).map(|i| outline(-s + width * (f64::from(i) + 0.5)).powi(2)).sum::<f64>() * width * PI;
    near(look(&shapes, &body).0, volume);
    // A plate with a slot that has round ends, and with rounded corners
    let plate = block(&mut shapes, at(0.0, 0.0, 0.0), at(40.0, 20.0, 4.0));
    let slot = block(&mut shapes, at(0.0, 0.0, 0.0), at(14.0, 6.0, 10.0));
    let ends = [-7.0, 7.0].map(|x| cylinder(&mut shapes, at(x, 0.0, -5.0), at(x, 0.0, 5.0), 3.0));
    let body = body::cut(&shapes, &plate, &[&slot, &ends[0], &ends[1]]).unwrap();
    let ball = sphere(&mut shapes, Vec3::ZERO, 1.0).unwrap();
    let grown = minkowski(&mut shapes, &body, &ball).unwrap();
    let area = 800.0 - 14.0 * 6.0 - PI * 9.0;
    let border = 120.0 + 28.0 + 6.0 * PI;
    near(look(&shapes, &grown).0, 4.0 * (area + border) + 2.0 * area + border * PI / 2.0);
}

#[test]
fn what_is_refused() {
    let mut shapes = Shapes::default();
    let cube = block(&mut shapes, Vec3::ZERO, at(1.0, 1.0, 1.0));
    let sheet = Body { solid: false, ..cube.clone() };
    let nothing = body::cut(&shapes, &cube, &[&cube]).unwrap();
    for other in [&sheet, &nothing] {
        assert_eq!(minkowski(&mut shapes, &cube, other).unwrap_err().fault, Fault::Refused);
        assert_eq!(minkowski(&mut shapes, other, &cube).unwrap_err().fault, Fault::Refused);
    }
    // Two cylinders around different axes
    let one = cylinder(&mut shapes, Vec3::ZERO, at(5.0, 0.0, 0.0), 1.0);
    let two = cylinder(&mut shapes, Vec3::ZERO, at(0.0, 5.0, 0.0), 1.0);
    let error = minkowski(&mut shapes, &one, &two).unwrap_err();
    assert_eq!(error.fault, Fault::Missing, "{error}");
    // A pipe that crosses another one
    let pipes = body::join(&shapes, &[&one, &two]).unwrap();
    let ball = sphere(&mut shapes, Vec3::ZERO, 0.5).unwrap();
    let error = minkowski(&mut shapes, &pipes, &ball).unwrap_err();
    assert_eq!(error.fault, Fault::Missing, "{error}");
}

/// Numbers from 0 to 1 that look random and are the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 20) as f64 / (1u64 << 44) as f64
    }

    fn place(&mut self, size: f64) -> Vec3 {
        let mut side = || size * (2.0 * self.roll() - 1.0);
        at(side(), side(), side())
    }

    fn block(&mut self, shapes: &mut Shapes, middle: Vec3) -> Body {
        let place = Frame::around(middle, self.place(1.0)).unwrap();
        cuboid(shapes, &place, at(2.0 + 8.0 * self.roll(), 2.0 + 8.0 * self.roll(), 2.0 + 8.0 * self.roll())).unwrap()
    }
}

fn many(usual: u64) -> u64 {
    std::env::var("SUMS").ok().and_then(|text| text.parse().ok()).unwrap_or(usual)
}

/// How far a body reaches in a direction, by the points of its mesh.
fn reach(body: &Body, way: Vec3) -> f64 {
    body.mesh.points.iter().map(|p| p.dot(way)).fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn random_convex_sums_reach_as_far_as_both_together() {
    for number in 0..many(40) {
        let mut dice = Dice(number * 7919 + 7);
        dice.roll();
        let mut shapes = Shapes::default();
        let stone = |shapes: &mut Shapes, dice: &mut Dice| {
            let points: Vec<Vec3> = (0..4 + (dice.roll() * 9.0) as usize).map(|_| dice.place(8.0)).collect();
            hull(shapes, &[Hulled::Points(&points)]).unwrap()
        };
        let a = stone(&mut shapes, &mut dice);
        let (from, to, r) = (dice.place(6.0), dice.place(6.0), 0.5 + 3.0 * dice.roll());
        let b = match number % 4 {
            0 => stone(&mut shapes, &mut dice),
            1 => sphere(&mut shapes, from, r).unwrap(),
            2 => cone(&mut shapes, End { centre: from, radius: r }, End { centre: to, radius: r }).unwrap(),
            _ => cone(&mut shapes, End { centre: from, radius: r }, End { centre: to, radius: 0.0 }).unwrap(),
        };
        let sum = minkowski(&mut shapes, &a, &b).unwrap_or_else(|error| panic!("{number}: {error}"));
        sum.mesh.check().unwrap();
        for _ in 0..200 {
            let way = dice.place(1.0).unit().unwrap();
            let gap = reach(&sum, way) - reach(&a, way) - reach(&b, way);
            assert!(gap.abs() < 0.0045, "{number}: {gap} along {way:?}");
        }
        if number % 4 == 1 {
            // Steiner: volume, area, and edges with the angle between their two sides
            let (first, parts) = (measure(&shapes, &a).unwrap(), topology(&shapes, &a).unwrap());
            let mut bend = 0.0;
            for edge in &parts.edges {
                let middle = edge.curve.curve.point(0.5 * (edge.curve.start + edge.curve.end));
                let normals: Vec<Vec3> = parts
                    .faces
                    .iter()
                    .enumerate()
                    .filter(|(_, face)| {
                        face.loops
                            .iter()
                            .flat_map(|l| &l.edges)
                            .any(|(i, _)| std::ptr::eq(&parts.edges[*i as usize], edge))
                    })
                    .map(|(_, face)| {
                        shapes.surfaces[face.surface as usize].normal(0.0, 0.0).unwrap()
                            * if face.reversed { -1.0 } else { 1.0 }
                    })
                    .collect();
                let [one, two] = normals[..] else { panic!("{number}: an edge at {middle:?} without two sides") };
                bend += edge.curve.length() * one.cross(two).length().atan2(one.dot(two)) / 2.0;
            }
            let expected = first.volume + first.area * r + bend * r * r + 4.0 / 3.0 * PI * r.powi(3);
            let volume = measure(&shapes, &sum).unwrap().volume;
            assert!((volume - expected).abs() < 1e-7 * expected, "{number}: {volume} {expected}");
        }
    }
}

#[test]
fn random_sums_of_crossed_blocks_are_the_union_of_their_parts() {
    let (mut made, count) = (0, many(24));
    for number in 0..count {
        let mut dice = Dice(number * 104_729 + 3);
        dice.roll();
        let mut shapes = Shapes::default();
        let (one, middle) = (dice.block(&mut shapes, Vec3::ZERO), dice.place(4.0));
        let two = dice.block(&mut shapes, middle);
        let Ok(both) = join(&shapes, &[&one, &two]) else { continue };
        let b = if number % 2 == 0 {
            sphere(&mut shapes, dice.place(5.0), 0.3 + 2.0 * dice.roll()).unwrap()
        } else {
            let middle = dice.place(3.0);
            dice.block(&mut shapes, middle)
        };
        let sum = minkowski(&mut shapes, &both, &b).unwrap_or_else(|error| panic!("{number}: {error}"));
        let parts = [&one, &two].map(|part| minkowski(&mut shapes, part, &b).unwrap());
        let Ok(union) = join(&shapes, &[&parts[0], &parts[1]]) else { continue };
        let (left, right) = (measure(&shapes, &sum).unwrap(), measure(&shapes, &union).unwrap());
        assert!((left.volume - right.volume).abs() < 1e-7 * right.volume, "{number}: {} {}", left.volume, right.volume);
        assert!((left.area - right.area).abs() < 1e-6 * right.area, "{number}: {} {}", left.area, right.area);
        made += 1;
    }
    assert!(made * 10 >= count * 9, "{made} of {count}");
}
