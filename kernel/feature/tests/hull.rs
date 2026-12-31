// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Convex hulls against formulas and against bodies that other steps make.

use body::{Body, Shapes, measure, topology};
use feature::{End, Hulled, cone, cuboid, hull, sphere};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::PI;

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn cylinder(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

/// Volume and area, and the kinds of the faces in alphabetical order: p(lane), c(ylinder), k(egel, a cone), s(phere),
/// t(orus), n(urbs).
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
fn a_box_is_its_own_hull() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, at(3.0, 4.0, 5.0)).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&block)]).unwrap();
    let (volume, area, faces) = look(&shapes, &body);
    near(volume, 60.0);
    near(area, 94.0);
    assert_eq!(faces, "pppppp");
}

#[test]
fn a_ball_a_cylinder_and_a_cone_are_their_own_hulls() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, at(1.0, 2.0, 3.0), 4.0).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&ball)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 4.0 / 3.0 * PI * 64.0);
    assert_eq!(faces, "s");
    let bar = cylinder(&mut shapes, at(0.0, 0.0, 0.0), at(3.0, 4.0, 0.0), 2.0);
    let body = hull(&mut shapes, &[Hulled::Body(&bar)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, PI * 4.0 * 5.0);
    assert_eq!(faces, "cpp");
    let tip = cone(
        &mut shapes,
        End { centre: at(0.0, 0.0, 0.0), radius: 3.0 },
        End { centre: at(0.0, 0.0, 7.0), radius: 0.0 },
    );
    let tip = tip.unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&tip)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, PI * 9.0 * 7.0 / 3.0);
    assert_eq!(faces, "kp");
}

#[test]
fn two_balls() {
    let mut shapes = Shapes::default();
    for (r, s, d) in [(3.0, 3.0, 10.0), (5.0, 2.0, 12.0), (5.0, 2.0, 4.0)] {
        let one = sphere(&mut shapes, Vec3::ZERO, r).unwrap();
        let two = sphere(&mut shapes, at(0.0, d, 0.0), s).unwrap();
        let body = hull(&mut shapes, &[Hulled::Body(&one), Hulled::Body(&two)]).unwrap();
        let (volume, _, faces) = look(&shapes, &body);
        // Two caps and a cone that touches both balls: its rims lie at the share c = (r - s) / d along both radii
        let c: f64 = (r - s) / d;
        let cap = |r: f64, h: f64| PI * h * h * (r - h / 3.0);
        let (a, b, high) = (r * (1.0 - c * c).sqrt(), s * (1.0 - c * c).sqrt(), d - (r - s) * c);
        let expected = cap(r, r + r * c) + cap(s, s - s * c) + PI * high * (a * a + a * b + b * b) / 3.0;
        near(volume, expected);
        assert_eq!(faces, if r == s { "css" } else { "kss" });
    }
    // One inside of the other
    let one = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let two = sphere(&mut shapes, at(0.0, 2.0, 0.0), 3.0).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&one), Hulled::Body(&two)]).unwrap();
    assert_eq!(look(&shapes, &body).2, "s");
}

#[test]
fn eight_balls_are_a_rounded_block() {
    let mut shapes = Shapes::default();
    let mut balls = Vec::new();
    for i in 0..8 {
        let side = |bit: i32, size: f64| if i & bit == 0 { 0.0 } else { size };
        balls.push(sphere(&mut shapes, at(side(1, 10.0), side(2, 20.0), side(4, 30.0)), 2.0).unwrap());
    }
    let parts: Vec<Hulled> = balls.iter().map(Hulled::Body).collect();
    let body = hull(&mut shapes, &parts).unwrap();
    let (volume, area, faces) = look(&shapes, &body);
    let sides = 2.0 * (200.0 + 300.0 + 600.0);
    near(volume, 6000.0 + sides * 2.0 + PI * 4.0 * 60.0 + 4.0 / 3.0 * PI * 8.0);
    near(area, sides + 2.0 * PI * 2.0 * 60.0 + 4.0 * PI * 4.0);
    assert_eq!(faces, "ccccccccccccppppppssssssss");
    // Again, from the body that came out
    let again = hull(&mut shapes, &[Hulled::Body(&body)]).unwrap();
    near(look(&shapes, &again).0, volume);
}

#[test]
fn a_cylinder_and_a_point() {
    let mut shapes = Shapes::default();
    let disc = cylinder(&mut shapes, Vec3::ZERO, at(0.0, 0.0, 2.0), 5.0);
    // On the axis: a cone on a disc
    let body = hull(&mut shapes, &[Hulled::Body(&disc), Hulled::Points(&[at(0.0, 0.0, 8.0)])]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, PI * 25.0 * 2.0 + PI * 25.0 * 6.0 / 3.0);
    assert_eq!(faces, "ckp");
    // Beside it, over the disc: a slanted cone has the same volume
    let body = hull(&mut shapes, &[Hulled::Body(&disc), Hulled::Points(&[at(3.0, 1.0, 8.0)])]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, PI * 25.0 * 2.0 + PI * 25.0 * 6.0 / 3.0);
    assert_eq!(faces, "cnp");
    // Far aside, at half height
    let body = hull(&mut shapes, &[Hulled::Body(&disc), Hulled::Points(&[at(13.0, 0.0, 1.0)])]).unwrap();
    look(&shapes, &body);
}

#[test]
fn a_box_and_a_cylinder() {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, &Frame::WORLD, at(20.0, 20.0, 4.0)).unwrap();
    let pin = cylinder(&mut shapes, at(0.0, 0.0, 0.0), at(0.0, 0.0, 30.0), 4.0);
    let body = hull(&mut shapes, &[Hulled::Body(&block), Hulled::Body(&pin)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    // Between a square and a circle in parallel planes the section at the share t is a square of the side 20 (1 - t)
    // rounded by 4 t
    let mixed = 400.0 / 3.0 + 80.0 * 4.0 / 6.0 + PI * 16.0 / 3.0;
    near(volume, 1600.0 + 28.0 * mixed);
    assert_eq!(faces, "nnnnpppppppppp");
}

#[test]
fn flat_things_are_refused() {
    let mut shapes = Shapes::default();
    let square = [at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 1.0, 0.0), at(0.0, 1.0, 0.0)];
    for points in [&square[..], &square[..2], &square[..1], &[]] {
        let error = hull(&mut shapes, &[Hulled::Points(points)]).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error}");
    }
    assert_eq!(hull(&mut shapes, &[]).unwrap_err().fault, Fault::Refused);
}

/// Turns by an angle around z.
fn round(radius: f64, degrees: f64, z: f64) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    at(radius * cos, radius * sin, z)
}

#[test]
fn round_things_beside_each_other() {
    let mut shapes = Shapes::default();
    // Two discs of one height: a belt around two wheels. The area of the belt: two arcs and two tangents
    let (r, s, d) = (6.0_f64, 2.0_f64, 15.0_f64);
    let one = cylinder(&mut shapes, Vec3::ZERO, at(0.0, 0.0, 3.0), r);
    let two = cylinder(&mut shapes, at(d, 0.0, 0.0), at(d, 0.0, 3.0), s);
    let body = hull(&mut shapes, &[Hulled::Body(&one), Hulled::Body(&two)]).unwrap();
    let lean = ((r - s) / d).asin();
    let flat = (PI / 2.0 + lean) * r * r + (PI / 2.0 - lean) * s * s + (r + s) * d * lean.cos();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 3.0 * flat);
    assert_eq!(faces, "ccpppp");
    // A ring and a ball in it that looks out on both sides
    let ring =
        feature::torus(&mut shapes, &feature::Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 10.0, 2.0).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&ring)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, PI * 100.0 * 4.0 + PI * PI * 10.0 * 4.0 + 4.0 / 3.0 * PI * 8.0);
    assert_eq!(faces, "ppt");
    let ball = sphere(&mut shapes, Vec3::ZERO, 6.0).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&ring), Hulled::Body(&ball)]).unwrap();
    assert_eq!(look(&shapes, &body).2, "kksst");
}

#[test]
fn half_a_ball_and_half_a_cylinder() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, Vec3::ZERO, 5.0).unwrap();
    let half =
        cuboid(&mut shapes, &Frame { origin: at(0.0, 0.0, 10.0), ..Frame::WORLD }, at(20.0, 20.0, 20.0)).unwrap();
    let dome = body::intersect(&shapes, &ball, &half).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&dome)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 2.0 / 3.0 * PI * 125.0);
    assert_eq!(faces, "ps");
    let bar = cylinder(&mut shapes, at(-7.0, 0.0, 0.0), at(7.0, 0.0, 0.0), 5.0);
    let gutter = body::intersect(&shapes, &bar, &half).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&gutter)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 14.0 * PI * 12.5);
    assert_eq!(faces, "cppp");
    // Both with a point under them
    for part in [&dome, &gutter] {
        let body = hull(&mut shapes, &[Hulled::Body(part), Hulled::Points(&[at(1.0, 0.5, -6.0)])]).unwrap();
        look(&shapes, &body);
    }
    // An eighth of a ball
    let corner =
        cuboid(&mut shapes, &Frame { origin: at(10.0, 10.0, 10.0), ..Frame::WORLD }, at(20.0, 20.0, 20.0)).unwrap();
    let eighth = body::intersect(&shapes, &ball, &corner).unwrap();
    let body = hull(&mut shapes, &[Hulled::Body(&eighth)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, PI * 125.0 / 6.0);
    assert_eq!(faces, "ppps");
}

#[test]
fn circles_in_all_directions() {
    let mut shapes = Shapes::default();
    // Two crossed bars, a leaning cone and a ball: whatever comes out is closed, holds all parts and is its own hull
    let one = cylinder(&mut shapes, at(-20.0, 0.0, 0.0), at(20.0, 0.0, 0.0), 3.0);
    let two = cylinder(&mut shapes, at(0.0, -15.0, 9.0), at(2.0, 15.0, 11.0), 2.0);
    let cone = cone(
        &mut shapes,
        End { centre: at(5.0, 5.0, -4.0), radius: 5.0 },
        End { centre: at(9.0, 7.0, -14.0), radius: 1.0 },
    );
    let cone = cone.unwrap();
    let ball = sphere(&mut shapes, round(14.0, 215.0, -3.0), 4.0).unwrap();
    let all = [&one, &two, &cone, &ball];
    for count in 2..=4 {
        let parts: Vec<Hulled> = all[..count].iter().map(|part| Hulled::Body(part)).collect();
        let body = hull(&mut shapes, &parts).unwrap();
        let (volume, _, _) = look(&shapes, &body);
        for part in &all[..count] {
            let left = body::cut(&shapes, part, &[&body]).unwrap();
            assert!(left.mesh.triangles.is_empty(), "{count}");
        }
        // The hull of a hull is that hull. Where its edge on the ball is a fitted curve, that is refused
        match hull(&mut shapes, &[Hulled::Body(&body)]) {
            Ok(again) => near(look(&shapes, &again).0, volume),
            Err(error) => assert!(count == 4 && error.fault == Fault::Missing, "{count} {error}"),
        }
        assert!(volume > 0.0);
    }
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
}

/// How far a body reaches in a direction, by the points of its mesh.
fn reach(body: &Body, way: Vec3) -> f64 {
    body.mesh.points.iter().map(|p| p.dot(way)).fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn random_heaps_of_balls_bars_and_boxes() {
    let mut missing = 0;
    let many = std::env::var("HEAPS").ok().and_then(|text| text.parse().ok()).unwrap_or(60);
    for number in 0..many {
        let mut dice = Dice(number * 7919 + 7);
        dice.roll();
        let mut shapes = Shapes::default();
        let mut parts = Vec::new();
        for _ in 0..2 + (dice.roll() * 4.0) as usize {
            let (from, to) = (dice.place(20.0), dice.place(20.0));
            let radii = [1.0 + 8.0 * dice.roll(), 1.0 + 8.0 * dice.roll()];
            let kind = (dice.roll() * 4.0) as usize;
            let made = match kind {
                0 => sphere(&mut shapes, from, radii[0]),
                1 => Ok(cylinder(&mut shapes, from, to, radii[0])),
                2 => cone(&mut shapes, End { centre: from, radius: radii[0] }, End { centre: to, radius: radii[1] }),
                _ => cuboid(&mut shapes, &Frame::around(from, to - from).unwrap(), at(radii[0], radii[1], 9.0)),
            };
            parts.push(made.unwrap());
        }
        let all: Vec<Hulled> = parts.iter().map(Hulled::Body).collect();
        let body = match hull(&mut shapes, &all) {
            Ok(body) => body,
            Err(error) => {
                assert_eq!(error.fault, Fault::Missing, "{number}: {error}");
                missing += 1;
                continue;
            }
        };
        body.mesh.check().unwrap();
        // It reaches as far as its parts in every direction, and each of its triangles touches one of them
        let most = |way: Vec3| parts.iter().map(|part| reach(part, way)).fold(f64::NEG_INFINITY, f64::max);
        for _ in 0..200 {
            let way = dice.place(1.0).unit().unwrap();
            let gap = reach(&body, way) - most(way);
            assert!(gap.abs() < 0.0045, "{number}: {gap} along {way:?}");
        }
        let middle = measure(&shapes, &body).unwrap().centre;
        for (t, surface) in body.mesh.triangles.iter().zip(&body.mesh.surfaces).step_by(37) {
            let a = body.mesh.points[t[0] as usize];
            let foot = shapes.surfaces[*surface as usize].nearest(a);
            assert!(foot.distance < 1e-5, "{number}: {a:?} lies {} beside its surface", foot.distance);
            // The tip of a cone has no normal
            if let Surface::Cone { frame, radius, half_angle } = &shapes.surfaces[*surface as usize]
                && (frame.origin - frame.z * (radius / half_angle.tan()) - a).length() < 1e-5
            {
                continue;
            }
            let Some(normal) = shapes.surfaces[*surface as usize].normal(foot.u, foot.v) else { continue };
            let way = if normal.dot(a - middle) < 0.0 { -normal } else { normal };
            let gap = most(way) - a.dot(way);
            assert!(
                gap < 0.0045,
                "{number}: {gap} over a corner at {a:?} of {:?}",
                &shapes.surfaces[*surface as usize]
            );
        }
    }
    println!("{missing} of {many} are missing");
    assert_eq!(missing, 0);
}

#[test]
fn heaps_of_corners_along_an_edge() {
    let mut shapes = Shapes::default();
    // A leaning box with more points on its edges and sides, each a few last digits off
    let place = Frame::new(at(3.0, -2.0, 1.0), at(1.0, 2.0, 5.0), at(4.0, 1.0, 0.3)).unwrap();
    let mut points = Vec::new();
    for i in 0..5 {
        for j in 0..5 {
            for k in 0..5 {
                points.push(place.point(at(f64::from(i) * 1.1, f64::from(j) * 0.7, f64::from(k) * 1.3)));
            }
        }
    }
    let body = hull(&mut shapes, &[Hulled::Points(&points)]).unwrap();
    let (volume, _, faces) = look(&shapes, &body);
    near(volume, 64.0 * 1.1 * 0.7 * 1.3);
    assert_eq!(faces, "pppppp");
    assert_eq!(body.mesh.triangles.len(), 12);
}
