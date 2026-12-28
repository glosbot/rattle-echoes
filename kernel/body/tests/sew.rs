// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids sewn from single faces. The volumes and areas are worked out by hand.

use body::faces::{Piece, Sewn, sew};
use body::{Shapes, faces, measure, topology};
use geom::{Curve, Ends, Frame, Segment, SplineSurface, Surface, Way};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    Segment { curve: Curve::Line { origin: from, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

/// A closed chain of straight lines.
fn chain(corners: &[Vec3]) -> Vec<Segment> {
    (0..corners.len()).map(|i| line(corners[i], corners[(i + 1) % corners.len()])).collect()
}

/// A circle around the origin that begins at an angle and runs around once.
fn circle(radius: f64, start: f64) -> Vec<Segment> {
    vec![Segment { curve: Curve::Circle { frame: Frame::WORLD, radius }, start, end: start + TAU }]
}

/// A flat piece at the height z that looks up.
fn flat(z: f64, outline: &[Segment], holes: &[Vec<Segment>]) -> Piece {
    let frame = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    Piece::outlined(Surface::Plane { frame }, outline, holes).unwrap()
}

/// Sews and compares: volume, area, how many faces, edges and corners.
fn expect(name: &str, pieces: &[Piece], limit: f64, [volume, area]: [f64; 2], counts: [usize; 3], part: f64) -> Sewn {
    let mut shapes = Shapes::default();
    let sewn = sew(&mut shapes, pieces, limit).unwrap_or_else(|error| panic!("{name}: {error}"));
    sewn.body.mesh.check().unwrap();
    let size = measure(&shapes, &sewn.body).unwrap_or_else(|error| panic!("{name}: {error}"));
    let near = |a: f64, b: f64| (a - b).abs() <= part * b.abs();
    assert!(near(size.volume, volume), "{name}: volume {} for {volume}", size.volume);
    assert!(near(size.area, area), "{name}: area {} for {area}", size.area);
    let t = topology(&shapes, &sewn.body).unwrap();
    assert_eq!([t.faces.len(), t.edges.len(), t.corners.len()], counts, "{name}: faces, edges, corners");
    assert_eq!(sewn.faces.faces.len(), pieces.len());
    // The exact faces are good for a file: they make the same solid once more
    let mut again = Shapes::default();
    let body = faces::body(&mut again, &sewn.faces).unwrap_or_else(|error| panic!("{name}, again: {error}"));
    assert!(near(measure(&again, &body).unwrap().volume, volume), "{name}, again");
    // The same input gives the same bits
    let mut again = Shapes::default();
    assert_eq!(sew(&mut again, pieces, limit).unwrap().body, sewn.body, "{name}");
    sewn
}

fn refused(pieces: &[Piece], limit: f64, words: &str) {
    let error = sew(&mut Shapes::default(), pieces, limit).unwrap_err();
    assert!(error.fault == Fault::Refused && error.text.contains(words), "{error}");
}

/// A box of 2 x 3 x 4 whose faces look here and there, and whose top lies `up` mm too high.
fn cuboid(up: f64) -> Vec<Piece> {
    let wall = |a: [f64; 2], b: [f64; 2]| {
        // Drawn on a plane whose x goes along the wall and whose y goes up
        let (from, to) = (v(a[0], a[1], 0.0), v(b[0], b[1], 0.0));
        let x = (to - from).unit().unwrap();
        let frame = Frame { origin: from, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        let long = (to - from).length();
        let corners = [v(0.0, 0.0, 0.0), v(long, 0.0, 0.0), v(long, 4.0, 0.0), v(0.0, 4.0, 0.0)];
        Piece::outlined(Surface::Plane { frame }, &chain(&corners), &[]).unwrap()
    };
    let ground = [v(0.0, 0.0, 0.0), v(2.0, 0.0, 0.0), v(2.0, 3.0, 0.0), v(0.0, 3.0, 0.0)];
    let mut back = ground;
    back.reverse();
    vec![
        // The bottom looks up into the box, and its outline is drawn against the clock
        flat(0.0, &chain(&back), &[]),
        // These two look outwards, those two inwards
        wall([0.0, 0.0], [2.0, 0.0]),
        wall([2.0, 0.0], [2.0, 3.0]),
        wall([0.0, 3.0], [2.0, 3.0]),
        wall([0.0, 0.0], [0.0, 3.0]),
        flat(4.0 + up, &chain(&ground), &[]),
    ]
}

#[test]
fn a_box_from_faces_that_look_here_and_there() {
    let sewn = expect("box", &cuboid(0.0), 1e-5, [24.0, 52.0], [6, 12, 8], 1e-9);
    assert!(sewn.gap < 1e-12, "{}", sewn.gap);
    let flipped: Vec<bool> = sewn.faces.faces.iter().map(|face| face.flipped).collect();
    assert_eq!(flipped, [true, false, false, true, true, false]);
    assert_eq!((sewn.faces.edges.len(), sewn.faces.corners.len()), (12, 8));
}

#[test]
fn a_gap_is_measured() {
    // The top lies 0.0001 mm too high. The volume lies between that of the two heights
    let sewn = expect("open box", &cuboid(1e-4), 2e-4, [24.0003, 52.0005], [6, 12, 8], 2e-5);
    assert!((sewn.gap - 1e-4).abs() < 1e-12, "{}", sewn.gap);
    refused(&cuboid(1e-4), 5e-5, "has no partner within 0.00005 mm");
}

#[test]
fn a_missing_and_a_doubled_face() {
    let mut pieces = cuboid(0.0);
    let last = pieces.pop().unwrap();
    refused(&pieces, 1e-5, "has no partner");
    pieces.extend([last.clone(), last]);
    refused(&pieces, 1e-5, "more than two borders meet");
    refused(&[], 1e-5, "no pieces");
    refused(&cuboid(0.0), 1e-10, "below 0.000000001 mm");
    let two: Vec<Piece> = [0.0, 10.0]
        .iter()
        .flat_map(|x| {
            let aside = move |p: Piece| {
                let put = num::Matrix { origin: Vec3::X * *x, ..num::Matrix::IDENTITY };
                let borders = p.borders.iter().map(|b| b.iter().map(|s| s.moved(&put).unwrap()).collect()).collect();
                Piece { surface: p.surface.moved(&put).unwrap(), borders }
            };
            cuboid(0.0).into_iter().map(aside)
        })
        .collect();
    refused(&two, 1e-5, "does not hang together");
}

/// A ring plate, 2 mm thick, from the radius 2 to 5, whose two rims bulge out by 0.5 as halves of an ellipse.
#[test]
fn a_ring_with_round_rims() {
    let rim = |radius: f64, bulge: f64, turn: f64| {
        let frame =
            Frame { origin: Vec3::X * radius, x: Vec3::X * bulge.signum(), y: Vec3::Z, z: -Vec3::Y * bulge.signum() };
        // The long half axis goes up, the short one out
        let frame = Frame { x: frame.y, y: -frame.x, z: frame.z, ..frame };
        let half = Segment { curve: Curve::Ellipse { frame, major: 1.0, minor: bulge.abs() }, start: -PI, end: 0.0 };
        let half = SplineSurface::revolved(&half.to_spline(), &Frame::WORLD, turn, turn + TAU);
        Piece::whole(half).unwrap()
    };
    // The circles of the flat faces begin elsewhere than the rims
    let pieces = [
        rim(5.0, 0.5, 0.3),
        flat(1.0, &circle(5.0, 1.0), &[circle(2.0, 2.0)]),
        rim(2.0, -0.5, 1.1),
        flat(-1.0, &circle(5.0, 0.0), &[circle(2.0, 0.5)]),
    ];
    // The flat ring has 42π. Half an ellipse has π/4, its centre lies c = 2/(3π) beside the rim: with Pappus
    // 2π (5 + c) π/4 outside and 2π (2 - c) π/4 inside, so c drops out
    let volume = 42.0 * PI + 3.5 * PI * PI;
    // The rims: 2π ∫ (r ± 0.5 cos t) ds with ds² = cos² t + 0.25 sin² t; the parts with cos drop out as well
    let steps = 2000;
    let arc = |k: usize| (((k as f64 + 0.5) / steps as f64 - 0.5) * PI).sin_cos();
    let length: f64 = (0..steps).map(arc).map(|(sin, cos)| cos.hypot(0.5 * sin)).sum::<f64>() * PI / steps as f64;
    let area = 2.0 * 21.0 * PI + 2.0 * PI * 7.0 * length;
    let sewn = expect("ring", &pieces, 1e-5, [volume, area], [4, 4, 0], 1e-6);
    assert!(sewn.gap < 1e-9, "{}", sewn.gap);
}

#[test]
fn a_dome_of_points_on_a_round_foot() {
    // The top is z = 2 + (x² - y²) / 10 + x / 20 through 7 x 7 points, cut out along a circle that is drawn in its
    // parameters. The wall is a cylinder between that curve and the circle on the ground.
    let way = Way::even(7, -4.0, 4.0, Ends::Open);
    let place = |x: f64, y: f64| v(x, y, 2.0 + (x * x - y * y) / 10.0 + x / 20.0);
    let points: Vec<Vec3> =
        way.places.iter().flat_map(|&x| way.places.iter().map(move |&y| (x, y))).map(|(x, y)| place(x, y)).collect();
    let top = SplineSurface::through_grid(&points, &way, &way).unwrap();
    let top = Piece::outlined(Surface::Spline(Arc::new(top)), &circle(3.0, 0.0), &[]).unwrap();
    let wall = Surface::Cylinder { frame: Frame::WORLD, radius: 3.0 };
    let wall = Piece { surface: wall, borders: vec![circle(3.0, 0.0), vec![top.borders[0][0].reversed()]] };
    let pieces = [flat(0.0, &circle(3.0, 0.0), &[]), wall, top];
    // Over the circle x² - y² and x add nothing: 9π times 2. The wall unrolled is 6π x 2, the top has no short formula:
    // ∫ √(1 + (x/5 + 1/20)² + (y/5)²), by rings and spokes
    let mut dome = 0.0;
    let (rings, spokes) = (400, 64);
    for i in 0..rings {
        let r = 3.0 * (i as f64 + 0.5) / rings as f64;
        for k in 0..spokes {
            let (sin, cos) = (TAU * k as f64 / spokes as f64).sin_cos();
            let slope = v(r * cos / 5.0 + 0.05, r * sin / 5.0, 1.0);
            dome += slope.length() * r * 3.0 / rings as f64 * TAU / spokes as f64;
        }
    }
    let area = 9.0 * PI + 12.0 * PI + dome;
    let sewn = expect("dome", &pieces, 1e-5, [18.0 * PI, area], [3, 2, 0], 2e-6);
    assert!(sewn.gap < 1e-9, "{}", sewn.gap);
}

#[test]
fn a_ring_without_a_border() {
    let round = Segment {
        curve: Curve::Circle {
            frame: Frame { origin: Vec3::X * 5.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y },
            radius: 2.0,
        },
        start: 0.0,
        end: TAU,
    };
    let ring = SplineSurface::revolved(&round.to_spline(), &Frame::WORLD, 0.0, TAU);
    let piece = Piece::whole(ring).unwrap();
    assert!(piece.borders.is_empty());
    expect("ring", &[piece], 1e-5, [40.0 * PI * PI, 40.0 * PI * PI], [1, 0, 0], 1e-6);
}

/// A pin whose wall is a rectangle on the cylinder, sewn to itself. The seam ends where the wall's circles begin; the
/// lids come first and begin elsewhere.
#[test]
fn a_wall_with_a_seam() {
    let corners = [v(0.0, 0.0, 0.0), v(TAU, 0.0, 0.0), v(TAU, 5.0, 0.0), v(0.0, 5.0, 0.0)];
    let wall = Surface::Cylinder { frame: Frame::WORLD, radius: 2.0 };
    let wall = Piece::outlined(wall, &chain(&corners), &[]).unwrap();
    let lid = |z| flat(z, &circle(2.0, 1.0), &[]);
    let sewn = expect("pin", &[lid(0.0), lid(5.0), wall], 1e-5, [20.0 * PI, 28.0 * PI], [3, 2, 0], 1e-6);
    // The circles of the wall are drawn within 1e-6 mm
    assert!(sewn.gap <= 1e-6, "{}", sewn.gap);
    let starts: Vec<Vec3> = sewn.faces.corners.clone();
    assert_eq!(starts.len(), 2);
    assert!(starts.iter().all(|p| (p.x - 2.0).abs() < 1e-9 && p.y.abs() < 1e-9), "{starts:?}");
}

/// A tube whose section is an eight that makes half a turn on the way round: its two ends fit each other, but the
/// inside of one meets the outside of the other.
#[test]
fn a_skin_with_one_side() {
    let place = |i: usize, j: usize| {
        let (turn, t) = (TAU * i as f64 / 24.0, TAU * j as f64 / 32.0);
        let (sin, cos) = (turn / 2.0).sin_cos();
        let (a, b) = (t.sin(), (2.0 * t).sin());
        let out = 5.0 + a * cos - b * sin;
        v(out * turn.cos(), out * turn.sin(), a * sin + b * cos)
    };
    let points: Vec<Vec3> = (0..=24).flat_map(|i| (0..32).map(move |j| place(i, j))).collect();
    let along = Way::even(25, 0.0, 1.0, Ends::Open);
    let bottle = SplineSurface::through_grid(&points, &along, &Way::even(32, 0.0, 1.0, Ends::Ring)).unwrap();
    refused(&[Piece::whole(bottle).unwrap()], 1e-5, "in the same direction");
}

#[test]
fn whole_surfaces_and_their_borders() {
    // Half a ball has one round border, a quarter of it three straight ones less one that shrank to the pole
    let quarter = Segment {
        curve: Curve::Circle { frame: Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }, radius: 2.0 },
        start: 0.0,
        end: FRAC_PI_2,
    }
    .to_spline();
    let ball = |to: f64| Piece::whole(SplineSurface::revolved(&quarter, &Frame::WORLD, 0.0, to)).unwrap();
    let counts = |piece: &Piece| piece.borders.iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(counts(&ball(TAU)), [1]);
    assert_eq!(counts(&ball(FRAC_PI_2)), [3]);
    let half = [ball(TAU), flat(0.0, &circle(2.0, 0.0), &[])];
    expect("half a ball", &half, 1e-5, [16.0 / 3.0 * PI, 12.0 * PI], [2, 1, 0], 1e-6);
}

/// A bolt of 0.8 mm height over a long ellipse. On the way up the ellipse turns by one radian, and its wall bulges out by
/// 0.075 as half an ellipse: the wall bends to one side across and to the other along the turn. There the longest side
/// of a triangle can be close to the wall while its parts are not, and the wall leans over its own border, so that a
/// place a little beside a point of the border is nearer to it than all places around.
#[test]
fn a_wall_that_bends_to_both_sides() {
    const AROUND: usize = 120;
    const ACROSS: usize = 25;
    let [long, short, height, bulge, twist] = [4.0, 0.8, 0.8, 0.075, 1.0];
    // The place on the wall at an angle of the ellipse and an angle of the bulge from 0 to π
    let place = |t: f64, turn: f64| {
        let ((sin, cos), (tilt, straight)) = (t.sin_cos(), f64::sin_cos(twist));
        let (a, b) = (long * cos, short * sin);
        let (low, high) = (v(a, b, 0.0), v(a * straight - b * tilt, a * tilt + b * straight, height));
        let out = v(-long * sin, short * cos, 0.0).cross(Vec3::Z).unit().unwrap();
        low + (high - low) * ((1.0 - turn.cos()) / 2.0) + out * (bulge * turn.sin())
    };
    let points: Vec<Vec3> = (0..AROUND * ACROSS)
        .map(|n| (TAU * (n / ACROSS) as f64 / AROUND as f64, PI * (n % ACROSS) as f64 / (ACROSS - 1) as f64))
        .map(|(t, turn)| place(t, turn))
        .collect();
    let around = Way::even(AROUND, 0.0, 1.0, Ends::Ring);
    let wall = SplineSurface::through_grid(&points, &around, &Way::even(ACROSS, 0.0, 1.0, Ends::Open)).unwrap();
    let wall = Piece::whole(wall).unwrap();
    let lid = |z: f64, border: Segment| {
        let frame = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
        Piece { surface: Surface::Plane { frame }, borders: vec![vec![border]] }
    };
    let border = |z: f64| wall.borders.iter().map(|b| b[0].clone()).find(|b| (b.start_point().z - z).abs() < 1e-6);
    let pieces = [lid(0.0, border(0.0).unwrap()), lid(height, border(height).unwrap().reversed()), wall.clone()];

    // A third of ∮ p · dA: the lid at the ground adds nothing, the upper one its height times the area of the ellipse
    let oval = PI * long * short;
    let [mut volume, mut area] = [height * oval / 3.0, 2.0 * oval];
    let (steps, rows) = (4000, 400);
    let (dt, dturn) = (TAU / steps as f64, PI / rows as f64);
    for i in 0..steps {
        for k in 0..rows {
            let (t, turn) = ((i as f64 + 0.5) * dt, (k as f64 + 0.5) * dturn);
            let along = place(t + dt / 2.0, turn) - place(t - dt / 2.0, turn);
            let part = along.cross(place(t, turn + dturn / 2.0) - place(t, turn - dturn / 2.0));
            volume += place(t, turn).dot(part) / 3.0;
            area += part.length();
        }
    }
    // The rims bend with a radius of 0.075² / 0.4 = 0.014 mm, only seven times what a facet may lie beside its surface.
    // So the sizes are less exact than elsewhere, the area more so than the volume
    expect("bolt", &pieces, 1e-5, [volume, area], [3, 2, 0], 1e-3);
    let mut shapes = Shapes::default();
    let sewn = sew(&mut shapes, &pieces, 1e-5).unwrap();
    let size = measure(&shapes, &sewn.body).unwrap();
    assert!((size.volume / volume - 1.0).abs() < 2e-5, "volume {} for {volume}", size.volume);
}
