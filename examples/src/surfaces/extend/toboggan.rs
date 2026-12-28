// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wooden sledge whose slats are bent up at the front; the bent end is made longer.

use super::longer;
use crate::draw::{arc, at, border, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    measure, moved,
    solid::{Extrude, extrude},
    surface::{Beyond, Cutter, Keep, thicken, trim},
};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "toboggan",
    name: "Two toboggans",
    about: "A sledge of five slats that bend up a quarter circle at the front. The bent end is made longer. In its own \
            shape it goes on around the same circle and curls back, as a classic toboggan does. Straight on it becomes a \
            tall upright front.",
    look_at: "Red is what was added to the wooden slats. Both sledges started alike and got the same length: the front \
              one in its own shape, the back one straight on. The setting can also show one of them alone.",
    variants: &["in its own shape, or straight on"],
    settings: &[
        Setting::choice("way", "Way of going on", &["both side by side", "in its own shape", "straight on"]),
        Setting::length("length", "Length that is added", 150.0, 60.0, 220.0),
        Setting::length("bend", "Radius of the bend", 120.0, 90.0, 140.0),
    ],
    build,
};

/// The flat part of a slat, its width, its thickness, the gap between two and how many there are.
const DECK: f64 = 560.0;
const WIDE: f64 = 48.0;
const THICK: f64 = 8.0;
const GAP: f64 = 7.0;
const SLATS: u32 = 5;
/// Half the width of the whole sledge.
const HALF: f64 = (SLATS as f64 * WIDE + (SLATS - 1) as f64 * GAP) / 2.0;
/// Radius of the cross bars, and how far the second sledge stands behind the first.
const BAR: f64 = 9.0;
const APART: f64 = 500.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, bend) = (values.number("length")?, values.number("bend")?);
    let ways: &[(&str, Beyond)] = match values.choice("way")? {
        "in its own shape" => &[("Curled", Beyond::Surface)],
        "straight on" => &[("Upright", Beyond::Straight)],
        _ => &[("Curled", Beyond::Surface), ("Upright", Beyond::Straight)],
    };

    stage.step("Slats", format!("Five thin strips: {DECK} mm flat, then a quarter circle of {bend} mm radius."));
    let sheets = (0..SLATS).map(|number| slat(stage, number, bend)).collect::<Result<Vec<_>>>()?;
    stage.before("Slats as they were", together(&sheets)?)?;

    for (number, (name, beyond)) in ways.iter().enumerate() {
        let y = APART * number as f64;
        sledge(stage, &sheets, name, *beyond, [length, bend, y])?;
    }
    Ok(())
}

/// One sledge whose slats go on in one of the two ways, set back by `y`.
fn sledge(stage: &mut Stage, sheets: &[Body], name: &str, beyond: Beyond, sizes: [f64; 3]) -> Result<()> {
    let [length, bend, y] = sizes;
    let how = if beyond == Beyond::Surface { "around its circle" } else { "straight" };
    stage.step(format!("{name}: longer"), format!("The front edge of every slat goes on {how} by {length} mm."));
    let end = Vec3::new(DECK + bend, 0.0, bend);
    let at_front = |p: Vec3| (p.x - end.x).abs() < 1e-6 && (p.z - end.z).abs() < 1e-6;
    let (mut old, mut new, mut area) = (Vec::new(), Vec::new(), 0.0);
    let cut = Frame { origin: end, ..Frame::WORLD };
    for sheet in sheets {
        let larger = longer(stage, sheet, at_front, length, beyond)?;
        area += measure(&stage.shapes, &larger)?.area;
        // What lies above the old front edge is new
        let added = trim(&mut stage.shapes, &larger, &[Cutter::Plane(&cut)], &Keep::Front)?;
        let wood = thicken(&mut stage.shapes, sheet, THICK / 2.0, true)?;
        old.push(placed(stage, &wood, y)?);
        let wood = thicken(&mut stage.shapes, &added, THICK / 2.0, true)?;
        new.push(placed(stage, &wood, y)?);
    }
    let way = DECK + bend * FRAC_PI_2 + length;
    stage.proof(format!("{name}: area of the longer slats"), area, "mm²", f64::from(SLATS) * WIDE * way);
    let (old, new) = (together(&old)?, together(&new)?);
    let volume = measure(&stage.shapes, &old)?.volume + measure(&stage.shapes, &new)?.volume;
    stage.proof(format!("{name}: wood in the slats"), volume, "mm³", f64::from(SLATS) * WIDE * way * THICK);
    stage.show(format!("{name}: slats"), Look::Wood, old)?;
    stage.show(format!("{name}: added front"), Look::Red, new)?;

    stage.step(
        format!("{name}: bars and rope"),
        "Round cross bars hold the slats; a rope runs from the front to the deck.",
    );
    bars_and_rope(stage, name, bend, y)
}

fn placed(stage: &mut Stage, body: &Body, y: f64) -> Result<Body> {
    let aside = Matrix { origin: Vec3::Y * y, ..Matrix::IDENTITY };
    moved(&mut stage.shapes, body, &aside)
}

/// One slat as a surface: its side view, pushed across its width.
fn slat(stage: &mut Stage, number: u32, bend: f64) -> Result<Body> {
    let low = -HALF + f64::from(number) * (WIDE + GAP);
    let place = Frame { origin: Vec3::Y * (low + WIDE), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let side = border([line(at(0.0, 0.0), at(DECK, 0.0))?, arc(at(DECK, bend), bend, -FRAC_PI_2, 0.0)]);
    let step = Extrude { place, borders: &[side], start: 0.0, end: WIDE, taper: [0.0; 2], solid: false };
    extrude(&mut stage.shapes, &step)
}

fn bars_and_rope(stage: &mut Stage, name: &str, bend: f64, y: f64) -> Result<()> {
    let out = HALF + 10.0;
    // The front bar lies inside of the bend, part of the way up, so that the rope can pull at it
    let turn: f64 = 70.0 * PI / 180.0;
    let inside = bend - THICK / 2.0 - BAR - 0.2;
    let front = Vec3::new(DECK + inside * turn.sin(), 0.0, bend - inside * turn.cos());
    let high = THICK / 2.0 + BAR;
    let places =
        [Vec3::new(30.0, 0.0, high), Vec3::new(DECK / 2.0, 0.0, high), Vec3::new(DECK - 40.0, 0.0, high), front];
    let mut bars = Vec::new();
    for place in places {
        bars.push(rod(&mut stage.shapes, place - Vec3::Y * out, place + Vec3::Y * out, BAR)?);
    }
    let bars = placed(stage, &together(&bars)?, y)?;
    stage.show(format!("{name}: cross bars"), Look::Black, bars)?;
    let mut ropes = Vec::new();
    for y in [-out - 4.0, out + 4.0] {
        let rear = places[1];
        let sag = Vec3::new((front.x + rear.x) / 2.0, y, (front.z + rear.z) / 2.0 - 30.0);
        let points = [Vec3::new(front.x, y, front.z), sag, Vec3::new(rear.x, y, rear.z)];
        let rope = Spline::through(&points, None, None).map_err(Error::refused)?;
        let end = rope.knots.last().copied().unwrap_or(1.0);
        ropes.push(Segment { curve: Curve::Spline(Arc::new(rope)), start: 0.0, end });
    }
    let rope = wires(&mut stage.shapes, &ropes, 7.0)?;
    let rope = placed(stage, &rope, y)?;
    stage.show(format!("{name}: rope"), Look::Yellow, rope)
}
