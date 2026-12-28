// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A case around a battery and a circuit board that are only there to be measured, and that leave the design at the end.

use crate::draw::{at, block, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, common, cut, join, measure};

pub(super) const EXAMPLE: Example = Example {
    key: "case_dummies",
    name: "Case around a battery and a board",
    about: "The battery and the circuit board of this case are bought, not made. Simple stand-ins of the right size give \
            the case its measures and prove that nothing touches. Then they are taken out, so that a file for the \
            printer holds only what is to be printed.",
    look_at: "The case is empty: battery and board were only stand-ins and are taken out again. Switch the removal off \
              to see how they lie in it. The numbers say how much material the case and the stand-ins have in common: \
              none.",
    variants: &["body or component"],
    settings: &[
        Setting::length("battery", "Length of the battery", 50.0, 35.0, 70.0),
        Setting::length("play", "Room around the parts", 1.0, 0.5, 3.0),
        Setting::length("wall", "Wall", 2.0, 1.5, 4.0),
        Setting::switch("taken", "Battery and board taken out", true),
    ],
    build,
};

/// Width and height of the battery, the board with its thickness, and the socket on it.
const BATTERY: (f64, f64) = (34.0, 8.0);
const BOARD: Vec3 = Vec3::new(30.0, 34.0, 1.6);
const SOCKET: Vec3 = Vec3::new(9.0, 7.4, 3.2);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (long, play, wall) = (values.number("battery")?, values.number("play")?, values.number("wall")?);
    // Battery on the left, board on the right. The floor of the room lies at 0.
    let start = long + 3.0;

    stage.step("Stand-ins", "A block for the battery, and a plate with a socket and a chip for the board.");
    let battery =
        block(&mut stage.shapes, at(0.0, 0.0) + Vec3::Z * play, Vec3::new(long, BATTERY.0, play + BATTERY.1))?;
    let foot = play + 4.0;
    let low = Vec3::new(start, 0.0, foot);
    let plate = block(&mut stage.shapes, low, low + BOARD)?;
    let on_top = low + Vec3::new(BOARD.x - SOCKET.x + 1.0, (BOARD.y - SOCKET.y) / 2.0, BOARD.z - 0.1);
    let socket = block(&mut stage.shapes, on_top, on_top + SOCKET)?;
    let chip = low + Vec3::new(6.0, 12.0, BOARD.z - 0.1);
    let chip = block(&mut stage.shapes, chip, chip + Vec3::new(9.0, 9.0, 1.4))?;
    let board = join(&stage.shapes, &[&plate, &socket, &chip])?;
    stage.show("Battery", Look::Black, battery.clone())?;
    stage.show("Circuit board", Look::Green, board.clone())?;

    stage.step("Case", format!("Room for both with {play} mm around them, and a wall of {wall} mm."));
    let (left, right) = (at(-play, -play), at(start + BOARD.x + play, BOARD.y + play));
    let around = at(wall, wall);
    let high = play + BATTERY.1 + play;
    let outside = rounded_rectangle(left - around, right + around, 3.0 + wall)?;
    let outside = raise(&mut stage.shapes, &level(-wall), &[outside], high + wall)?;
    let room = raise(&mut stage.shapes, &level(0.0), &[rounded_rectangle(left, right, 0.4)?], high + 1.0)?;
    // The opening for the plug is as large as the socket with its room around it.
    let gap = Vec3::new(0.0, play, play);
    let opening = block(&mut stage.shapes, on_top - gap, on_top + SOCKET + gap + Vec3::X * 20.0)?;
    let case = cut(&stage.shapes, &outside, &[&room, &opening])?;

    stage.step("Posts", "Four posts carry the board, 4 mm above the floor and the room below it.");
    let mut posts = Vec::new();
    for (x, y) in [(4.0, 4.0), (BOARD.x - 4.0, 4.0), (4.0, BOARD.y - 4.0), (BOARD.x - 4.0, BOARD.y - 4.0)] {
        let place = at(start + x, y);
        posts.push(rod(&mut stage.shapes, place - Vec3::Z * 0.5, place + Vec3::Z * (foot - 0.1), 2.2)?);
    }
    let posts = together(&posts)?;
    let case = join(&stage.shapes, &[&case, &posts])?;

    stage.step(
        "Does it fit?",
        "What the case has in common with the stand-ins, in cubic millimetres: it has to be nothing.",
    );
    for (name, part) in [("Battery inside the wall", &battery), ("Board inside the wall", &board)] {
        let both = common(&stage.shapes, &[&case, part])?;
        if !both.mesh.triangles.is_empty() {
            return Err(Error::refused(format!("{name}: {} mm³", measure(&stage.shapes, &both)?.volume)));
        }
        stage.proof(name, 0.0, "mm³", 0.0);
    }
    stage.show("Case", Look::Blue, case)?;

    if values.is_on("taken")? {
        stage.step("Take the stand-ins out", "Only the case is left, ready to be printed.");
        stage.remove("Battery")?;
        stage.remove("Circuit board")?;
    }
    Ok(())
}
