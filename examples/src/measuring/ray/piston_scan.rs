// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A scanner that sends a fan of rays through an engine piston: how much metal each of them crosses.

use super::{Beams, inside};
use crate::draw::{block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Result, Shapes, Vec3, cut, inspect::Subject, join, moved, topology, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "piston_scan",
    name: "Scanner bench with an engine piston",
    about: "A source sends a fan of rays through a piston on to a row of detectors. Each ray lists all places where it \
            goes into the metal and comes out again; the bar behind the detector shows how long its way in the metal \
            is. A second fan through the plain wall above the pin proves the lengths against the formula of a ring.",
    look_at: "Move the height of the scan: across the pin bore the bars show two bosses, at the grooves the wall gets \
              thinner, in the crown the piston is solid. Turn the piston and the profile turns with it.",
    variants: &["all faces that a ray meets, in order, exactly"],
    settings: &[
        Setting::length("height", "Height of the scan", 28.0, 8.0, 56.0),
        Setting::angle("turned", "Piston turned by", 30.0, 0.0, 90.0),
        Setting::count("rays", "Rays in the fan", 21, 9, 33),
    ],
    build,
};

/// The radius of the piston and of its hollow, its height, and where the source and the detectors stand.
const OUTER: f64 = 35.0;
const HOLLOW: f64 = 29.0;
const TALL: f64 = 60.0;
const SOURCE: f64 = -130.0;
const DETECTOR: f64 = 75.0;
/// Half the width of the fan at the detectors.
const SPREAD: f64 = 56.0;
/// A height where the wall is a plain ring.
const PLAIN: f64 = 47.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, turned) = (values.number("height")?, values.angle("turned")?);
    let rays = values.count("rays")?;

    stage.step("Piston", "A hollow piston with two bosses for the pin, two ring grooves and an oil groove.");
    let whole = piston(&mut stage.shapes)?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turning = turn(&axis, turned)?;
    let whole = moved(&mut stage.shapes, &whole, &turning)?;

    stage.step("Scan", "Each ray gives its places in their order; the metal between them is added up.");
    let faces = topology(&stage.shapes, &whole)?;
    let subject = Subject::new(&stage.shapes, &whole, &faces)?;
    let mut beams = Beams::default();
    let mut lengths = Vec::new();
    let mut total = 0.0;
    let source = Vec3::new(SOURCE, 0.0, height);
    let (mut ring, mut formula, mut places) = (0.0, 0.0, 0);
    for k in 0..rays {
        let y = SPREAD * (2.0 * f64::from(k) / f64::from(rays - 1) - 1.0);
        let way = Vec3::new(DETECTOR - SOURCE, y, 0.0);
        let meets = subject.ray(source, way)?;
        beams.add(source, way, way.length(), &meets)?;
        places += meets.len();
        let long = inside(&meets);
        total += long;
        lengths.push((y, long));
        // The same ray through the plain wall, where the piston is a ring: chords of two circles.
        let plain = Vec3::new(SOURCE, 0.0, PLAIN);
        let unit = way / way.length();
        let beside = (plain.x * unit.y - plain.y * unit.x).abs();
        let chord = |r: f64| 2.0 * (r * r - beside * beside).max(0.0).sqrt();
        ring += inside(&subject.ray(plain, way)?);
        formula += chord(OUTER) - chord(HOLLOW);
    }
    drop(subject);
    let mut bars = Vec::new();
    for (y, long) in lengths {
        if long > 0.3 {
            let start = Vec3::new(DETECTOR + 6.0, y - 1.2, height - 1.5);
            bars.push(block(&mut stage.shapes, start, start + Vec3::new(long, 2.4, 3.0))?);
        }
    }
    stage.note("Places met by all rays", places as f64, "");
    stage.note("Metal on the ways of all rays", total, "mm");
    stage.proof("Metal on the ways through the plain wall", ring, "mm", formula);

    stage.step("Show", "The piston is cut at the height of the scan, so that the rays lie on its cut face.");
    let above = block(&mut stage.shapes, Vec3::new(-50.0, -50.0, height), Vec3::new(50.0, 50.0, TALL + 10.0))?;
    stage.before("Whole piston", whole.clone())?;
    let lower = cut(&stage.shapes, &whole, &[&above])?;
    stage.show("Piston, cut at the scan", Look::Aluminium, lower)?;
    let lamp =
        block(&mut stage.shapes, Vec3::new(SOURCE - 14.0, -8.0, height - 6.0), Vec3::new(SOURCE, 8.0, height + 6.0))?;
    stage.show("Source", Look::Black, lamp)?;
    let plate = block(
        &mut stage.shapes,
        Vec3::new(DETECTOR, -SPREAD - 5.0, height - 6.0),
        Vec3::new(DETECTOR + 5.0, SPREAD + 5.0, height + 6.0),
    )?;
    stage.show("Detectors", Look::Black, plate)?;
    if !bars.is_empty() {
        stage.show("Metal crossed by each ray", Look::Blue, together(&bars)?)?;
    }
    beams.show(stage, 0.8)
}

fn piston(shapes: &mut Shapes) -> Result<Body> {
    let up = |z: f64| Vec3::Z * z;
    let body = rod(shapes, up(0.0), up(TALL), OUTER)?;
    let hollow = rod(shapes, up(-2.0), up(50.0), HOLLOW)?;
    let recess = rod(shapes, up(TALL - 3.0), up(TALL + 2.0), 24.0)?;
    let mut tools = vec![hollow, recess];
    for (low, high, deep) in [(41.0, 44.0, 32.0), (51.0, 53.0, 32.0), (55.0, 57.0, 32.0)] {
        let outside = rod(shapes, up(low), up(high), OUTER + 2.0)?;
        let core = rod(shapes, up(low - 1.0), up(high + 1.0), deep)?;
        tools.push(cut(shapes, &outside, &[&core])?);
    }
    let body = cut(shapes, &body, &tools.iter().collect::<Vec<_>>())?;
    // Two bosses for the pin reach from the wall inwards.
    let pin = Vec3::Z * 28.0;
    let mut parts = vec![body];
    for side in [-1.0, 1.0] {
        parts.push(rod(shapes, pin + Vec3::Y * (14.0 * side), pin + Vec3::Y * (31.0 * side), 12.5)?);
    }
    let body = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let bore = rod(shapes, pin - Vec3::Y * 40.0, pin + Vec3::Y * 40.0, 9.0)?;
    cut(shapes, &body, &[&bore])
}
