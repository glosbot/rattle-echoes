// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A spring balance, its case cut open: a tension spring with a hook at each end, pulled out by the load.

use crate::draw::{at, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Result, Shapes, Vec3, join, measure,
    solid::{Revolve, revolve},
    spring::{Hook, Spring, tension},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "balance",
    name: "Spring balance",
    about: "The load hangs on the lower hook of a tension spring whose upper hook hangs on a pin in the case. The \
            heavier the load, the further the turns part, and the pointer moves down the scale by as much. The case \
            is cut open.",
    look_at: "Change the load: the turns open, the lower hook and the pointer move down to the next mark. The loops \
              lie around their pins.",
    variants: &["tension spring with hooks, torsion spring with legs"],
    settings: &[
        Setting::factor("load", "Load in kilograms", 2.0, 0.0, 5.0),
        Setting::count("turns", "Turns of the spring", 7, 5, 9),
    ],
    build,
};

const WIRE: f64 = 0.8;
const COIL: f64 = 6.0;
/// The bend and the straight rise of a hook, and through which angle its loop goes.
const BEND: f64 = 1.5;
const RISE: f64 = 3.0;
const ROUND: f64 = 4.8;
/// The pins through the loops, and how much the air between two turns grows with a kilogram.
const PIN: f64 = 0.7;
const GIVE: f64 = 0.2;
/// Radius of the case inside, and the height of the pin it hangs on.
const CASE: f64 = 8.0;
const TOP: f64 = 30.0;

/// The pitch of the spring with this load.
fn pitch(load: f64) -> f64 {
    super::close_pitch(COIL / 2.0, WIRE + 0.05 + GIVE * load)
}

/// How high the middle of a loop lies above the end of the coil, and how far its wire is from the axis.
fn hook(pitch: f64) -> (f64, f64) {
    let steep = (pitch / (PI * COIL)).atan();
    (BEND * steep.cos() + RISE, (COIL / 2.0).hypot(BEND * (1.0 - steep.sin())))
}

/// Where the pin of the yoke and the foot of the yoke stand with this load.
fn stand(load: f64, turns: f64) -> (f64, f64) {
    let rise = pitch(load);
    let (reach, round) = hook(rise);
    let low = TOP - 2.0 * (round - WIRE / 2.0 - PIN - 0.05 + reach) - rise * turns;
    (low, low - hook(pitch(0.0)).1 - 2.5)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let load = values.number("load")?;
    let turns = f64::from(values.count("turns")?);
    let rise = pitch(load);
    let (reach, round) = hook(rise);
    // The upper pin stays where it is; the coil hangs below it.
    let seat = round - WIRE / 2.0 - PIN - 0.05;
    let top_end = TOP - seat - reach;
    let bottom_end = top_end - rise * turns;

    stage.step("Spring", format!("{turns} turns of {WIRE} mm wire with a loop at each end, under {load} kg."));
    let axis = Frame { origin: Vec3::Z * bottom_end, ..Frame::WORLD };
    let spring = Spring { axis, wire: WIRE, diameter: COIL, left: false };
    let loops = Hook::Centre { bend: BEND, rise: RISE, angle: ROUND };
    let body = tension(&mut stage.shapes, &spring, turns, 0.05 + GIVE * load, [loops; 2])?;
    let found = measure(&stage.shapes, &body)?.volume;
    // The length of the middle of the wire: the coil, and at each end a bend, a straight piece and the loop.
    let steep = (rise / (PI * COIL)).atan();
    let each = BEND * (FRAC_PI_2 - steep) + RISE + round * ROUND;
    let length = turns * (PI * COIL).hypot(rise) + 2.0 * each;
    stage.proof("Volume of the wire", found, "mm³", PI * WIRE * WIRE / 4.0 * length);
    stage.note("Stretched by the load", turns * (rise - pitch(0.0)), "mm");
    stage.show("Spring", Look::Red, body)?;

    stage.step("Pins and yoke", "A pin through each loop: the upper one in the case, the lower one in a sliding yoke.");
    let lean = (BEND * (1.0 - steep.sin())).atan2(COIL / 2.0);
    let (low, foot) = stand(load, turns);
    pins(stage, lean, TOP, low, foot)?;

    stage.step("Case", "A tube cut in half, closed by a cap with a ring above and a guide below.");
    // The case is just long enough for the yoke with the greatest load.
    let bottom = stand(5.0, turns).1 - 5.0;
    case(stage, bottom)?;

    stage.step("Hook and pointer", "Below, a rod with a hook for the load; at the side, a pointer and marks every kg.");
    // The yoke ends below the loop; the rod goes on down through the guide.
    let end = foot - (stand(0.0, turns).1 - bottom + 2.0);
    let shapes = &mut stage.shapes;
    let rod_down = rod(shapes, Vec3::Z * end, Vec3::Z * (foot + 1.0), 1.0)?;
    let front = |y: f64| Frame { origin: Vec3::Y * y, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let crook = polygon(&[
        at(-1.0, end + 1.0),
        at(-1.0, end - 7.0),
        at(3.0, end - 11.0),
        at(7.0, end - 7.0),
        at(7.0, end - 3.0),
        at(5.4, end - 3.0),
        at(5.4, end - 6.5),
        at(3.0, end - 9.0),
        at(1.0, end - 6.5),
        at(1.0, end + 1.0),
    ])?;
    let crook = raise(shapes, &front(1.0), &[crook], 2.0)?;
    stage.show("Load hook", Look::Black, join(&stage.shapes, &[&rod_down, &crook])?)?;
    pointer(stage, foot)?;
    if load > 0.0 {
        weight(stage, end - 9.0, load)?;
    }
    marks(stage, turns)
}

/// A round weight on a short wire in the hook, larger for a heavier load.
fn weight(stage: &mut Stage, from: f64, load: f64) -> Result<()> {
    let at = |z: f64| Vec3::new(3.0, 0.0, z);
    let wire = rod(&mut stage.shapes, at(from - 6.0), at(from), 0.6)?;
    let lump = rod(&mut stage.shapes, at(from - 13.0), at(from - 5.5), 3.5 + load)?;
    stage.show("Weight", Look::Brass, join(&stage.shapes, &[&wire, &lump])?)
}

/// A block along the axes from one corner to the other.
fn plate(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Result<Body> {
    crate::draw::block(shapes, Vec3::new(low[0], low[1], low[2]), Vec3::new(high[0], high[1], high[2]))
}

fn pins(stage: &mut Stage, lean: f64, high: f64, low: f64, foot: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    // Each pin stands across the plane of its loop, from a little in front of it to the back.
    let pin = |shapes: &mut Shapes, z: f64, side: f64| {
        let way = Vec3::new(side * lean.sin(), lean.cos(), 0.0);
        rod(shapes, Vec3::Z * z - way * 2.0, Vec3::Z * z + way * 6.0, PIN)
    };
    let upper = pin(shapes, high, -1.0)?;
    let lower = pin(shapes, low, 1.0)?;
    let lug = plate(shapes, [-4.0, 4.9, high - 1.5], [1.0, 6.4, TOP + 9.0])?;
    let upper = join(shapes, &[&upper, &lug])?;
    stage.show("Upper pin", Look::Steel, upper)?;
    let shapes = &mut stage.shapes;
    let side = plate(shapes, [0.5, 4.9, foot - 1.0], [4.5, 6.4, low + 1.5])?;
    let under = plate(shapes, [-1.5, -1.5, foot - 1.0], [4.5, 6.4, foot + 1.0])?;
    let yoke = join(shapes, &[&lower, &side, &under])?;
    stage.show("Sliding yoke", Look::Brass, yoke)
}

fn case(stage: &mut Stage, bottom: f64) -> Result<()> {
    let turned = |shapes: &mut Shapes, outline: &[(f64, f64)], to: f64| {
        let corners: Vec<Vec3> = outline.iter().map(|(r, z)| at(*r, *z)).collect();
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
        let borders = [polygon(&corners)?];
        revolve(shapes, &Revolve { place, borders: &borders, axis, start: 0.0, end: to, solid: true })
    };
    let tube = [(CASE, bottom), (CASE + 1.5, bottom), (CASE + 1.5, TOP + 9.0), (CASE, TOP + 9.0)];
    let tube = turned(&mut stage.shapes, &tube, PI)?;
    stage.show("Case", Look::Blue, tube)?;
    let cap = [(0.0, TOP + 9.0), (CASE + 1.5, TOP + 9.0), (CASE + 1.5, TOP + 12.0), (0.0, TOP + 12.0)];
    let cap = turned(&mut stage.shapes, &cap, TAU)?;
    let front = Frame { origin: Vec3::new(0.0, 1.2, TOP + 18.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let ring = [crate::draw::circle(Vec3::ZERO, 6.5), crate::draw::round_hole(Vec3::ZERO, 4.0)];
    let ring = raise(&mut stage.shapes, &front, &ring, 2.4)?;
    stage.show("Cap and ring", Look::Black, join(&stage.shapes, &[&cap, &ring])?)?;
    let guide = [(1.2, bottom), (CASE, bottom), (CASE, bottom + 3.0), (1.2, bottom + 3.0)];
    let guide = turned(&mut stage.shapes, &guide, PI)?;
    stage.show("Guide", Look::Black, guide)
}

/// A thin tongue from the foot of the yoke to the front of the case.
fn pointer(stage: &mut Stage, z: f64) -> Result<()> {
    let arm = plate(&mut stage.shapes, [4.4, -1.4, z - 0.4], [5.6, 6.0, z + 0.4])?;
    let tongue = plate(&mut stage.shapes, [4.4, -1.4, z - 0.4], [8.6, -0.4, z + 0.4])?;
    stage.show("Pointer", Look::Yellow, join(&stage.shapes, &[&arm, &tongue])?)
}

/// A mark on the cut edge of the case where the pointer stands with 0 to 5 kg.
fn marks(stage: &mut Stage, turns: f64) -> Result<()> {
    let mut all = Vec::new();
    for kilogram in 0..=5 {
        let z = stand(f64::from(kilogram), turns).1;
        let long = if kilogram == 0 || kilogram == 5 { 3.0 } else { 0.0 };
        all.push(plate(&mut stage.shapes, [CASE + 0.1, -0.5, z - 0.25], [CASE + 1.4 + long, -0.01, z + 0.25])?);
    }
    stage.show("Marks", Look::White, together(&all)?)
}
