// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lamp with 32 flat panes, some of them taken out.

use super::sheets::{plate, shifted};
use crate::draw::{level, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Result, Vec3, measure, moved,
    solid::sphere,
    surface::{stitch, thicken, unstitch},
    topology, turn,
};

pub(super) const EXAMPLE: Example = Example {
    key: "lantern",
    name: "Ball lamp with panes taken out",
    about: "A ball lamp is made of twelve five-sided and twenty six-sided flat panes. The panes that face you are \
            taken out of the closed body, to get at the bulb. Each comes out as a surface of its own, and the rest \
            stays together in one piece.",
    look_at: "The panes beside the lamp were taken out of the openings you look through: red ones have five sides, \
              yellow ones six. The blue skin is what is left, still one surface. Change how many come out.",
    variants: &["single faces out of a body (unstitch)", "to a closed solid, within a limit"],
    settings: &[
        Setting::count("panes", "Panes taken out", 5, 1, 9),
        Setting::length("away", "How far from the lamp they are set down", 20.0, 0.0, 60.0),
        Setting::length("side", "Side of a pane", 40.0, 32.0, 46.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let side = values.number("side")?;
    let count = values.count("panes")? as usize;
    let away = values.number("away")?;

    stage.step("The whole ball", "32 flat panes sewn to one closed body.");
    let mut sheets = Vec::new();
    for pane in panes(side) {
        sheets.push(plate(&mut stage.shapes, &pane)?);
    }
    let all: Vec<&Body> = sheets.iter().collect();
    let ball = stitch(&mut stage.shapes, &all, 0.001, true)?.bodies.remove(0);
    let size = measure(&stage.shapes, &ball)?;
    let five = 5f64.sqrt();
    stage.proof("Volume of the closed ball", size.volume, "mm³", (125.0 + 43.0 * five) / 4.0 * side.powi(3));
    stage.before("Closed ball", ball.clone())?;

    stage.step("Take panes out", "The panes that look most towards you come out of the body, each by itself.");
    let own = topology(&stage.shapes, &ball)?;
    let eye = Vec3::new(0.7, -1.6, 1.0);
    let eye = eye * (1.0 / eye.length());
    let mut order: Vec<u32> = (0..own.faces.len() as u32).collect();
    let toward = |face: u32| own.faces[face as usize].centre.dot(eye) / own.faces[face as usize].centre.length();
    order.sort_by(|a, b| toward(*b).total_cmp(&toward(*a)));
    order.truncate(count);
    let parts = unstitch(&mut stage.shapes, &ball, &own, &order)?;
    let mut area = 0.0;
    for body in &parts {
        area += measure(&stage.shapes, body)?.area;
    }
    let total = 3.0 * (10.0 * 3f64.sqrt() + (25.0 + 10.0 * five).sqrt()) * side * side;
    stage.proof("Area of the panes and the rest together", area, "mm²", total);

    stage.step("Set them down", "Each pane taken out gets 1.5 mm of thickness and is set down facing you.");
    for (number, (face, sheet)) in order.iter().zip(&parts).enumerate() {
        let face = &own.faces[*face as usize];
        // Turned about its own middle until it looks to the front, then moved to its place in rows of three.
        let out = face.centre * (1.0 / face.centre.length());
        let front = -Vec3::Y;
        let pane = thicken(&mut stage.shapes, sheet, 1.5, false)?;
        let pane = match out.cross(front).unit() {
            Some(direction) => {
                let axis = Axis { origin: face.centre, direction };
                let matrix = turn(&axis, out.dot(front).clamp(-1.0, 1.0).acos())?;
                moved(&mut stage.shapes, &pane, &matrix)?
            }
            None => pane,
        };
        let (column, row) = ((number % 3) as f64, (number / 3) as f64);
        let place = Vec3::new(side * (3.8 + 2.2 * column) + away, 0.0, side * (1.6 - 2.2 * row));
        let pane = shifted(&mut stage.shapes, &pane, place - face.centre)?;
        let look = if face.loops[0].edges.len() == 5 { Look::Red } else { Look::Yellow };
        stage.show(format!("Pane {}", number + 1), look, pane)?;
    }
    for (number, rest) in parts[count..].iter().enumerate() {
        stage.show(format!("Rest {}", number + 1), Look::Blue, rest.clone())?;
    }

    stage.step("Bulb and foot", "What the lamp is for: a bulb on a stem, over a round foot.");
    let low = own.faces.iter().map(|face| face.centre.z).fold(0.0, f64::min);
    let shapes = &mut stage.shapes;
    let bulb = sphere(shapes, Vec3::new(0.0, 0.0, 8.0), 28.0)?;
    let stem = rod(shapes, Vec3::Z * (low - 20.0), Vec3::Z * -15.0, 9.0)?;
    let foot = rod(shapes, level(low - 16.0).origin, level(low - 1.8).origin, side * 1.3)?;
    stage.show("Bulb", Look::White, bulb)?;
    stage.show("Stem", Look::Brass, stem)?;
    stage.show("Foot", Look::Brass, foot)
}

/// The corners of the 32 panes of a ball with sides of this length, each pane counter-clockwise from outside.
fn panes(side: f64) -> Vec<Vec<Vec3>> {
    let golden = (1.0 + 5f64.sqrt()) / 2.0;
    // All three turns of (x, y, z) with every choice of signs, each place once.
    let turns = |x: f64, y: f64, z: f64| {
        let mut all: Vec<Vec3> = Vec::new();
        for signs in 0..8 {
            let s = |bit: u32| if signs >> bit & 1 == 0 { 1.0 } else { -1.0 };
            let (x, y, z) = (x * s(0), y * s(1), z * s(2));
            for p in [Vec3::new(x, y, z), Vec3::new(z, x, y), Vec3::new(y, z, x)] {
                if all.iter().all(|q| (*q - p).length() > 1e-9) {
                    all.push(p);
                }
            }
        }
        all
    };
    let mut corners = turns(0.0, 1.0, 3.0 * golden);
    corners.extend(turns(1.0, 2.0 + golden, 2.0 * golden));
    corners.extend(turns(golden, 2.0, 2.0 * golden + 1.0));
    let corners: Vec<Vec3> = corners.into_iter().map(|p| p * (side / 2.0)).collect();
    // The middles of the panes: towards the corners of a twenty-sided and of a twelve-sided body.
    let mut middles = turns(0.0, 1.0, golden);
    middles.extend(turns(1.0, 1.0, 1.0));
    middles.extend(turns(0.0, golden, 1.0 / golden));
    middles
        .into_iter()
        .map(|middle| {
            let out = middle * (1.0 / middle.length());
            let most = corners.iter().map(|p| p.dot(out)).fold(0.0, f64::max);
            let mut own: Vec<Vec3> = corners.iter().copied().filter(|p| p.dot(out) > most - side * 0.01).collect();
            let centre = own.iter().fold(Vec3::ZERO, |sum, p| sum + *p) * (1.0 / own.len() as f64);
            let first = own[0] - centre;
            let angle = |p: &Vec3| out.dot(first.cross(*p - centre)).atan2(first.dot(*p - centre));
            own.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
            own
        })
        .collect()
}
