// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Holes whose wall leans a little, as taper pipe threads need them: a tee for water pipes with its plug.

use crate::draw::{at, block, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Vec3, cut,
    hole::{Depth, Hole, drill, for_pipe, hole},
    join, measure, moved, topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pipe_tee",
    name: "Tee for water pipes",
    about: "A tee with three mouths for taper pipe threads. Such a thread is tight because its wall leans: 1 mm on each \
            side for 32 mm of depth, so the pipe wedges itself in as it is turned. The hole step makes this leaning wall \
            as a taper reamer does. The thread is cut into it afterwards, and is not shown here.",
    look_at: "Zoom in on the orange pin in the tee that is cut open. The pin is straight and just fits at the bottom of the \
              hole; the gap around it grows to the mouth. The plug above has the same lean as the hole.",
    variants: &["with a leaning wall for tapered pipe threads"],
    settings: &[
        Setting::choice("size", "Size of the pipe", &["1/2", "3/8", "3/4"]),
        Setting::choice("kind", "Kind of thread", &["Rc", "NPT"]),
        Setting::length("depth", "Depth of the leaning holes", 16.0, 10.0, 20.0),
    ],
    build,
};

/// The thickness of the wall around the mouths, and how far a mouth is from the outside of the pipe across.
const WALL: f64 = 5.0;
const ARM: f64 = 24.0;
/// The ring around each mouth: how long it is, and how far it stands out.
const RING: f64 = 9.0;
const RIM: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let thread = format!("{} {}", values.choice("kind")?, values.choice("size")?);
    let depth = values.number("depth")?;
    let kind = Hole { tip: None, ..for_pipe(&thread, Depth::Shoulder(depth))? };
    let mouth = kind.diameter / 2.0;
    let (outside, arm) = (mouth + WALL, mouth + WALL + ARM);

    stage.step("Casting", "Two round bars that cross, with a thicker ring at each of the three ends.");
    let ways = [Vec3::X, -Vec3::X, Vec3::Z];
    let mut parts = vec![rod(&mut stage.shapes, Vec3::X * (2.0 - arm), Vec3::X * (arm - 2.0), outside)?];
    parts.push(rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * (arm - 2.0), outside)?);
    for way in ways {
        parts.push(rod(&mut stage.shapes, way * (arm - RING), way * arm, outside + RIM)?);
    }
    let casting = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    stage.before("Casting", casting.clone())?;

    let end = mouth - depth * kind.taper.tan();
    stage.step(
        "Leaning holes",
        format!(
            "Three holes for {thread}, {depth} mm deep: {:.2} mm wide at the mouth, which is the usual drill for this thread, and \
             {:.2} mm at the bottom.",
            2.0 * mouth,
            2.0 * end
        ),
    );
    let places = ways.map(|way| Axis { origin: way * arm, direction: -way });
    let reamed = drilled(stage, &casting, &places, &kind)?;
    let gone = measure(&stage.shapes, &casting)?.volume - measure(&stage.shapes, &reamed)?.volume;
    // Each is a cone without its tip.
    let cone = PI / 3.0 * depth * (mouth * mouth + mouth * end + end * end);
    stage.proof("Cut out by the three holes", gone, "mm³", 3.0 * cone);
    stage.note("Lean of the wall", kind.taper.to_degrees(), "deg");
    let reamer = places.iter().map(|place| drill(&mut stage.shapes, place, &kind)).collect::<Result<Vec<_>>>()?;
    stage.tool("What the reamer takes away", together(&reamer)?)?;

    let channel = 2.0 * end - 4.0;
    stage.step("Channels", "A plain hole through the long bar, and a narrower one that comes down to it from above.");
    let tee = drilled(stage, &reamed, &places[..1], &Hole::new(channel, Depth::Through))?;
    let tee = drilled(stage, &tee, &places[2..], &Hole::new(channel - 2.0, Depth::Shoulder(arm)))?;
    stage.show("Tee", Look::Brass, tee.clone())?;

    stage.step(
        "Plug",
        "A plug with a six-sided head and the same lean. It is a little wider than the hole, so it sits tight when two thirds of it are in.",
    );
    let lift = Vec3::Z * (arm + depth + 8.0);
    let place = Axis { origin: lift, direction: -Vec3::Z };
    let wider = depth / 3.0 * kind.taper.tan();
    let cone = drill(&mut stage.shapes, &place, &Hole { diameter: 2.0 * (mouth + wider), ..kind })?;
    let corner = |number: u32| {
        let angle = TAU * f64::from(number) / 6.0;
        at(angle.cos(), angle.sin()) * (mouth + 2.0)
    };
    let head = polygon(&[0, 1, 2, 3, 4, 5].map(corner))?;
    let head = raise(&mut stage.shapes, &Frame { origin: lift, ..Frame::WORLD }, &[head], 7.0)?;
    let plug = join(&stage.shapes, &[&cone, &head])?;
    stage.show("Plug", Look::Steel, plug)?;

    stage.step(
        "Cut open",
        "The same tee without its front half, moved to the front, with half of a straight pin in one mouth.",
    );
    let far = 200.0;
    let front = block(&mut stage.shapes, Vec3::new(-far, -far, -far), Vec3::new(far, 0.0, far))?;
    let pin = rod(&mut stage.shapes, Vec3::X * (arm - depth), Vec3::X * (arm + 6.0), end)?;
    let aside = Matrix { origin: Vec3::Y * -(2.0 * outside + 40.0), ..Matrix::IDENTITY };
    let mut half = |body: &Body| {
        let half = cut(&stage.shapes, body, &[&front])?;
        moved(&mut stage.shapes, &half, &aside)
    };
    let (seen, pin) = (half(&tee)?, half(&pin)?);
    stage.show("Tee, cut open", Look::Blue, seen)?;
    stage.mark("Straight pin", pin)
}

fn drilled(stage: &mut Stage, body: &Body, places: &[Axis], kind: &Hole) -> Result<Body> {
    let faces = topology(&stage.shapes, body)?;
    hole(&mut stage.shapes, body, &faces, places, kind)
}
