// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A sample board: one short strip for each of the six hems, so that one sees their sections.

use crate::draw::{at, block, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Hem, HemPlace, Rule, Sheet};
use echoes_kernel::{Body, Frame, Result, Vec3, examine};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "samples",
    name: "The six hems side by side",
    about: "Six strips of sheet, each held by a block of wood and each with another hem at its end: flat, open, rolled, teardrop, rope and \
            double. The hems are short pieces, so that one looks straight into their sections; the rolled and the rope hem \
            hold a wire.",
    look_at: "Front row from left to right: flat, open, rolled. Back row: teardrop, rope, double. Turn the hems to the other \
              side, change the gap, the radius and the sheet thickness, and see what each form makes of them.",
    variants: &["flat, open, rolled, teardrop, rope, double"],
    settings: &[
        Setting::length("radius", "Inner radius of the round hems", 3.0, 2.0, 4.0),
        Setting::length("gap", "Gap between the layers", 0.6, 0.3, 1.5),
        Setting::length("thickness", "Thickness of the sheet", 1.5, 1.0, 2.0),
        Setting::switch("up", "Turn the hems up", true),
        Setting::switch("wires", "Wires in the rolled and the rope hem", true),
    ],
    build,
};

/// Length of a strip with its hem, and its width.
const LENGTH: f64 = 30.0;
const WIDE: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (r, gap, t) = (values.number("radius")?, values.number("gap")?, values.number("thickness")?);
    let (up, wired) = (values.is_on("up")?, values.is_on("wires")?);
    let rule = Rule::new(t);
    let rows = [
        [
            ("Flat hem", Hem::Flat { length: 10.0, gap }),
            ("Open hem", Hem::Open { radius: r, length: 10.0 }),
            ("Rolled hem", Hem::Rolled { radius: r, angle: 4.9 }),
        ],
        [
            ("Teardrop hem", Hem::Teardrop { radius: r, length: 10.0, gap }),
            ("Rope hem", Hem::Rope { radius: r, length: 9.0, foot: 6.0, gap }),
            ("Double hem", Hem::Double { length: 11.0, inner: 8.0, gap }),
        ],
    ];
    let looks = [[Look::Steel, Look::Aluminium, Look::Blue], [Look::Green, Look::Copper, Look::Yellow]];

    for (row, (strips, looks)) in rows.iter().zip(looks).enumerate() {
        // The back row stands higher and further back
        let (y, z) = (row as f64 * 32.0, row as f64 * 22.0);
        for (column, ((name, hem), look)) in strips.iter().zip(looks).enumerate() {
            let x = column as f64 * (LENGTH + 14.0);
            stage.step(*name, about(hem));
            let place = Frame { origin: Vec3::new(x, y, z), ..Frame::WORLD };
            let strip = Sheet::flat(&rule, &place, &[rectangle(at(0.0, 0.0), at(LENGTH, WIDE))?])?;
            let edge = strip.edge_near(Vec3::new(x + LENGTH, y + WIDE / 2.0, z + t / 2.0))?;
            let bent = strip.hem(&edge, hem, &HemPlace { up, ..HemPlace::default() })?;
            let body = bent.body(&mut stage.shapes)?;
            stage.proof(
                format!("Volume of the {}", name.to_lowercase()),
                volume(stage, &body)?,
                "mm³",
                formula(hem, &bent, t),
            );
            stage.show(*name, look, body)?;
            if wired && matches!(hem, Hem::Rolled { .. } | Hem::Rope { .. }) {
                // In the middle of the loop, beside the end of the strip
                let centre = x + LENGTH - (r + t);
                let height = if up { z + t + r } else { z - r };
                let wire = rod(
                    &mut stage.shapes,
                    Vec3::new(centre, y - 5.0, height),
                    Vec3::new(centre, y + WIDE + 5.0, height),
                    r - 0.15,
                )?;
                stage.show(format!("Wire in the {}", name.to_lowercase()), Look::Brass, wire)?;
            }
        }
    }

    stage.step(
        "Blocks",
        "Small blocks of wood hold each strip by its plain end, so that the hems hang free on either side.",
    );
    let mut blocks = Vec::new();
    for row in 0..2 {
        let (y, z) = (f64::from(row) * 32.0, f64::from(row) * 22.0);
        for column in 0..3 {
            let x = f64::from(column) * (LENGTH + 14.0);
            let (low, high) = (Vec3::new(x - 5.0, y - 1.0, z - 12.0), Vec3::new(x + 7.0, y + WIDE + 1.0, z));
            blocks.push(block(&mut stage.shapes, low, high)?);
        }
    }
    let board = together(&blocks)?;
    stage.show("Blocks", Look::Wood, board)
}

fn about(hem: &Hem) -> &'static str {
    match hem {
        Hem::Flat { .. } => "Turned back by half a turn and pressed down to the gap.",
        Hem::Open { .. } => "Turned back around a radius, so that the layers stay apart.",
        Hem::Rolled { .. } => "Rolled up by 4.9 radians, without a flat leg.",
        Hem::Teardrop { .. } => "Turned by more than half a turn, so that the end comes back to the sheet.",
        Hem::Rope { .. } => "A round loop whose foot lies along the sheet.",
        Hem::Double { .. } => "Turned over twice, so that the raw edge lies inside.",
    }
}

/// Width times the section: the strip up to where the first bend begins, its bends and its legs.
fn formula(hem: &Hem, bent: &Sheet, t: f64) -> f64 {
    let bow = |angle: f64, r: f64| angle.abs() / 2.0 * ((r + t).powi(2) - r * r);
    let (first, legs) = match *hem {
        Hem::Flat { length, gap } => (bow(PI, gap / 2.0), length),
        Hem::Open { radius, length } => (bow(PI, radius), length),
        Hem::Rolled { radius, angle } => (bow(angle, radius), 0.0),
        Hem::Double { length, inner, gap } => (bow(PI, t / 2.0 + gap) + bow(PI, gap / 2.0), length + inner),
        // How far these lean the kernel finds out; their sections are those of their bends
        Hem::Teardrop { length, .. } => (bent.bends().iter().map(|b| bow(b.angle, b.radius)).sum(), length),
        Hem::Rope { length, foot, .. } => (bent.bends().iter().map(|b| bow(b.angle, b.radius)).sum(), length + foot),
    };
    // The bend begins the outer radius before the edge, so that the part keeps its length
    let outer = bent.bends()[0].radius + t;
    WIDE * (first + (LENGTH - outer + legs) * t)
}

fn volume(stage: &Stage, body: &Body) -> Result<f64> {
    Ok(examine(&stage.shapes, body)?.1?.volume)
}
