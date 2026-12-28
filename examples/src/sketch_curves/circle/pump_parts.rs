// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The parts of the gear pump that are not the lesson: its outline from circles, the wheels and the screws.

use crate::draw::{arc, at, block, border, level, polygon, raise, rod, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Error, Result, Vec3,
    curve::{Curve, Segment},
    cut, join,
    sketch::{
        Border, Drawing,
        shapes::{
            self,
            touch::{Demand, circles},
        },
    },
};
use std::f64::consts::{PI, TAU};

/// The outline around circles in counter-clockwise order, with a blend circle of `radius` between neighbours. Also how
/// far the first blend lies from the centre of the second circle.
pub(super) fn blended(sketch: &mut Drawing, order: &[u32], radius: f64) -> Result<(Border, f64)> {
    let mut rounds = vec![];
    for &number in order {
        let Segment { curve: Curve::Circle { frame, radius }, .. } = sketch.segment(number)? else {
            return Err(Error::broken("the layout has circles only"));
        };
        rounds.push((frame.origin, radius, sketch.segment(number)?));
    }
    let count = rounds.len();
    let mut blends = vec![];
    for k in 0..count {
        let (one, two) = (&rounds[k], &rounds[(k + 1) % count]);
        let demands = [Demand::Touches(&one.2), Demand::Touches(&two.2), Demand::Radius(radius)];
        let outside = circles(&demands)?.into_iter().find(|found| {
            let right = (two.0 - one.0).cross(found.centre - one.0).z < 0.0;
            let apart = |c: &(Vec3, f64, Segment)| ((found.centre - c.0).length() - c.1 - radius).abs() < 1e-6;
            right && apart(one) && apart(two)
        });
        let found = outside.ok_or_else(|| Error::refused("no blend fits between two circles"))?;
        shapes::circle(sketch, found.centre, radius)?;
        blends.push(found.centre);
    }
    let angle = |centre: Vec3, to: Vec3| (to - centre).y.atan2((to - centre).x);
    let mut pieces = vec![];
    for k in 0..count {
        let (centre, r, _) = rounds[k];
        let (before, after) = (blends[(k + count - 1) % count], blends[k]);
        let from = angle(centre, before);
        let turn = (angle(centre, after) - from).rem_euclid(TAU);
        pieces.push(arc(centre, r, from, from + turn));
        let next = rounds[(k + 1) % count].0;
        let from = angle(after, centre);
        let turn = (from - angle(after, next)).rem_euclid(TAU);
        pieces.push(arc(after, radius, from, from - turn));
    }
    let touched = (blends[0] - rounds[1].0).length();
    Ok((border(pieces), touched))
}

/// A wheel with ten teeth, trapezoids around a circle.
fn wheel(x: f64, turned: f64) -> Result<Border> {
    let mut corners = vec![];
    for tooth in 0..10 {
        let middle = turned + TAU * f64::from(tooth) / 10.0;
        for (radius, side) in [(16.0, -0.19), (23.0, -0.08), (23.0, 0.08), (16.0, 0.19)] {
            let (s, c) = (middle + side).sin_cos();
            corners.push(at(x + radius * c, radius * s));
        }
    }
    polygon(&corners)
}

/// Both wheels and their shafts. The driving shaft reaches up through the cover.
pub(super) fn wheels(stage: &mut Stage, places: [f64; 2], apart: f64) -> Result<()> {
    stage.step("Wheels", "Two wheels with ten teeth, the second one turned by half a tooth.");
    let gears = [wheel(places[0], 0.0)?, wheel(places[1], PI / 10.0)?];
    for (name, outline) in ["Driving wheel", "Driven wheel"].into_iter().zip(gears) {
        let gear = raise(&mut stage.shapes, &level(4.0), &[outline], 13.8)?;
        let x = if name == "Driving wheel" { places[0] } else { places[1] };
        let bore = rod(&mut stage.shapes, Vec3::new(x, 0.0, 0.0), Vec3::new(x, 0.0, 30.0), 6.05)?;
        let gear = cut(&stage.shapes, &gear, &[&bore])?;
        stage.show(name, Look::Brass, gear)?;
    }
    let low = |x: f64| Vec3::new(x, 0.0, 4.0);
    let drive = rod(&mut stage.shapes, low(places[0]), low(places[0]) + Vec3::Z * (2.0 * apart + 42.0), 6.0)?;
    let driven = rod(&mut stage.shapes, low(places[1]), low(places[1]) + Vec3::Z * 16.0, 6.0)?;
    stage.show("Shafts", Look::Steel, together(&[drive, driven])?)?;
    Ok(())
}

/// The screws, standing over their holes with their heads at `top`.
pub(super) fn screws(stage: &mut Stage, places: &[(f64, f64)], top: f64, screw: f64) -> Result<()> {
    stage.step("Screws", "Six screws stand over their holes.");
    let mut bolts = vec![];
    for &(x, y) in places {
        let under = Vec3::new(x, y, top);
        let shank = rod(&mut stage.shapes, under - Vec3::Z * 20.0, under, screw - 0.5)?;
        let head = rod(&mut stage.shapes, under, under + Vec3::Z * 5.0, screw + 2.2)?;
        let bolt = join(&stage.shapes, &[&shank, &head])?;
        let key = block(&mut stage.shapes, under + Vec3::new(-2.0, -2.0, 2.0), under + Vec3::new(2.0, 2.0, 8.0))?;
        bolts.push(cut(&stage.shapes, &bolt, &[&key])?);
    }
    stage.show("Screws", Look::Black, together(&bolts)?)
}

/// Screw holes as circles of the sketch.
pub(super) fn drilled(sketch: &mut Drawing, places: &[(f64, f64)], radius: f64) -> Result<Vec<Border>> {
    let mut holes = vec![];
    for &(x, y) in places {
        let hole = shapes::circle(sketch, at(x, y), radius)?;
        holes.push(border([sketch.segment(hole)?]));
    }
    Ok(holes)
}
