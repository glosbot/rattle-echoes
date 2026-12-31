// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bearing block from a file whose outlines do not close: beside the repaired one, its faces float apart.

use super::damage::{
    apart, exact_of, face_alone, looking, loops, middle, outlines, repaired, shifted, shifted_curve, short, speed,
    surfaces, volume,
};
use crate::draw::{arc, arrow, at, border, dots, line, raise, rod, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Shapes, Vec3,
    curve::Segment,
    cut,
    file::exact,
    repair::{Kind, Limits, heal, look},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "bearing",
    name: "Bearing block with open outlines",
    about: "A bearing block comes from a file in which every face has edges of its own that stop short of each other, \
            some stand in the wrong order or run backwards, and the bore has lost its seam. The repair closes all of it \
            into one solid again.",
    look_at: "Left: the faces as they came, floating apart, with their outlines. The gaps are drawn 150 times as large \
              and marked with red dots; red lines are sides that run backwards or stand in the wrong order. Right: the \
              healed block.",
    variants: &["order and direction of edges, missing seams, gaps in outlines"],
    settings: &[
        Setting {
            key: "gap",
            name: "Each edge stops short by",
            kind: crate::Kind::Number { default: 0.02, low: 0.015, high: 0.03, step: 0.005, unit: "mm" },
        },
        Setting::switch("order", "Sides out of order and backwards", true),
        Setting::switch("seam", "Bore and screw holes lost their seam", true),
        Setting::factor("spread", "How far the faces float apart", 0.45, 0.3, 0.6),
    ],
    build,
};

/// Width and depth of the block, the thickness of the foot and the height of the bore.
const WIDTH: f64 = 80.0;
const DEPTH: f64 = 30.0;
const FOOT: f64 = 8.0;
const AXIS: f64 = 28.0;
/// Radius of the round top, of the bore and of the screw holes.
const TOP: f64 = 21.0;
const BORE: f64 = 12.0;
const SCREW: f64 = 4.5;

/// The sound block.
fn good(shapes: &mut Shapes) -> Result<exact::Body> {
    let (w, t) = (WIDTH / 2.0, TOP);
    let outline = border([
        line(at(-w, 0.0), at(w, 0.0))?,
        line(at(w, 0.0), at(w, FOOT))?,
        line(at(w, FOOT), at(t, FOOT))?,
        line(at(t, FOOT), at(t, AXIS))?,
        arc(at(0.0, AXIS), t, 0.0, PI),
        line(at(-t, AXIS), at(-t, FOOT))?,
        line(at(-t, FOOT), at(-w, FOOT))?,
        line(at(-w, FOOT), at(-w, 0.0))?,
    ]);
    let front = Frame { origin: Vec3::new(0.0, DEPTH / 2.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let body = raise(shapes, &front, &[outline, round_hole(at(0.0, AXIS), BORE)], DEPTH)?;
    let screws = [-31.0, 31.0].map(|x| rod(shapes, Vec3::new(x, 0.0, -2.0), Vec3::new(x, 0.0, FOOT + 2.0), SCREW));
    let [one, two] = screws;
    let body = cut(shapes, &body, &[&one?, &two?])?;
    exact_of(shapes, &body)
}

/// What the file did to it, the sides that are wrong, and among them those that run backwards.
fn damage(good: &exact::Body, gap: f64, order: bool, seam: bool) -> (exact::Body, Vec<Segment>, Vec<Segment>) {
    let mut broken = good.clone();
    if seam {
        for face in &mut broken.faces {
            for sides in loops(face) {
                let twice = |i: usize| (i + 1..sides.len()).find(|&j| sides[j].edge == sides[i].edge);
                if let Some(second) = (0..sides.len()).find_map(twice) {
                    sides.remove(second);
                }
            }
        }
    }
    let mut broken = apart(&broken);
    let (mut wrong, mut backwards) = (Vec::new(), Vec::new());
    for edge in &mut broken.edges {
        let curve = &mut edge.curve;
        let by = gap / speed(curve) * (curve.end - curve.start).signum();
        (curve.start, curve.end) = (curve.start + by, curve.end - by);
        let first = broken.corners.len() as u32;
        broken.corners.extend([curve.start_point(), curve.end_point()]);
        (edge.start, edge.end) = (first, first + 1);
    }
    if order {
        for (number, face) in broken.faces.iter_mut().enumerate() {
            for sides in loops(face).filter(|sides| sides.len() > 3) {
                // Every other face has two sides swapped, the others one side that runs backwards
                if number % 2 == 0 {
                    sides.swap(0, 1);
                    wrong.push(broken.edges[sides[0].edge as usize].curve.clone());
                } else {
                    let side = &mut sides[2];
                    side.forward = !side.forward;
                    wrong.push(broken.edges[side.edge as usize].curve.clone());
                    backwards.push(broken.edges[side.edge as usize].curve.clone());
                }
            }
        }
    }
    (broken, wrong, backwards)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, spread) = (values.number("gap")?, values.number("spread")?);
    let (order, seam) = (values.is_on("order")?, values.is_on("seam")?);

    stage.step("File", "A bearing block, 80 x 30 x 49 mm, arrives as faces whose edges do not fit together.");
    let sound = good(&mut stage.shapes)?;
    let (broken, wrong, backwards) = damage(&sound, gap, order, seam);
    let left = Vec3::new(-100.0, 0.0, 0.0);
    let centre = Vec3::new(0.0, 0.0, 25.0);
    let (mut skins, mut plain, mut red, mut corners, mut arrows) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for number in 0..sound.faces.len() {
        let face = face_alone(&mut stage.shapes, &sound, number)?;
        let (place, _) = looking(&face)?;
        let out = left + (place - centre) * spread;
        skins.push(shifted(&mut stage.shapes, &face, out)?);
        for side in outlines(&broken, number).into_iter().flatten() {
            // Where the sound body has its corner
            let shown = short(&side, gap * 150.0);
            let among = |list: &[Segment]| list.iter().any(|w| (middle(w) - middle(&side)).length() < 1e-6);
            let bad = among(&wrong);
            let curve = shifted_curve(&mut stage.shapes, &shown, out, if bad { 1.3 } else { 0.8 })?;
            if bad {
                red.push(curve);
                let [from, to] = [0.35, 0.65].map(|s| side.curve.point(side.start + (side.end - side.start) * s) + out);
                if among(&backwards) && (to - from).length() > 4.0 {
                    arrows.push(arrow(&mut stage.shapes, from, to, 1.3)?);
                }
            } else {
                plain.push(curve);
            }
            let ends = [side.start_point(), side.end_point()];
            corners.extend(
                ends.map(|p| p + out)
                    .into_iter()
                    .filter(|p| corners.iter().all(|q: &Vec3| (*q - *p).length() > 0.5))
                    .collect::<Vec<_>>(),
            );
        }
    }
    let skins = together(&skins)?;
    stage.show("Faces as they came", Look::Aluminium, skins)?;
    stage.show("Their outlines", Look::Black, together(&plain)?)?;
    if let Some(red) = surfaces(&red)? {
        stage.show("Sides backwards or out of order", Look::Red, red)?;
    }
    if let Some(arrows) = surfaces(&arrows)? {
        stage.show("They run the wrong way", Look::Red, arrows)?;
    }
    let balls = dots(&mut stage.shapes, &corners, 2.4)?;
    stage.show("Gaps at the corners", Look::Red, balls)?;

    stage.step("Repair", "Heal sorts the sides, closes the gaps, gives the bore its seam back and joins the faces.");
    let found = look(&broken, &Limits::car_industry(0.1))?;
    let healed = heal(&mut stage.shapes, &broken, &Limits::car_industry(0.1))?;
    let moved = healed.moved();
    let counts = [Kind::Open, Kind::Order, Kind::Seam].map(|kind| repaired(&healed, kind));
    let part = healed.solids()?.remove(0);
    let own = volume(&stage.shapes, &part.body)?;
    let block = WIDTH * FOOT + 2.0 * TOP * (AXIS - FOOT) + PI * TOP * TOP / 2.0 - PI * BORE * BORE;
    stage.proof("Volume of the healed block", own, "mm³", block * DEPTH - TAU * SCREW * SCREW * FOOT);
    stage.proof("Faces of the healed block", part.faces.faces.len() as f64, "", sound.faces.len() as f64);
    stage.note("Faults found before", found.len() as f64, "");
    for (name, count) in ["Open outlines closed", "Sides put in order", "Seams put back"].iter().zip(counts) {
        stage.note(*name, count, "");
    }
    stage.note("Farthest that an edge was moved", moved, "mm");
    let right = shifted(&mut stage.shapes, &part.body, Vec3::new(45.0, 0.0, 0.0))?;
    stage.show("Healed block", Look::Blue, right)
}
