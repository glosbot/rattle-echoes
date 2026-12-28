// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What has to stay free in front of a kitchen: the rooms of a door, a flap and a drawer that open.

use crate::draw::{block, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, intersect, join, measure, moved,
    solid::{SweepSolid, sweep_solid},
    turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "kitchen",
    name: "Kitchen with its doors open",
    about: "Three units at a scale of 1 to 10. A drawer is pulled out, the flap of the oven falls down and the door of the \
            fridge turns. The clear bodies are the rooms that they pass through on their way. The red body is where the \
            flap would hit the stool.",
    look_at: "Open the door and the flap further, and pull the stool away until nothing is red any more. The doors in \
              their closed places can be switched on.",
    variants: &["the room that a moving tool passes through"],
    settings: &[
        Setting::angle("door", "Opening of the fridge", 80.0, 15.0, 120.0),
        Setting::angle("flap", "Opening of the oven", 90.0, 15.0, 90.0),
        Setting::length("drawer", "Pull of the drawer", 40.0, 5.0, 50.0),
        Setting::length("stool", "Distance of the stool", 34.0, 30.0, 70.0),
    ],
    build,
};

/// The depth of the units and the height of the two low ones, below the worktop.
const DEEP: f64 = 58.0;
const HIGH: f64 = 80.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let at = Vec3::new;
    let shapes = &mut stage.shapes;
    let drawers = block(shapes, at(0.0, 0.0, 10.0), at(60.0, DEEP, HIGH))?;
    // Where the drawer runs, open to the front.
    let bay = block(shapes, at(3.0, -1.0, 55.0), at(57.0, DEEP - 3.0, 77.0))?;
    let drawers = cut(shapes, &drawers, &[&bay])?;
    let mut fronts = Vec::new();
    for low in [12.0, 33.5] {
        fronts.push(block(shapes, at(1.0, -3.0, low), at(59.0, 0.0, low + 20.0))?);
        fronts.push(block(shapes, at(20.0, -5.0, low + 15.0), at(40.0, -3.0, low + 16.5))?);
    }
    let oven = block(shapes, at(60.0, 0.0, 10.0), at(120.0, DEEP, HIGH))?;
    let hot = block(shapes, at(66.0, -1.0, 20.0), at(114.0, DEEP - 8.0, 60.0))?;
    let oven = cut(shapes, &oven, &[&hot])?;
    let fridge = block(shapes, at(120.0, 0.0, 4.0), at(180.0, DEEP, 170.0))?;
    let cold = block(shapes, at(124.0, -1.0, 10.0), at(176.0, DEEP - 5.0, 165.0))?;
    let fridge = cut(shapes, &fridge, &[&cold])?;
    let shelves = [45.0, 80.0, 115.0].map(|z| block(shapes, at(124.0, 3.0, z), at(176.0, DEEP - 5.0, z + 1.5)));
    let shelves = shelves.into_iter().collect::<Result<Vec<_>>>()?;
    let shelves = crate::draw::together(&shelves)?;
    let knobs = [70.0, 80.0, 100.0, 110.0].map(|x| rod(shapes, at(x, 0.0, 72.0), at(x, -3.0, 72.0), 2.5));
    let knobs = crate::draw::together(&knobs.into_iter().collect::<Result<Vec<_>>>()?)?;
    let top = block(shapes, at(-1.0, -4.0, HIGH), at(120.0, DEEP, HIGH + 4.0))?;
    let plates = [(78.0, 16.0, 8.0), (102.0, 16.0, 6.0), (78.0, 40.0, 6.0), (102.0, 40.0, 8.0)];
    let plates = plates.map(|(x, y, r)| rod(shapes, at(x, y, HIGH + 4.0), at(x, y, HIGH + 4.6), r));
    let plates = crate::draw::together(&plates.into_iter().collect::<Result<Vec<_>>>()?)?;

    stage.step("Units", "Three units, 60 mm wide each: drawers, an oven and a fridge.");
    stage.show("Drawer unit", Look::White, drawers)?;
    stage.show("Closed drawers", Look::Blue, join(&stage.shapes, &fronts.iter().collect::<Vec<_>>())?)?;
    stage.show("Oven", Look::Grey, oven)?;
    stage.show("Knobs", Look::Black, knobs)?;
    stage.show("Fridge", Look::White, fridge)?;
    stage.show("Shelves", Look::Steel, shelves)?;
    stage.show("Worktop", Look::Wood, top)?;
    stage.show("Cooking plates", Look::Black, plates)?;

    let pull = values.number("drawer")?;
    stage.step("Drawer", format!("A box moves {pull} mm straight to the front. Its room is the box made longer."));
    let (low, high) = (at(4.0, 0.0, 56.0), at(56.0, 52.0, 72.0));
    let front = block(&mut stage.shapes, at(1.0, -3.0, 55.0), at(59.0, 0.0, 78.5))?;
    let grip = block(&mut stage.shapes, at(20.0, -5.0, 71.0), at(40.0, -3.0, 72.5))?;
    let outside = block(&mut stage.shapes, low, high)?;
    let inside = block(&mut stage.shapes, low + at(1.5, 0.0, 1.5), high + at(-1.5, -1.5, 1.0))?;
    let tray = cut(&stage.shapes, &outside, &[&inside])?;
    let drawer = join(&stage.shapes, &[&front, &grip, &tray])?;
    let way = [line(Vec3::ZERO, at(0.0, -pull, 0.0))?];
    let step = SweepSolid { body: &front, path: &way, keeps_direction: true };
    let room = sweep_solid(&mut stage.shapes, &step)?;
    stage.proof("Room of the drawer front", volume(&stage.shapes, &room)?, "mm³", 58.0 * 23.5 * (3.0 + pull));
    let out = Matrix { origin: at(0.0, -pull, 0.0), ..Matrix::IDENTITY };
    let opened = moved(&mut stage.shapes, &drawer, &out)?;
    stage.before("Drawer, closed", drawer)?;
    // Without the drawer itself, so that the two do not lie in each other.
    let free = cut(&stage.shapes, &room, &[&opened])?;
    stage.show("Drawer", Look::Blue, opened)?;
    stage.show("Room of the drawer", Look::Clear, free)?;

    let angle = values.angle("flap")?;
    stage.step(
        "Flap of the oven",
        "It turns around its lower edge. The path is an arc around that edge, and the flap turns with it.",
    );
    let (low, high) = (at(61.0, -4.0, 14.0), at(119.0, 0.0, 64.0));
    let hinge = Axis { origin: low, direction: Vec3::X };
    let bar = block(&mut stage.shapes, at(66.0, -7.0, 57.0), at(114.0, -4.0, 59.0))?;
    let flap = Door { name: "Oven flap", look: Look::Black, low, high, hinge, far: Vec3::Z * 50.0, angle, bar };
    let falls = opens(stage, flap, 58.0, 50.0, 4.0)?;

    let angle = values.angle("door")?;
    stage.step(
        "Door of the fridge",
        "The same around an upright edge. A door that is thick needs more room than its width.",
    );
    let (low, high) = (at(121.0, -5.0, 5.0), at(179.0, 0.0, 169.0));
    let hinge = Axis { origin: at(179.0, -5.0, 0.0), direction: Vec3::Z };
    let bar = block(&mut stage.shapes, at(125.0, -8.0, 80.0), at(127.0, -5.0, 110.0))?;
    let door = Door { name: "Fridge door", look: Look::Green, low, high, hinge, far: Vec3::X * -58.0, angle, bar };
    opens(stage, door, 164.0, 58.0, 5.0)?;

    stage.step("Stool", "What the room of the flap and the stool have in common is where they hit each other.");
    let y = -values.number("stool")? - 15.0;
    let seat = rod(&mut stage.shapes, at(78.0, y, 42.0), at(78.0, y, 46.0), 15.0)?;
    let legs = [(-8.0, -8.0), (8.0, -8.0), (8.0, 8.0), (-8.0, 8.0)].map(|(right, back)| {
        let head = at(78.0 + right, y + back, 43.0);
        rod(&mut stage.shapes, at(78.0 + right * 1.3, y + back * 1.3, 0.0), head, 1.6)
    });
    let mut parts = legs.into_iter().collect::<Result<Vec<_>>>()?;
    parts.push(seat);
    let stool = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    let hit = intersect(&stage.shapes, &falls, &stool)?;
    if hit.mesh.triangles.is_empty() {
        stage.note("Hit by the flap", 0.0, "mm³");
    } else {
        stage.note("Hit by the flap", volume(&stage.shapes, &hit)?, "mm³");
        let rest = cut(&stage.shapes, &stool, &[&hit])?;
        stage.show("Where the flap hits", Look::Red, hit)?;
        return stage.show("Stool", Look::Wood, rest);
    }
    stage.show("Stool", Look::Wood, stool)
}

/// A flat box that turns around one of its edges.
struct Door {
    name: &'static str,
    look: Look,
    low: Vec3,
    high: Vec3,
    hinge: Axis,
    /// From the hinge to the far edge.
    far: Vec3,
    angle: f64,
    bar: Body,
}

/// Shows it open and returns the room of its way. Its sizes along the hinge, away from it and across are for the proof.
fn opens(stage: &mut Stage, door: Door, along: f64, wide: f64, thick: f64) -> Result<Body> {
    let Door { name, look, hinge, angle, .. } = door;
    let panel = block(&mut stage.shapes, door.low, door.high)?;
    let frame = Frame::new(hinge.origin, hinge.direction, door.far).ok_or_else(|| Error::broken("a hinge"))?;
    let path = [Segment { curve: Curve::Circle { frame, radius: wide }, start: 0.0, end: angle }];
    let step = SweepSolid { body: &panel, path: &path, keeps_direction: false };
    let room = sweep_solid(&mut stage.shapes, &step)?;
    // Every circle around the hinge that meets the door covers the same angle more: the far corner tells how large it is.
    let area = wide * thick + angle / 2.0 * (wide * wide + thick * thick);
    stage.proof(format!("Room of the {}", name.to_lowercase()), volume(&stage.shapes, &room)?, "mm³", area * along);
    let whole = join(&stage.shapes, &[&panel, &door.bar])?;
    let opened = moved(&mut stage.shapes, &whole, &turn(&hinge, angle)?)?;
    let free = cut(&stage.shapes, &room, &[&opened])?;
    stage.before(format!("{name}, closed"), whole)?;
    stage.show(name, look, opened)?;
    stage.show(format!("Room of the {}", name.to_lowercase()), Look::Clear, free)?;
    Ok(room)
}

fn volume(shapes: &Shapes, body: &Body) -> Result<f64> {
    Ok(measure(shapes, body)?.volume)
}
