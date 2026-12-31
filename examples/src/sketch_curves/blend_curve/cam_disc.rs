// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A disc cam whose flanks are joining curves between a base arc and a nose arc, with combs that show how it bends.

use super::comb::{bend, comb};
use crate::draw::{arc, at, block, border, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Smooth, blend},
    cut, join, measure, moved, turn,
};
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "cam_disc",
    name: "Disc cam with smooth flanks",
    about: "A cam whose two flanks are curves that join the base arc to the nose arc. With the same direction only, the \
            bend of the outline jumps where a flank meets an arc and the roller gets a knock. With the same bend the \
            curvature runs on without a break. Beside the cam both outlines carry a comb of teeth: each tooth is as long \
            as the outline bends at its foot.",
    look_at: "Look at the two combs on the right: the left one, G2, ends every piece as high as the next begins; the \
              right one, G1, has steps at the four joints. Change the pull and the nose.",
    variants: &["same direction at both ends (G1)", "same bend at both ends (G2)"],
    settings: &[
        Setting::choice(
            "join",
            "Flanks of the cam",
            &["same bend at both ends (G2)", "same direction at both ends (G1)"],
        ),
        Setting::factor("pull", "Pull of the flanks", 1.1, 0.9, 1.4),
        Setting::length("nose", "Radius of the nose", 8.0, 6.0, 11.0),
        Setting::length("lift", "Lift of the follower", 14.0, 9.0, 16.0),
        Setting::angle("turn", "Turn of the cam", 40.0, 0.0, 360.0),
    ],
    build,
};

pub(super) const BASE: f64 = 22.0;
const ROLLER: f64 = 7.0;
const THICK: f64 = 10.0;
/// Half the angle that the nose side takes from the base circle, and half the angle of the nose arc.
const EVENT: f64 = 70.0;
const TIP: f64 = 30.0;
/// The outline: base arc, one flank, nose arc, the other flank, counter-clockwise.
fn outline(nose: f64, lift: f64, pull: f64, smooth: Smooth) -> Result<[Segment; 4]> {
    let (event, tip) = (EVENT.to_radians(), TIP.to_radians());
    let base = arc(Vec3::ZERO, BASE, FRAC_PI_2 + event, 5.0 * FRAC_PI_2 - event);
    let top = arc(at(0.0, BASE + lift - nose), nose, FRAC_PI_2 - tip, FRAC_PI_2 + tip);
    let join = |from: &Segment, to: &Segment| -> Result<Segment> {
        let curve = blend((from, true), (to, false), [smooth; 2], [pull; 2])?;
        let (start, end) = curve.domain();
        Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
    };
    let (up, down) = (join(&base, &top)?, join(&top, &base)?);
    Ok([base, up, top, down])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let smooth = if values.count("join")? == 0 { Smooth::Bend } else { Smooth::Direction };
    let (pull, nose, lift) = (values.number("pull")?, values.number("nose")?, values.number("lift")?);
    let angle = values.angle("turn")?;

    stage.step("Two arcs", "The base circle and the nose, as arcs that do not yet meet.");
    let pieces = outline(nose, lift, pull, smooth)?;

    stage.step("Flanks", "Each flank is one joining curve from the end of an arc to the start of the next.");
    for (joint, (arc_at, flank, at_end, radius)) in
        [(&pieces[0], &pieces[1], false, BASE), (&pieces[2], &pieces[1], true, nose)].into_iter().enumerate()
    {
        let (arc_t, flank_t) = if at_end { (arc_at.start, flank.end) } else { (arc_at.end, flank.start) };
        let direction = |piece: &Segment, t: f64| piece.curve.tangent(t).ok_or_else(|| Error::broken("no direction"));
        let gap = (direction(arc_at, arc_t)? - direction(flank, flank_t)?).length();
        let name = if joint == 0 { "base" } else { "nose" };
        stage.proof(format!("Change of direction at the {name}"), gap, "", 0.0);
        let own = bend(flank, flank_t);
        if smooth == Smooth::Bend {
            stage.proof(format!("Curvature of the flank at the {name}"), own, "", 1.0 / radius);
        } else {
            stage.note(format!("Jump of the curvature at the {name}"), 1.0 / radius - own, "");
        }
    }

    stage.step("Cam", "The area inside the four curves, 10 mm thick, with a bore and a keyway.");
    let face = Frame { origin: Vec3::Y * THICK, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let plate = raise(&mut stage.shapes, &face, &[border(pieces.clone())], THICK)?;
    stage.note("Volume of the cam without its bore", measure(&stage.shapes, &plate)?.volume, "mm³");
    let along = |from: f64, to: f64| (Vec3::Y * from, Vec3::Y * to);
    let (a, b) = along(-1.0, 12.0);
    let bore = rod(&mut stage.shapes, a, b, 8.0)?;
    let groove = block(&mut stage.shapes, Vec3::new(-2.5, -1.0, 5.0), Vec3::new(2.5, 12.0, 10.5))?;
    let plate = cut(&stage.shapes, &plate, &[&bore, &groove])?;
    let spin = turn(&Axis { origin: Vec3::ZERO, direction: -Vec3::Y }, angle)?;
    let plate = moved(&mut stage.shapes, &plate, &spin)?;
    stage.show("Cam", Look::Brass, plate)?;
    let (a, b) = along(-4.0, 20.0);
    let axle = rod(&mut stage.shapes, a, b, 7.98)?;
    let slot = block(&mut stage.shapes, Vec3::new(-2.5, -6.0, 6.0), Vec3::new(2.5, 30.0, 12.0))?;
    let axle = cut(&stage.shapes, &axle, &[&slot])?;
    let key = block(&mut stage.shapes, Vec3::new(-2.48, -2.0, 5.9), Vec3::new(2.48, 11.0, 10.4))?;
    let (axle, key) = (moved(&mut stage.shapes, &axle, &spin)?, moved(&mut stage.shapes, &key, &spin)?);
    stage.show("Shaft", Look::Steel, axle)?;
    stage.show("Key", Look::Copper, key)?;

    follower(stage, height(&pieces, angle)?)?;

    stage.step("Curvature combs", "Both kinds of flank side by side. A tooth is as long as the curvature at its foot.");
    for (kind, name, x) in [(Smooth::Bend, "G2", 80.0), (Smooth::Direction, "G1", 175.0)] {
        comb(stage, &outline(nose, lift, pull, kind)?, name, at(x, 0.0))?;
    }
    Ok(())
}

/// How high above the shaft the roller rests on the turned cam: where its centre is one roller radius from the outline.
fn height(pieces: &[Segment; 4], angle: f64) -> Result<f64> {
    let way = at((FRAC_PI_2 - angle).cos(), (FRAC_PI_2 - angle).sin());
    let near = |h: f64| {
        let p = way * h;
        let each = pieces.iter().map(|piece| (piece.curve.point(piece.nearest(p)) - p).length());
        each.fold(f64::MAX, f64::min)
    };
    let (mut low, mut high) = (BASE, BASE + 40.0);
    if near(high) < ROLLER {
        return Err(Error::refused("the roller finds no place on the cam"));
    }
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if near(middle) < ROLLER { low = middle } else { high = middle }
    }
    Ok((low + high) / 2.0)
}

/// The roller in its fork on a rod, with a guide.
fn follower(stage: &mut Stage, height: f64) -> Result<()> {
    stage.step("Follower", "A roller in a fork on a rod, resting on the cam.");
    let y = |from: f64, z: f64| Vec3::new(0.0, from, z);
    let roller = rod(&mut stage.shapes, y(0.0, height), y(THICK, height), ROLLER)?;
    let bore = rod(&mut stage.shapes, y(-6.0, height), y(16.0, height), 3.0)?;
    let roller = cut(&stage.shapes, &roller, &[&bore])?;
    stage.show("Roller", Look::Black, roller)?;
    let pin = rod(&mut stage.shapes, y(-4.0, height), y(14.0, height), 2.98)?;
    stage.show("Pin", Look::Copper, pin)?;
    let front = block(&mut stage.shapes, Vec3::new(-4.0, -3.0, height - 4.0), Vec3::new(4.0, -0.2, height + 13.0))?;
    let rear = block(&mut stage.shapes, Vec3::new(-4.0, 10.2, height - 4.0), Vec3::new(4.0, 13.0, height + 13.0))?;
    let bridge = block(&mut stage.shapes, Vec3::new(-4.0, -3.0, height + 9.0), Vec3::new(4.0, 13.0, height + 14.0))?;
    let shaft = rod(&mut stage.shapes, y(5.0, height + 12.0), y(5.0, height + 50.0), 4.0)?;
    let fork = join(&stage.shapes, &[&front, &rear, &bridge, &shaft])?;
    let fork = cut(&stage.shapes, &fork, &[&bore])?;
    stage.show("Fork and rod", Look::Aluminium, fork)?;
    let guide = block(&mut stage.shapes, Vec3::new(-12.0, -3.0, 76.0), Vec3::new(12.0, 13.0, 88.0))?;
    let hole = rod(&mut stage.shapes, Vec3::new(0.0, 5.0, 70.0), Vec3::new(0.0, 5.0, 95.0), 4.05)?;
    let guide = cut(&stage.shapes, &guide, &[&hole])?;
    stage.show("Guide", Look::Blue, guide)
}
