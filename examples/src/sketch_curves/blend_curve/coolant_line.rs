// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Coolant tubes in space from a pump to a heat exchanger and an expansion tank, each one joining curve between two ports.

use crate::draw::{block, line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3,
    curve::{Curve, Segment, Smooth, blend},
    cut, join,
    solid::{PathCorners, Pipe, PipeSection, pipe},
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "coolant_line",
    name: "Coolant tubes from pump to heat exchanger",
    about: "Every port of the pump, the heat exchanger and the tank points its own way. Each tube leaves its port \
            straight and is one joining curve in space to the next port. The two wide tubes go on with the same bend as \
            the straight stubs, which are flat; the thin vent only goes on in the same direction, so it starts to bend \
            at once.",
    look_at: "Turn the model and follow the tubes. Move the heat exchanger sideways and up, and change the pull: each \
              tube takes a new way but stays smooth at its ports.",
    variants: &["same bend at both ends (G2)", "same direction at both ends (G1)"],
    settings: &[
        Setting::factor("pull", "Pull at the ports", 1.1, 0.8, 1.4),
        Setting::length("side", "Sideways offset of the exchanger", 30.0, -10.0, 60.0),
        Setting::length("high", "Height of the exchanger", 60.0, 45.0, 90.0),
    ],
    build,
};

/// Outer diameters of the wide hoses and of the vent, and the wall of the supply tube.
/// Only the supply is made hollow: a second surface along a space curve takes long to work out.
const WIDE: f64 = 12.0;
const THIN: f64 = 6.0;
const WALL: f64 = 1.5;
/// How far a tube runs straight out of a port.
const STUB: f64 = 16.0;

/// A port: the middle of its face, the way it points, and the straight stub.
type Port = (Vec3, Vec3);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (pull, side, high) = (values.number("pull")?, values.number("side")?, values.number("high")?);
    let v = Vec3::new;
    let outlet = (v(0.0, 0.0, 44.0), Vec3::Z);
    let inlet = (v(0.0, -30.0, 0.0), -Vec3::Y);
    let hot = (v(140.0, side, high), -Vec3::X);
    let cold = (v(190.0, side, high - 34.0), -Vec3::Z);
    let vent = (v(235.0, side, high + 34.0), Vec3::Z);
    let tank = (v(70.0, 54.0, 112.0), Vec3::X);

    stage.step("Pump", "A volute with its motor on a base, with a nozzle up and one to the front.");
    pump(stage, outlet, inlet)?;
    stage.step("Heat exchanger", "A drum on two saddles, with one nozzle at the end, one below and one on top.");
    exchanger(stage, side, high, [hot, cold, vent])?;
    stage.step("Expansion tank", "A small tank on a post over the motor.");
    tank_body(stage, tank)?;

    stage.step("Supply tube", "From the pump up and over into the end of the exchanger, with the same bend (G2).");
    tube(stage, "Supply tube", [outlet, hot], WIDE, Smooth::Bend, pull, Look::Copper)?;
    stage.step("Return tube", "From below the exchanger to the front of the pump, with the same bend (G2).");
    tube(stage, "Return tube", [cold, inlet], WIDE, Smooth::Bend, 0.7 * pull, Look::Blue)?;
    stage.step("Vent tube", "A thin tube from the top of the exchanger to the tank, with the same direction (G1).");
    tube(stage, "Vent tube", [vent, tank], THIN, Smooth::Direction, pull, Look::Brass)
}

fn tube(
    stage: &mut Stage,
    name: &str,
    ports: [Port; 2],
    size: f64,
    smooth: Smooth,
    pull: f64,
    look: Look,
) -> Result<()> {
    let [(a, out), (b, back)] = ports;
    let first = line(a, a + out * STUB)?;
    let last = line(b + back * STUB, b)?;
    let curve = blend((&first, true), (&last, false), [smooth; 2], [pull; 2])?;
    let (start, end) = curve.domain();
    let middle = Segment { curve: Curve::Spline(Arc::new(curve.clone())), start, end };
    let bend = |t: f64| {
        let [_, d1, d2] = curve.derivatives(t);
        d1.cross(d2).length() / d1.length().powi(3)
    };
    let heading = |t: f64| curve.derivatives(t)[1].unit().ok_or_else(|| Error::broken("no direction"));
    let turned = (heading(start)? - out).length().max((heading(end)? + back).length());
    stage.proof(format!("{name}: change of direction at the joints"), turned, "", 0.0);
    if smooth == Smooth::Bend {
        stage.proof(format!("{name}: curvature at the joints"), bend(start).max(bend(end)), "", 0.0);
    } else {
        stage.note(format!("{name}: curvature jumps to"), bend(start).max(bend(end)), "");
    }
    let tightest = (0..=400).map(|i| bend(start + (end - start) * f64::from(i) / 400.0)).fold(0.0, f64::max);
    stage.note(format!("{name}: tightest bend radius"), 1.0 / tightest, "mm");

    let path = [first, middle, last];
    let step = Pipe {
        path: &path,
        section: PipeSection::Round,
        size,
        wall: (name == "Supply tube").then_some(WALL),
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let body = pipe(&mut stage.shapes, &step)?;
    stage.note(format!("{name}: length with its stubs"), 2.0 * STUB + length(&curve, start, end), "mm");
    stage.show(name, look, body)?;
    let clamps = [(a + out * 6.0, out), (b + back * 6.0, back)];
    for (number, (at, way)) in clamps.into_iter().enumerate() {
        let band = clamp(stage, at, way, size / 2.0)?;
        stage.show(format!("{name} clamp {}", number + 1), Look::Steel, band)?;
    }
    Ok(())
}

/// The length of the curve by Simpson's rule.
fn length(curve: &echoes_kernel::curve::Spline, from: f64, to: f64) -> f64 {
    let speed = |i: u32| curve.derivatives(from + (to - from) * f64::from(i) / 1000.0)[1].length();
    let inner: f64 = (1..1000).map(|i| speed(i) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
    (speed(0) + speed(1000) + inner) * (to - from) / 3000.0
}

/// A hose clamp: a band around the tube with the lug of its screw.
fn clamp(stage: &mut Stage, at: Vec3, way: Vec3, radius: f64) -> Result<Body> {
    let across = if way.z.abs() < 0.5 { Vec3::Z } else { -Vec3::Y };
    let shapes = &mut stage.shapes;
    let band = rod(shapes, at, at + way * 5.0, radius + 1.4)?;
    let lug = rod(shapes, at + way * 2.5 + across * radius, at + way * 2.5 + across * (radius + 4.5), 2.2)?;
    let whole = join(shapes, &[&band, &lug])?;
    let bore = rod(shapes, at - way, at + way * 6.0, radius + 0.02)?;
    cut(shapes, &whole, &[&bore])
}

/// The flange at a port and the nozzle from `from` to it.
fn nozzle(stage: &mut Stage, from: Vec3, port: Port) -> Result<Body> {
    let (at, way) = port;
    let shapes = &mut stage.shapes;
    let neck = rod(shapes, from, at - way * 3.0, 10.0)?;
    let flange = rod(shapes, at - way * 4.0, at, 13.0)?;
    join(shapes, &[&neck, &flange])
}

fn pump(stage: &mut Stage, outlet: Port, inlet: Port) -> Result<()> {
    let v = Vec3::new;
    let case = rod(&mut stage.shapes, v(0.0, -14.0, 0.0), v(0.0, 14.0, 0.0), 30.0)?;
    let up = nozzle(stage, v(0.0, 0.0, 20.0), outlet)?;
    let front = nozzle(stage, v(0.0, -10.0, 0.0), inlet)?;
    let volute = join(&stage.shapes, &[&case, &up, &front])?;
    stage.show("Pump casing", Look::Green, volute)?;
    let shapes = &mut stage.shapes;
    let mut motor = vec![rod(shapes, v(0.0, 14.0, 0.0), v(0.0, 68.0, 0.0), 20.0)?];
    for i in 0..6 {
        let y = 24.0 + 7.0 * f64::from(i);
        motor.push(rod(shapes, v(0.0, y, 0.0), v(0.0, y + 2.5, 0.0), 24.0)?);
    }
    let motor = join(shapes, &motor.iter().collect::<Vec<_>>())?;
    let foot = block(shapes, v(-22.0, 20.0, -50.0), v(22.0, 60.0, -15.0))?;
    let motor_body = cut(shapes, &foot, &[&motor])?;
    stage.show("Motor", Look::Black, motor)?;
    stage.show("Motor foot", Look::Grey, motor_body)?;
    let plate = block(&mut stage.shapes, v(-40.0, -26.0, -58.0), v(265.0, 75.0, -50.0))?;
    stage.show("Base plate", Look::Grey, plate)
}

fn exchanger(stage: &mut Stage, side: f64, high: f64, ports: [Port; 3]) -> Result<()> {
    let v = Vec3::new;
    let [hot, cold, vent] = ports;
    let drum = rod(&mut stage.shapes, v(158.0, side, high), v(255.0, side, high), 22.0)?;
    let lid = rod(&mut stage.shapes, v(252.0, side, high), v(260.0, side, high), 26.0)?;
    let end = nozzle(stage, v(165.0, side, high), hot)?;
    let below = nozzle(stage, v(190.0, side, high - 10.0), cold)?;
    let top = rod(&mut stage.shapes, v(235.0, side, high + 10.0), vent.0 - vent.1 * 3.0, 6.0)?;
    let collar = rod(&mut stage.shapes, vent.0 - vent.1 * 4.0, vent.0, 8.0)?;
    let drum = join(&stage.shapes, &[&drum, &lid, &end, &below, &top, &collar])?;
    stage.show("Heat exchanger", Look::Aluminium, drum.clone())?;
    let mut legs = vec![];
    for x in [204.0, 238.0] {
        let shapes = &mut stage.shapes;
        let post = block(shapes, v(x, side - 16.0, -50.0), v(x + 9.0, side + 16.0, high - 12.0))?;
        legs.push(cut(shapes, &post, &[&drum])?);
    }
    stage.show("Saddle 1", Look::Grey, legs.remove(0))?;
    stage.show("Saddle 2", Look::Grey, legs.remove(0))
}

fn tank_body(stage: &mut Stage, port: Port) -> Result<()> {
    let v = Vec3::new;
    let shapes = &mut stage.shapes;
    let can = rod(shapes, v(44.0, 54.0, 100.0), v(44.0, 54.0, 138.0), 18.0)?;
    let cap = rod(shapes, v(44.0, 54.0, 137.0), v(44.0, 54.0, 146.0), 8.0)?;
    let tap = rod(shapes, v(55.0, 54.0, port.0.z), port.0 - port.1 * 3.0, 6.0)?;
    let collar = rod(shapes, port.0 - port.1 * 4.0, port.0, 8.0)?;
    let tank = join(shapes, &[&can, &cap, &tap, &collar])?;
    let post = block(shapes, v(36.0, 62.0, -50.0), v(52.0, 70.0, 104.0))?;
    let post = cut(shapes, &post, &[&tank])?;
    stage.show("Expansion tank", Look::White, tank)?;
    stage.show("Tank post", Look::Grey, post)
}
