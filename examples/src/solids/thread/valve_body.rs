// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A valve body whose threads are only data: the walls stay smooth, and thin wires show what the data says.

use super::hexagon;
use crate::draw::{block, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut, join, measure, moved,
    solid::torus,
    thread::{self, Finish, Marked, Picture, Side, Thread, find, mark},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "valve_body",
    name: "Valve body with marked threads",
    about: "A valve body with two pipe ports, four screw holes, a threaded neck and its gland nut. No thread is cut: \
            every wall stays smooth and only carries data, with size, pitch and length, which drawings, parts lists \
            and files can read. Thin wires show where the data lies.",
    look_at: "Look through the clear body at the rings or the drawing lines in each hole and on the neck. Lift the \
              gland nut: its data goes up with it. The piece beside has the neck thread really cut, to compare.",
    variants: &["shown only by its data"],
    settings: &[
        Setting::choice("picture", "Threads shown as", &["rings", "drawing lines"]),
        Setting::choice("screws", "Thread of the screw holes", &["M6", "M8"]),
        Setting::length("lift", "Gland nut lifted", 18.0, 13.0, 34.0),
        Setting::switch("glass", "Body shown clear", true),
        Setting::switch("compare", "A really cut neck beside it", true),
    ],
    build,
};

/// Width, depth and height of the block, the height of the neck, and the depth of the ports and screw holes.
const SIZE: Vec3 = Vec3::new(70.0, 50.0, 50.0);
const NECK: f64 = 14.0;
const PORT: f64 = 16.0;
const SCREW: f64 = 11.0;
/// The spindle bore goes from the top of the neck down through the flow channel.
const DEEP: f64 = 47.0;
/// Across the flats of the gland nut.
const FLATS: f64 = 40.0;

/// A thread of a named size that runs from a place in a direction.
fn thread(name: &str, side: Side, origin: Vec3, into: Vec3, length: f64) -> Result<Thread> {
    let other = if into.x.abs() < 0.5 { Vec3::X } else { Vec3::Z };
    let axis = Frame::new(origin, into, other).ok_or_else(|| Error::broken("the axis of a thread"))?;
    Thread::new(axis, find(name)?, side, length)
}

/// Writes a thread down for a body and checks that the data finds its wall.
fn marked(stage: &mut Stage, body: &Body, thread: &Thread) -> Result<Marked> {
    let data = mark(&stage.shapes, body, thread, "")?;
    let faces = data.faces(&stage.shapes, body, &topology(&stage.shapes, body)?)?;
    stage.proof(
        format!("Faces that carry {} at {:.0} mm", data.shown.text, thread.axis.origin.x),
        faces.len() as f64,
        "",
        1.0,
    );
    Ok(data)
}

/// Lines as thin wires and circles as thin rings, which are much quicker to make than wires bent round.
fn drawn(stage: &mut Stage, lines: &[Segment]) -> Result<Body> {
    let (mut straight, mut parts) = (Vec::new(), Vec::new());
    for line in lines {
        if let Curve::Circle { frame, radius } = &line.curve {
            let axis = Axis { origin: frame.origin, direction: frame.z };
            parts.push(torus(&mut stage.shapes, &axis, *radius, 0.22)?);
        } else {
            straight.push(line.clone());
        }
    }
    if !straight.is_empty() {
        parts.push(wires(&mut stage.shapes, &straight, 0.45)?);
    }
    together(&parts)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let screws = values.choice("screws")?;
    let picture = if values.choice("picture")? == "rings" { Picture::Rings } else { Picture::Thin };
    let top = Vec3::Z * (SIZE.z + NECK);
    let port = |x: f64| thread("G 1/2", Side::Inside, Vec3::new(x, 0.0, 25.0), Vec3::X * -x.signum(), 14.0);
    let ports = [port(-SIZE.x / 2.0)?, port(SIZE.x / 2.0)?];
    let mut neck = thread("M30x1.5", Side::Outside, top, -Vec3::Z, 11.0)?;
    neck.finish = [Finish::Through, Finish::RunOut(2.0)];
    let holes = [(-24.0, 10.0), (24.0, 10.0), (-24.0, 40.0), (24.0, 40.0)];
    let holes: Vec<Thread> = holes
        .iter()
        .map(|&(x, z)| thread(screws, Side::Inside, Vec3::new(x, -SIZE.y / 2.0, z), Vec3::Y, 8.0))
        .collect::<Result<_>>()?;

    stage.step("Body", "A block with a round neck that has exactly the diameter of the crests of its thread.");
    let neck_r = neck.crest_diameter()? / 2.0;
    let half = Vec3::new(SIZE.x / 2.0, SIZE.y / 2.0, 0.0);
    let raw = block(&mut stage.shapes, -half, half + Vec3::Z * SIZE.z)?;
    let round = rod(&mut stage.shapes, Vec3::Z * (SIZE.z - 2.0), top, neck_r)?;
    let raw = join(&stage.shapes, &[&raw, &round])?;

    stage.step("Bores", "Ports, flow channel, spindle bore and screw holes, each as wide as the crests of its thread.");
    let port_r = ports[0].crest_diameter()? / 2.0;
    let screw_r = holes[0].crest_diameter()? / 2.0;
    let mut tools = Vec::new();
    for port in &ports {
        let axis = port.axis;
        tools.push(rod(&mut stage.shapes, axis.origin - axis.z, axis.origin + axis.z * PORT, port_r)?);
    }
    let reach = Vec3::X * (SIZE.x / 2.0 - PORT + 0.5);
    tools.push(rod(&mut stage.shapes, Vec3::Z * 25.0 - reach, Vec3::Z * 25.0 + reach, 5.0)?);
    tools.push(rod(&mut stage.shapes, top - Vec3::Z * DEEP, top + Vec3::Z, 7.0)?);
    for hole in &holes {
        let axis = hole.axis;
        tools.push(rod(&mut stage.shapes, axis.origin - axis.z, axis.origin + axis.z * SCREW, screw_r)?);
    }
    let body = cut(&stage.shapes, &raw, &tools.iter().collect::<Vec<_>>())?;
    // What the crossing bores of 5 and 7 mm radius share, as a sum over half a turn that is exact to all digits
    let part = |k: u32| (PI * f64::from(k) / 64.0).sin_cos();
    let shared: f64 = (0..64).map(part).map(|(s, c)| 100.0 * c * c * (49.0 - 25.0 * s * s).sqrt() * PI / 64.0).sum();
    let bored = PI * (2.0 * port_r * port_r * PORT + 25.0 * (SIZE.x - 2.0 * PORT) + 49.0 * DEEP) - shared
        + PI * 4.0 * screw_r * screw_r * SCREW;
    let volume = SIZE.x * SIZE.y * SIZE.z + PI * neck_r * neck_r * NECK - bored;
    stage.proof("Volume of the smooth body", measure(&stage.shapes, &body)?.volume, "mm³", volume);
    let look = if values.is_on("glass")? { Look::Clear } else { Look::Brass };
    stage.show("Valve body", look, body.clone())?;

    stage.step("Gland nut", "A hexagon that goes over the neck, with a lip at its end.");
    let nut_thread = thread("M30x1.5", Side::Inside, Vec3::Z * (top.z - 11.0), Vec3::Z, 11.0)?;
    let nut_r = nut_thread.crest_diameter()? / 2.0;
    let hex = hexagon(&mut stage.shapes, FLATS, top.z - 11.0, top.z + 3.0)?;
    let bore = rod(&mut stage.shapes, Vec3::Z * (top.z - 12.0), top, nut_r)?;
    let lip = rod(&mut stage.shapes, top - Vec3::Z, top + Vec3::Z * 4.0, 8.0)?;
    let nut = cut(&stage.shapes, &hex, &[&bore, &lip])?;
    let around = 3f64.sqrt() / 2.0 * FLATS * FLATS * 14.0 - PI * (nut_r * nut_r * 11.0 + 64.0 * 3.0);
    stage.proof("Volume of the smooth nut", measure(&stage.shapes, &nut)?.volume, "mm³", around);

    stage.step("Threads as data", "Each thread is written down beside its body: nothing is cut.");
    let mut data = Vec::new();
    for one in ports.iter().chain([&neck]).chain(&holes) {
        data.push(marked(stage, &body, one)?);
    }
    let on_nut = marked(stage, &nut, &nut_thread)?;
    for (name, one) in [("port", &data[0]), ("neck", &data[2]), ("screw holes", &data[3])] {
        let pitch = one.thread.size.pitch;
        let whole = one.shown.whole[1] - one.shown.whole[0];
        stage.note(format!("Pitch, {name} {}", one.shown.text), pitch, "mm");
        stage.note(format!("Length with the whole depth, {name}"), whole, "mm");
    }

    stage.step("Lift the nut", "The nut goes up along its axis, and its thread data moves with the same matrix.");
    let up = Matrix { origin: Vec3::Z * values.number("lift")?, ..Matrix::IDENTITY };
    let nut = moved(&mut stage.shapes, &nut, &up)?;
    let on_nut = on_nut.moved(&up)?;
    let found = on_nut.faces(&stage.shapes, &nut, &topology(&stage.shapes, &nut)?)?;
    stage.proof("Faces that the moved data finds on the moved nut", found.len() as f64, "", 1.0);
    stage.show("Gland nut", look, nut)?;

    stage.step("Pictures", "The data draws itself: a ring for each ridge, or the thin lines of a drawing.");
    let mut lines = Vec::new();
    for one in data.iter().chain([&on_nut]) {
        lines.extend(one.picture(picture)?);
    }
    let shown = drawn(stage, &lines)?;
    stage.mark("Threads of the data", shown)?;

    if values.is_on("compare")? {
        stage.step(
            "For comparison",
            "The neck once more, this time with its thread really cut into it, and a quarter taken away.",
        );
        let foot = hexagon(&mut stage.shapes, FLATS, 0.0, 10.0)?;
        let pin = rod(&mut stage.shapes, Vec3::Z * 9.0, Vec3::Z * (10.0 + NECK), neck_r)?;
        let stub = join(&stage.shapes, &[&foot, &pin])?;
        let mut real = neck.clone();
        // It begins at the back, so that the groove does not fade out where the quarter is cut
        real.axis = Frame::new(Vec3::Z * (10.0 + NECK), -Vec3::Z, Vec3::Y).ok_or_else(|| Error::broken("no axis"))?;
        let stub = thread::cut(&mut stage.shapes, &stub, &real)?;
        let quarter = block(&mut stage.shapes, Vec3::new(0.0, -30.0, -1.0), Vec3::new(30.0, 0.0, top.z))?;
        let stub = cut(&stage.shapes, &stub, &[&quarter])?;
        let aside = Matrix { origin: Vec3::X * 72.0, ..Matrix::IDENTITY };
        let stub = moved(&mut stage.shapes, &stub, &aside)?;
        stage.show("Neck with a cut thread", Look::Brass, stub)?;
    }
    Ok(())
}
