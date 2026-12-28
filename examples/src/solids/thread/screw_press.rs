// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small press: a lead screw with a trapezoid thread of two starts in a nut that is cut open, or another screw form.

use super::{half, mean_square};
use crate::draw::{block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, cut, join, measure,
    solid::sphere,
    thread::{self, Family, Finish, Side, Thread, Tip, find},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "screw_press",
    name: "Bench press with lead screw",
    about: "A small press for gluing and pressing. The lead screw has a thread for moving loads: at the start a \
            trapezoid thread with two starts, which lifts twice as far with each turn. The nut in the top beam is cut \
            open so that screw and nut can be seen working together.",
    look_at: "Look into the cut: the teeth of the screw run in the grooves of the nut with a small gap between them. Choose another form \
              of thread and compare the teeth.",
    variants: &[
        "table of sizes: ISO metric, UN, pipe, trapezoid",
        "cut into the body: outside and inside, left and right, with run-out",
        "ACME, square with one and two starts, buttress, round",
        "bolt in its nut with a gap for printing, cut open",
    ],
    settings: &[
        Setting::choice(
            "form",
            "Form of the thread",
            &["Tr 20x8 P4", "Sq 20x4", "Sq 20x8 P4", "3/4-6 ACME", "S 20x4", "Rd 20x1/8"],
        ),
        Setting::count("lift", "Turns up", 1, 0, 2),
        Setting {
            key: "gap",
            name: "Gap between screw and nut",
            kind: crate::Kind::Number { default: 0.2, low: 0.1, high: 0.3, step: 0.05, unit: "mm" },
        },
    ],
    build,
};

/// The top of the base, and the underside and top of the beam with the nut.
const BASE: f64 = 0.0;
const BEAM: [f64; 2] = [44.0, 58.0];
/// The top of the work that lies in the press, and the thickness of the plate that presses on it.
const WORK: f64 = 12.0;
const PLATE: f64 = 7.0;

fn upright(z: f64) -> Frame {
    Frame { origin: Vec3::Z * z, ..Frame::WORLD }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let size = find(values.choice("form")?)?;
    let (d, pitch, lead) = (size.diameter, size.pitch, size.lead());
    let gap = values.number("gap")?;
    let lift = f64::from(values.count("lift")?) * lead;
    let under = WORK + lift;
    let top = BEAM[1] + lift + 16.0;
    let flat = size.family != Family::Round;

    stage.step("Screw blank", format!("A pin of {d} mm from the pressing plate up through the nut to the handle."));
    let pin = rod(&mut stage.shapes, Vec3::Z * (under + PLATE), Vec3::Z * top, d / 2.0)?;
    stage.before("Screw without thread", pin.clone())?;

    // Both threads go by the same axis, so the screw stands in its nut as if it had been turned there.
    let mut screw = Thread::new(upright(BEAM[0]), size.clone(), Side::Outside, 1.0)?;
    let mut nut =
        Thread { side: Side::Inside, shape: size.inside.ok_or_else(|| Error::broken("no nut"))?, ..screw.clone() };
    screw.air = gap / 2.0;
    nut.air = gap / 2.0;
    if flat {
        for shape in [&mut screw.shape, &mut nut.shape] {
            (shape.at_major, shape.at_minor) = (Tip::Flat, Tip::Flat);
        }
    }
    let from = under + PLATE - BEAM[0];
    let to = top - 10.0 - BEAM[0];
    (screw.ends, screw.finish) = ([from, to], [Finish::Through, Finish::RunOut(pitch)]);
    stage.step(
        "Thread of the screw",
        format!(
            "{}: {} start(s), {lead} mm per turn, cut from the lower end and running out below the handle.",
            size.name, size.starts
        ),
    );
    let threaded = thread::cut(&mut stage.shapes, &pin, &screw)?;
    if flat {
        // A short pin of three pitches: with a plain end of the groove every cut across the thread has the same area.
        let length = 3.0 * pitch;
        let mut plain = screw.clone();
        (plain.ends, plain.finish) = ([0.0, length], [Finish::Through, Finish::Wall]);
        let short = rod(&mut stage.shapes, Vec3::Z * BEAM[0], Vec3::Z * (BEAM[0] + length + pitch), d / 2.0)?;
        let body = thread::cut(&mut stage.shapes, &short, &plain)?;
        let expected = PI * mean_square(&screw) * length + PI * d * d / 4.0 * pitch;
        stage.proof("Volume of a short piece of the screw", measure(&stage.shapes, &body)?.volume, "mm³", expected);
    }

    stage.step("Handle and foot", "A knob with a bar on top, and a round foot that turns in the pressing plate.");
    let head = rod(&mut stage.shapes, Vec3::Z * (top - 2.0), Vec3::Z * (top + 12.0), d * 0.62)?;
    let cross = rod(&mut stage.shapes, Vec3::new(-36.0, 0.0, top + 5.0), Vec3::new(36.0, 0.0, top + 5.0), 3.5)?;
    let left = sphere(&mut stage.shapes, Vec3::new(-36.0, 0.0, top + 5.0), 9.0)?;
    let right = sphere(&mut stage.shapes, Vec3::new(36.0, 0.0, top + 5.0), 9.0)?;
    let foot = rod(&mut stage.shapes, Vec3::Z * (under + 3.0), Vec3::Z * (under + PLATE + 1.0), d / 2.0 - pitch)?;
    let screw_body = join(&stage.shapes, &[&threaded, &head, &cross, &left, &right, &foot])?;

    stage.step("Nut", "A bronze nut with a flange, pressed into the beam from below.");
    let neck = rod(&mut stage.shapes, Vec3::Z * BEAM[0], Vec3::Z * (BEAM[1] + 0.0), d * 0.85)?;
    let flange = rod(&mut stage.shapes, Vec3::Z * (BEAM[0] - 5.0), Vec3::Z * BEAM[0], d * 1.2)?;
    let blank = join(&stage.shapes, &[&neck, &flange])?;
    let bore = rod(&mut stage.shapes, Vec3::Z * (BEAM[0] - 6.0), Vec3::Z * (BEAM[1] + 1.0), d / 2.0 - pitch)?;
    let blank = cut(&stage.shapes, &blank, &[&bore])?;
    (nut.ends, nut.finish) = ([-5.0, BEAM[1] - BEAM[0]], [Finish::Through; 2]);
    stage.step("Thread of the nut", "The same size from inside, open at both ends.");
    let bronze = thread::cut(&mut stage.shapes, &blank, &nut)?;

    stage.step("Frame", "A base, two round columns and a beam with a seat for the nut.");
    let base = block(&mut stage.shapes, Vec3::new(-58.0, -30.0, BASE - 12.0), Vec3::new(58.0, 30.0, BASE))?;
    let beam = block(&mut stage.shapes, Vec3::new(-56.0, -19.0, BEAM[0]), Vec3::new(56.0, 19.0, BEAM[1]))?;
    let seat = rod(&mut stage.shapes, Vec3::Z * (BEAM[0] - 1.0), Vec3::Z * (BEAM[1] + 1.0), d * 0.85)?;
    let columns = [-42.0, 42.0]
        .map(|x| rod(&mut stage.shapes, Vec3::new(x, 0.0, BASE - 6.0), Vec3::new(x, 0.0, BEAM[1] + 6.0), 6.0))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let beam = cut(&stage.shapes, &beam, &[&seat, &columns[0], &columns[1]])?;
    let base = cut(&stage.shapes, &base, &[&columns[0], &columns[1]])?;

    stage.step("Pressing plate and work", "The plate slides on the columns. Below it lie two boards to be glued.");
    let plate = block(&mut stage.shapes, Vec3::new(-52.0, -24.0, under), Vec3::new(52.0, 24.0, under + PLATE))?;
    let mut holes = Vec::new();
    for x in [-42.0, 42.0] {
        holes.push(rod(
            &mut stage.shapes,
            Vec3::new(x, 0.0, under - 1.0),
            Vec3::new(x, 0.0, under + PLATE + 1.0),
            6.3,
        )?);
    }
    holes.push(rod(
        &mut stage.shapes,
        Vec3::Z * (under + 3.0 - gap),
        Vec3::Z * (under + PLATE + 1.0),
        d / 2.0 - pitch + gap,
    )?);
    let plate = cut(&stage.shapes, &plate, &holes.iter().collect::<Vec<_>>())?;
    let low = block(&mut stage.shapes, Vec3::new(-28.0, -22.0, BASE), Vec3::new(28.0, 22.0, WORK / 2.0))?;
    let high = block(&mut stage.shapes, Vec3::new(-25.0, -20.0, WORK / 2.0), Vec3::new(25.0, 20.0, WORK))?;

    stage.step("Cut open", "The front half of the beam, the nut and the threaded part of the screw is taken away.");
    let beam = half(&mut stage.shapes, &beam)?;
    let bronze = half(&mut stage.shapes, &bronze)?;
    // The screw loses its front half only where it has its thread, so the handle stays whole.
    let front = block(&mut stage.shapes, Vec3::new(-d, -d, under + PLATE), Vec3::new(d, 0.0, top - 9.0))?;
    let screw_body = cut(&stage.shapes, &screw_body, &[&front])?;
    stage.show("Base", Look::Green, base)?;
    stage.show("Columns", Look::Steel, together(&columns)?)?;
    stage.show("Beam", Look::Green, beam)?;
    stage.show("Nut", Look::Brass, bronze)?;
    stage.show("Lead screw", Look::Steel, screw_body)?;
    stage.show("Pressing plate", Look::Blue, plate)?;
    stage.show("Lower board", Look::Wood, low)?;
    stage.show("Upper board", Look::Wood, high)?;
    stage.note("Height gained by one turn", lead, "mm");
    Ok(())
}
