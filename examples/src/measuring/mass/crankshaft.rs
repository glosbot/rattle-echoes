// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A crankshaft with counterweights: where its centre of mass lies and about which axis it would spin without shaking.

use crate::draw::{arc, arrow, at, block, border, dots, line, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Result, Shapes, Vec3, join, measure, measures::inertia};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "crankshaft",
    name: "Balanced crankshaft",
    about: "A crankshaft with two cranks runs without shaking when its centre of mass lies on the shaft and one of its \
            main axes is the shaft itself. The operation finds both. The arrows are the three main axes at the centre of \
            mass, and the thin black line is the shaft. The crankshaft behind has no counterweights: its long arrow \
            leans away from the black line.",
    look_at: "Compare the long arrow with the black line at both ends, in front and behind. Make the counterweights \
              small or too large and the front arrow tips away too. Put both crankpins on the same side to move the \
              centre of mass off the shaft.",
    variants: &["volume, area, centre of flat and round bodies", "moments and main axes of inertia"],
    settings: &[
        Setting::factor("weight", "Counterweights, in parts of what balances", 1.0, 0.0, 1.4),
        Setting::choice("second", "Second crankpin", &["on the other side", "on the same side"]),
        Setting::length("throw", "Crankpins, from the shaft", 34.0, 26.0, 42.0),
    ],
    build,
};

/// Radii of the shaft journals and of the crankpins, the round end of a web beside the pin, the length of a pin and the
/// thickness of a web.
const JOURNAL: f64 = 16.0;
const PIN: f64 = 14.0;
const EYE: f64 = 20.0;
const LONG: f64 = 30.0;
const WEB: f64 = 12.0;
/// Where the middle of each crank lies along the shaft, where the shaft ends, and the height of its axis.
const CRANK: f64 = 50.0;
const END: f64 = 126.0;
const HIGH: f64 = 92.0;
/// How far behind the second crankshaft stands.
const BEHIND: f64 = 215.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (share, out) = (values.number("weight")?, values.number("throw")?);
    let sides = [1.0, if values.number("second")? == 0.0 { -1.0 } else { 1.0 }];
    // The radius of counterweight at which the webs make up for the pins: found by halving.
    let need = -PI * PIN * PIN * LONG * out / (2.0 * WEB);
    let (mut low, mut high) = (EYE, 120.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if web_moment(middle, out) > need { low = middle } else { high = middle }
    }
    let radius = EYE + share * (low - EYE);
    stage.note("Radius of the counterweights", radius, "mm");

    stage.step("Crankshaft", "Three journals on the shaft, two crankpins, and four flat webs with half round weights.");
    let front = crank(stage, "", Look::Brass, radius, out, sides, 0.0)?;
    stage.step("Without weights", "The same shaft behind, with webs that end as narrow as they are beside the pin.");
    let back = crank(stage, "No weights: ", Look::Grey, EYE, out, sides, BEHIND)?;

    stage.step(
        "Measure",
        "Volume, centre of mass and the main axes of inertia, beside the sum over journals, pins and webs.",
    );
    let found = measure(&stage.shapes, &front)?;
    let journals = PI * JOURNAL * JOURNAL * (2.0 * (END - CRANK - LONG / 2.0 - WEB) + 2.0 * (CRANK - LONG / 2.0 - WEB));
    let pins = PI * PIN * PIN * LONG;
    let volume = journals + 2.0 * pins + 4.0 * WEB * web_area(radius, out);
    stage.proof("Volume", found.volume, "mm³", volume);
    // Each crank adds its pin and its two webs, to the side on which it stands.
    let lever = pins * out + 2.0 * WEB * web_moment(radius, out);
    let height = (sides[0] + sides[1]) * lever / volume;
    stage.proof("Centre of mass, above the shaft", found.centre.z - HIGH, "mm", height);
    stage.note("Mass in steel, kg", found.volume * 7.85e-6, "");
    for (name, body, weights) in [("In front", &front, radius), ("Behind", &back, EYE)] {
        let spin = inertia(body)?;
        let lever = pins * out + 2.0 * WEB * web_moment(weights, out);
        // Minus the sum of volume times x times height over the two cranks. The kernel works from fine triangles.
        let product = CRANK * (sides[0] - sides[1]) * lever;
        if (spin.zx - product).abs() > 2e-4 * spin.xx {
            return Err(Error::broken(format!("product of inertia {} is not {product}", spin.zx)));
        }
        let [(_, first), (_, second), (_, third)] = spin.main_axes();
        let first = if first.x < 0.0 { -first } else { first };
        stage.note(format!("{name}: lean of the first main axis"), first.z.atan2(first.x).to_degrees(), "deg");
        let centre = measure(&stage.shapes, body)?.centre;
        axes(stage, name, centre, [first, second, third])?;
    }

    stage.step("Bearings", "Each shaft rests in two bearing blocks on a plate. A thin black line marks its axis.");
    for (name, place) in [("", 0.0), ("No weights: ", BEHIND)] {
        stand(stage, name, place)?;
    }
    Ok(())
}

/// The area of a web: a half circle for the weight, a straight part up to the pin, a half circle around the pin.
fn web_area(weight: f64, out: f64) -> f64 {
    PI * (weight * weight + EYE * EYE) / 2.0 + (weight + EYE) * out
}

/// That area times the mean distance from the shaft towards the pin.
fn web_moment(weight: f64, out: f64) -> f64 {
    let half_discs = -2.0 * weight.powi(3) / 3.0 + PI * EYE * EYE * out / 2.0 + 2.0 * EYE.powi(3) / 3.0;
    half_discs + out * out * (weight + 2.0 * EYE) / 3.0
}

/// One crankshaft, shown as shaft and webs, and given back as one body.
fn crank(stage: &mut Stage, name: &str, look: Look, weight: f64, out: f64, sides: [f64; 2], back: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let on = |x: f64, z: f64| Vec3::new(x, back, HIGH + z);
    let inner = CRANK - LONG / 2.0 - WEB;
    let outer = CRANK + LONG / 2.0 + WEB;
    let mut shaft = vec![
        rod(shapes, on(-END, 0.0), on(-outer, 0.0), JOURNAL)?,
        rod(shapes, on(-inner, 0.0), on(inner, 0.0), JOURNAL)?,
        rod(shapes, on(outer, 0.0), on(END, 0.0), JOURNAL)?,
    ];
    let mut webs = Vec::new();
    for (side, x) in sides.into_iter().zip([-CRANK, CRANK]) {
        shaft.push(rod(shapes, on(x - LONG / 2.0, side * out), on(x + LONG / 2.0, side * out), PIN)?);
        for start in [x - LONG / 2.0 - WEB, x + LONG / 2.0] {
            webs.push(web(shapes, on(start, 0.0), weight, out, side)?);
        }
    }
    let all: Vec<&Body> = shaft.iter().chain(&webs).collect();
    let whole = join(shapes, &all)?;
    let shaft = together(&shaft)?;
    let webs = together(&webs)?;
    stage.show(format!("{name}Shaft and pins"), Look::Steel, shaft)?;
    stage.show(format!("{name}Webs"), look, webs)?;
    Ok(whole)
}

/// A web from this point of the shaft, pushed along it, with the pin upwards or downwards.
fn web(shapes: &mut Shapes, start: Vec3, weight: f64, out: f64, side: f64) -> Result<Body> {
    let place = Frame::new(start, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("no plane"))?;
    let turn = if side > 0.0 { 0.0 } else { PI };
    let spot = |x: f64, y: f64| at(x * side, y * side);
    let outline = border([
        arc(Vec3::ZERO, weight, turn + PI, turn + 2.0 * PI),
        line(spot(weight, 0.0), spot(EYE, out))?,
        arc(spot(0.0, out), EYE, turn, turn + PI),
        line(spot(-EYE, out), spot(-weight, 0.0))?,
    ]);
    raise(shapes, &place, &[outline], WEB)
}

/// Arrows along the three main axes and a ball at the centre of mass.
fn axes(stage: &mut Stage, name: &str, centre: Vec3, [first, second, third]: [Vec3; 3]) -> Result<()> {
    let shapes = &mut stage.shapes;
    let ball = dots(shapes, &[centre], 40.0)?;
    let along = [
        arrow(shapes, centre + first * 20.5, centre + first * 172.0, 5.0)?,
        arrow(shapes, centre - first * 20.5, centre - first * 172.0, 5.0)?,
    ];
    let upward = |axis: Vec3| if axis.z - axis.y < 0.0 { -axis } else { axis };
    let across =
        [second, third].map(|axis| arrow(shapes, centre + upward(axis) * 20.5, centre + upward(axis) * 82.0, 3.5));
    let across = across.into_iter().collect::<Result<Vec<_>>>()?;
    let long = together(&along)?;
    let short = together(&across)?;
    stage.mark(format!("{name}: centre of mass"), ball)?;
    stage.mark(format!("{name}: first main axis"), long)?;
    stage.mark(format!("{name}: other main axes"), short)
}

fn stand(stage: &mut Stage, name: &str, back: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let mut parts = vec![block(shapes, Vec3::new(-138.0, back - 46.0, 0.0), Vec3::new(138.0, back + 46.0, 8.0))?];
    for x in [-117.0, 103.0] {
        let place = Frame::new(Vec3::new(x, back, 0.0), Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("no plane"))?;
        let top = at(0.0, HIGH);
        let outline = border([
            line(at(-34.0, 8.0), at(34.0, 8.0))?,
            line(at(34.0, 8.0), at(26.0, HIGH))?,
            arc(top, 26.0, 0.0, PI),
            line(at(-26.0, HIGH), at(-34.0, 8.0))?,
        ]);
        parts.push(raise(shapes, &place, &[outline, round_hole(top, JOURNAL + 0.1)], 14.0)?);
    }
    let frame = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let axis = [
        rod(shapes, Vec3::new(-178.0, back, HIGH), Vec3::new(-END - 0.2, back, HIGH), 1.3)?,
        rod(shapes, Vec3::new(END + 0.2, back, HIGH), Vec3::new(178.0, back, HIGH), 1.3)?,
    ];
    let axis = together(&axis)?;
    stage.show(format!("{name}Bearings"), Look::Black, frame)?;
    stage.show(format!("{name}Line of the shaft"), Look::Black, axis)
}
