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

/// A pyramid of 20 x 20 x 10 whose walls lean at 45 degrees. Two of them stand off by `by`, the other two in by as much, so
/// that no point lies on all four: the tip is `by` beside each. Wide limits must not make a body that later steps refuse.
/// Triangles can lean a little to come through one tip. Walls with a fourth corner, in the middle of the ground, cannot.
#[test]
fn walls_that_miss_each_other_in_the_tip() {
    let ends = [v(10.0, -10.0, 0.0), v(10.0, 10.0, 0.0), v(-10.0, 10.0, 0.0), v(-10.0, -10.0, 0.0)];
    let pieces = |by: f64, is_large: bool| {
        let middle = |a: Vec3, b: Vec3| is_large.then_some((a + b) * 0.5);
        let ground: Vec<Vec3> =
            (0..4).flat_map(|i| [Some(ends[i]), middle(ends[i], ends[(i + 1) % 4])]).flatten().collect();
        let mut pieces = vec![Piece { surface: Surface::Plane { frame: Frame::WORLD }, borders: vec![chain(&ground)] }];
        for i in 0..4 {
            let (a, b, tip) = (ends[i], ends[(i + 1) % 4], v(0.0, 0.0, 10.0));
            let normal = (b - a).cross(tip - a).unit().unwrap();
            let off = normal * if i % 2 == 0 { by } else { -by };
            let corners: Vec<Vec3> =
                [Some(a), middle(a, b), Some(b), Some(tip)].into_iter().flatten().map(|p| p + off).collect();
            let frame = Frame::around(corners[0], normal).unwrap();
            pieces.push(Piece { surface: Surface::Plane { frame }, borders: vec![chain(&corners)] });
        }
        pieces
    };
    refused(&pieces(0.05, true), 0.3, "do not meet");
    for (by, is_large) in [(0.004, true), (0.004, false), (0.05, false)] {
        let mut shapes = Shapes::default();
        let sewn = sew(&mut shapes, &pieces(by, is_large), 0.3).unwrap();
        let volume = measure(&shapes, &sewn.body).unwrap().volume;
        assert!((volume - 4000.0 / 3.0).abs() < 250.0 * by, "{by}: {volume}");
        assert!(is_large || sewn.faces.gap < 1e-9, "{by}: {}", sewn.faces.gap);
    }
}

/// A folded shade: rings of corners, each turned by half a step against the one below, with triangles between them. Every
/// face lies in its own plane, but its corners are pushed towards its middle by up to `astray`.
fn shade(sides: usize, astray: f64) -> (Vec<Piece>, f64) {
    const RINGS: [(f64, f64); 5] = [(29.25, 0.0), (55.25, 26.0), (65.0, 58.5), (46.8, 97.5), (22.1, 130.0)];
    let point = |ring: usize, k: usize| {
        let (r, z) = RINGS[ring];
        let angle = TAU * (k as f64 + 0.5 * (ring % 2) as f64) / sides as f64;
        v(r * angle.cos(), r * angle.sin(), z)
    };
    let mut faces = vec![(0..sides).rev().map(|k| point(0, k)).collect::<Vec<_>>()];
    for ring in 0..RINGS.len() - 1 {
        for k in 0..sides {
            let turned = ring % 2;
            faces.push(vec![point(ring, k), point(ring, k + 1), point(ring + 1, k + turned)]);
            faces.push(vec![point(ring + 1, k + turned), point(ring, k + 1), point(ring + 1, k + turned + 1)]);
        }
    }
    faces.push((0..sides).map(|k| point(RINGS.len() - 1, k)).collect());
    let mut seed: u32 = 7;
    let mut volume = 0.0;
    let mut pieces = Vec::new();
    for corners in &faces {
        for pair in corners[1..].windows(2) {
            volume += corners[0].dot(pair[0].cross(pair[1])) / 6.0;
        }
        let middle = corners.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / corners.len() as f64;
        let mut own = Vec::new();
        for p in corners {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let share = f64::from(seed >> 16 & 1023) / 1023.0;
            own.push(*p + (middle - *p).unit().unwrap() * (astray * share));
        }
        let frame = Frame::around(own[0], (own[1] - own[0]).cross(own[2] - own[0])).unwrap();
        pieces.push(Piece { surface: Surface::Plane { frame }, borders: vec![chain(&own)] });
    }
    (pieces, volume)
}

#[test]
fn faces_astray_meet_where_their_planes_do() {
    // The planes are the exact ones, so the solid is the exact one, too
    for astray in [0.0, 0.05, 0.2, 0.45] {
        let (pieces, volume) = shade(7, astray);
        let mut shapes = Shapes::default();
        let sewn = sew(&mut shapes, &pieces, 1.0).unwrap_or_else(|error| panic!("{astray}: {error}"));
        let size = measure(&shapes, &sewn.body).unwrap_or_else(|error| panic!("{astray}: {error}"));
        assert!((size.volume - volume).abs() < 1e-6 * volume, "{astray}: volume {} for {volume}", size.volume);
        assert!(sewn.moved <= astray * 1.5 + 1e-9, "{astray}: moved by {}", sewn.moved);
    }
}

#[test]
fn surfaces_that_do_not_meet_are_refused() {
    // The lid is a plane 0.31 mm above the end of a wall that is a ball: nothing can bring the two together along the
    // whole border, because the top of a ball of 2 mm lies below it
    let ball = Surface::Sphere { frame: Frame::WORLD, radius: 2.0 };
    let rim = |z: f64, radius: f64| {
        let frame = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU }
    };
    let small = 0.5;
    let bowl = Piece { surface: ball, borders: vec![vec![rim(f64::sqrt(4.0 - small * small), small).reversed()]] };
    let lid = flat(2.25, &[rim(0.0, small)], &[]);
    refused(&[bowl, lid], 0.35, "do not meet there");
}

#[test]
fn an_edge_between_smooth_faces_stays_in_its_place() {
    // The top of a plate is flat up to x = 0 and then an arc of 100 mm that begins there with a kink of 0.03 degrees,
    // but 0.002 mm too low. The two surfaces cross 0.58 mm beside the edge: it is not to go there
    let (r, low, end) = (100.0f64, 0.002, 5.0f64);
    let lean = 0.05f64;
    let (from, turn) = ((lean / r).asin(), ((lean + end) / r).asin());
    let up = r * from.cos() - low;
    let middle = |y: f64| Frame { origin: v(-lean, y, up), x: -Vec3::Z, y: Vec3::X, z: -Vec3::Y };
    let arc = |y: f64| Segment { curve: Curve::Circle { frame: middle(y), radius: r }, start: from, end: turn };
    let high = arc(0.0).end_point().z;
    let side = |y: f64| {
        let frame = Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let border = vec![
            line(v(-3.0, y, -3.0), v(end, y, -3.0)),
            line(v(end, y, -3.0), v(end, y, high)),
            arc(y).reversed(),
            line(v(0.0, y, -low), v(-3.0, y, 0.0)),
            line(v(-3.0, y, 0.0), v(-3.0, y, -3.0)),
        ];
        Piece { surface: Surface::Plane { frame }, borders: vec![border] }
    };
    let across = |x: f64, z: f64| line(v(x, 0.0, z), v(x, 2.0, z));
    // With the face on its left, seen from outside of the cylinder
    let round = vec![across(0.0, -low), arc(2.0), across(end, high).reversed(), arc(0.0).reversed()];
    let wall = |a: Vec3, b: Vec3| {
        let border = chain(&[a, b, b + Vec3::Y * 2.0, a + Vec3::Y * 2.0]);
        let frame = Frame::around(a, (b - a).cross(Vec3::Y)).unwrap();
        Piece { surface: Surface::Plane { frame }, borders: vec![border] }
    };
    let pieces = [
        side(0.0),
        side(2.0),
        Piece { surface: Surface::Cylinder { frame: middle(0.0), radius: r }, borders: vec![round] },
        wall(v(-3.0, 0.0, 0.0), Vec3::ZERO),
        wall(v(-3.0, 0.0, -3.0), v(end, 0.0, -3.0)),
        wall(v(-3.0, 0.0, -3.0), v(-3.0, 0.0, 0.0)),
        wall(v(end, 0.0, -3.0), v(end, 0.0, high)),
    ];
    let mut shapes = Shapes::default();
    let sewn = sew(&mut shapes, &pieces, 0.01).unwrap();
    assert!(sewn.moved < 0.003, "moved by {}", sewn.moved);
    // Below a circle from its middle to x
    let below = |x: f64| (x * (r * r - x * x).sqrt() + r * r * (x / r).asin()) / 2.0;
    let volume = 2.0 * (24.0 + end * up - below(lean + end) + below(lean));
    let size = measure(&shapes, &sewn.body).unwrap();
    assert!((size.volume / volume - 1.0).abs() < 2e-5, "volume {} for {volume}", size.volume);
}

/// Twelve sides around a drum of height 10: two flat ends with six corners and a zigzag of triangles between them, each
/// triangle with its own corners up to `astray` beside the true ones.
fn loose_drum(astray: f64) -> Vec<Piece> {
    let at = |ring: usize, k: usize| {
        let angle = TAU * (k as f64 + 0.5 * ring as f64) / 6.0;
        Vec3::new(20.0 * angle.cos(), 20.0 * angle.sin(), 10.0 * ring as f64)
    };
    let mut faces: Vec<Vec<Vec3>> = vec![(0..6).rev().map(|k| at(0, k)).collect(), (0..6).map(|k| at(1, k)).collect()];
    for k in 0..6 {
        faces.push(vec![at(0, k), at(0, k + 1), at(1, k)]);
        faces.push(vec![at(1, k), at(0, k + 1), at(1, k + 1)]);
    }
    let mut dice = 7u32;
    let mut piece = |corners: &[Vec3]| {
        let middle = corners.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / corners.len() as f64;
        let mut own = Vec::new();
        for p in corners {
            dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            own.push(*p + (middle - *p).unit().unwrap() * (astray * f64::from(dice >> 16 & 1023) / 1023.0));
        }
        let frame = Frame::around(own[0], (own[1] - own[0]).cross(own[2] - own[0])).unwrap();
        Piece { surface: Surface::Plane { frame }, borders: vec![chain(&own)] }
    };
    faces.iter().map(|corners| piece(corners)).collect()
}

#[test]
fn loose_triangles_close_without_gaps() {
    for astray in [0.0, 0.001, 0.09] {
        let sewn = sew(&mut Shapes::default(), &loose_drum(astray), 0.2).unwrap();
        let faces = &sewn.faces;
        assert!(faces.gap < 1e-9, "{astray}: {}", faces.gap);
        let mut volume = 0.0;
        for face in &faces.faces {
            let Surface::Plane { frame } = &face.surface else { panic!("a flat face") };
            let body::exact::Loop::Edges(sides) = &face.loops[0] else { panic!("edges") };
            let corners: Vec<Vec3> = sides
                .iter()
                .map(|side| {
                    let edge = &faces.edges[side.edge as usize];
                    let end = if side.forward { edge.curve.start_point() } else { edge.curve.end_point() };
                    let corner = faces.corners[if side.forward { edge.start } else { edge.end } as usize];
                    assert!(
                        (end - corner).length() < 1e-9 && frame.local(corner).z.abs() < 1e-8,
                        "{astray}: {corner:?}"
                    );
                    corner
                })
                .collect();
            for i in 1..corners.len() - 1 {
                volume += corners[0].dot(corners[i].cross(corners[i + 1])) / 6.0;
            }
        }
        // The six corners of each end, and a zigzag between them: 1/3 h (A + A + the middle section of the drum)
        let right = 10.0 / 6.0 * (2.0 * 600.0 * 3f64.sqrt() + 4.0 * middle_section());
        assert!((volume.abs() - right).abs() < 0.02 * right, "{astray}: {volume} instead of {right}");
        assert!(astray > 0.0 || (volume.abs() - right).abs() < 1e-9 * right, "{volume} instead of {right}");
    }
}

/// Half way up the drum has twelve corners, each the middle of a corner below and one above.
fn middle_section() -> f64 {
    // cos 15 degrees times the radius, twelve triangles of 30 degrees
    let radius = 20.0 * (TAU / 24.0).cos();
    6.0 * radius * radius * (TAU / 12.0).sin()
}
