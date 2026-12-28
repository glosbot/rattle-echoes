// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A toy railway: sleepers and wagons are copies along the middle line of the track, and turn with it.

use crate::draw::{arc, at, block, border, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    join, measure, moved,
    pattern::{Along, Distance, along, copies},
    solid::{End, cone},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "toy_railway",
    name: "Toy railway",
    about: "A closed track of straight and curved pieces, with a dent in one side. Only one sleeper and one wagon are \
            made: the others are copies along the middle line of the track, and each turns as the line does.",
    look_at: "The yellow sleeper is the one that is drawn. Drive the train round with its slider and watch the wagons \
              follow the curves, also the one that bends the other way. Make the dent deeper.",
    variants: &["along a curve or a chain of edges, turning with it or not"],
    settings: &[
        Setting::length("dent", "Depth of the dent", 60.0, 30.0, 100.0),
        Setting::length("spacing", "Wanted space between sleepers", 24.0, 16.0, 36.0),
        Setting::count("wagons", "Wagons", 3, 1, 5),
        Setting::length("drive", "Where the engine is, along the track", 310.0, 0.0, 1400.0),
    ],
    build,
};

/// Half the distance between the middles of the two curves, and their radius.
const LONG: f64 = 170.0;
const ROUND: f64 = 130.0;
/// Half the distance from rail to rail.
const GAUGE: f64 = 16.0;
/// From one wagon to the next.
const CAR: f64 = 74.0;

/// The middle line, `out` millimetres further out, from the left end of the front side. `dent` is how far the back
/// side reaches in.
fn track(dent: f64, out: f64) -> Result<(Vec<Segment>, Vec3, f64)> {
    let low = ROUND - dent;
    // A circle behind the track that touches both end curves from outside.
    let radius = (LONG * LONG + low * low - ROUND * ROUND) / (2.0 * (ROUND - low));
    let middle = at(0.0, low + radius);
    let up = middle.y.atan2(LONG);
    let (left, right) = (at(-LONG, 0.0), at(LONG, 0.0));
    let y = -ROUND - out;
    let pieces = vec![
        line(at(-LONG, y), at(LONG, y))?,
        arc(right, ROUND + out, -FRAC_PI_2, PI - up),
        arc(middle, radius - out, -up, up - PI),
        arc(left, ROUND + out, up, 3.0 * FRAC_PI_2),
    ];
    Ok((pieces, middle, radius))
}

/// The places of `count` copies along the track, each turned with it.
fn places_along(path: &[Segment], count: u32, distance: Distance, start: f64) -> Result<Vec<Matrix>> {
    along(&Along { path, count, distance, start, symmetric: false, turns: true })
}

/// Where something that was made at the start of the track stands `way` millimetres further.
fn place(path: &[Segment], way: f64) -> Result<Matrix> {
    let length: f64 = path.iter().map(Segment::length).sum();
    let way = way.rem_euclid(length);
    if way < 0.001 || way > length - 0.001 {
        return Ok(Matrix::IDENTITY);
    }
    Ok(places_along(path, 2, Distance::Step(way), 0.0)?[1])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (dent, spacing) = (values.number("dent")?, values.number("spacing")?);
    let (wagons, drive) = (values.count("wagons")?, values.number("drive")?);
    let (path, middle, radius) = track(dent, 0.0)?;
    let length: f64 = path.iter().map(Segment::length).sum();

    stage.step("Ground", "A green board under the track.");
    let ground = block(&mut stage.shapes, Vec3::new(-340.0, -175.0, -8.0), Vec3::new(340.0, 175.0, 0.0))?;
    stage.show("Board", Look::Green, ground)?;

    stage.step("One sleeper", "A flat piece of wood across the start of the middle line.");
    let sleeper = block(
        &mut stage.shapes,
        Vec3::new(-LONG - 4.0, -ROUND - 26.0, 0.0),
        Vec3::new(-LONG + 4.0, -ROUND + 26.0, 4.0),
    )?;
    stage.show("The sleeper that is drawn", Look::Yellow, sleeper.clone())?;

    let count = (length / spacing).round() as u32;
    stage.step(
        "Sleepers along the track",
        format!("{count} places share the closed line of {length:.0} mm evenly, and each copy turns with the line."),
    );
    let places = places_along(&path, count, Distance::Whole, 0.0)?;
    let made = copies(&mut stage.shapes, &sleeper, &places[1..])?;
    let step = length / f64::from(count);
    stage.note("From sleeper to sleeper along the line", step, "mm");
    // The circle of the dent touches the end curves from outside: nothing of the track is nearer to its middle.
    let mut nearest = f64::MAX;
    for body in &made {
        let centre = measure(&stage.shapes, body)?.centre;
        nearest = nearest.min((at(centre.x, centre.y) - middle).length());
    }
    stage.proof("Nearest sleeper to the middle of the dent", nearest, "mm", radius);
    let one = measure(&stage.shapes, &sleeper)?.volume;
    let made = together(&made)?;
    stage.proof("Volume of the copies", measure(&stage.shapes, &made)?.volume, "mm³", f64::from(count - 1) * one);
    stage.show("Sleepers", Look::Wood, made)?;

    stage.step("Rails", "The middle line, moved out and in by half the gauge, raised to two thin rails.");
    let mut rails = Vec::new();
    for side in [-GAUGE, GAUGE] {
        let (outer, ..) = track(dent, side + 2.0)?;
        let (inner, ..) = track(dent, side - 2.0)?;
        let hole = border(inner.iter().rev().map(Segment::reversed));
        rails.push(raise(&mut stage.shapes, &level(4.0), &[border(outer), hole], 5.0)?);
    }
    stage.show("Rails", Look::Steel, together(&rails)?)?;

    stage.step("Engine", "Made at the start of the track, then taken along it to where it is now.");
    let (body, wheels) = engine(&mut stage.shapes)?;
    let there = place(&path, drive)?;
    for (name, look, part) in [("Engine", Look::Red, body), ("Engine wheels", Look::Black, wheels)] {
        let part = moved(&mut stage.shapes, &part, &there)?;
        stage.show(name, look, part)?;
    }

    stage.step("Wagons", format!("One wagon behind the engine, and {wagons} places {CAR} mm apart, going backwards."));
    let (load, chassis, wheels) = wagon(&mut stage.shapes)?;
    let behind = (drive - CAR).rem_euclid(length);
    let first = place(&path, behind)?;
    let row = places_along(&path, wagons, Distance::Step(-CAR), behind)?;
    for (name, look, part) in
        [("Wagon frames", Look::Blue, chassis), ("Logs", Look::Wood, load), ("Wagon wheels", Look::Black, wheels)]
    {
        let part = moved(&mut stage.shapes, &part, &first)?;
        let all = copies(&mut stage.shapes, &part, &row)?;
        stage.show(name, look, together(&all)?)?;
    }

    stage.step("Trees", "A few turned trees inside the ring.");
    trees(stage)
}

/// Four wheels on the rails around a middle at the start of the track.
fn wheels(shapes: &mut Shapes) -> Result<Body> {
    let mut all = Vec::new();
    for x in [-15.0, 15.0] {
        for side in [-GAUGE, GAUGE] {
            let middle = Vec3::new(-LONG + x, -ROUND + side, 16.0);
            all.push(rod(shapes, middle - Vec3::Y * 2.5, middle + Vec3::Y * 2.5, 7.0)?);
        }
    }
    together(&all)
}

fn engine(shapes: &mut Shapes) -> Result<(Body, Body)> {
    let point = |x: f64, y: f64, z: f64| Vec3::new(-LONG + x, -ROUND + y, z);
    let frame = block(shapes, point(-28.0, -12.0, 19.0), point(28.0, 12.0, 26.0))?;
    let cab = block(shapes, point(-27.0, -15.0, 25.0), point(-6.0, 15.0, 52.0))?;
    let roof = block(shapes, point(-31.0, -18.0, 51.0), point(-2.0, 18.0, 55.0))?;
    let boiler = rod(shapes, point(-7.0, 0.0, 37.0), point(27.0, 0.0, 37.0), 13.0)?;
    let chimney = cone(
        shapes,
        End { centre: point(18.0, 0.0, 47.0), radius: 4.0 },
        End { centre: point(18.0, 0.0, 66.0), radius: 7.0 },
    )?;
    let body = join(shapes, &[&frame, &cab, &roof, &boiler, &chimney])?;
    Ok((body, wheels(shapes)?))
}

fn wagon(shapes: &mut Shapes) -> Result<(Body, Body, Body)> {
    let point = |x: f64, y: f64, z: f64| Vec3::new(-LONG + x, -ROUND + y, z);
    let floor = block(shapes, point(-25.0, -15.0, 19.0), point(25.0, 15.0, 26.0))?;
    let mut parts = vec![floor];
    for x in [-22.0, 22.0] {
        for y in [-12.0, 12.0] {
            parts.push(block(shapes, point(x - 2.0, y - 2.0, 25.0), point(x + 2.0, y + 2.0, 42.0))?);
        }
    }
    let chassis = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let logs =
        [(-6.0, 32.1), (6.0, 32.1), (0.0, 42.5)].map(|(y, z)| rod(shapes, point(-18.0, y, z), point(18.0, y, z), 5.9));
    let logs = together(&logs.into_iter().collect::<Result<Vec<_>>>()?)?;
    Ok((logs, chassis, wheels(shapes)?))
}

fn trees(stage: &mut Stage) -> Result<()> {
    let (mut trunks, mut crowns) = (Vec::new(), Vec::new());
    for (x, y, size) in [(-170.0, -10.0, 1.0), (-110.0, 40.0, 0.7), (155.0, -20.0, 0.9), (-20.0, -60.0, 0.65)] {
        let foot = Vec3::new(x, y, 0.0);
        let shapes = &mut stage.shapes;
        trunks.push(rod(shapes, foot, foot + Vec3::Z * 20.0 * size, 6.0 * size)?);
        let low = End { centre: foot + Vec3::Z * 18.0 * size, radius: 30.0 * size };
        crowns.push(cone(shapes, low, End { centre: foot + Vec3::Z * 85.0 * size, radius: 0.0 })?);
    }
    stage.show("Trunks", Look::Brass, together(&trunks)?)?;
    stage.show("Crowns", Look::Green, together(&crowns)?)
}
