// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model racing circuit: one closed line, whose start is moved along it, divided into sectors and driven both ways.

use crate::draw::{arrow, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    measure,
    solid::{Stand, Sweep, Ways, sweep_by},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "racing_circuit",
    name: "Model racing circuit",
    about: "The track is drawn as one closed line. The operation lets that line begin where the start gate is to \
            stand, divides it into sectors of the same length, cuts out the bend that gets red and white kerbs, and \
            turns the line around for a race the other way.",
    look_at: "Move the start line: gate, sectors and arrows move with it, while the kerbs stay at their bend. Choose \
              the number of sectors, or switch the driving direction and watch the arrows.",
    variants: &["at places along it, a range, turned around, begun elsewhere"],
    settings: &[
        Setting::factor("start", "Start line, as a share of the lap from where the line was drawn", 0.1, 0.0, 0.95),
        Setting::count("sectors", "Number of sectors", 3, 2, 5),
        Setting::switch("back", "Drive the other way round", false),
    ],
    build,
};

/// Half the width of the track and its thickness.
const HALF: f64 = 10.0;
const THICK: f64 = 3.0;
const COLOURS: [Look; 5] = [Look::Black, Look::Blue, Look::Yellow, Look::Copper, Look::Aluminium];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (start, back) = (values.number("start")?, values.is_on("back")?);
    let sectors = values.count("sectors")? as usize;

    stage.step("Table", "A green board of 390 x 260 mm.");
    let table = [(-198.0, -115.0), (192.0, -115.0), (192.0, 145.0), (-198.0, 145.0)].map(|(x, y)| at(x, y, 0.0));
    let outline = polygon(&table)?;
    let board = raise(&mut stage.shapes, &Frame { origin: Vec3::Z * -5.0, ..Frame::WORLD }, &[outline], 5.0)?;
    stage.show("Board", Look::Green, board)?;

    stage.step("Line of the track", "One closed curve through eleven points. It was drawn from the lower left corner.");
    let drawn = circuit()?;
    let length = drawn.length();
    let thin = crate::draw::wires(&mut stage.shapes, [&drawn], 1.2)?;
    stage.tool("Line as it was drawn", thin)?;

    stage.step(
        "Begin elsewhere",
        format!("The closed line now begins {:.0} per cent further on. Its shape does not change.", start * 100.0),
    );
    let place = drawn.at_length(start * length)?;
    let mut lap = drawn.starting_at(place)?;
    let line = drawn.curve.point(place);
    stage.proof(
        "New start: distance from the place along the old line",
        (lap.start_point() - line).length(),
        "mm",
        0.0,
    );
    stage.proof("Length of a lap after moving the start", lap.length(), "mm", length);

    stage
        .step("Turned around", "For a race the other way the same line is walked backwards, from the same start line.");
    let forward = lap.clone();
    if back {
        lap = lap.reversed();
    }
    let along = direction(&lap, lap.start)?.dot(direction(&forward, forward.start)?);
    stage.proof("Driving direction at the start, against the drawn one", along, "", if back { -1.0 } else { 1.0 });

    stage.step("Sectors", format!("The lap is cut at places along it into {sectors} parts of the same length."));
    let cuts = (1..sectors).map(|k| lap.at_length(length * k as f64 / sectors as f64)).collect::<Result<Vec<_>>>()?;
    let pieces = lap.split(&cuts)?;
    stage.proof("Length of the first sector", pieces[0].length(), "mm", length / sectors as f64);
    stage.proof("All sectors together", pieces.iter().map(Segment::length).sum(), "mm", length);
    for (number, piece) in pieces.iter().enumerate() {
        let body = strip(&mut stage.shapes, piece, -HALF, HALF, 0.0, THICK)?;
        if number == 0 {
            // A flat strip that lies evenly on both sides of its line holds its section times the length of the line.
            let held = measure(&stage.shapes, &body)?.volume;
            stage.proof("Volume of the first sector", held, "mm³", 2.0 * HALF * THICK * length / sectors as f64);
        }
        stage.show(format!("Sector {}", number + 1), COLOURS[number], body)?;
    }

    stage.step(
        "Kerbs",
        "A range of the line is cut out at the sharpest bend, and that into short red and white stones.",
    );
    let range = drawn.cut(drawn.at_length(0.17 * length)?, drawn.at_length(0.33 * length)?)?;
    let stones = range.every(9.0)?;
    let (mut red, mut white) = (Vec::new(), Vec::new());
    for (number, pair) in stones.windows(2).enumerate() {
        let stone = range.cut(pair[0], pair[1])?;
        let body = strip(&mut stage.shapes, &stone, HALF, HALF + 4.0, 0.0, THICK + 1.5)?;
        if number % 2 == 0 { red.push(body) } else { white.push(body) }
    }
    stage.show("Red kerb stones", Look::Red, together(&red)?)?;
    stage.show("White kerb stones", Look::White, together(&white)?)?;

    stage.step("Start line and gate", "Black and white squares across the track, and a gate over them.");
    let (point, ahead) = (lap.start_point(), direction(&lap, lap.start)?);
    let across = ahead.cross(Vec3::Z);
    let (mut dark, mut light) = (Vec::new(), Vec::new());
    for row in 0..2 {
        for column in 0..8 {
            let low = point + ahead * (2.5 * f64::from(row)) + across * (2.5 * f64::from(column) - HALF);
            let (a, b) = (ahead * 2.5, across * 2.5);
            let square = polygon(&[low, low + b, low + a + b, low + a])?;
            let level = Frame { origin: Vec3::Z * THICK, ..Frame::WORLD };
            let tile = raise(&mut stage.shapes, &level, &[square], 0.6)?;
            if (row + column) % 2 == 0 { dark.push(tile) } else { light.push(tile) }
        }
    }
    stage.show("Black squares", Look::Black, together(&dark)?)?;
    stage.show("White squares", Look::White, together(&light)?)?;
    let feet = [-1.0, 1.0].map(|side| point + across * (side * (HALF + 7.0)));
    let posts = feet.map(|foot| rod(&mut stage.shapes, foot, foot + Vec3::Z * 34.0, 2.5));
    let posts = posts.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Gate posts", Look::White, together(&posts)?)?;
    let beam = rod(&mut stage.shapes, feet[0] + Vec3::Z * 36.5, feet[1] + Vec3::Z * 36.5, 2.5)?;
    stage.show("Gate beam", Look::Red, beam)?;

    stage.step("Arrows", "Six arrows at even lengths show which way the cars go.");
    let mut arrows = Vec::new();
    for k in 0..6 {
        let t = lap.at_length(length * (f64::from(k) + 0.5) / 6.0)?;
        let middle = lap.curve.point(t) + Vec3::Z * (THICK + 4.0);
        let way = direction(&lap, t)?;
        arrows.push(arrow(&mut stage.shapes, middle - way * 9.0, middle + way * 9.0, 2.4)?);
    }
    stage.mark("Driving direction", together(&arrows)?)?;

    stage.step("Grandstand", "Three steps of seats beside the lower straight.");
    for (number, name) in ["Lower seats", "Middle seats", "Upper seats"].into_iter().enumerate() {
        let (y, high) = (-48.0 + 9.0 * number as f64, 6.0 * (number + 1) as f64);
        let body = crate::draw::block(&mut stage.shapes, at(-105.0, y, 0.0), at(-35.0, y + 9.0, high))?;
        stage.show(name, if number == 1 { Look::Red } else { Look::White }, body)?;
    }
    Ok(())
}

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The closed curve of the circuit.
fn circuit() -> Result<Segment> {
    let points = [
        (-150.0, -75.0),
        (-30.0, -90.0),
        (100.0, -88.0),
        (165.0, -30.0),
        (130.0, 35.0),
        (50.0, 30.0),
        (25.0, 80.0),
        (-30.0, 120.0),
        (-100.0, 115.0),
        (-155.0, 75.0),
        (-175.0, 0.0),
    ];
    let points = points.map(|(x, y)| at(x, y, 0.0));
    let spline = Spline::through_closed(&points).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(spline)), start, end })
}

/// The direction of travel at a parameter of a piece, whichever way it runs.
fn direction(curve: &Segment, t: f64) -> Result<Vec3> {
    let way = curve.curve.tangent(t).ok_or_else(|| Error::broken("the track stands still"))?;
    Ok(if curve.end < curve.start { -way } else { way })
}

/// A flat strip along a piece of the line, from `left` to `right` of it as seen in its direction, `high` thick.
fn strip(shapes: &mut Shapes, path: &Segment, left: f64, right: f64, low: f64, high: f64) -> Result<Body> {
    let way = direction(path, path.start)?;
    let across = way.cross(Vec3::Z);
    let place = Frame::new(path.start_point(), way, across).ok_or_else(|| Error::broken("no plane across"))?;
    let up = place.y.z.signum();
    let flat = |x: f64, y: f64| Vec3::new(x, y * up, 0.0);
    let mut corners = [flat(left, low), flat(right, low), flat(right, high), flat(left, high)];
    if up < 0.0 {
        corners.reverse();
    }
    let borders = [polygon(&corners)?];
    let sweep = Sweep {
        place,
        borders: &borders,
        path: std::slice::from_ref(path),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    sweep_by(shapes, &sweep, &Ways { stand: Stand::Upright(Vec3::Z), ..Ways::default() })
}
