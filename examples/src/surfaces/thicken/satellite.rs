// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The satellite that carries the folding wing: only surroundings, but for its dish, which is thickened too.

use super::folded_wing::Fold;
use crate::draw::{arc, at, border, dots, polygon, raise, rod, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Axis, Frame, Matrix, Result, Vec3, moved,
    solid::{End, Revolve, cone, revolve},
    surface::thicken,
};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Body, yoke and dish, on the side of the wing where it begins.
pub(super) fn build(stage: &mut Stage, wing: &Fold, side: &str, wall: f64) -> Result<()> {
    let rows = wing.grid[0].len() - 1;
    let steep = (1.0 - wing.slope * wing.slope).sqrt() / wing.slope;
    stage.step("Satellite", "An eight-sided body with nozzle, camera and antennas. A yoke holds the wing.");
    // The creases of the rim lie at height 0. `mid` is the middle of the wing, but not farther from where it is at 45°.
    let wide = wing.grid[0][1].y;
    let mid = wing.grid[0][rows / 2].y;
    let bar = -12.0;
    let turned = Frame { origin: Vec3::new(-92.0, mid, 0.0), x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let corner = |k: u32| {
        let angle = TAU * (f64::from(k) + 0.5) / 8.0;
        at(27.0 * angle.cos(), 27.0 * angle.sin())
    };
    let outline = polygon(&(0..8).map(corner).collect::<Vec<_>>())?;
    let hull = raise(&mut stage.shapes, &turned, &[outline], 48.0)?;
    stage.show("Satellite body", Look::Brass, hull)?;
    let nozzle = cone(
        &mut stage.shapes,
        End { centre: Vec3::new(-92.0, mid, 0.0), radius: 7.0 },
        End { centre: Vec3::new(-108.0, mid, 0.0), radius: 14.0 },
    )?;
    stage.show("Nozzle", Look::Black, nozzle)?;
    let ends = [wide, (rows - 1) as f64 * wide];
    let yoke = rod(&mut stage.shapes, Vec3::new(bar, ends[0] - 4.0, 0.0), Vec3::new(bar, ends[1] + 4.0, 0.0), 2.4)?;
    stage.show("Yoke", Look::Aluminium, yoke)?;
    let mut arms = vec![rod(&mut stage.shapes, Vec3::new(-44.0, mid, 0.0), Vec3::new(bar - 2.4, mid, 0.0), 3.0)?];
    // The thin rim stands square to the first panel and leans out. Each pin ends where it touches it.
    let top = match side {
        "to the front" => wall,
        "to the back" => 0.0,
        _ => wall / 2.0,
    };
    let lean = (top * wing.slope).min(1.2) * steep;
    for j in 1..rows {
        let to = wing.grid[0][j];
        let tip = Vec3::new(to.x - lean, to.y, 0.0);
        arms.push(rod(&mut stage.shapes, Vec3::new(bar + 2.4, to.y, 0.0), tip, 1.2)?);
    }
    stage.show("Arm and pins", Look::Steel, together(&arms)?)?;
    let eye = Vec3::new(-68.0, mid - 25.0, 0.0);
    let lens = rod(&mut stage.shapes, eye, eye - Vec3::Y * 10.0, 8.0)?;
    stage.show("Camera", Look::Black, lens)?;
    let foot = Vec3::new(-68.0, mid, 25.0);
    let mast = rod(&mut stage.shapes, foot - Vec3::Z * 0.1, foot + Vec3::Z * 12.0, 2.0)?;
    let tips = [Vec3::new(-84.0, mid + 16.0, 52.0), Vec3::new(-52.0, mid + 16.0, 58.0)];
    let mut whips = vec![mast];
    for tip in tips {
        whips.push(rod(&mut stage.shapes, Vec3::new(tip.x, mid + 14.0, 18.0), tip, 0.7)?);
    }
    stage.show("Mast and whip antennas", Look::Steel, together(&whips)?)?;
    let balls = dots(&mut stage.shapes, &tips, 4.0)?;
    stage.show("Ends of the antennas", Look::Red, balls)?;

    stage.step("Dish", "One face of a ball, turned from an arc, and thickened as well: 0.6 mm to each side.");
    let (radius, open) = (28.0, 0.75);
    let profile = [border([arc(at(0.0, radius), radius, -FRAC_PI_2, open - FRAC_PI_2)])];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let turn = Revolve { place, borders: &profile, axis, start: 0.0, end: TAU, solid: false };
    let cap = revolve(&mut stage.shapes, &turn)?;
    let dish = thicken(&mut stage.shapes, &cap, 0.6, true)?;
    let seat = Matrix { origin: foot + Vec3::Z * 12.6, ..Matrix::IDENTITY };
    let dish = moved(&mut stage.shapes, &dish, &seat)?;
    stage.show("Dish", Look::White, dish)?;
    let feed = rod(&mut stage.shapes, foot + Vec3::Z * 13.2, foot + Vec3::Z * 26.0, 0.9)?;
    stage.show("Feed of the dish", Look::Black, feed)
}
