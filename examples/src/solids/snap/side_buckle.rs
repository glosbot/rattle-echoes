// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A side-release buckle: two arms of the plug click into two windows of the socket.

use crate::draw::{at, block, level, polygon, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, join, measure, moved,
    plastic::{Beam, Hook, snap_hook, snap_window},
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "side_buckle",
    name: "Side-release buckle",
    about: "The buckle of a backpack strap. Two hooks on the plug bend inwards as it goes into the socket and spring out \
            into two windows. Squeezing the two catches lets the plug go again.",
    look_at: "The buckle behind is open, so one sees the arms. The one in front is closed and cut at half height: the \
              catches sit behind the edges of the windows. Set the distance to 0 to close the buckle behind.",
    variants: &["hook with its bending strain", "window for the catch of a hook"],
    settings: &[
        Setting::length("pulled", "How far the plug is out", 30.0, 0.0, 40.0),
        Setting::length("length", "Length of an arm down to the catch", 22.0, 18.0, 28.0),
        Setting::length("undercut", "How far a catch stands out", 2.0, 1.2, 2.4),
        Setting::length("thick", "Thickness of an arm", 2.4, 1.8, 3.0),
    ],
    build,
};

/// Half the width inside of the socket, its walls, half its height, and half the height of the arms.
const INNER: f64 = 14.0;
const WALL: f64 = 2.5;
const HIGH: f64 = 7.0;
const ARM: f64 = 4.0;
const FOOT: f64 = 1.5;
const LAND: f64 = 2.0;
const TIP: f64 = 1.2;
const ROOM: f64 = 0.3;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pulled, length) = (values.number("pulled")?, values.number("length")?);
    let (undercut, thick) = (values.number("undercut")?, values.number("thick")?);
    let lead = 35f64.to_radians();
    let hook = Hook {
        beam: Beam { length, thickness: [thick; 2], width: [2.0 * ARM; 2] },
        undercut,
        hold: FRAC_PI_2,
        lead,
        land: LAND,
        tip: TIP,
        foot: FOOT,
    };
    let end = length + LAND + (undercut + thick - TIP) / lead.tan();
    // The root of the arms is at x = 0 and the mouth of the socket a little beyond its rounding.
    let (mouth, bottom) = (FOOT + 0.5, end + 3.0);
    let outer = INNER + WALL;

    stage.step("Plug", "A head with a slot for the strap, a tongue that guides, and two hooks.");
    let head = block(&mut stage.shapes, Vec3::new(-16.0, -outer, -HIGH), Vec3::new(0.0, outer, HIGH))?;
    let slot = block(&mut stage.shapes, Vec3::new(-11.0, -13.0, -HIGH - 1.0), Vec3::new(-6.0, 13.0, HIGH + 1.0))?;
    let head = cut(&stage.shapes, &head, &[&slot])?;
    let tongue = block(&mut stage.shapes, Vec3::new(-1.0, -5.0, -2.0), Vec3::new(length - 4.0, 5.0, 2.0))?;
    let bare = join(&stage.shapes, &[&head, &tongue])?;
    stage.before("Plug without arms", bare.clone())?;
    let mut arms = Vec::new();
    let places = places();
    for place in &places {
        arms.push(snap_hook(&mut stage.shapes, place, &hook)?);
    }
    let plug = join(&stage.shapes, &[&bare, &arms[0], &arms[1]])?;

    stage.step("Socket", "A flat sleeve that is open towards the plug, with a slot for its own strap.");
    let outline = rounded_rectangle(at(mouth, -outer), at(bottom + 16.0, outer), 3.0)?;
    let shell = raise(&mut stage.shapes, &level(-HIGH), &[outline], 2.0 * HIGH)?;
    let cavity =
        block(&mut stage.shapes, Vec3::new(mouth - 1.0, -INNER, -ARM - ROOM), Vec3::new(bottom, INNER, ARM + ROOM))?;
    let far = block(
        &mut stage.shapes,
        Vec3::new(bottom + 6.0, -13.0, -HIGH - 1.0),
        Vec3::new(bottom + 11.0, 13.0, HIGH + 1.0),
    )?;
    let plain = cut(&stage.shapes, &shell, &[&cavity, &far])?;
    stage.before("Socket without windows", plain.clone())?;

    stage.step("Windows", format!("Two openings, {ROOM} mm larger than the catches, in the front and back wall."));
    let mut socket = plain.clone();
    for place in &places {
        socket = snap_window(&mut stage.shapes, &socket, place, &hook, ROOM, Some(WALL + 0.5))?;
    }
    let opening = (2.0 * ARM + 2.0 * ROOM) * (end + ROOM - length) * WALL;
    let removed = measure(&stage.shapes, &plain)?.volume - measure(&stage.shapes, &socket)?.volume;
    stage.proof("Plastic taken by two windows", removed, "mm³", 2.0 * opening);
    stage.tool("What the windows take away", cut(&stage.shapes, &plain, &[&socket])?)?;

    stage.step("Strain", "The arms bend by the height of the catch on the way in and when they are squeezed.");
    let strain = hook.beam.strain(undercut)?;
    stage.proof("Strain at the root", 100.0 * strain, "", 150.0 * thick * undercut / (length * length));
    stage.note("Force to squeeze one catch free, in newtons", hook.beam.force(undercut, 2200.0)?, "");
    stage.note("Force to push the plug in, in newtons", 2.0 * hook.push(2200.0, 0.3)?, "");

    stage.step("Straps", "A webbing strap loops through each slot.");
    let strap = webbing(&mut stage.shapes, -1.0, -8.5, -60.0)?;
    let other = webbing(&mut stage.shapes, 1.0, bottom + 8.5, bottom + 62.0)?;

    stage.step("Open and closed", "The same two parts twice: apart, and closed with the upper half taken off.");
    let out = Matrix { origin: Vec3::X * -pulled, ..Matrix::IDENTITY };
    let apart = moved(&mut stage.shapes, &plug, &out)?;
    let tail = moved(&mut stage.shapes, &strap, &out)?;
    stage.show("Plug", Look::Red, apart)?;
    stage.show("Socket", Look::Black, socket.clone())?;
    stage.show("Straps", Look::Grey, together(&[tail, other])?)?;

    let lower = block(&mut stage.shapes, Vec3::new(-40.0, -40.0, -HIGH - 1.0), Vec3::new(bottom + 40.0, 40.0, 0.0))?;
    let front = Matrix { origin: Vec3::Y * -48.0, ..Matrix::IDENTITY };
    for (name, look, body) in [("Plug, cut open", Look::Red, &plug), ("Socket, cut open", Look::Black, &socket)] {
        let half = intersect(&stage.shapes, body, &lower)?;
        let half = moved(&mut stage.shapes, &half, &front)?;
        stage.show(name, look, half)?;
    }
    Ok(())
}

/// The two arms stand at the front and at the back, along x, and their catches point outwards.
fn places() -> [Frame; 2] {
    [-1.0, 1.0].map(|side| {
        let (x, z) = (Vec3::Y * side, Vec3::X);
        Frame { origin: Vec3::new(0.0, INNER * side, 0.0), x, y: z.cross(x), z }
    })
}

/// A flat strap that comes from the far end, goes down through the slot at `slot` and runs back below.
fn webbing(shapes: &mut Shapes, way: f64, slot: f64, far: f64) -> Result<Body> {
    let (top, thick) = (HIGH + 0.5, 1.5);
    let near = slot + way;
    let through = slot - way;
    let mut corners = vec![
        at(far, top + thick),
        at(through, top + thick),
        at(through, -top - thick),
        at(far, -top - thick),
        at(far, -top),
        at(near, -top),
        at(near, top),
        at(far, top),
    ];
    if way < 0.0 {
        corners.reverse();
    }
    let plane = Frame { origin: Vec3::Y * 12.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &plane, &[polygon(&corners)?], 24.0)
}
