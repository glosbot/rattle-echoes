// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Drilled holes. The faces of the hole at the line 2 of the table are `hole 2 wall`, `hole 2 floor`, `hole 2 bore`,
//! `hole 2 step` for a counterbore and `hole 2 sink` for a countersink.

use super::places::on_face;
use crate::{Column, Kind, Mark, Operation, Setting, Use, Work};
use feature::Axis;
use feature::hole::{Depth, Hole, Mouth, hole};
use geom::Frame;
use num::{Error, Result, Vec3};

pub(super) fn all() -> Vec<Operation> {
    vec![
        Operation::new("hole", "Drills the same hole at one or more places of a flat face.", drilled)
            .with(Setting::new("body", "Body", Kind::Body(Use::Change)))
            .with(Setting::new("face", "Flat face from which it is drilled", Kind::Faces))
            .with(Setting::new(
                "places",
                "Places on the face, from the point of its plane that is nearest to the origin",
                Kind::Table(vec![Column::length("x"), Column::length("y")]),
            ))
            .with(Setting::new("diameter", "Diameter", Kind::Length))
            .with(Setting::length("depth", "Depth; 0 goes through everything", 0.0).from(0.0))
            .with(Setting::angle("tip", "Full angle of the point; 0 is flat", 0.0).between(0.0, 179.0))
            .with(Setting::choice("mouth", "Upper end", &["plain", "counterbore", "countersink"]))
            .with(Setting::length("wide", "Diameter of the upper end", 0.0).from(0.0))
            .with(Setting::length("deep", "Depth of the counterbore", 0.0).from(0.0))
            .with(Setting::angle("sink", "Full angle of the countersink", 90.0).between(1.0, 179.0)),
    ]
}

fn drilled(work: &mut Work) -> Result<()> {
    let (name, body) = work.body("body")?;
    // Where the face is in pieces, all of them lie in one plane
    let faces = work.faces_of("face", &name)?;
    let first = faces.first().ok_or_else(|| Error::argument("no face was chosen"))?;
    let frame = on_face(work, &body, *first)?;
    for other in &faces[1..] {
        let other = on_face(work, &body, *other)?;
        if other.z.dot(frame.z) < 1.0 - 1e-12 || (other.origin - frame.origin).length() > 1e-6 {
            return Err(Error::refused("the chosen faces lie on several planes"));
        }
    }
    let (diameter, depth, tip) = (work.number("diameter")?, work.number("depth")?, work.number("tip")?);
    let (wide, deep, sink) = (work.number("wide")?, work.number("deep")?, work.number("sink")?);
    let word = work.text("mouth")?.to_string();
    let mouth = match word.as_str() {
        "counterbore" => Mouth::Bore { diameter: wide, depth: deep },
        "countersink" => Mouth::Sink { diameter: wide, angle: sink, recess: 0.0 },
        _ => Mouth::Plain,
    };
    let depth_kind = if depth == 0.0 { Depth::Through } else { Depth::Shoulder(depth) };
    let step =
        Hole { depth: depth_kind, tip: (tip > 0.0).then_some(tip), mouth, ..Hole::new(diameter, Depth::Through) };
    let rows = work.rows("places")?.to_vec();
    if rows.is_empty() {
        return Err(Error::argument("there is no place for a hole"));
    }
    let place = |row: &[f64]| frame.point(Vec3::new(row[0], row[1], 0.0));
    let axes: Vec<Axis> = rows.iter().map(|(_, row)| Axis { origin: place(row), direction: -frame.z }).collect();
    let made = hole(&mut work.shapes, &body.body, &body.topology, &axes, &step)?;

    let reach = if depth == 0.0 {
        body.topology.corners.iter().map(|p| (frame.origin - *p).dot(frame.z)).fold(deep, f64::max)
    } else {
        depth
    };
    let begin = match word.as_str() {
        "counterbore" => deep,
        "countersink" => (wide - diameter) / 2.0 / (sink / 2.0).tan(),
        _ => 0.0,
    };
    let mut marks = Vec::new();
    for ((key, _), axis) in rows.iter().zip(&axes) {
        let ring = |radius: f64, down: f64| round(&frame, axis.origin - frame.z * down, radius);
        let wall =
            [0.5, 0.05, 0.27, 0.95].into_iter().flat_map(|share| ring(diameter / 2.0, begin + (reach - begin) * share));
        marks.push(Mark::role(format!("hole {key} wall"), wall.collect()));
        match word.as_str() {
            "counterbore" => {
                marks.push(Mark::role(format!("hole {key} bore"), ring(wide / 2.0, deep / 2.0)));
                marks.push(Mark::role(format!("hole {key} step"), ring((wide + diameter) / 4.0, deep)));
            }
            "countersink" => {
                marks.push(Mark::role(format!("hole {key} sink"), ring((wide + diameter) / 4.0, begin / 2.0)));
            }
            _ => {}
        }
        if depth > 0.0 {
            let down = if tip > 0.0 { diameter / 4.0 / (tip / 2.0).tan() } else { 0.0 };
            marks.push(Mark::role(format!("hole {key} floor"), ring(diameter / 4.0, depth + down)));
        }
    }
    let nearest = |p: Vec3| {
        let far = |axis: &Axis| (p - axis.origin).cross(frame.z).length();
        let place = (0..axes.len()).min_by(|a, b| far(&axes[*a]).total_cmp(&far(&axes[*b])));
        place.map_or(String::new(), |place| format!("hole {} ", rows[place].0))
    };
    let made = work.after_parts(made, &body, &marks, &nearest)?;
    work.put(&name, made)
}

/// Eight places on a circle across the normal of the frame.
fn round(frame: &Frame, centre: Vec3, radius: f64) -> Vec<Vec3> {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let ways =
        [(1.0, 0.0), (half, half), (0.0, 1.0), (-half, half), (-1.0, 0.0), (-half, -half), (0.0, -1.0), (half, -half)];
    ways.iter().map(|(x, y)| centre + frame.x * (x * radius) + frame.y * (y * radius)).collect()
}
