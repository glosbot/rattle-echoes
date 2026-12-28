// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gearbox whose front is taken away like the front of a doll's house.

use crate::draw::{at, block, level, polygon, raise, rod, round_hole, rounded_rectangle};
use crate::faces::history::pick::{area, chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Vec3, cut, face::open_face, join, measure, moved, sketch::Border, topology, turn,
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gearbox",
    name: "Gearbox housing, opened up",
    about: "A gearbox housing is a closed box with a hollow inside. To show what is in it, faces of the box are taken \
            away: both skins of the front wall, and if wanted also of the top and the right side. The gears stay.",
    look_at: "The faces that were taken lie in red around the box, the front ones flat on the floor before it. Look through the opening at the \
              two gears. Choose more walls to take away, or change the number of teeth.",
    variants: &["faces taken away without closing the gap, leaves a surface body"],
    settings: &[
        Setting::choice("away", "Walls that are taken away", &["front", "front and top", "front, top and right side"]),
        Setting::count("small", "Teeth of the small gear", 14, 11, 18),
        Setting::count("big", "Teeth of the large gear", 26, 22, 30),
    ],
    build,
};

/// The module of the gears: the size of a tooth.
const MODULE: f64 = 4.0;
/// The thickness of the walls of the housing and of its gears, and the radius of its upright edges.
const WALL: f64 = 8.0;
const FACE: f64 = 18.0;
const EDGE: f64 = 14.0;
/// Half the depth of the box.
const DEEP: f64 = 34.0;
/// The bearing caps on the front wall: how far they stand out and their radius.
const CAP: f64 = 7.0;
const RIM: f64 = 19.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (small, big) = (values.count("small")?, values.count("big")?);
    let chosen_walls = values.number("away")? as usize;
    let radius = |teeth: u32| MODULE * f64::from(teeth) / 2.0;
    let apart = radius(small) + radius(big);
    // The box reaches round both gears with some room
    // More room to the right and on top, where the frame of the opening would hide the wheels from the eye
    let left = -apart / 2.0 - radius(small) - 30.0;
    let right = apart / 2.0 + radius(big) + 40.0;
    let low = -radius(big) - 22.0;
    let high = radius(big) + 34.0;
    let centres = [Vec3::new(-apart / 2.0, 0.0, 0.0), Vec3::new(apart / 2.0, 0.0, 0.0)];

    stage.step("Housing", "A box with round upright edges and a hollow inside, with bearing seats on the back wall.");
    let outer = rounded_rectangle(at(left, -DEEP), at(right, DEEP), EDGE)?;
    let outer = raise(&mut stage.shapes, &level(low), &[outer], high - low)?;
    let inner = rounded_rectangle(at(left + WALL, -DEEP + WALL), at(right - WALL, DEEP - WALL), EDGE - WALL)?;
    let inner = raise(&mut stage.shapes, &level(low + WALL), &[inner], high - low - 2.0 * WALL)?;
    let hollow = cut(&stage.shapes, &outer, &[&inner])?;
    let mut solids = vec![hollow];
    for centre in centres {
        let seat = rod(&mut stage.shapes, centre + Vec3::Y * (DEEP - WALL - 8.0), centre + Vec3::Y * DEEP, 17.0)?;
        solids.push(seat);
        let cap = rod(&mut stage.shapes, centre - Vec3::Y * (DEEP + CAP), centre - Vec3::Y * (DEEP - WALL), RIM)?;
        solids.push(cap);
    }
    let feet = block(&mut stage.shapes, Vec3::new(left - 14.0, -16.0, low), Vec3::new(right + 14.0, 16.0, low + 9.0))?;
    solids.push(feet);
    let parts: Vec<&Body> = solids.iter().collect();
    let housing = join(&stage.shapes, &parts)?;
    let core =
        block(&mut stage.shapes, Vec3::new(left + WALL, -16.0, low + WALL), Vec3::new(right - WALL, 16.0, low + 12.0))?;
    let housing = cut(&stage.shapes, &housing, &[&core])?;
    stage.before("Housing, closed", housing.clone())?;

    stage.step(
        "Take the walls away",
        "The outer and the inner face of each chosen wall go. The other faces stay where they are.",
    );
    let own = topology(&stage.shapes, &housing)?;
    let walls: [(&str, Vec3, [f64; 2]); 3] = [
        ("Front", -Vec3::Y, [DEEP, DEEP - WALL]),
        ("Top", Vec3::Z, [high, high - WALL]),
        ("Right side", Vec3::X, [right, right - WALL]),
    ];
    // The front swings down to lie on the floor, the top is lifted off, the side is pulled to the right.
    // The inner skin of each wall goes further than the outer one, so that both are seen.
    let hinge = Axis { origin: Vec3::new(0.0, -DEEP - 16.0, low), direction: Vec3::X };
    let down = turn(&hinge, FRAC_PI_2)?;
    let along = |by: Vec3| Matrix { origin: by, ..Matrix::IDENTITY };
    let further = Matrix { origin: down.origin + Vec3::new(0.0, WALL - (high - low) - 14.0, -WALL), ..down };
    // The outer skin of the front is also turned over, so that its bearing caps stand upwards
    let over = turn(&Axis { origin: Vec3::new((left + right) / 2.0, 0.0, low + 16.0), direction: Vec3::Y }, PI)?;
    let ways = [
        [vec![down, over], vec![further]],
        [vec![along(Vec3::Z * 45.0)], vec![along(Vec3::Z * 90.0)]],
        [vec![along(Vec3::X * 55.0)], vec![along(Vec3::X * 115.0)]],
    ];
    let mut gone = Vec::new();
    for ((name, out, places), ways) in walls.iter().zip(&ways).take(chosen_walls + 1) {
        // The two skins of one wall look in opposite directions; the caps stand on the outer one
        let outer = chosen(&stage.shapes, &own, |face| {
            let at_wall = face.centre.dot(*out) - places[0];
            if *name == "Front" { at_wall > -0.01 } else { face.looks(*out) && at_wall.abs() < 0.01 }
        })?;
        let inner =
            chosen(&stage.shapes, &own, |face| face.looks(-*out) && (face.centre.dot(*out) - places[1]).abs() < 0.01)?;
        for ((skin, faces), way) in [("outer", outer), ("inner", inner)].into_iter().zip(ways) {
            let mut panel = only(&housing, &own, &faces)?;
            for step in way {
                panel = moved(&mut stage.shapes, &panel, step)?;
            }
            stage.show(format!("{name} wall, {skin} face taken away"), Look::Red, panel)?;
            gone.extend(faces);
        }
    }
    let open = open_face(&housing, &own, &gone)?;
    stage.show("Housing", Look::Blue, open.clone())?;

    stage.step("Gears and shafts", "A small gear drives a large one, each on its own shaft in the bearing seats.");
    let pitch = TAU / f64::from(small);
    let turns = [0.0, PI - TAU / f64::from(big) / 2.0];
    for (number, (teeth, centre)) in [(small, centres[0]), (big, centres[1])].into_iter().enumerate() {
        let back = Frame { origin: centre + Vec3::Y * (FACE / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let mut outline = vec![gear(teeth, turns[number])?, round_hole(Vec3::ZERO, 7.0)];
        if teeth > 20 {
            for spoke in 0..5 {
                let turn = f64::from(spoke) * TAU / 5.0 + pitch;
                let middle = Vec3::new(turn.cos(), turn.sin(), 0.0) * (radius(teeth) * 0.55);
                outline.push(round_hole(middle, radius(teeth) * 0.2));
            }
        }
        let wheel = raise(&mut stage.shapes, &back, &outline, FACE)?;
        let name = ["Small gear", "Large gear"][number];
        stage.show(name, [Look::Brass, Look::Steel][number], wheel)?;
        let shaft =
            rod(&mut stage.shapes, centre - Vec3::Y * (FACE / 2.0 + 5.0), centre + Vec3::Y * (DEEP + 12.0), 7.0)?;
        stage.show(["Drive shaft", "Output shaft"][number], Look::Steel, shaft)?;
    }

    // Each wall has a flat face outside and one inside, between the rounded edges
    let (width, depth, tall) = (right - left, 2.0 * DEEP, high - low);
    // Each cap adds its round wall to the front
    let flat_front = (width - 2.0 * EDGE) * (tall + tall - 2.0 * WALL) + 2.0 * TAU * RIM * CAP;
    let lid = |w: f64, d: f64, r: f64| w * d - (4.0 - PI) * r * r;
    let top = lid(width, depth, EDGE) + lid(width - 2.0 * WALL, depth - 2.0 * WALL, EDGE - WALL);
    // The feet cover a strip of 32 by 9 mm on the outer face of the side
    let side = (depth - 2.0 * EDGE) * (tall + tall - 2.0 * WALL) - 32.0 * 9.0;
    let expected: f64 = [flat_front, top, side].iter().take(chosen_walls + 1).sum();
    let whole = measure(&stage.shapes, &housing)?.area;
    stage.note("Faces of the closed housing", own.faces.len() as f64, "");
    stage.note("Faces taken away", gone.len() as f64, "");
    stage.proof("Area of the open skin", measure(&stage.shapes, &open)?.area, "mm²", whole - area(&own, &gone));
    stage.proof("Area of the faces taken away", area(&own, &gone), "mm²", expected);
    stage.note("Ratio of the gears", f64::from(big) / f64::from(small), "");
    Ok(())
}

/// The outline of a gear with straight-flanked teeth, one tooth in the direction `turn`, counter-clockwise.
fn gear(teeth: u32, turn: f64) -> Result<Border> {
    let pitch_radius = MODULE * f64::from(teeth) / 2.0;
    let (tip, root) = (pitch_radius + 0.85 * MODULE, pitch_radius - 1.15 * MODULE);
    let step = TAU / f64::from(teeth);
    let mut corners = Vec::new();
    for number in 0..teeth {
        let middle = turn + f64::from(number) * step;
        for (angle, radius) in [(-0.34, root), (-0.14, tip), (0.14, tip), (0.34, root)] {
            let angle = middle + angle * step;
            corners.push(at(radius * angle.cos(), radius * angle.sin()));
        }
    }
    polygon(&corners)
}
