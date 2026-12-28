// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An electronics housing that is cleared of its small shapes before a simulation: holes, pockets and screw bosses go.

use crate::draw::{at, block, level, raise, rod, rounded_rectangle, together};
use crate::faces::history::pick::only;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Topology, Vec3, cut, face::delete_face, join, measure, moved, origin::origins,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "enclosure",
    name: "Electronics housing, cleared for simulation",
    about: "A housing has screw bosses, vent slots, a cable hole, mounting holes and two shallow pockets. A simulation \
            needs none of these small shapes, and each would cost many elements. Their faces are named and deleted, and the \
            floor and walls close again.",
    look_at: "Left the finished housing: holes red, pockets yellow, bosses green. Right the cleared one in blue. Switch \
              off one kind of shape to keep it, or change the number of vent slots.",
    variants: &["holes, pockets, bosses"],
    settings: &[
        Setting::switch("holes", "Take away the holes and slots", true),
        Setting::switch("pockets", "Take away the pockets", true),
        Setting::switch("bosses", "Take away the screw bosses", true),
        Setting::count("slots", "Vent slots in the front", 7, 3, 8),
    ],
    build,
};

/// Half the length and width, the height, the walls, and the radius of the corners.
const HALF: (f64, f64) = (65.0, 42.0);
const HIGH: f64 = 26.0;
const WALL: f64 = 3.0;
const ROUND: f64 = 10.0;
/// Where the screw bosses stand, and their height above the outer bottom.
const BOSS: (f64, f64) = (53.0, 30.0);
const UP: f64 = 18.0;

/// What a face belongs to: the number of its group among the bodies that made the housing.
const TRAY: u32 = 0;
const BOSSES: u32 = 1;
const PILOTS: u32 = 2;
const HOLES: u32 = 3;
const POCKETS: u32 = 4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let goes = [values.is_on("holes")?, values.is_on("pockets")?, values.is_on("bosses")?];
    let slots = values.count("slots")?;
    stage.step("Housing", "A tray of 130 x 84 x 26 mm with 3 mm walls, four screw bosses with pilot holes.");
    let groups = groups(stage, slots)?;
    stage.step("Holes and pockets", "Vent slots and a label pocket in the front, a cable hole, four mounting holes.");
    let full = assemble(stage, &groups, [true; 3])?;

    stage.step("Name the faces", "Each face is asked which of the shapes made it.");
    let own = topology(&stage.shapes, &full)?;
    let all: Vec<&Body> = groups.iter().collect();
    let story = origins(&stage.shapes, &all, &full)?;
    let of = |groups: &[u32]| -> Vec<u32> {
        (0..own.faces.len() as u32)
            .filter(|face| story.sources[*face as usize].iter().all(|source| groups.contains(&source.body)))
            .collect()
    };
    let kinds: [(&str, Look, Vec<u32>, bool); 3] = [
        ("holes", Look::Red, of(&[HOLES]), goes[0]),
        ("pockets", Look::Yellow, of(&[POCKETS]), goes[1]),
        ("bosses", Look::Green, of(&[BOSSES, PILOTS]), goes[2]),
    ];
    let gone: Vec<u32> = kinds.iter().filter(|kind| kind.3).flat_map(|kind| kind.2.clone()).collect();

    stage.step("Delete", "All named faces are taken away at once. The floor and the walls close the gaps.");
    let plain = if gone.is_empty() { full.clone() } else { delete_face(&mut stage.shapes, &full, &own, &gone)? };
    // The same housing built without what was taken away.
    let built = assemble(stage, &groups, goes.map(|gone| !gone))?;
    let cleared = measure(&stage.shapes, &plain)?;
    stage.proof("Volume of the cleared housing", cleared.volume, "mm³", measure(&stage.shapes, &built)?.volume);
    stage.note("Faces before", own.faces.len() as f64, "");
    stage.note("Faces after", topology(&stage.shapes, &plain)?.faces.len() as f64, "");

    stage.step("Paint", "The housing as it was, with the faces that go in three colours, beside the cleared one.");
    let painted: Vec<u32> = kinds.iter().flat_map(|kind| kind.2.clone()).collect();
    let rest: Vec<u32> = (0..own.faces.len() as u32).filter(|face| !painted.contains(face)).collect();
    paint(stage, "Housing: stays", Look::Aluminium, &full, &own, &rest)?;
    for (what, look, faces, _) in &kinds {
        paint(stage, &format!("Housing: {what}"), *look, &full, &own, faces)?;
    }
    stage.before("Housing with all shapes", full)?;
    let aside = Matrix { origin: Vec3::X * 95.0, ..Matrix::IDENTITY };
    let plain = moved(&mut stage.shapes, &plain, &aside)?;
    stage.show("Cleared housing", Look::Blue, plain)
}

/// The bodies of which the housing is made: the tray, the bosses, their pilot holes, the holes and the pockets.
fn groups(stage: &mut Stage, slots: u32) -> Result<[Body; 5]> {
    let shapes = &mut stage.shapes;
    let (x, y) = HALF;
    let outer = rounded_rectangle(at(-x, -y), at(x, y), ROUND)?;
    let outer = raise(shapes, &level(0.0), &[outer], HIGH)?;
    let inner = rounded_rectangle(at(-x + WALL, -y + WALL), at(x - WALL, y - WALL), ROUND - WALL)?;
    let inner = raise(shapes, &level(WALL), &[inner], HIGH)?;
    let tray = cut(shapes, &outer, &[&inner])?;

    let mut bosses = Vec::new();
    let mut pilots = Vec::new();
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let foot = Vec3::new(sx * BOSS.0, sy * BOSS.1, WALL - 1.0);
        bosses.push(rod(shapes, foot, foot + Vec3::Z * (UP - foot.z), 5.5)?);
        pilots.push(rod(shapes, foot + Vec3::Z * 6.0, foot + Vec3::Z * 30.0, 2.0)?);
    }

    // Outlines on the front wall: x to the right, y up.
    let front = Frame { origin: Vec3::new(0.0, -y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut holes = Vec::new();
    for number in 0..slots {
        let left = -50.0 + f64::from(number) * 7.0;
        let slot = rounded_rectangle(at(left, 7.0), at(left + 3.2, 21.0), 1.5)?;
        holes.push(raise(shapes, &Frame { origin: Vec3::new(0.0, -y + 6.0, 0.0), ..front }, &[slot], 12.0)?);
    }
    holes.push(rod(shapes, Vec3::new(x - 8.0, 8.0, 14.0), Vec3::new(x + 6.0, 8.0, 14.0), 7.0)?);
    for (hx, hy) in [(-34.0, -20.0), (34.0, -20.0), (34.0, 20.0), (-34.0, 20.0)] {
        holes.push(rod(shapes, Vec3::new(hx, hy, -3.0), Vec3::new(hx, hy, WALL + 3.0), 3.5)?);
    }
    let pockets = [
        // A label on the front, and a shallow seat for a battery in the floor.
        block(shapes, Vec3::new(14.0, -y - 4.0, 8.0), Vec3::new(50.0, -y + 1.2, 20.0))?,
        block(shapes, Vec3::new(-24.0, -14.0, WALL - 1.5), Vec3::new(24.0, 14.0, WALL + 6.0))?,
    ];
    Ok([tray, together(&bosses)?, together(&pilots)?, together(&holes)?, together(&pockets)?])
}

/// The housing with or without the holes, the pockets and the bosses.
fn assemble(stage: &mut Stage, groups: &[Body; 5], with: [bool; 3]) -> Result<Body> {
    let shapes = &stage.shapes;
    let mut body = groups[TRAY as usize].clone();
    if with[2] {
        body = join(shapes, &[&body, &groups[BOSSES as usize]])?;
    }
    let mut tools = Vec::new();
    if with[2] {
        tools.push(&groups[PILOTS as usize]);
    }
    if with[0] {
        tools.push(&groups[HOLES as usize]);
    }
    if with[1] {
        tools.push(&groups[POCKETS as usize]);
    }
    if tools.is_empty() { Ok(body) } else { cut(shapes, &body, &tools) }
}

fn paint(stage: &mut Stage, name: &str, look: Look, body: &Body, own: &Topology, faces: &[u32]) -> Result<()> {
    let sheet = only(body, own, faces)?;
    let aside = Matrix { origin: -Vec3::X * 95.0, ..Matrix::IDENTITY };
    let sheet = moved(&mut stage.shapes, &sheet, &aside)?;
    stage.show(name, look, sheet)
}
