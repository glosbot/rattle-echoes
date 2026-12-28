// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A welded storage tank from plates whose borders never meet corner to corner.

use super::turned::{arc, aside, flat, plate};
use crate::draw::{circle, level, raise, rod, round_hole, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3, curve::Segment, file::faces::Piece, measure, moved, surface::stitch_pieces,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tank",
    name: "Welded storage tank",
    about: "A tank from curved plates. Each course has another number of plates, so the joints are staggered as a welder \
            would want them: a long circle meets several short arcs. Sewing still closes it into one solid.",
    look_at: "The drawn lines are the welds. Beside it, the same plates are pulled apart, one colour per course. Change \
              the number of plates and see the joints move.",
    variants: &["faces whose borders are divided differently: a circle beside two halves of one"],
    settings: &[
        Setting::count("courses", "Courses of plates", 3, 2, 4),
        Setting::count("plates", "Plates in the lowest course", 4, 3, 7),
        Setting::length("radius", "Radius of the tank", 80.0, 60.0, 100.0),
        Setting::length("rise", "Rise of the roof", 30.0, 15.0, 45.0),
    ],
    build,
};

/// The height of a course, and the size of the hatch on the roof.
const COURSE: f64 = 45.0;
const HATCH: f64 = 18.0;
const COLLAR: f64 = 12.0;

/// The plates, course by course, then bottom, roof, collar and lid.
fn plates(courses: u32, lowest: u32, r: f64, rise: f64) -> Result<Vec<Vec<Piece>>> {
    let mut all = Vec::new();
    for course in 0..courses {
        let (low, high) = (f64::from(course) * COURSE, f64::from(course + 1) * COURSE);
        let count = lowest + course;
        let step = TAU / f64::from(count);
        let start = 0.4 * f64::from(course);
        let row = (0..count)
            .map(|k| plate((r, low), (r, high), start + step * f64::from(k), start + step * f64::from(k + 1)));
        all.push(row.collect::<Result<Vec<_>>>()?);
    }
    let high = f64::from(courses) * COURSE;
    let (eave, ridge) = ((r, high), (HATCH, high + rise));
    let roof = (0..3).map(|k| plate(eave, ridge, TAU * f64::from(k) / 3.0 + 0.9, TAU * f64::from(k + 1) / 3.0 + 0.9));
    all.push(roof.collect::<Result<Vec<_>>>()?);
    let collar = (HATCH, high + rise + COLLAR);
    all.push(vec![plate(ridge, collar, 0.2, PI + 0.2)?, plate(ridge, collar, PI + 0.2, TAU + 0.2)?]);
    all.push(vec![flat(0.0, r, 0.0)]);
    all.push(vec![flat(high + rise + COLLAR, HATCH, 0.0)]);
    Ok(all)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (courses, lowest) = (values.count("courses")?, values.count("plates")?);
    let (r, rise) = (values.number("radius")?, values.number("rise")?);
    let rows = plates(courses, lowest, r, rise)?;
    let all: Vec<Piece> = rows.concat();
    let high = f64::from(courses) * COURSE;

    stage.step(
        "Plates",
        format!("{} plates, each a face with its own borders. Bottom and lid are whole circles.", all.len()),
    );
    stage.step("Sew", "The borders are matched over their whole length, whatever number of pieces each has.");
    let sewn = stitch_pieces(&mut stage.shapes, &all, 1e-5, true)?;
    stage.proof("Borders left without a partner", sewn.free.len() as f64, "", 0.0);
    let [tank] = <[Body; 1]>::try_from(sewn.bodies).map_err(|_| Error::broken("the plates make several bodies"))?;
    let measured = measure(&stage.shapes, &tank)?;
    let cone = PI * rise / 3.0 * (r * r + r * HATCH + HATCH * HATCH);
    let holds = PI * r * r * high + cone + PI * HATCH * HATCH * COLLAR;
    stage.proof("Room in the tank", measured.volume, "mm³", holds);
    stage.note("Holds, in litres at this scale of 1 to 20", measured.volume * 8000.0 / 1e6, "");
    stage.show("Tank", Look::Aluminium, tank)?;

    stage.step("Welds", "Each joint drawn as a dark line.");
    let mut seams: Vec<Segment> = Vec::new();
    for piece in &all {
        for curve in piece.borders.iter().flatten() {
            let middle = curve.curve.point((curve.start + curve.end) / 2.0);
            if !seams.iter().any(|s| (s.curve.point((s.start + s.end) / 2.0) - middle).length() < 0.1) {
                seams.push(curve.clone());
            }
        }
    }
    // A ring of its own for each course, so that the joints above and below it show.
    for course in 1..=courses {
        seams.push(arc(f64::from(course) * COURSE, r, 0.0, TAU));
    }
    let welds = wires(&mut stage.shapes, &seams, 2.4)?;
    stage.mark("Welds", welds)?;

    stage.step("Base and ladder", "A concrete ring under the tank and a ladder up its front.");
    let ring = [circle(Vec3::ZERO, r + 12.0), round_hole(Vec3::ZERO, r - 20.0)];
    let base = raise(&mut stage.shapes, &level(-12.0), &ring, 12.0)?;
    stage.show("Base", Look::Grey, base)?;
    let ladder = ladder(&mut stage.shapes, r, high)?;
    stage.show("Ladder", Look::Yellow, ladder)?;

    stage.step("Plates apart", "The same plates once more, each drawn out from the middle.");
    let place = Vec3::new(r * 1.75, r * 1.75, 20.0);
    let looks =
        [Look::Blue, Look::Green, Look::Red, Look::Yellow, Look::Brass, Look::Steel, Look::Copper, Look::Copper];
    let above = rows.len() - 4;
    for (number, row) in rows.iter().enumerate() {
        for (k, piece) in row.iter().enumerate() {
            let alone = stitch_pieces(&mut stage.shapes, std::slice::from_ref(piece), 1e-5, false)?;
            let face = &alone.bodies[0];
            let centre = measure(&stage.shapes, face)?.centre;
            let out = Vec3::new(centre.x, centre.y, 0.0) * 0.45;
            let lift = match number {
                n if n < courses as usize => f64::from(n as u32) * 14.0,
                n if n == above => high * 0.2 + 30.0,
                n if n == above + 1 => high * 0.2 + 55.0,
                n if n == above + 2 => -30.0,
                _ => high * 0.2 + 75.0,
            };
            let way = aside(0.6, place + (out + Vec3::Z * lift) * 0.6);
            let face = moved(&mut stage.shapes, face, &way)?;
            stage.show(format!("Plate {}.{}", number + 1, k + 1), looks[number % looks.len()], face)?;
        }
    }
    Ok(())
}

/// Two rails and their rungs, a little in front of the wall.
fn ladder(shapes: &mut Shapes, r: f64, high: f64) -> Result<Body> {
    let y = -r - 6.0;
    let mut bars = Vec::new();
    for x in [-9.0, 9.0] {
        bars.push(rod(shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, high + 14.0), 1.8)?);
    }
    let mut rungs = Vec::new();
    let mut z = 4.0;
    while z < high + 8.0 {
        rungs.push(rod(shapes, Vec3::new(-9.0, y, z), Vec3::new(9.0, y, z), 1.2)?);
        z += 14.0;
    }
    let mut parts = vec![bars[0].clone(), bars[1].clone()];
    parts.append(&mut rungs);
    let parts: Vec<&Body> = parts.iter().collect();
    echoes_kernel::join(shapes, &parts)
}
