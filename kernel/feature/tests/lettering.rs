// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Letters on faces, with invented outlines: polygons and parabolas, whose areas are known by hand. Volumes follow from
//! them: a letter of flat area A pushed onto any face adds A h, and one bent around a cylinder of radius R adds
//! A (h + h² / 2R) outside and takes A (h - h² / 2R) when it is cut.

use body::{Body, Shapes, measure, topology};
use feature::{End, Ends, Relief, Seat, cone, cuboid, letters_straight, letters_wrapped, sphere};
use geom::{Frame, Surface};
use num::{Fault, Vec2, Vec3};
use sketch::Area;
use sketch::letters::{Contour, Outline, Piece, Spot, areas};

fn contour(points: &[[f64; 2]]) -> Contour {
    let at = |p: &[f64; 2]| Vec2::new(p[0], p[1]);
    let start = at(&points[0]);
    let pieces = points[1..].iter().chain(&points[..1]).map(|p| Piece::Line(at(p))).collect();
    Contour { start, pieces }
}

fn letters(contours: Vec<Contour>) -> Vec<Area> {
    let spot = Spot { origin: Vec2::ZERO, right: Vec2::new(1.0, 0.0), up: Vec2::new(0.0, 1.0) };
    areas(&Outline { contours }, spot, &mut 0).expect("areas")
}

fn square(x: f64, y: f64, w: f64, h: f64) -> Contour {
    contour(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]])
}

/// A square with a square hole and a dot above it: area 16 - 4 + 1 = 13.
fn holed() -> Vec<Area> {
    let hole = square(-1.0, -1.0, 2.0, 2.0).reversed();
    letters(vec![square(-2.0, -2.0, 4.0, 4.0), hole, square(-0.5, 2.5, 1.0, 1.0)])
}

/// Between a line of length 4 and a parabola of height 3: area 2/3 * 4 * 3 = 8.
fn bow() -> Vec<Area> {
    let start = Vec2::new(-2.0, -1.0);
    let pieces = vec![Piece::Line(Vec2::new(2.0, -1.0)), Piece::Quadratic(Vec2::new(0.0, 5.0), start)];
    letters(vec![Contour { start, pieces }])
}

fn volume(shapes: &Shapes, body: &Body) -> f64 {
    body.mesh.check().expect("a closed mesh");
    measure(shapes, body).expect("measured").volume
}

fn close(found: f64, wanted: f64) {
    assert!((found - wanted).abs() <= 1e-5 * wanted.abs(), "{found} and not {wanted}");
}

fn box_at(shapes: &mut Shapes, size: [f64; 3]) -> Body {
    let [x, y, z] = size;
    let frame = Frame { origin: Vec3::new(0.0, 0.0, -z / 2.0), ..Frame::WORLD };
    cuboid(shapes, &frame, Vec3::new(x, y, z)).expect("a box")
}

fn top(z: f64) -> Frame {
    Frame { origin: Vec3::new(0.0, 0.0, z), ..Frame::WORLD }
}

#[test]
fn straight_on_a_flat_face() {
    let mut shapes = Shapes::default();
    let body = box_at(&mut shapes, [20.0, 20.0, 5.0]);
    for (areas, size) in [(holed(), 13.0), (bow(), 8.0)] {
        for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
            for end in [Ends::Flat, Ends::Along] {
                let done = letters_straight(&mut shapes, &body, &areas, &top(0.0), 1.5, relief, end).expect("lettered");
                close(volume(&shapes, &done), 2000.0 + sign * size * 1.5);
            }
        }
    }
}

#[test]
fn straight_refusals() {
    let mut shapes = Shapes::default();
    let body = box_at(&mut shapes, [20.0, 20.0, 5.0]);
    let mut ask = |areas: &[Area], place: Frame, height: f64, relief, end| {
        letters_straight(&mut shapes, &body, areas, &place, height, relief, end).map(|_| ()).map_err(|e| e.fault)
    };
    for height in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(ask(&holed(), top(0.0), height, Relief::Raised, Ends::Flat), Err(Fault::Refused));
    }
    assert_eq!(ask(&[], top(0.0), 1.0, Relief::Cut, Ends::Flat), Err(Fault::Refused));
    // Over the rim, and past the flat end
    let beside = Frame { origin: Vec3::new(9.0, 0.0, 0.0), ..Frame::WORLD };
    for relief in [Relief::Raised, Relief::Cut] {
        for end in [Ends::Flat, Ends::Along] {
            assert_eq!(ask(&holed(), beside, 1.0, relief, end), Err(Fault::Refused), "{relief:?} {end:?}");
        }
    }
    assert_eq!(ask(&holed(), top(-4.0), 1.0, Relief::Raised, Ends::Flat), Err(Fault::Refused));
    assert_eq!(ask(&holed(), top(3.0), 1.0, Relief::Cut, Ends::Flat), Err(Fault::Refused));
}

#[test]
fn straight_touching_the_rim() {
    let mut shapes = Shapes::default();
    let body = box_at(&mut shapes, [20.0, 20.0, 5.0]);
    let areas = letters(vec![square(6.0, -10.0, 4.0, 4.0)]);
    for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
        let done = letters_straight(&mut shapes, &body, &areas, &top(0.0), 1.0, relief, Ends::Along).expect("lettered");
        close(volume(&shapes, &done), 2000.0 + sign * 16.0);
    }
}

#[test]
fn straight_on_a_thin_plate_and_through_it() {
    let mut shapes = Shapes::default();
    let body = box_at(&mut shapes, [20.0, 20.0, 1.0]);
    for end in [Ends::Flat, Ends::Along] {
        let up = letters_straight(&mut shapes, &body, &holed(), &top(0.0), 3.0, Relief::Raised, end).expect("raised");
        close(volume(&shapes, &up), 400.0 + 13.0 * 3.0);
        let through = letters_straight(&mut shapes, &body, &holed(), &top(0.0), 3.0, Relief::Cut, end).expect("cut");
        close(volume(&shapes, &through), 400.0 - 13.0);
    }
}

#[test]
fn straight_on_a_ball() {
    let mut shapes = Shapes::default();
    let body = sphere(&mut shapes, Vec3::ZERO, 10.0).expect("a ball");
    let whole = 4000.0 * std::f64::consts::PI / 3.0;
    for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
        let done = letters_straight(&mut shapes, &body, &holed(), &top(12.0), 1.0, relief, Ends::Along).expect("ball");
        close(volume(&shapes, &done), whole + sign * 13.0);
    }
}

/// The number of the round face of a body.
fn round_face(shapes: &Shapes, body: &Body, inner: bool) -> u32 {
    let found = topology(shapes, body).expect("faces");
    let round = |face: &body::Face| {
        let surface = &shapes.surfaces[face.surface as usize];
        matches!(surface, Surface::Cylinder { .. } | Surface::Cone { .. }) && face.reversed == inner
    };
    found.faces.iter().position(round).expect("a round face") as u32
}

/// A cylinder or cone from z = 0 up.
fn upright(shapes: &mut Shapes, [bottom, top]: [f64; 2], height: f64) -> Body {
    let end = |z, radius| End { centre: Vec3::new(0.0, 0.0, z), radius };
    cone(shapes, end(0.0, bottom), end(height, top)).expect("a cone")
}

/// A rod along y, so that its wall is no plane of the coordinates.
fn rod(shapes: &mut Shapes, radius: f64, length: f64) -> Body {
    let [from, to] = [-length / 2.0, length / 2.0].map(|y| End { centre: Vec3::new(3.0, y, 1.0), radius });
    cone(shapes, from, to).expect("a rod")
}

#[test]
fn wrapped_on_a_cylinder() {
    let (radius, length) = (8.0, 30.0);
    let whole = std::f64::consts::PI * radius * radius * length;
    let seat = Seat { point: Vec3::new(3.0, 0.0, 9.0), direction: Vec3::X };
    // Level, turned by a right angle and aslant
    for direction in [Vec3::X, Vec3::Y, Vec3::new(1.0, 1.0, 0.0)] {
        for (areas, size) in [(holed(), 13.0), (bow(), 8.0)] {
            for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
                let mut shapes = Shapes::default();
                let body = rod(&mut shapes, radius, length);
                let face = round_face(&shapes, &body, false);
                let seat = Seat { direction, ..seat };
                let done = letters_wrapped(&mut shapes, &body, face, &areas, &seat, 1.0, relief).expect("wrapped");
                close(volume(&shapes, &done), whole + sign * size * (1.0 + sign * 1.0 / (2.0 * radius)));
            }
        }
    }
}

#[test]
fn wrapped_in_a_bore() {
    let mut shapes = Shapes::default();
    let outer = upright(&mut shapes, [12.0, 12.0], 20.0);
    let inner = upright(&mut shapes, [9.0, 9.0], 20.0);
    let tube = body::cut(&shapes, &outer, &[&inner]).expect("a tube");
    let whole = std::f64::consts::PI * 63.0 * 20.0;
    let face = round_face(&shapes, &tube, true);
    let seat = Seat { point: Vec3::new(0.0, 9.0, 10.0), direction: Vec3::X };
    // Raised letters stand into the bore, towards the axis
    for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
        let done = letters_wrapped(&mut shapes, &tube, face, &holed(), &seat, 1.0, relief).expect("wrapped");
        close(volume(&shapes, &done), whole + sign * 13.0 * (1.0 - sign / 18.0));
    }
}

/// The integral of 1 / distance to the tip over a flat square of side `side` whose middle is `far` from the tip.
fn over_distance(far: f64, side: f64) -> f64 {
    let steps = 400;
    let step = side / steps as f64;
    let mut sum = 0.0;
    for i in 0..steps {
        for j in 0..steps {
            let [u, v] = [i, j].map(|k| (k as f64 + 0.5) * step - side / 2.0);
            sum += 1.0 / (far + u).hypot(v);
        }
    }
    sum * step * step
}

#[test]
fn wrapped_on_a_cone() {
    // Radius 10 at the bottom, 4 at height 12
    let mut shapes = Shapes::default();
    let body = upright(&mut shapes, [10.0, 4.0], 12.0);
    let whole = std::f64::consts::PI * 12.0 / 3.0 * (100.0 + 40.0 + 16.0);
    let half = 0.5_f64.atan();
    let face = round_face(&shapes, &body, false);
    let seat = Seat { point: Vec3::new(7.0, 0.0, 6.0), direction: Vec3::Y };
    let areas = letters(vec![square(-2.0, -2.0, 4.0, 4.0)]);
    let far = 7.0 / half.sin();
    for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
        let done = letters_wrapped(&mut shapes, &body, face, &areas, &seat, 0.8, relief).expect("wrapped");
        let bend = 0.8 * 0.8 / 2.0 * half.cos() / half.sin() * over_distance(far, 4.0);
        close(volume(&shapes, &done), whole + sign * (16.0 * 0.8 + sign * bend));
    }
}

#[test]
fn wrapped_refusals() {
    let mut shapes = Shapes::default();
    let body = rod(&mut shapes, 8.0, 30.0);
    let face = round_face(&shapes, &body, false);
    let seat = Seat { point: Vec3::new(3.0, 0.0, 9.0), direction: Vec3::X };
    let mut ask = |areas: &[Area], seat: Seat, height: f64, relief| {
        letters_wrapped(&mut shapes, &body, face, areas, &seat, height, relief).map(|_| ()).map_err(|e| e.fault)
    };
    for height in [0.0, f64::NAN] {
        assert_eq!(ask(&holed(), seat, height, Relief::Raised), Err(Fault::Refused));
    }
    assert_eq!(ask(&holed(), seat, 8.0, Relief::Cut), Err(Fault::Refused), "to the axis");
    // Once around is 16 pi = 50.3 mm
    let long = letters(vec![square(0.0, 0.0, 51.0, 1.0)]);
    assert_eq!(ask(&long, seat, 1.0, Relief::Raised), Err(Fault::Refused));
    let tall = letters(vec![square(0.0, 0.0, 2.0, 16.0)]);
    assert_eq!(ask(&tall, seat, 1.0, Relief::Raised), Err(Fault::Refused), "over the end of the rod");
    let away = Seat { point: Vec3::new(3.0, 0.0, 10.0), ..seat };
    assert_eq!(ask(&holed(), away, 1.0, Relief::Raised), Err(Fault::Refused));
    let flat = Seat { direction: Vec3::Z, ..seat };
    assert_eq!(ask(&holed(), flat, 1.0, Relief::Raised), Err(Fault::Refused), "across the face");

    let ball = sphere(&mut shapes, Vec3::ZERO, 10.0).expect("a ball");
    let seat = Seat { point: Vec3::new(10.0, 0.0, 0.0), direction: Vec3::Y };
    let refused = letters_wrapped(&mut shapes, &ball, 0, &holed(), &seat, 1.0, Relief::Cut);
    assert_eq!(refused.map(|_| ()).map_err(|e| e.fault), Err(Fault::Refused));
}

#[test]
fn wrapped_over_the_tip_is_refused() {
    let mut shapes = Shapes::default();
    let body = upright(&mut shapes, [6.0, 0.0], 8.0);
    let face = round_face(&shapes, &body, false);
    let seat = Seat { point: Vec3::new(1.5, 0.0, 6.0), direction: Vec3::Y };
    let tall = letters(vec![square(-1.0, -1.0, 2.0, 5.0)]);
    for relief in [Relief::Raised, Relief::Cut] {
        let done = letters_wrapped(&mut shapes, &body, face, &tall, &seat, 0.3, relief);
        assert_eq!(done.map(|_| ()).map_err(|e| e.fault), Err(Fault::Refused));
    }
}

#[test]
fn wrapped_faces_have_their_exact_areas() {
    // A slanted bar turns into helices. The wall of the rod loses the flat area and the top has it (1 + h/R) times.
    // Both were wrong: the first when the letter began on the face itself, the second when its walls ended at the top.
    let (radius, height) = (10.0, 0.8);
    let bar = letters(vec![contour(&[[0.0, 0.0], [0.7, 0.4], [-2.3, 5.6], [-3.0, 5.2]])]);
    let flat = bar[0].size;
    for (relief, sign) in [(Relief::Raised, 1.0), (Relief::Cut, -1.0)] {
        let mut shapes = Shapes::default();
        let body = upright(&mut shapes, [radius, radius], 30.0);
        let face = round_face(&shapes, &body, false);
        let seat = Seat { point: Vec3::new(radius, 0.0, 12.0), direction: Vec3::Y };
        let done = letters_wrapped(&mut shapes, &body, face, &bar, &seat, height, relief).expect("wrapped");
        let found = topology(&shapes, &done).expect("faces");
        let of = |wanted: f64| {
            let round = found.faces.iter().filter(|face| {
                matches!(shapes.surfaces[face.surface as usize], Surface::Cylinder { radius, .. } if (radius - wanted).abs() < 1e-9)
            });
            round.map(|face| face.area).sum::<f64>()
        };
        close(of(radius + sign * height), flat * (1.0 + sign * height / radius));
        let wall = 2.0 * std::f64::consts::PI * radius * 30.0 - flat;
        assert!((of(radius) - wall).abs() < 1e-5, "{} and not {wall}", of(radius));
    }
}

/// Two blocks: one below z = `low`, 20 x 20, and one from `from` to 10 over its half with x < 0.
fn stepped(shapes: &mut Shapes, low: f64, from: f64) -> Body {
    let block = |shapes: &mut Shapes, x: f64, wide: f64, a: f64, b: f64| {
        let frame = Frame { origin: Vec3::new(x, 0.0, (a + b) / 2.0), ..Frame::WORLD };
        cuboid(shapes, &frame, Vec3::new(wide, 20.0, b - a)).expect("a block")
    };
    let one = block(shapes, 0.0, 20.0, 0.0, low);
    let two = block(shapes, -5.0, 10.0, from, 10.0);
    let post = block(shapes, -9.5, 1.0, low, 10.0);
    body::join(shapes, &[&one, &two, &post]).expect("joined")
}

#[test]
fn a_letter_across_a_step_fills_it() {
    // A bar of 4 x 2, one half of it on each level: 4 * 1 above the upper one and 4 * 5 above the lower one, 4 deep.
    let bar = letters(vec![square(-2.0, -1.0, 4.0, 2.0)]);
    let mut shapes = Shapes::default();
    let body = stepped(&mut shapes, 6.0, 6.0);
    let before = volume(&shapes, &body);
    let done = letters_straight(&mut shapes, &body, &bar, &top(10.0), 1.0, Relief::Raised, Ends::Flat).expect("raised");
    close(volume(&shapes, &done) - before, 4.0 + 20.0);
    let done = letters_straight(&mut shapes, &body, &bar, &top(6.0), 1.0, Relief::Cut, Ends::Flat).expect("cut");
    close(before - volume(&shapes, &done), 20.0 + 4.0);
}

#[test]
fn a_letter_that_reaches_under_a_shelf_is_missing() {
    let bar = letters(vec![square(-2.0, -1.0, 4.0, 2.0)]);
    let mut shapes = Shapes::default();
    let body = stepped(&mut shapes, 2.0, 8.0);
    let done = letters_straight(&mut shapes, &body, &bar, &top(10.0), 1.0, Relief::Raised, Ends::Flat);
    let error = done.expect_err("the room under the shelf would be filled too");
    assert!(matches!(error.fault, Fault::Missing), "{error}");
}

#[test]
fn a_wrapped_letter_over_a_hole_is_refused() {
    let mut shapes = Shapes::default();
    let rod = upright(&mut shapes, [10.0, 10.0], 30.0);
    let end = |x: f64| End { centre: Vec3::new(x, 0.0, 15.0), radius: 0.5 };
    let drill = cone(&mut shapes, end(5.0), end(15.0)).expect("a drill");
    let body = body::cut(&shapes, &rod, &[&drill]).expect("drilled");
    let face = round_face(&shapes, &body, false);
    let seat = Seat { point: Vec3::new(10.0, 0.0, 15.0), direction: Vec3::Y };
    // The hole lies inside of the letter and touches none of its sides.
    let bar = letters(vec![square(-2.0, -2.0, 4.0, 4.0)]);
    let error = letters_wrapped(&mut shapes, &body, face, &bar, &seat, 1.0, Relief::Raised).expect_err("over a hole");
    assert!(matches!(error.fault, Fault::Refused), "{error}");
    // Beside the hole there is room: 16 (h + h² / 2R).
    let seat = Seat { point: Vec3::new(10.0, 0.0, 22.0), direction: Vec3::Y };
    let done = letters_wrapped(&mut shapes, &body, face, &bar, &seat, 1.0, Relief::Raised).expect("beside it");
    close(volume(&shapes, &done) - volume(&shapes, &body), 16.0 * 1.05);
}

#[test]
fn a_letter_in_a_conical_bore_is_the_one_cut_into_the_cone() {
    // What stands into the bore is the same solid that a cut takes out of a cone of the bore's size.
    let bar = letters(vec![square(-1.5, -2.0, 3.0, 4.0)]);
    let mut shapes = Shapes::default();
    let plug = upright(&mut shapes, [8.0, 14.0], 20.0);
    let block = Frame { origin: Vec3::new(0.0, 0.0, 10.0), ..Frame::WORLD };
    let block = cuboid(&mut shapes, &block, Vec3::new(40.0, 40.0, 20.0)).expect("a block");
    let bored = body::cut(&shapes, &block, &[&plug]).expect("bored");
    let seat = Seat { point: Vec3::new(11.0, 0.0, 10.0), direction: Vec3::Y };
    let mut change = |body: &Body, inner: bool, relief| {
        let face = round_face(&shapes, body, inner);
        let done = letters_wrapped(&mut shapes, body, face, &bar, &seat, 0.8, relief).expect("wrapped");
        volume(&shapes, &done) - volume(&shapes, body)
    };
    let (inside, outside) = (change(&bored, true, Relief::Raised), change(&plug, false, Relief::Cut));
    close(inside, -outside);
    // Less than on a flat face, by about h / 2 over the radius of curvature, 11 / cos of the half angle.
    let half = (6.0f64 / 20.0).atan();
    assert!((inside - 12.0 * 0.8 * (1.0 - 0.4 * half.cos() / 11.0)).abs() < 0.02, "{inside}");
}
