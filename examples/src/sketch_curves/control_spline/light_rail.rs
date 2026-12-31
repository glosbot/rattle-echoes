// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A curved ceiling rail for lamps, drawn as a control spline: the sketch is asked how long it is, where each lamp
//! hangs and where the stays from the ceiling hooks meet it.

use super::{draw_curve, thin};
use crate::draw::{dots, level, line, rectangle, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment},
    sketch::{Border, CurveKind, Drawing, ask},
    solid::{End, Sweep, cone, sphere, sweep},
};

pub(super) const EXAMPLE: Example = Example {
    key: "light_rail",
    name: "Curved light rail",
    about: "The rail over a long table is one control spline in a sketch. The sketch tells its length, so the right \
            length can be ordered; it says where each lamp hangs at even steps along the curve, and where the stay from \
            every ceiling hook has to meet the rail, which is the nearest place to the hook.",
    look_at: "The orange points pull the curve; change how far it swings and the lamps stay evenly spaced along it. \
              Each stay meets the rail square to it, seen from below.",
    variants: &["as a sketch curve whose length and nearest point can be asked by a program"],
    settings: &[
        Setting::length("swing", "How far the rail swings out", 200.0, 60.0, 320.0),
        Setting::count("lamps", "Lamps", 5, 3, 8),
        Setting::length("drop", "How far the rail hangs below the ceiling", 260.0, 150.0, 400.0),
    ],
    build,
};

/// The width and height of the rail, and the places of the ceiling hooks seen from above.
const RAIL: (f64, f64) = (22.0, 14.0);
const HOOKS: [(f64, f64); 3] = [(140.0, 190.0), (600.0, -200.0), (1050.0, 180.0)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (swing, lamps) = (values.number("swing")?, values.count("lamps")?);
    let drop = values.number("drop")?;

    stage.step("Sketch", "Six points pull a control spline of degree 3, seen from above.");
    let at = [(0.0, 0.0), (220.0, swing), (430.0, -0.2 * swing), (700.0, -swing), (960.0, 0.5 * swing), (1200.0, 0.0)];
    let mut drawing = Drawing::default();
    let places: Vec<Vec3> = at.iter().map(|(x, y)| Vec3::new(*x, *y, 0.0)).collect();
    let points = places.iter().map(|p| drawing.point(*p)).collect();
    let rail = draw_curve(&mut drawing, CurveKind::Control { points, degree: 3, closed: false });
    let curve = drawing.segment(rail)?;
    let length = ask::length(&drawing, rail)?;

    stage.step("Rail", format!("A flat bar is swept along the curve; it is {length:.0} mm long."));
    let (start, way) = ask::place(&drawing, rail, 0.0)?;
    let across = Vec3::Z.cross(way);
    let place = Frame::new(start, way, across).ok_or_else(|| Error::broken("a rail without a direction"))?;
    let half = Vec3::new(RAIL.0 / 2.0, RAIL.1 / 2.0, 0.0);
    let section: Border = rectangle(-half, half)?;
    let step = Sweep {
        place,
        borders: std::slice::from_ref(&section),
        path: std::slice::from_ref(&curve),
        keeps_direction: false,
        twist: 0.0,
        scale: 1.0,
        solid: true,
    };
    let bar = sweep(&mut stage.shapes, &step)?;
    stage.show("Rail", Look::Aluminium, bar)?;

    stage.step("Lamps", "The curve is cut into equal lengths, and a lamp hangs in the middle of each.");
    let (mut shades, mut glows, mut grips) = (Vec::new(), Vec::new(), Vec::new());
    let mut worst: f64 = 0.0;
    for i in 0..lamps {
        let along = length * (f64::from(i) + 0.5) / f64::from(lamps);
        let (p, way) = ask::place(&drawing, rail, along)?;
        worst = worst.max((p - by_own_steps(&curve, along)).length());
        // A grip around the rail, turned along it.
        let side = Vec3::Z.cross(way) * (RAIL.0 / 2.0 + 3.0);
        let line = line(p - way * 22.0 - Vec3::Z * 9.0, p + way * 22.0 - Vec3::Z * 9.0)?;
        grips.push(thin(&mut stage.shapes, &line, side.length() * 1.5)?);
        let stem = rod(&mut stage.shapes, p - Vec3::Z * 16.0, p - Vec3::Z * 70.0, 5.0)?;
        grips.push(stem);
        let top = End { centre: p - Vec3::Z * 60.0, radius: 14.0 };
        let rim = End { centre: p - Vec3::Z * 135.0, radius: 52.0 };
        shades.push(cone(&mut stage.shapes, top, rim)?);
        glows.push(sphere(&mut stage.shapes, p - Vec3::Z * 141.0, 22.0)?);
    }
    stage.show("Grips and stems", Look::Black, together(&grips)?)?;
    stage.show("Shades", Look::Green, together(&shades)?)?;
    stage.show("Bulbs", Look::Yellow, together(&glows)?)?;

    stage.step("Stays", "From each hook in the ceiling a stay goes to the place of the rail that is nearest to it.");
    let mut stays = Vec::new();
    let mut hooks = Vec::new();
    let (mut square, mut shortest) = (0.0_f64, 0.0_f64);
    for (x, y) in HOOKS {
        let hook = Vec3::new(x, y, 0.0);
        let (foot, far) = ask::nearest(&drawing, rail, hook)?;
        shortest = shortest.max((far - brute(&curve, hook)).abs());
        let way = curve.curve.tangent(curve.nearest(hook)).ok_or_else(|| Error::broken("no direction"))?;
        let end = (foot - start).length().min((foot - curve.end_point()).length()) < 1e-3;
        if !end {
            square = square.max(way.dot(foot - hook).abs() / far);
        }
        let top = hook + Vec3::Z * drop;
        stays.push(rod(&mut stage.shapes, top, foot + Vec3::Z * (RAIL.1 / 2.0 - 1.0), 3.0)?);
        hooks.push(rod(&mut stage.shapes, top - Vec3::Z * 8.0, top + Vec3::Z * 6.0, 20.0)?);
    }
    stage.show("Stays", Look::Steel, together(&stays)?)?;
    stage.show("Ceiling hooks", Look::White, together(&hooks)?)?;
    let canopy = rod(&mut stage.shapes, start + Vec3::Z * drop, start + Vec3::Z * (drop + 25.0), 45.0)?;
    let cable = rod(&mut stage.shapes, start + Vec3::Z * (RAIL.1 / 2.0 - 1.0), start + Vec3::Z * (drop + 1.0), 4.0)?;
    stage.show("Canopy with its cable", Look::White, together(&[canopy, cable])?)?;

    stage.step("Points of the curve", "The sketch points that pull the rail, joined by thin lines.");
    let up = Vec3::Z * 30.0;
    let mut lines = Vec::new();
    for pair in places.windows(2) {
        lines.push(line(pair[0] + up, pair[1] + up)?);
    }
    let lines = wires(&mut stage.shapes, &lines, 2.5)?;
    stage.mark("Lines between the points", lines)?;
    let balls = dots(&mut stage.shapes, &places.iter().map(|p| *p + up).collect::<Vec<_>>(), 20.0)?;
    stage.mark("Points that pull the rail", balls)?;
    let ceiling = crate::draw::raise(
        &mut stage.shapes,
        &level(drop + 27.0),
        &[rectangle(Vec3::new(-100.0, -360.0, 0.0), Vec3::new(1300.0, 360.0, 0.0))?],
        10.0,
    )?;
    stage.before("Ceiling", ceiling)?;

    stage.proof("Length of the rail", length, "mm", by_sum(&curve, 1000));
    stage.proof("Farthest a lamp is from where own steps put it", worst, "mm", 0.0);
    stage.proof("Farthest a stay is from the shortest of 4000 places", shortest, "mm", 0.0);
    stage.proof("Slant of a stay to the rail, as a cosine", square, "", 0.0);
    Ok(())
}

/// How fast the spline runs at a parameter.
fn speed(curve: &Segment, t: f64) -> f64 {
    match &curve.curve {
        Curve::Spline(spline) => spline.derivatives(t)[1].length(),
        _ => 0.0,
    }
}

/// The length of a piece of the curve from its start to `end`, with Gauss's rule of three places in `steps` steps of
/// every span between two knots, where the curve is one polynomial.
fn part(curve: &Segment, end: f64, steps: u32) -> f64 {
    let mut marks = vec![curve.start, end];
    if let Curve::Spline(spline) = &curve.curve {
        marks.extend(spline.knots.iter().filter(|&&knot| knot > curve.start && knot < end));
    }
    marks.sort_by(f64::total_cmp);
    let mut sum = 0.0;
    for span in marks.windows(2) {
        let step = (span[1] - span[0]) / f64::from(steps);
        for i in 0..steps {
            for (share, weight) in [(0.112_701_665_379_258, 5.0), (0.5, 8.0), (0.887_298_334_620_742, 5.0)] {
                sum += weight / 18.0 * step * speed(curve, span[0] + step * (f64::from(i) + share));
            }
        }
    }
    sum
}

fn by_sum(curve: &Segment, steps: u32) -> f64 {
    part(curve, curve.end, steps)
}

/// The place after so many millimetres, found by halving the parameter until the own sum fits.
fn by_own_steps(curve: &Segment, length: f64) -> Vec3 {
    let (mut low, mut high) = (curve.start, curve.end);
    for _ in 0..50 {
        let middle = (low + high) / 2.0;
        if part(curve, middle, 60) < length {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve.curve.point(low)
}

/// The smallest distance from a point to the curve: 4000 places, and then closer between the neighbours of the best.
fn brute(curve: &Segment, p: Vec3) -> f64 {
    let span = curve.end - curve.start;
    let away = |t: f64| (curve.curve.point(t) - p).length();
    let at = |i: u32| curve.start + span * f64::from(i) / 4000.0;
    let best = (0..=4000).min_by(|a, b| away(at(*a)).total_cmp(&away(at(*b)))).unwrap_or(0);
    let (mut low, mut high) = (at(best.saturating_sub(1)), at((best + 1).min(4000)));
    for _ in 0..80 {
        let third = (high - low) / 3.0;
        if away(low + third) < away(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    away(low)
}
