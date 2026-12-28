// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two glasses and the tray of the carafe.

use super::{round, upright};
use crate::draw::{arc, at, border, line};
use crate::{Look, Stage};
use echoes_kernel::{
    Axis, Result, Vec3, join, measure,
    sketch::Border,
    solid::{Revolve, revolve_thin},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Of a glass: where the bowl begins, its radius, the angle where the straight rim begins and its length.
const FOOT: f64 = 52.0;
const BOWL: f64 = 24.0;
const LEAN: f64 = 0.3;
const RIM: f64 = 20.0;

/// A turned board with a rounded rim.
pub(super) fn tray() -> Result<Border> {
    Ok(border([
        line(at(0.0, -10.0), at(120.0, -10.0))?,
        line(at(120.0, -10.0), at(126.0, -4.0))?,
        line(at(126.0, -4.0), at(126.0, 5.0))?,
        arc(at(122.5, 5.0), 3.5, 0.0, PI),
        line(at(119.0, 5.0), at(119.0, 0.0))?,
        line(at(119.0, 0.0), at(0.0, 0.0))?,
        line(at(0.0, 0.0), at(0.0, -10.0))?,
    ]))
}

/// A glass at `foot`: a thin-walled bowl on a solid stem.
pub(super) fn glass_at(stage: &mut Stage, foot: Vec3, wall: f64, number: usize) -> Result<()> {
    let end = arc(at(0.0, FOOT + BOWL), BOWL, -FRAC_PI_2, LEAN);
    let from = end.end_point();
    let rim = line(from, from + Vec3::new(-LEAN.sin(), LEAN.cos(), 0.0) * RIM)?;
    let open = border([end, rim]);
    let step = Revolve {
        place: upright(foot),
        borders: std::slice::from_ref(&open),
        axis: Axis { origin: foot, direction: Vec3::Z },
        start: 0.0,
        end: TAU,
        solid: true,
    };
    let bowl = revolve_thin(&mut stage.shapes, &step, [0.0, wall])?;
    let curved = ((BOWL + wall).powi(3) - BOWL.powi(3)) / 3.0 * (LEAN.sin() + 1.0);
    let straight = wall * RIM * ((BOWL + wall / 2.0) * LEAN.cos() - RIM / 2.0 * LEAN.sin());
    let size = measure(&stage.shapes, &bowl)?.volume;
    stage.proof(format!("Volume of bowl {number}"), size, "mm³", TAU * (curved + straight));
    let top = FOOT - wall / 2.0;
    let stem = border([
        line(at(0.0, 0.0), at(23.0, 0.0))?,
        line(at(23.0, 0.0), at(23.0, 1.2))?,
        arc(at(23.0, 21.7), 20.5, -FRAC_PI_2, -PI),
        line(at(2.5, 21.7), at(2.5, top))?,
        line(at(2.5, top), at(0.0, top))?,
        line(at(0.0, top), at(0.0, 0.0))?,
    ]);
    let stem = round(&mut stage.shapes, foot, &stem)?;
    let glass = join(&stage.shapes, &[&stem, &bowl])?;
    stage.show(format!("Glass {number}"), Look::Clear, glass)
}

/// Red wine in the glass at `foot`.
pub(super) fn pour(stage: &mut Stage, foot: Vec3) -> Result<()> {
    stage.step("Pour", "Red wine in the first glass: an arc and two lines turned around its axis.");
    let height = FOOT + BOWL * 0.75;
    let reach = ((FOOT + BOWL - height) / BOWL).acos();
    let drink = border([
        arc(at(0.0, FOOT + BOWL), BOWL, -FRAC_PI_2, reach - FRAC_PI_2),
        line(at(BOWL * reach.sin(), height), at(0.0, height))?,
        line(at(0.0, height), at(0.0, FOOT))?,
    ]);
    let body = round(&mut stage.shapes, foot, &drink)?;
    let deep = height - FOOT;
    stage.proof(
        "Wine in the glass",
        measure(&stage.shapes, &body)?.volume,
        "mm³",
        PI * deep * deep * (BOWL - deep / 3.0),
    );
    stage.show("Wine in the glass", Look::Red, body)
}
