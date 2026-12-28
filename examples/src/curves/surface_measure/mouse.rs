// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A computer mouse: the operation looks all over its shell for the place where it bends most tightly.

use super::cross::{arms, reach, under};
use crate::draw::{arrow, at, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    solid::{PathCorners, Pipe, PipeSection, pipe, sphere, torus},
    surface::{
        SplineSurface, Surface,
        patches::{Bend, bend},
    },
};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "mouse",
    name: "Computer mouse, its tightest bend marked",
    about: "A mouse whose curved shell is laid through five cross sections. A moulded shell must nowhere bend too \
            tightly for the hand or the mould. The operation is asked at many places how the shell bends. Crosses show \
            the two main directions, and an orange ring with an arrow marks the tightest place that was found.",
    look_at: "Blue crosses sit where the shell bends little, yellow where it bends more, red where it bends tightly. \
              Make the shell higher or narrower and watch the colours change and the ring find the tightest place.",
    variants: &["curvature at a point"],
    settings: &[
        Setting::length("height", "Height of the shell above its skirt", 32.0, 24.0, 40.0),
        Setting::length("width", "Half the width of the mouse", 36.0, 32.0, 42.0),
        Setting::count("marks", "Crosses along the shell", 4, 3, 5),
    ],
    build,
};

/// The height of the straight skirt. The five sections: their place along the mouse and their share of width and height.
const SKIRT: f64 = 7.0;
const SECTIONS: [(f64, f64, f64); 5] =
    [(-62.0, 0.66, 0.4), (-42.0, 0.94, 0.85), (-10.0, 0.92, 1.0), (28.0, 0.98, 0.78), (60.0, 0.7, 0.24)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, width, count) = (values.number("height")?, values.number("width")?, values.count("marks")?);

    stage.step("Sections", "Five arches across the mouse, each through five points.");
    let arches = SECTIONS.map(|(x, wide, high)| {
        let (w, h) = (width * wide, height * high);
        let points = [(-w, 0.0), (-0.8 * w, 0.68 * h), (0.0, h), (0.8 * w, 0.68 * h), (w, 0.0)];
        let points = points.map(|(y, z)| Vec3::new(x, y, z + SKIRT));
        Spline::through(&points, None, None).map_err(Error::refused)
    });
    let arches = arches.into_iter().collect::<Result<Vec<_>>>()?;

    stage.step("Shell", "A smooth surface through the five arches, closed down to a flat bottom.");
    let smooth = SplineSurface::through(&arches, false, None, None).map_err(Error::refused)?;
    let surface = Surface::Spline(Arc::new(smooth.clone()));
    let body = under(&mut stage.shapes, std::slice::from_ref(&smooth), |_| 0.0)?;
    stage.show("Shell", Look::White, body)?;

    stage.step("How it bends", "Crosses at even steps: blue bends gently, yellow more, red tightly.");
    let of = |knots: &[f64], degree: usize| (knots[degree], knots[knots.len() - degree - 1]);
    let (u, v) = (of(&smooth.knots_u, smooth.degree_u), of(&smooth.knots_v, smooth.degree_v));
    // Which of the two parameters runs from the back of the mouse to its front depends on the surface.
    let lengthwise = (surface.point(u.1, (v.0 + v.1) / 2.0) - surface.point(u.0, (v.0 + v.1) / 2.0)).x.abs() > 50.0;
    // By shares of the way from the back to the front and from one side to the other.
    let place = |along: f64, across: f64| {
        let (a, b) = if lengthwise { (along, across) } else { (across, along) };
        (u.0 + (u.1 - u.0) * a, v.0 + (v.1 - v.0) * b)
    };
    let asked = |along: f64, across: f64| {
        let (a, b) = place(along, across);
        bend(&surface, a, b)
    };
    let size = |b: &Bend| b.least.abs().max(b.most.abs());

    // The third arch is one of the given ones, and it lies across the mouse. At its crest the shell is mirrored, so
    // one main direction there runs across. The arch stands upright, the shell may lean: by Meusnier's theorem the
    // curvature of the shell is that of the arch times the upright part of the normal.
    let (first, last) = arches[2].domain();
    let [crest, way, more] = arches[2].derivatives((first + last) / 2.0);
    let arch = way.cross(more).length() / way.length().powi(3);
    let found = surface.nearest(crest);
    let here = bend(&surface, found.u, found.v)?;
    let across = if here.ways[0].y.abs() > 0.7 { here.least } else { here.most };
    stage.proof("Curvature across the crest of the middle arch", across.abs(), "1/mm", arch * here.normal.z.abs());

    // The normal of this surface may point into the mouse: marks are lifted to the side that looks up.
    let out = |b: &Bend| if b.normal.z < 0.0 { -b.normal } else { b.normal };
    let mut groups: [Vec<Body>; 3] = Default::default();
    for i in 0..count {
        for side in [0.2, 0.5, 0.8] {
            let along = 0.12 + 0.74 * f64::from(i) / f64::from(count - 1);
            // The crest in front is left free, so that the gap between the buttons shows.
            if side == 0.5 && along > 0.55 {
                continue;
            }
            let here = asked(along, side)?;
            let radius = 1.0 / size(&here);
            let group = usize::from(radius < 45.0) + usize::from(radius < 25.0);
            let lift = 2.2 * if here.normal.z < 0.0 { -1.0 } else { 1.0 };
            for (number, curvature) in [here.least, here.most].into_iter().enumerate() {
                let long = reach(curvature, 8.0, 32.0 / f64::from(count) + 5.0, 22.0);
                groups[group].extend(arms(&mut stage.shapes, &here, number, lift, 2.8, long, 2.8)?);
            }
            groups[group].push(sphere(&mut stage.shapes, here.point + out(&here) * 2.2, 4.0)?);
        }
    }
    let names = ["Gentle bends", "Stronger bends", "Tight bends"];
    for (name, (look, group)) in names.into_iter().zip([Look::Blue, Look::Yellow, Look::Red].into_iter().zip(groups)) {
        if !group.is_empty() {
            stage.show(name, look, together(&group)?)?;
        }
    }

    stage.step("Tightest place", "A search over 800 places on the side that faces you.");
    let mut worst: Option<Bend> = None;
    for i in 0..40 {
        for j in 0..20 {
            let here = asked(0.05 + 0.9 * f64::from(i) / 39.0, 0.08 + 0.42 * f64::from(j) / 19.0)?;
            // The shell is mirrored: take the half that lies towards the front of the picture.
            let here = if here.point.y > 0.0 {
                asked(0.05 + 0.9 * f64::from(i) / 39.0, 0.92 - 0.42 * f64::from(j) / 19.0)?
            } else {
                here
            };
            if worst.is_none_or(|old| size(&here) > size(&old)) {
                worst = Some(here);
            }
        }
    }
    let worst = worst.ok_or_else(|| Error::broken("no place was looked at"))?;
    stage.note("Tightest radius found", 1.0 / size(&worst), "mm");
    let centre = worst.point + out(&worst) * 8.0;
    let ring = torus(&mut stage.shapes, &Axis { origin: centre, direction: out(&worst) }, 10.0, 2.4)?;
    stage.mark("Ring on the tightest place", ring)?;
    let from = centre + out(&worst) * 14.0 + Vec3::Z * 52.0;
    let pointer = arrow(&mut stage.shapes, from, centre + Vec3::Z * 13.0, 4.0)?;
    stage.mark("Arrow to the ring", pointer)?;

    stage.step("Buttons, wheel and pad", "The gaps between the two buttons, the wheel, the cable and the pad.");
    let divide: Vec<(f64, f64)> = (0..9).map(|k| place(0.56 + 0.05 * f64::from(k), 0.5)).collect();
    let behind: Vec<(f64, f64)> = (0..9).map(|k| place(0.56, 0.08 + 0.105 * f64::from(k))).collect();
    let gaps = [groove(&mut stage.shapes, &surface, &divide)?, groove(&mut stage.shapes, &surface, &behind)?];
    stage.show("Gap between the buttons", Look::Black, gaps[0].clone())?;
    stage.show("Gap behind the buttons", Look::Black, gaps[1].clone())?;
    let hub = asked(0.74, 0.5)?.point - Vec3::Z * 3.0;
    let wheel = rod(&mut stage.shapes, hub - Vec3::Y * 4.5, hub + Vec3::Y * 4.5, 10.0)?;
    stage.show("Wheel", Look::Black, wheel)?;
    let end = Vec3::new(60.5, 0.0, 6.0);
    let cable = rod(&mut stage.shapes, end, end + Vec3::X * 40.0, 2.6)?;
    stage.show("Cable", Look::Black, cable)?;
    let outline = rounded_rectangle(at(-95.0, -65.0), at(95.0, 65.0), 12.0)?;
    let pad = raise(&mut stage.shapes, &level(-4.0), &[outline], 3.6)?;
    stage.show("Pad", Look::Wood, pad)?;
    Ok(())
}

/// A thin dark line on the surface through the given places.
fn groove(shapes: &mut Shapes, surface: &Surface, places: &[(f64, f64)]) -> Result<Body> {
    let points: Vec<Vec3> = places.iter().map(|&(u, v)| surface.point(u, v)).collect();
    let spline = Spline::through(&points, None, None).map_err(Error::refused)?;
    let (start, end) = spline.domain();
    let path = Segment { curve: Curve::Spline(Arc::new(spline)), start, end };
    let wire = Pipe {
        path: std::slice::from_ref(&path),
        section: PipeSection::Round,
        size: 1.6,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    pipe(shapes, &wire)
}
