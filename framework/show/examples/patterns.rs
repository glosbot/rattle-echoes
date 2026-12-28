// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One picture for each variant of the patterns: `cargo run --release -p show --example patterns FOLDER`.

use body::{Body, Shapes, topology};
use feature::{
    Along, Axis, Change, Distance, End, Extrude, Operation, Row, Step, along, circle, circle_level, combined, cone,
    cuboid, extrude, grid, hexagonal, joined, mirror, mirrored, moved, onto_frames, onto_points, random, repeated,
    repeated_faces, rows, screw, sphere, square, varied, without,
};
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type Make = fn(&mut Shapes) -> Result<Body>;

/// Operation, variant, body.
const SHOWN: [(&str, &str, Make); 26] = [
    ("pattern_row", "one direction", one_direction),
    ("pattern_row", "two directions at any angle", two_directions),
    ("pattern_row", "three directions in space", in_space),
    ("pattern_row", "by total length", by_total_length),
    ("pattern_row", "symmetric, odd number", odd),
    ("pattern_row", "symmetric, even number", even),
    ("pattern_row", "single copies left out", left_out),
    ("pattern_row", "of features and of faces instead of bodies", row_of_features),
    ("pattern_circle", "full turn", full_turn),
    ("pattern_circle", "part of a turn, one side", one_side),
    ("pattern_circle", "part of a turn, symmetric", part_of_a_turn),
    ("pattern_circle", "copies that keep their direction", keeps_direction),
    ("pattern_circle", "of features and of faces instead of bodies", circle_of_features),
    ("pattern_circle", "on a staircase", staircase),
    ("pattern_path", "along a curve or a chain of edges, turning with it or not", on_a_path),
    ("pattern_places", "on given points", on_points),
    ("pattern_places", "turned into given frames", in_frames),
    ("pattern_places", "square grid inside an outline", in_squares),
    ("pattern_places", "hexagonal grid inside an outline", in_hexagons),
    ("pattern_places", "at random inside an outline", at_random),
    ("pattern_places", "pattern of a pattern", twice),
    ("pattern_places", "size changes from copy to copy", growing),
    ("pattern_places", "angle changes from copy to copy", turning),
    ("mirror", "bodies", image),
    ("mirror", "features and faces", mirrored_features),
    ("mirror", "joined to the original in one step", mirrored_whole),
];

const Z: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn row(direction: Vec3, count: u32, spacing: f64) -> Row {
    Row { direction, count, spacing, symmetric: false }
}

/// A block between two corners.
fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: (low + high) * 0.5, ..Frame::WORLD }, high - low)
}

/// An upright pin that stands on a point.
fn pin(shapes: &mut Shapes, foot: Vec3, radius: f64, height: f64) -> Result<Body> {
    cone(shapes, End { centre: foot, radius }, End { centre: foot + Vec3::Z * height, radius })
}

fn border(corners: &[(f64, f64)]) -> Border {
    let corner = |i: usize| at(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    (0..corners.len()).map(|i| (i as u32, line(corner(i), corner(i + 1)))).collect()
}

fn line(from: Vec3, to: Vec3) -> Segment {
    let way = to - from;
    let direction = way.unit().unwrap_or(Vec3::X);
    Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }
}

fn arc(centre: Vec3, radius: f64, start: f64, end: f64) -> Segment {
    Segment { curve: Curve::Circle { frame: Frame { origin: centre, ..Frame::WORLD }, radius }, start, end }
}

fn prism(shapes: &mut Shapes, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true })
}

/// A flat arrow with its middle at a point. It points along x.
fn arrow(shapes: &mut Shapes, middle: Vec3, size: f64) -> Result<Body> {
    let corners = [(-1.0, -0.3), (0.1, -0.3), (0.1, -0.8), (1.0, 0.0), (0.1, 0.8), (0.1, 0.3), (-1.0, 0.3)];
    let corners = corners.map(|(x, y)| (middle.x + x * size, middle.y + y * size));
    prism(shapes, &[border(&corners)], middle.z, middle.z + 3.0)
}

/// A base with one body at many places on it.
fn on(shapes: &mut Shapes, base: &Body, body: &Body, places: &[Matrix]) -> Result<Body> {
    let all = joined(shapes, &[body], places)?;
    body::join(shapes, &[base, &all])
}

/// The faces of a body that lie on no surface of an earlier one, copied to other places.
fn new_faces(shapes: &mut Shapes, before: &Body, now: &Body, places: &[Matrix]) -> Result<Body> {
    let parts = topology(shapes, now)?;
    let is_new = |face: &u32| !before.mesh.surfaces.contains(&parts.faces[*face as usize].surface);
    let chosen: Vec<u32> = (0..parts.faces.len() as u32).filter(is_new).collect();
    repeated_faces(shapes, now, &parts, &chosen, places)
}

fn two_directions(shapes: &mut Shapes) -> Result<Body> {
    let base = prism(shapes, &[border(&[(-10.0, -10.0), (90.0, -10.0), (125.0, 50.0), (25.0, 50.0)])], 0.0, 3.0)?;
    let peg = pin(shapes, at(3.0, 0.0, 3.0), 4.0, 8.0)?;
    let slanted = at(0.5, 0.75f64.sqrt(), 0.0);
    let places = rows(&row(Vec3::X, 6, 16.0), Some(&row(slanted, 3, 23.0)))?;
    on(shapes, &base, &peg, &places)
}

fn in_space(shapes: &mut Shapes) -> Result<Body> {
    let cube = block(shapes, Vec3::ZERO, at(10.0, 8.0, 6.0))?;
    let places = grid(&[row(Vec3::X, 4, 16.0), row(Vec3::Y, 3, 16.0), row(Vec3::Z, 3, 16.0)])?;
    joined(shapes, &[&cube], &places)
}

fn by_total_length(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, Vec3::ZERO, at(104.0, 30.0, 4.0))?;
    let rib = block(shapes, at(0.0, 0.0, 4.0), at(4.0, 30.0, 16.0))?;
    let places = rows(&Row::over(Vec3::X, 7, 100.0, false)?, None)?;
    on(shapes, &base, &rib, &places)
}

fn one_direction(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-8.0, -10.0, 0.0), at(98.0, 10.0, 4.0))?;
    let wedge = prism(shapes, &[border(&[(-5.0, -7.0), (5.0, -7.0), (-5.0, 7.0)])], 4.0, 14.0)?;
    on(shapes, &base, &wedge, &rows(&row(Vec3::X, 7, 15.0), None)?)
}

/// Pegs in a row to both sides of the original, which carries a tip.
fn both_sides(shapes: &mut Shapes, count: u32, from: f64, to: f64) -> Result<Body> {
    let base = block(shapes, at(from, -12.0, 0.0), at(to, 12.0, 4.0))?;
    let peg = pin(shapes, Vec3::Z * 4.0, 7.0, 10.0)?;
    let tip = cone(shapes, End { centre: Vec3::Z * 14.0, radius: 7.0 }, End { centre: Vec3::Z * 28.0, radius: 0.0 })?;
    let places = rows(&Row { symmetric: true, ..row(Vec3::X, count, 25.0) }, None)?;
    let all = on(shapes, &base, &peg, &places)?;
    body::join(shapes, &[&all, &tip])
}

fn odd(shapes: &mut Shapes) -> Result<Body> {
    both_sides(shapes, 5, -62.0, 62.0)
}

/// Two copies stand ahead of the original and one behind.
fn even(shapes: &mut Shapes) -> Result<Body> {
    both_sides(shapes, 4, -37.0, 62.0)
}

fn left_out(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-8.0, -8.0, 0.0), at(92.0, 64.0, 4.0))?;
    let hole = pin(shapes, Vec3::Z * -1.0, 4.0, 6.0)?;
    let one = body::cut(shapes, &base, &[&hole])?;
    let all = rows(&row(Vec3::X, 7, 14.0), Some(&row(Vec3::Y, 5, 14.0)))?;
    // An empty cross in the middle.
    let cross: Vec<usize> = (0..35)
        .filter(|i| (i / 5 == 3 && (1..4).contains(&(i % 5))) || (i % 5 == 2 && (2..5).contains(&(i / 5))))
        .collect();
    repeated(shapes, &one, &[Step { tool: &hole, operation: Operation::Cut }], &without(&all, &cross)?)
}

/// Behind a boss with a hole, copied by its two steps; in front a pocket, copied by its faces.
fn row_of_features(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, Vec3::ZERO, at(110.0, 50.0, 8.0))?;
    let boss = pin(shapes, at(13.0, 35.0, 8.0), 8.0, 8.0)?;
    let hole = pin(shapes, at(13.0, 35.0, -1.0), 4.0, 18.0)?;
    let places = rows(&row(Vec3::X, 5, 21.0), None)?;
    let one = body::cut(shapes, &body::join(shapes, &[&base, &boss])?, &[&hole])?;
    let steps = [Step { tool: &boss, operation: Operation::Join }, Step { tool: &hole, operation: Operation::Cut }];
    let bosses = repeated(shapes, &one, &steps, &places)?;
    let pocket = prism(shapes, &[border(&[(6.0, 6.0), (20.0, 6.0), (6.0, 20.0)])], 3.0, 9.0)?;
    let one = body::cut(shapes, &bosses, &[&pocket])?;
    new_faces(shapes, &bosses, &one, &places)
}

fn full_turn(shapes: &mut Shapes) -> Result<Body> {
    let base = pin(shapes, Vec3::ZERO, 50.0, 4.0)?;
    let arrow = arrow(shapes, at(37.0, 0.0, 4.0), 9.0)?;
    on(shapes, &base, &arrow, &circle(&Z, 8, TAU, false)?)
}

fn part_of_a_turn(shapes: &mut Shapes) -> Result<Body> {
    let base = pin(shapes, Vec3::ZERO, 50.0, 4.0)?;
    let arrow = arrow(shapes, at(37.0, 0.0, 4.0), 9.0)?;
    on(shapes, &base, &arrow, &circle(&Z, 5, PI, true)?)
}

/// Four arrows over 120 degrees, the original at the end.
fn one_side(shapes: &mut Shapes) -> Result<Body> {
    let base = pin(shapes, Vec3::ZERO, 50.0, 4.0)?;
    let arrow = arrow(shapes, at(37.0, 0.0, 4.0), 9.0)?;
    on(shapes, &base, &arrow, &circle(&Z, 4, TAU / 3.0, false)?)
}

fn keeps_direction(shapes: &mut Shapes) -> Result<Body> {
    let base = pin(shapes, Vec3::ZERO, 50.0, 4.0)?;
    let arrow = arrow(shapes, at(37.0, 0.0, 4.0), 9.0)?;
    on(shapes, &base, &arrow, &circle_level(&Z, at(37.0, 0.0, 4.0), 8, TAU, false)?)
}

/// Pins on a disc, copied by their step; gaps in its rim, copied by their faces.
fn circle_of_features(shapes: &mut Shapes) -> Result<Body> {
    let base = pin(shapes, Vec3::ZERO, 50.0, 8.0)?;
    let peg = pin(shapes, at(28.0, 0.0, 8.0), 5.0, 8.0)?;
    let one = body::join(shapes, &[&base, &peg])?;
    let pegs = repeated(shapes, &one, &[Step { tool: &peg, operation: Operation::Join }], &circle(&Z, 6, TAU, false)?)?;
    let gap = block(shapes, at(40.0, -3.0, -1.0), at(60.0, 3.0, 9.0))?;
    let one = body::cut(shapes, &pegs, &[&gap])?;
    new_faces(shapes, &pegs, &one, &circle(&Z, 24, TAU, false)?)
}

fn staircase(shapes: &mut Shapes) -> Result<Body> {
    let column = pin(shapes, Vec3::ZERO, 8.0, 124.0)?;
    let step = prism(shapes, &[border(&[(5.0, -2.0), (40.0, -9.0), (40.0, 9.0), (5.0, 2.0)])], 0.0, 4.0)?;
    on(shapes, &column, &step, &screw(&Z, 21, PI / 8.0, 5.0, false)?)
}

/// The same path twice: in front the arrows turn with it, behind they keep their direction.
fn on_a_path(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-15.0, -45.0, 0.0), at(155.0, 95.0, 4.0))?;
    let path = [
        line(Vec3::ZERO, at(20.0, 0.0, 0.0)),
        arc(at(20.0, 30.0, 0.0), 30.0, -FRAC_PI_2, 0.0),
        arc(at(80.0, 30.0, 0.0), 30.0, PI, 0.0),
        arc(at(140.0, 30.0, 0.0), 30.0, PI, 3.0 * FRAC_PI_2),
    ];
    let mut whole = base;
    for (y, turns) in [(-30.0, true), (30.0, false)] {
        let arrow = arrow(shapes, at(0.0, y, 4.0), 8.0)?;
        let places =
            along(&Along { path: &path, count: 13, distance: Distance::Whole, start: 0.0, symmetric: false, turns })?;
        // The path begins where the arrow stands.
        let here = Matrix { origin: Vec3::Y * y, ..Matrix::IDENTITY };
        let back = Matrix { origin: Vec3::Y * -y, ..Matrix::IDENTITY };
        let places: Vec<Matrix> = places.iter().map(|place| back.then(place).then(&here)).collect();
        whole = on(shapes, &whole, &arrow, &places)?;
    }
    Ok(whole)
}

fn on_points(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-10.0, -10.0, 0.0), at(90.0, 60.0, 4.0))?;
    let peg = pin(shapes, at(0.0, 0.0, 2.0), 5.0, 12.0)?;
    let points =
        [(0.0, 0.0), (22.0, 9.0), (47.0, 3.0), (78.0, 14.0), (64.0, 33.0), (31.0, 36.0), (8.0, 48.0), (80.0, 50.0)];
    let points = points.map(|(x, y)| at(x, y, 2.0));
    on(shapes, &base, &peg, &onto_points(points[0], &points)?)
}

/// Pins that stand on a ball.
fn in_frames(shapes: &mut Shapes) -> Result<Body> {
    let ball = sphere(shapes, Vec3::ZERO, 25.0)?;
    let peg = cone(shapes, End { centre: Vec3::Z * 20.0, radius: 5.0 }, End { centre: Vec3::Z * 42.0, radius: 2.0 })?;
    let ways = [
        at(1.0, 0.0, 0.0),
        at(0.0, 1.0, 0.0),
        at(-1.0, 0.0, 0.0),
        at(0.0, -1.0, 0.0),
        at(1.0, 1.0, 1.0),
        at(-1.0, -1.0, 1.0),
    ];
    let frame = |way: Vec3| Frame::around(Vec3::ZERO, way).ok_or(Error::argument("a direction without a length"));
    let frames = ways.into_iter().map(frame).collect::<Result<Vec<_>>>()?;
    on(shapes, &ball, &peg, &onto_frames(&Frame::WORLD, &frames)?)
}

/// Holes at some points of a plate that is given by its border.
fn holes(shapes: &mut Shapes, outline: Border, points: &[Vec3], radius: f64) -> Result<Body> {
    let plate = prism(shapes, &[outline], 0.0, 4.0)?;
    let first = *points.first().ok_or(Error::refused("no point lies inside"))?;
    let hole = pin(shapes, first - Vec3::Z, radius, 6.0)?;
    let one = body::cut(shapes, &plate, &[&hole])?;
    repeated(shapes, &one, &[Step { tool: &hole, operation: Operation::Cut }], &onto_points(first, points)?)
}

fn in_squares(shapes: &mut Shapes) -> Result<Body> {
    let outline = border(&[(0.0, 0.0), (100.0, 0.0), (100.0, 35.0), (40.0, 35.0), (40.0, 80.0), (0.0, 80.0)]);
    let place = Frame { origin: at(8.0, 8.0, 0.0), ..Frame::WORLD };
    let local: Border = outline
        .iter()
        .map(|(id, s)| (*id, line(s.start_point() - place.origin, s.end_point() - place.origin)))
        .collect();
    let points = square(&place, &[local], 12.0, 0.0, 6.0)?;
    holes(shapes, outline, &points, 4.0)
}

fn in_hexagons(shapes: &mut Shapes) -> Result<Body> {
    let outline = vec![(0, arc(Vec3::ZERO, 50.0, 0.0, TAU))];
    let points = hexagonal(&Frame::WORLD, std::slice::from_ref(&outline), 12.0, 0.0, 6.0)?;
    holes(shapes, outline, &points, 4.5)
}

fn at_random(shapes: &mut Shapes) -> Result<Body> {
    let outline = vec![(0, arc(Vec3::ZERO, 50.0, 0.0, TAU))];
    let points = random(&Frame::WORLD, std::slice::from_ref(&outline), 60, 9.0, 5.0, 1)?;
    holes(shapes, outline, &points, 3.0)
}

/// A row of rings of pins.
fn twice(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-22.0, -22.0, 0.0), at(122.0, 22.0, 4.0))?;
    let peg = pin(shapes, at(15.0, 0.0, 4.0), 4.0, 8.0)?;
    let places = combined(&rows(&row(Vec3::X, 3, 50.0), None)?, &circle(&Z, 6, TAU, false)?)?;
    on(shapes, &base, &peg, &places)
}

fn growing(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-8.0, -20.0, 0.0), at(152.0, 20.0, 4.0))?;
    let peg = pin(shapes, Vec3::Z * 4.0, 5.0, 8.0)?;
    let change = Change { centre: Vec3::Z * 4.0, growth: 0.3, axis: Vec3::Z, angle: 0.0 };
    let places = varied(&rows(&row(Vec3::X, 6, 26.0), None)?, &change)?;
    on(shapes, &base, &peg, &places)
}

/// A tower of slabs.
fn turning(shapes: &mut Shapes) -> Result<Body> {
    let slab = block(shapes, at(-25.0, -15.0, 0.0), at(25.0, 15.0, 5.0))?;
    let change = Change { centre: Vec3::ZERO, growth: 0.0, axis: Vec3::Z, angle: PI / 30.0 };
    let places = varied(&rows(&row(Vec3::Z, 20, 5.0), None)?, &change)?;
    joined(shapes, &[&slab], &places)
}

/// Behind a boss with a hole, mirrored by its steps; in front a pocket, mirrored by its faces.
fn mirrored_features(shapes: &mut Shapes) -> Result<Body> {
    let base = block(shapes, at(-50.0, 0.0, 0.0), at(50.0, 50.0, 8.0))?;
    let boss = pin(shapes, at(30.0, 35.0, 8.0), 9.0, 8.0)?;
    let hole = pin(shapes, at(30.0, 35.0, -1.0), 4.0, 18.0)?;
    let image = feature::mirror(&Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X })?;
    let places = [Matrix::IDENTITY, image];
    let one = body::cut(shapes, &body::join(shapes, &[&base, &boss])?, &[&hole])?;
    let steps = [Step { tool: &boss, operation: Operation::Join }, Step { tool: &hole, operation: Operation::Cut }];
    let bosses = repeated(shapes, &one, &steps, &places)?;
    let pocket = prism(shapes, &[border(&[(8.0, 5.0), (44.0, 5.0), (44.0, 20.0)])], 3.0, 9.0)?;
    let one = body::cut(shapes, &bosses, &[&pocket])?;
    new_faces(shapes, &bosses, &one, &places)
}

/// Half a bracket that ends in the plane x = 0.
fn half_bracket(shapes: &mut Shapes) -> Result<Body> {
    let outline = [(0.0, 0.0), (50.0, 0.0), (50.0, 8.0), (25.0, 8.0), (15.0, 40.0), (0.0, 40.0)];
    let half = prism(shapes, &[border(&outline)], 0.0, 20.0)?;
    let bore = pin(shapes, at(0.0, 25.0, -1.0), 9.0, 22.0)?;
    body::cut(shapes, &half, &[&bore])
}

/// The half and its image: the bore in the middle is one round face.
/// The image of half a bracket at a plane beside it.
fn image(shapes: &mut Shapes) -> Result<Body> {
    let half = half_bracket(shapes)?;
    let plane = Frame { origin: at(-8.0, 0.0, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    moved(shapes, &half, &mirror(&plane)?)
}

fn mirrored_whole(shapes: &mut Shapes) -> Result<Body> {
    let half = half_bracket(shapes)?;
    mirrored(shapes, &half, &Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X })
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    show.from(Vec3::new(0.5, -1.2, 1.3));
    for (operation, variant, make) in SHOWN {
        let mut shapes = Shapes::default();
        let body = make(&mut shapes).map_err(|error| format!("{operation}, {variant}: {error}"))?;
        body.mesh.check().map_err(|why| format!("{operation}, {variant}: {why}"))?;
        if operation == "mirror" && variant.starts_with("joined") {
            // Behind the result, in another colour: the half before.
            let half = half_bracket(&mut shapes)?;
            let half = moved(&mut shapes, &half, &Matrix { origin: at(0.0, 45.0, 30.0), ..Matrix::IDENTITY })?;
            show.add(operation, variant, &shapes, &[&body, &half])?;
        } else if operation == "mirror" && variant == "bodies" {
            let half = half_bracket(&mut shapes)?;
            show.add(operation, variant, &shapes, &[&body, &half])?;
        } else {
            show.add(operation, variant, &shapes, &[&body])?;
        }
    }
    Ok(())
}
