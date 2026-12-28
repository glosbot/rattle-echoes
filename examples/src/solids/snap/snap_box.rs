// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A box whose lid clicks on: four hooks hang from the lid and catch in four windows of the box.

use crate::draw::{at, block, level, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, join, measure, moved,
    plastic::{Beam, Hook, snap_hook, snap_window},
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "snap_box",
    name: "Box with a click-on lid",
    about: "A small electronics box that closes without screws. Four hooks hang from the lid. Each bends inwards while \
            the lid goes down and springs out into a window of the box wall. The window is cut by the same step as the \
            hook is made, so both always fit.",
    look_at: "On the right is a slice of the closed box: the catch sits in the window and holds under its upper edge. \
              Lower the lid to 0, make the catch larger, or make the arm longer and watch the strain fall.",
    variants: &["hook with its bending strain", "window for the catch of a hook"],
    settings: &[
        Setting::length("lift", "How high the lid floats", 20.0, 0.0, 30.0),
        Setting::length("length", "Length of the arm down to the catch", 15.0, 10.0, 16.0),
        Setting::length("undercut", "How far the catch stands out", 2.0, 0.8, 2.4),
        Setting::length("thick", "Thickness of the arm", 1.5, 1.2, 2.2),
        Setting::length("room", "Room around the catch", 0.5, 0.0, 1.0),
    ],
    build,
};

/// Half the length and width of the box, its height, the walls and the lid.
const HALF: [f64; 2] = [30.0, 21.0];
const HIGH: f64 = 28.0;
const WALL: f64 = 3.0;
const LID: f64 = 3.0;
/// How wide a hook is, how long its catch keeps its full height, and how thick its end is.
const WIDE: f64 = 8.0;
const LAND: f64 = 2.0;
const TIP: f64 = 0.8;
/// Where the hooks stand along the box.
const PLACES: f64 = 15.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lift, length) = (values.number("lift")?, values.number("length")?);
    let (undercut, thick, room) = (values.number("undercut")?, values.number("thick")?, values.number("room")?);
    let lead = 35f64.to_radians();
    let hook = Hook {
        beam: Beam { length, thickness: [thick; 2], width: [WIDE; 2] },
        undercut,
        hold: FRAC_PI_2,
        lead,
        land: LAND,
        tip: TIP,
        foot: 0.0,
    };
    let [x, y] = HALF;

    stage.step("Box", format!("A rounded box, {} x {} x {HIGH} mm, with walls of {WALL} mm.", 2.0 * x, 2.0 * y));
    let outline = rounded_rectangle(at(-x, -y), at(x, y), 6.0)?;
    let whole = raise(&mut stage.shapes, &level(0.0), &[outline], HIGH)?;
    let inner = rounded_rectangle(at(WALL - x, WALL - y), at(x - WALL, y - WALL), 3.5)?;
    let hollow = raise(&mut stage.shapes, &level(WALL), &[inner], HIGH)?;
    let plain = cut(&stage.shapes, &whole, &[&hollow])?;
    stage.before("Box without windows", plain.clone())?;

    stage.step(
        "Windows",
        format!(
            "One window step for each hook: an opening under whose upper edge the catch holds, with {room} mm room."
        ),
    );
    let mut case = plain.clone();
    let places = places();
    for place in &places {
        case = snap_window(&mut stage.shapes, &case, place, &hook, room, Some(WALL + 0.5))?;
    }
    let end = length + LAND + (undercut + thick - TIP) / lead.tan();
    let opening = (WIDE + 2.0 * room) * (end + room - length) * WALL;
    let removed = measure(&stage.shapes, &plain)?.volume - measure(&stage.shapes, &case)?.volume;
    stage.proof("Plastic taken by four windows", removed, "mm³", 4.0 * opening);
    let gaps = cut(&stage.shapes, &plain, &[&case])?;
    stage.tool("What the windows take away", gaps)?;

    stage.step(
        "Lid with hooks",
        format!("A plate of {LID} mm with four hooks of {thick} mm, {length} mm down to the catch."),
    );
    let plate = rounded_rectangle(at(-x, -y), at(x, y), 6.0)?;
    let plate = raise(&mut stage.shapes, &level(HIGH), &[plate], LID)?;
    let grip = block(&mut stage.shapes, Vec3::new(-10.0, -4.0, HIGH + LID), Vec3::new(10.0, 4.0, HIGH + LID + 2.0))?;
    let mut hooks = Vec::new();
    for place in &places {
        hooks.push(snap_hook(&mut stage.shapes, place, &hook)?);
    }
    let area = thick * length + (thick + undercut) * LAND + (thick + undercut + TIP) / 2.0 * (end - length - LAND);
    stage.proof("Volume of one hook", measure(&stage.shapes, &hooks[0])?.volume, "mm³", area * WIDE);
    let mut pieces = vec![&plate, &grip];
    pieces.extend(&hooks);
    let lid = join(&stage.shapes, &pieces)?;

    stage
        .step("Strain", "The arm bends by the height of the catch while the lid closes. Most plastics bear about 2 %.");
    let strain = hook.beam.strain(undercut)?;
    stage.proof("Strain at the root", 100.0 * strain, "", 150.0 * thick * undercut / (length * length));
    stage.note("Force to push one hook in, in newtons", hook.push(2200.0, 0.3)?, "");

    stage.step("Board", "A circuit board lies inside. The hooks stay clear of it.");
    let board = block(&mut stage.shapes, Vec3::new(-23.0, -13.0, WALL), Vec3::new(23.0, 13.0, WALL + 1.6))?;
    let top = WALL + 1.6;
    let chip = block(&mut stage.shapes, Vec3::new(-6.0, -6.0, top), Vec3::new(5.0, 6.0, top + 3.0))?;
    let plug = block(&mut stage.shapes, Vec3::new(12.0, -5.0, top), Vec3::new(21.0, 5.0, top + 6.0))?;
    let cap = crate::draw::rod(&mut stage.shapes, Vec3::new(-15.0, 4.0, top), Vec3::new(-15.0, 4.0, top + 9.0), 4.0)?;

    let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
    let lifted = moved(&mut stage.shapes, &lid, &up)?;
    stage.show("Box", Look::Blue, case.clone())?;
    stage.show("Lid", Look::White, lifted)?;
    stage.show("Board", Look::Green, board)?;
    stage.show("Parts on the board", Look::Black, together(&[chip, plug])?)?;
    stage.show("Capacitor", Look::Aluminium, cap)?;

    stage.step("Slice", "A slice of the closed box through two hooks, turned so that one sees the profile.");
    let slab =
        block(&mut stage.shapes, Vec3::new(PLACES - 7.0, -y - 1.0, -1.0), Vec3::new(PLACES, y + 1.0, HIGH + 9.0))?;
    let turned = Matrix { x: -Vec3::Y, y: Vec3::X, z: Vec3::Z, origin: Vec3::new(x + y + 9.0, 0.0, 0.0) };
    let slice = |shapes: &mut Shapes, body: &Body| -> Result<Body> {
        let part = intersect(shapes, body, &slab)?;
        moved(shapes, &part, &turned)
    };
    let lower = slice(&mut stage.shapes, &case)?;
    let upper = slice(&mut stage.shapes, &lid)?;
    stage.show("Slice of the box", Look::Blue, lower)?;
    stage.show("Slice of the lid", Look::White, upper)
}

/// The places of the four hooks: on the inner faces of the front and back wall, hanging from the lid.
fn places() -> [Frame; 4] {
    let mut places = [Frame::WORLD; 4];
    let inner = HALF[1] - WALL;
    for (place, (along, side)) in places.iter_mut().zip([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]) {
        let (z, x) = (-Vec3::Z, Vec3::Y * side);
        let origin = Vec3::new(PLACES * along, inner * side, HIGH);
        *place = Frame { origin, x, y: z.cross(x), z };
    }
    places
}
