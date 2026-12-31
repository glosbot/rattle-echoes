// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A camera plate with slivers at its corners: beside it, one corner of it a thousand times enlarged.

use super::damage::{apart, exact_of, face_alone, looking, outlines, repaired, shifted, volume};
use crate::draw::{at, dots, level, line, polygon, raise, round_hole, wires};
use crate::{Example, Kind as Value, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Shapes, Vec3,
    file::{exact, faces},
    repair::{Kind, Limits, heal},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "plate",
    name: "Camera plate with slivers at its corners",
    about: "A quick release plate for a camera comes from a file in which its corners are cut off by a few thousandths \
            of a millimetre: faces and edges far too small to mill or to mesh. The repair takes them out and lets the \
            walls beside them meet again.",
    look_at: "Red dots mark the damaged corners. The corner in front is one of them, enlarged a thousand times: the red \
              face is the sliver. Right: the healed plate and the same corner, sharp again.",
    variants: &["edges and faces that are too small"],
    settings: &[
        Setting {
            key: "cut",
            name: "How much is cut off each corner",
            kind: Value::Number { default: 0.004, low: 0.002, high: 0.006, step: 0.001, unit: "mm" },
        },
        Setting::count("corners", "How many corners are cut", 6, 1, 8),
        Setting::length("thick", "Thickness of the plate", 8.0, 5.0, 12.0),
    ],
    build,
};

/// The corners of the plate, with a notch for a strap in its back. All are square.
const CORNERS: [[f64; 2]; 8] =
    [[30.0, -22.0], [30.0, 22.0], [9.0, 22.0], [9.0, 13.0], [-9.0, 13.0], [-9.0, 22.0], [-30.0, 22.0], [-30.0, -22.0]];
/// The screw hole for the camera and four holes for pins: places and radii.
const HOLES: [(f64, f64, f64); 5] =
    [(0.0, -3.0, 3.2), (-21.0, -12.0, 2.2), (21.0, -12.0, 2.2), (-21.0, 10.0, 2.2), (21.0, 10.0, 2.2)];
/// How much larger the model of one corner is.
const ENLARGED: f64 = 1000.0;

/// The plate with the first corners cut off by this much along both sides.
fn plate(shapes: &mut Shapes, cut: f64, count: usize, thick: f64) -> Result<exact::Body> {
    let corner = |i: usize| at(CORNERS[i % 8][0], CORNERS[i % 8][1]);
    let mut outline = Vec::new();
    for i in 0..8 {
        let v = corner(i);
        if i >= count {
            outline.push(v);
            continue;
        }
        let toward = |j: usize| (corner(j) - v).unit().ok_or_else(|| Error::argument("two corners in one place"));
        outline.extend([v + toward(i + 7)? * cut, v + toward(i + 1)? * cut]);
    }
    let mut borders = vec![polygon(&outline)?];
    borders.extend(HOLES.map(|(x, y, r)| round_hole(at(x, y), r)));
    let body = raise(shapes, &level(0.0), &borders, thick)?;
    exact_of(shapes, &body)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cut, thick) = (values.number("cut")?, values.number("thick")?);
    let count = values.count("corners")? as usize;
    let (left, right) = (Vec3::new(-40.0, 0.0, 0.0), Vec3::new(40.0, 0.0, 0.0));
    let front = Vec3::new(0.0, -60.0, 0.0);

    stage.step("File", "A camera plate, 60 x 44 mm, comes with tiny faces across its corners.");
    let broken = apart(&plate(&mut stage.shapes, cut, count, thick)?);
    let mut pieces = Vec::new();
    for number in 0..broken.faces.len() {
        pieces.push(face_alone(&mut stage.shapes, &broken, number)?);
    }
    let shown = shifted(&mut stage.shapes, &crate::draw::together(&pieces)?, left)?;
    stage.show("Plate as it came", Look::Aluminium, shown)?;
    let marks: Vec<Vec3> = (0..count).map(|i| at(CORNERS[i][0], CORNERS[i][1]) + left + Vec3::Z * thick).collect();
    let marks = dots(&mut stage.shapes, &marks, 3.6)?;
    stage.show("Damaged corners", Look::Red, marks)?;

    stage.step("Under the glass", "The front right corner, a thousand times enlarged: a face a few micrometres wide.");
    // The corner at x = 30, y = -22 with the sides to -x and +y, its tip at the right front of the model
    let wide = cut * ENLARGED;
    let tip = left + front + Vec3::new(22.0, -3.0, 0.0);
    let model = |shapes: &mut Shapes, points: &[Vec3], place: Vec3| -> Result<_> {
        let body = raise(shapes, &level(0.0), &[polygon(points)?], thick)?;
        shifted(shapes, &body, place)
    };
    let sliver = [at(-24.0, 0.0), at(-wide, 0.0), at(0.0, wide), at(0.0, 24.0), at(-24.0, 24.0)];
    let big = model(&mut stage.shapes, &sliver, tip)?;
    let exact = exact_of(&stage.shapes, &big)?;
    let mut face = None;
    for number in 0..exact.faces.len() {
        let one = face_alone(&mut stage.shapes, &exact, number)?;
        let (_, normal) = looking(&one)?;
        // The one wall that looks between the two others
        if normal.x > 0.5 && normal.y < -0.5 {
            face = Some((one, normal, number));
        }
    }
    let (face, normal, number) = face.ok_or_else(|| Error::broken("the enlarged corner has no sliver"))?;
    stage.show("Enlarged corner as it came", Look::Grey, big)?;
    let red = shifted(&mut stage.shapes, &face, normal * 0.05)?;
    stage.show("The sliver face", Look::Red, red)?;
    let edges: Vec<_> = outlines(&exact, number).into_iter().flatten().collect();
    let lines = wires(&mut stage.shapes, &edges, 0.8)?;
    stage.show("Its short edges", Look::Red, lines)?;
    let corner = left + at(30.0, -22.0) + Vec3::Z * thick;
    let lead = line(corner, tip + at(0.0, wide / 2.0) + Vec3::Z * thick)?;
    let lead = wires(&mut stage.shapes, &[lead], 0.5)?;
    stage.mark("Which corner is enlarged", lead)?;

    stage.step("Repair", "Heal drops the faces and edges below 0.01 mm, and the walls meet in one corner again.");
    let healed = heal(&mut stage.shapes, &broken, &Limits::car_industry(0.02))?;
    let (short, narrow) = (repaired(&healed, Kind::ShortEdge), repaired(&healed, Kind::NarrowFace));
    let moved = healed.moved();
    let part = healed.solids()?.remove(0);
    let own = volume(&stage.shapes, &part.body)?;
    let holes: f64 = HOLES.iter().map(|(_, _, r)| PI * r * r).sum();
    stage.proof("Volume of the healed plate", own, "mm³", (60.0 * 44.0 - 18.0 * 9.0 - holes) * thick);
    stage.proof("Faces of the healed plate", part.faces.faces.len() as f64, "", 15.0);
    stage.proof("Slivers taken out", narrow, "", count as f64);
    stage.note("Short edges taken out", short, "");
    stage.note("Farthest that an edge was moved", moved, "mm");
    let shown = shifted(&mut stage.shapes, &part.body, right)?;
    stage.show("Healed plate", Look::Blue, shown)?;
    let sharp = [at(-24.0, 0.0), at(0.0, 0.0), at(0.0, 24.0), at(-24.0, 24.0)];
    let sharp = model(&mut stage.shapes, &sharp, right + front + Vec3::new(22.0, -3.0, 0.0))?;
    let again = faces::body(&mut stage.shapes, &part.faces)?;
    stage.proof("Volume read back from its faces", volume(&stage.shapes, &again)?, "mm³", own);
    stage.show("Enlarged corner, healed", Look::Blue, sharp)
}
