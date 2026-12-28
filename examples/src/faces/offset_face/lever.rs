// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A forged hand lever that is changed after it is finished: a wider bore, a higher boss, a deeper web.

use super::hull;
use crate::draw::{at, circle, level, polygon, raise, rod, rounded_rectangle};
use crate::faces::history::pick::{chosen, only};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Topology, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    face::offset_face,
    join, measure, moved, topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "lever",
    name: "Hand lever with a changed bore and boss",
    about: "A forged brake lever gets a thicker pivot, a longer cable seat and a lighter blade. Nothing is drawn again: \
            the wall of the pivot bore, the top of the cable boss and the floor of the web pocket are pushed, and \
            everything beside them follows.",
    look_at: "Behind: the lever before, its three kinds of faces to be pushed in red. In front: afterwards, red where \
              faces were pushed, yellow where neighbours had to follow. Change the three sizes and see them move.",
    variants: &["flat faces, neighbours follow", "round faces: a hole becomes wider, a rounding gets another radius"],
    settings: &[
        Setting::length("bore", "New diameter of the pivot bore", 20.0, 15.0, 22.0),
        Setting::length("rise", "Cable boss raised by", 7.0, 1.0, 12.0),
        Setting::length("deeper", "Web pocket deepened by", 4.0, 1.0, 5.5),
    ],
    build,
};

/// The thickness of the blade, the heights of the two bosses, and the floor of the pocket before.
const THICK: f64 = 12.0;
const PIVOT: f64 = 17.0;
const CABLE: f64 = 15.0;
const FLOOR: f64 = 8.0;
/// The pivot bore before, and the hole for the cable.
const BORE: f64 = 14.0;
const NIPPLE: f64 = 3.5;
const EAR: Vec3 = Vec3::new(25.0, -23.0, 0.0);

/// The lever with these three sizes, built from the start: the second way for the proof.
fn lever(shapes: &mut Shapes, bore: f64, rise: f64, deeper: f64) -> Result<Body> {
    let blade = raise(shapes, &level(0.0), &[hull(0.0, 18.0, 168.0, 8.0)?], THICK)?;
    let ear = rounded_rectangle(at(14.0, -32.0), at(36.0, -4.0), 9.0)?;
    let ear = raise(shapes, &level(0.0), &[ear], THICK)?;
    let flat = join(shapes, &[&blade, &ear])?;
    // A forged part has no sharp edges around its upper side.
    let own = topology(shapes, &flat)?;
    let around = |edge: &echoes_kernel::Edge| {
        let (a, b) = (edge.curve.start_point().z, edge.curve.end_point().z);
        (a - THICK).abs() < 1e-6 && (b - THICK).abs() < 1e-6
    };
    let edges = (0..).zip(&own.edges).filter(|(_, edge)| around(edge)).map(|(number, _)| number).collect();
    let forged =
        fillet(shapes, &flat, &own, &[Rounding { edges, radius: Radius::Constant(2.5), smooth: false }], true)?;
    let pivot = raise(shapes, &level(THICK - 1.0), &[circle(Vec3::ZERO, 13.0)], PIVOT - THICK + 1.0)?;
    let seat = raise(shapes, &level(THICK - 1.0), &[circle(EAR, 6.0)], CABLE + rise - THICK + 1.0)?;
    let whole = join(shapes, &[&forged, &pivot, &seat])?;
    // The pocket in the web, with three slanted ribs left standing in it.
    let floor = FLOOR - deeper;
    let outline = hull(36.0, 8.5, 140.0, 4.0)?;
    let mut pocket = raise(shapes, &level(floor), &[outline], THICK + 2.0 - floor)?;
    for (x, lean) in [(62.0, 9.0), (88.0, -9.0), (114.0, 8.0)] {
        let corners = [at(x - lean, -12.0), at(x - lean + 3.5, -12.0), at(x + lean + 3.5, 12.0), at(x + lean, 12.0)];
        let rib = raise(shapes, &level(floor - 1.0), &[polygon(&corners)?], THICK + 4.0 - floor)?;
        pocket = cut(shapes, &pocket, &[&rib])?;
    }
    let pivot = rod(shapes, Vec3::Z * -2.0, Vec3::Z * 25.0, bore / 2.0)?;
    let cable = rod(shapes, EAR - Vec3::Z * 2.0, EAR + Vec3::Z * 35.0, NIPPLE)?;
    let eye = rod(shapes, Vec3::new(156.0, 0.0, -2.0), Vec3::new(156.0, 0.0, 20.0), 3.0)?;
    cut(shapes, &whole, &[&pocket, &pivot, &cable, &eye])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let [bore, rise, deeper] = ["bore", "rise", "deeper"].map(|key| values.number(key));
    let (bore, rise, deeper) = (bore?, rise?, deeper?);

    stage.step("Lever as forged", "A blade 12 mm thick with two bosses, a pocket with three ribs and rounded edges.");
    let old = lever(&mut stage.shapes, BORE, 0.0, 0.0)?;
    let parts = topology(&stage.shapes, &old)?;
    let named = faces(&stage.shapes, &parts, BORE, CABLE, FLOOR)?;

    stage.step(
        "Mark the faces",
        format!("The wall of the bore of {BORE} mm, the ring on the cable boss and the floors of the pocket."),
    );
    paint(stage, "Before", &old, &parts, [&named.concat(), &[]], 100.0)?;

    stage.step(
        "Push the faces",
        format!(
            "The bore goes to {bore} mm, the boss up by {rise} mm and the floors down by {deeper} mm, all at once."
        ),
    );
    let [wall, top, floors] = &named;
    let mut pushes: Vec<(u32, f64)> = wall.iter().map(|face| (*face, (BORE - bore) / 2.0)).collect();
    pushes.extend(top.iter().map(|face| (*face, rise)));
    pushes.extend(floors.iter().map(|face| (*face, -deeper)));
    let new = offset_face(&mut stage.shapes, &old, &parts, &pushes)?;

    let own = topology(&stage.shapes, &new)?;
    let pushed = faces(&stage.shapes, &own, bore, CABLE + rise, FLOOR - deeper)?.concat();
    // The walls of the boss, of the pocket and of the ribs are longer now.
    let followed = chosen(&stage.shapes, &own, |face| {
        let c = face.centre;
        let boss = face.is_wall(6.0) && (c - EAR).x.hypot((c - EAR).y) < 0.1;
        let inside = face.out.z.abs() < 0.5 && c.x > 27.0 && c.x < 145.0 && c.y.abs() < 8.6 && c.z > FLOOR - deeper;
        boss || inside
    })?;
    paint(stage, "After", &new, &own, [&pushed, &followed], 0.0)?;

    stage.step("Bush and cable", "What the new sizes are for: a thicker bush, and a cable end for the longer seat.");
    let out = bore / 2.0 - 0.1;
    let place = Vec3::new(-42.0, -6.0, 0.0);
    let sleeve = rod(&mut stage.shapes, place, place + Vec3::Z * 22.0, out)?;
    let flange = rod(&mut stage.shapes, place + Vec3::Z * 21.0, place + Vec3::Z * 25.0, out + 3.0)?;
    let bush = join(&stage.shapes, &[&sleeve, &flange])?;
    let hole = rod(&mut stage.shapes, place - Vec3::Z * 2.0, place + Vec3::Z * 30.0, 4.0)?;
    let bush = cut(&stage.shapes, &bush, &[&hole])?;
    stage.show("Pivot bush", Look::Brass, bush)?;
    let end = Vec3::new(25.0, -52.0, 5.0);
    let nipple = rod(&mut stage.shapes, end - Vec3::Y * 4.0, end + Vec3::Y * 4.0, NIPPLE + 1.5)?;
    let core = rod(&mut stage.shapes, end - Vec3::X * 50.0, end, 1.2)?;
    stage.show("Cable end", Look::Steel, join(&stage.shapes, &[&nipple, &core])?)?;

    let direct = lever(&mut stage.shapes, bore, rise, deeper)?;
    let [was, is, wanted] = [&old, &new, &direct].map(|body| measure(&stage.shapes, body).map(|sizes| sizes.volume));
    let (was, is) = (was?, is?);
    stage.proof("Volume after pushing, against the lever built with the new sizes", is, "mm³", wanted?);
    let floor: f64 = floors.iter().map(|face| parts.faces[*face as usize].area).sum();
    let ring = PI * (36.0 - NIPPLE * NIPPLE);
    let gain = ring * rise - floor * deeper - PI * (bore * bore - BORE * BORE) / 4.0 * PIVOT;
    stage.proof("Change of volume, against ring, floor and bore", is - was, "mm³", gain);
    Ok(())
}

/// The wall of the pivot bore, the ring on the cable boss and the floors of the pocket, for these sizes.
fn faces(shapes: &Shapes, own: &Topology, bore: f64, high: f64, floor: f64) -> Result<[Vec<u32>; 3]> {
    let wall = chosen(shapes, own, |face| face.is_wall(bore / 2.0) && face.centre.x.hypot(face.centre.y) < 0.1)?;
    let top = chosen(shapes, own, |face| face.looks(Vec3::Z) && (face.centre.z - high).abs() < 1e-6)?;
    let floors = chosen(shapes, own, |face| face.looks(Vec3::Z) && (face.centre.z - floor).abs() < 1e-6)?;
    Ok([wall, top, floors])
}

/// Shows a lever as painted faces: the rest grey, the pushed ones red and those that followed yellow.
fn paint(
    stage: &mut Stage,
    name: &str,
    body: &Body,
    own: &Topology,
    [pushed, followed]: [&[u32]; 2],
    back: f64,
) -> Result<()> {
    let rest: Vec<u32> =
        (0..own.faces.len() as u32).filter(|face| !pushed.contains(face) && !followed.contains(face)).collect();
    let sets =
        [(&rest[..], "rest", Look::Aluminium), (pushed, "pushed", Look::Red), (followed, "followed", Look::Yellow)];
    for (faces, what, look) in sets.into_iter().filter(|set| !set.0.is_empty()) {
        let sheet = only(body, own, faces)?;
        let place = Matrix { origin: Vec3::Y * back, ..Matrix::IDENTITY };
        let sheet = moved(&mut stage.shapes, &sheet, &place)?;
        stage.show(format!("{name}: {what}"), look, sheet)?;
    }
    Ok(())
}
