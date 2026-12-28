// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The nose of the car of `bonnet`: a front panel up to the inner skin, a grille, two lamps and a bumper.

use crate::draw::{at, block, border, line, raise, rod, rounded_rectangle, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Axis, Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    solid::{sphere, torus},
    surface::SplineSurface,
};
use std::sync::Arc;

/// Half the width of the car between the outer faces of its side plates.
pub(super) const HALF: f64 = 52.0;

/// The u at which the line across the surface at v passes this x. The line runs from low x to high x.
pub(super) fn across(surface: &SplineSurface, x: f64, v: f64) -> f64 {
    let (mut low, mut high) = surface.domain_u();
    for _ in 0..50 {
        let middle = (low + high) / 2.0;
        if surface.point(middle, v).x < x { low = middle } else { high = middle }
    }
    low
}

pub(super) fn build(stage: &mut Stage, inner: &SplineSurface) -> Result<()> {
    stage.step(
        "Nose",
        "A panel closes the front up to the inner skin. In it a grille of seven bars, beside it two lamps.",
    );
    let end = inner.domain_v().1;
    let edge = |x: f64| inner.point(across(inner, x, end), end);
    let side = HALF - 3.0;
    let top: Vec<Vec3> = (0..=16).map(|i| edge(side - side * f64::from(i) / 8.0)).map(|p| at(p.x, p.z - 0.2)).collect();
    let y = edge(0.0).y;
    let (right, left) = (top[0], top[16]);
    let curve = Spline::through(&top, None, None).map_err(Error::refused)?;
    let (from, to) = curve.domain();
    let outline = border([
        line(at(-side, -2.0), at(side, -2.0))?,
        line(at(side, -2.0), right)?,
        Segment { curve: Curve::Spline(Arc::new(curve)), start: from, end: to },
        line(left, at(-side, -2.0))?,
    ]);
    // Drawn upright: x to the side, y up, and it grows towards the front of the car
    let upright = |y: f64| Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    // Lamps and grille stay below the lowest place of the edge that they reach
    let low = edge(36.0).z.min(edge(-36.0).z);
    let (bottom, height) = (9.0, low - 5.0);
    let window = rounded_rectangle(at(-23.0, bottom), at(23.0, height), 5.0)?;
    let knife = raise(&mut stage.shapes, &upright(y + 8.0), std::slice::from_ref(&window), 16.0)?;
    let panel = raise(&mut stage.shapes, &upright(y + 3.0), &[outline], 3.0)?;
    let panel = cut(&stage.shapes, &panel, &[&knife])?;
    stage.show("Front panel", Look::Blue, panel)?;
    let ring = rounded_rectangle(at(-26.0, bottom - 3.0), at(26.0, height + 3.0), 8.0)?;
    let ring = raise(&mut stage.shapes, &upright(y - 0.2), &[ring], 1.5)?;
    let ring = cut(&stage.shapes, &ring, &[&knife])?;
    stage.show("Grille frame", Look::Aluminium, ring)?;
    let mut bars = Vec::new();
    for number in 0..7 {
        let x = -18.0 + 6.0 * f64::from(number);
        bars.push(rod(
            &mut stage.shapes,
            Vec3::new(x, y + 1.0, bottom - 0.5),
            Vec3::new(x, y + 1.0, height + 0.5),
            1.2,
        )?);
    }
    stage.show("Grille bars", Look::Aluminium, together(&bars)?)?;
    let back =
        block(&mut stage.shapes, Vec3::new(-28.0, y + 3.2, bottom - 4.0), Vec3::new(28.0, y + 5.0, height + 3.0))?;
    stage.show("Behind the grille", Look::Black, back)?;

    let (mut glasses, mut rims) = (Vec::new(), Vec::new());
    for x in [-36.5, 36.5] {
        let centre = Vec3::new(x, y - 3.0, low - 10.0);
        glasses.push(rod(&mut stage.shapes, centre + Vec3::Y * 2.8, centre, 6.5)?);
        rims.push(torus(&mut stage.shapes, &Axis { origin: centre, direction: -Vec3::Y }, 7.0, 1.4)?);
    }
    stage.show("Lamp glasses", Look::Yellow, together(&glasses)?)?;
    stage.show("Lamp rings", Look::Aluminium, together(&rims)?)?;

    let bar = |x: f64| Vec3::new(x, y - 9.0, 2.0);
    let bumper = rod(&mut stage.shapes, bar(-58.0), bar(58.0), 4.0)?;
    stage.show("Bumper", Look::Aluminium, bumper)?;
    let ends = [sphere(&mut stage.shapes, bar(-58.0), 4.0)?, sphere(&mut stage.shapes, bar(58.0), 4.0)?];
    stage.show("Bumper ends", Look::Aluminium, together(&ends)?)?;
    let mut holders = Vec::new();
    for x in [-30.0, 30.0] {
        holders.push(block(&mut stage.shapes, Vec3::new(x - 3.0, y - 6.0, 0.0), Vec3::new(x + 3.0, y - 0.2, 4.0))?);
    }
    stage.show("Bumper holders", Look::Black, together(&holders)?)
}
