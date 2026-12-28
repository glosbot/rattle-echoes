// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The belt drive at the front of an engine: each straight run of the belt is a line that touches two pulleys.

use crate::draw::{arc, at, border, circle, dots, line, raise, rod, round_hole, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    sketch::shapes::touch::{LineDemand, lines},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "belt_drive",
    name: "Engine belt drive with tensioner",
    about: "One flat belt drives the alternator and the water pump from the crankshaft. A tensioner presses on the back \
            of the belt. Every straight run is a line that touches two pulleys: four such lines exist, and the belt takes \
            the one that leaves each pulley on the right side.",
    look_at: "The thin orange lines are all four lines that touch the crankshaft pulley and the tensioner. The belt uses \
              one of the two crossing ones. Press the tensioner further in: every run is found again and the belt gets \
              longer.",
    variants: &["lines touching two curves"],
    settings: &[
        Setting::length("press", "How far the tensioner presses in", 16.0, 2.0, 28.0),
        Setting::length("alternator", "Radius of the alternator pulley", 24.0, 18.0, 34.0),
        Setting::length("pump", "Radius of the water pump pulley", 33.0, 24.0, 42.0),
        Setting::switch("four", "Show all four lines of one pair", true),
    ],
    build,
};

/// Thickness and width of the belt.
const THICK: f64 = 6.0;
const WIDTH: f64 = 20.0;

/// A pulley: its name, centre, radius, and 1 when the belt runs around it with its inside, -1 with its back.
type Pulley = (&'static str, Vec3, f64, f64);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let press = values.number("press")?;
    let (crank, alternator) = (at(0.0, 0.0), at(150.0, 100.0));
    // The tensioner stands beside the run from the crankshaft to the alternator and moves across it.
    let way = (alternator - crank) * (1.0 / (alternator - crank).length());
    let across = at(way.y, -way.x);
    let idler = (crank + alternator) * 0.5 + across * (33.0 + THICK + 18.0 - press);
    let pulleys: [Pulley; 4] = [
        ("Crankshaft pulley", crank, 42.0, 1.0),
        ("Tensioner", idler, 18.0, -1.0),
        ("Alternator pulley", alternator, values.number("alternator")?, 1.0),
        ("Water pump pulley", at(12.0, 140.0), values.number("pump")?, 1.0),
    ];
    // The plane of the drive stands upright and faces the front.
    let face = |depth: f64| Frame { origin: Vec3::Y * depth, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let upright = |p: Vec3, front: f64| Vec3::new(p.x, -front, p.y);

    stage.step("Engine front", "A cover plate, and on it a stud for every pulley.");
    let plate = rounded_rectangle(at(-62.0, -62.0), at(188.0, 190.0), 34.0)?;
    let plate = raise(&mut stage.shapes, &face(14.0), &[plate], 6.0)?;
    stage.show("Cover plate", Look::Grey, plate)?;
    for (name, centre, radius, _) in pulleys {
        let stud = rod(&mut stage.shapes, upright(centre, -8.0), upright(centre, WIDTH + 6.0), radius * 0.2)?;
        stage.show(format!("Stud of the {}", name.to_lowercase()), Look::Steel, stud)?;
    }

    stage.step("Pulleys", "Four wheels of different sizes, each with round openings to save weight.");
    for (name, centre, radius, side) in pulleys {
        let mut borders = vec![circle(centre, radius), round_hole(centre, radius * 0.2)];
        for k in 0..5 {
            let angle = TAU * f64::from(k) / 5.0 + 0.3;
            let hole = centre + at(angle.cos(), angle.sin()) * (radius * 0.6);
            borders.push(round_hole(hole, radius * 0.2));
        }
        let body = raise(&mut stage.shapes, &face(0.0), &borders, WIDTH)?;
        stage.show(name, if side > 0.0 { Look::Aluminium } else { Look::Brass }, body)?;
    }

    stage.step(
        "Straight runs",
        "For each pair of neighbours a line that touches both circles. Which of the four depends on the side on which \
         the belt passes each pulley; at the tensioner it crosses over.",
    );
    let middle = run(&pulleys, THICK / 2.0, THICK / 2.0)?;
    let inner = run(&pulleys, 0.0, THICK)?;
    let outer = run(&pulleys, THICK, 0.0)?;
    let mut straight = 0.0;
    let mut bent = 0.0;
    for piece in &middle {
        match piece.curve {
            Curve::Line { .. } => straight += (piece.end_point() - piece.start_point()).length(),
            Curve::Circle { radius, .. } => bent += radius * (piece.end - piece.start).abs(),
            _ => return Err(Error::broken("a belt has only lines and arcs")),
        }
    }
    // The same length from the centres and radii alone.
    let formula = by_formula(&pulleys);
    stage.proof("Straight runs together", straight, "mm", formula.0);
    stage.proof("Length of the belt at its middle", straight + bent, "mm", formula.0 + formula.1);

    stage.step("Belt", "The inside and the outside of the belt are two such rounds, 6 mm apart. 20 mm wide.");
    let hole: Vec<Segment> = inner.iter().rev().map(back).collect::<Result<_>>()?;
    let belt = raise(&mut stage.shapes, &face(0.0), &[border(outer), border(hole)], WIDTH)?;
    let volume = echoes_kernel::examine(&stage.shapes, &belt)?.1?;
    stage.proof("Volume of the belt", volume.volume, "mm³", WIDTH * THICK * (formula.0 + formula.1));
    stage.show("Belt", Look::Black, belt)?;

    stage
        .step("Touching places", "A dot where a straight run leaves a pulley or meets it: there belt and wheel touch.");
    let ends: Vec<Vec3> = middle
        .iter()
        .filter(|piece| matches!(piece.curve, Curve::Line { .. }))
        .flat_map(|piece| [upright(piece.start_point(), WIDTH), upright(piece.end_point(), WIDTH)])
        .collect();
    let body = dots(&mut stage.shapes, &ends, 4.5)?;
    stage.mark("Touching places", body)?;

    if values.is_on("four")? {
        let [one, two] = [pulleys[0], pulleys[1]].map(|(_, c, r, _)| arc(c, r, 0.0, TAU));
        let found = lines(&[LineDemand::Touches(&one), LineDemand::Touches(&two)])?;
        stage.note("Lines that touch these two", found.len() as f64, "");
        let mut strokes = Vec::new();
        for tangent in &found {
            let [p, q] = [tangent.touches[0].point, tangent.touches[1].point];
            let more = tangent.direction * 22.0;
            let turned = Segment { ..line(upright(p - more, WIDTH + 8.0), upright(q + more, WIDTH + 8.0))? };
            strokes.push(turned);
        }
        for (k, stroke) in strokes.iter().enumerate() {
            let wire = wires(&mut stage.shapes, [stroke], 1.6)?;
            stage.mark(format!("Touching line {}", k + 1), wire)?;
        }
    }
    Ok(())
}

/// The closed way around all pulleys, counter-clockwise. To the radius of a pulley comes `front` where the belt wraps
/// it with its inside and `behind` where it wraps it with its back.
fn run(pulleys: &[Pulley], front: f64, behind: f64) -> Result<Vec<Segment>> {
    let rounds: Vec<(Vec3, f64, f64)> =
        pulleys.iter().map(|&(_, c, r, side)| (c, r + if side > 0.0 { front } else { behind }, side)).collect();
    let mut straight = Vec::new();
    for (k, &(c, r, side)) in rounds.iter().enumerate() {
        let (next_c, next_r, next_side) = rounds[(k + 1) % rounds.len()];
        let [one, two] = [arc(c, r, 0.0, TAU), arc(next_c, next_r, 0.0, TAU)];
        let found = lines(&[LineDemand::Touches(&one), LineDemand::Touches(&two)])?;
        // A wheel that the belt wraps with its inside lies to the left of the way, one behind it to the right.
        let fits = found.iter().find(|line| {
            let to_the_left = |centre: Vec3, k: usize| line.direction.cross(centre - line.touches[k].point).z;
            to_the_left(c, 0) * side > 0.0 && to_the_left(next_c, 1) * next_side > 0.0
        });
        let tangent = fits.ok_or_else(|| Error::refused("the pulleys stand too close for this belt"))?;
        straight.push([tangent.touches[0].point, tangent.touches[1].point]);
    }
    let mut way = Vec::new();
    for (k, &(c, r, side)) in rounds.iter().enumerate() {
        let arrive = straight[(k + rounds.len() - 1) % rounds.len()][1];
        let [leave, next] = straight[k];
        let from = (arrive.y - c.y).atan2(arrive.x - c.x);
        let to = (leave.y - c.y).atan2(leave.x - c.x);
        way.push(arc(c, r, from, from + side * (side * (to - from)).rem_euclid(TAU)));
        way.push(line(leave, next)?);
    }
    Ok(way)
}

/// Straight and bent length of the middle of the belt, from centres and radii alone.
fn by_formula(pulleys: &[Pulley]) -> (f64, f64) {
    let ways: Vec<(f64, f64)> = (0..pulleys.len())
        .map(|k| {
            let ((_, c, r, s), (_, d, q, t)) = (pulleys[k], pulleys[(k + 1) % pulleys.len()]);
            let step = t * (q + THICK / 2.0) - s * (r + THICK / 2.0);
            let apart = (d - c).length();
            let angle = (d - c).y.atan2((d - c).x) - (step / apart).asin();
            ((apart * apart - step * step).sqrt(), angle)
        })
        .collect();
    let bent = pulleys.iter().enumerate().map(|(k, &(_, _, r, side))| {
        let before = ways[(k + pulleys.len() - 1) % pulleys.len()].1;
        (r + THICK / 2.0) * (side * (ways[k].1 - before)).rem_euclid(TAU)
    });
    (ways.iter().map(|way| way.0).sum(), bent.sum())
}

/// The same piece the other way round, for the border of a hole.
fn back(piece: &Segment) -> Result<Segment> {
    match piece.curve {
        Curve::Line { .. } => line(piece.end_point(), piece.start_point()),
        _ => Ok(Segment { curve: piece.curve.clone(), start: piece.end, end: piece.start }),
    }
}
