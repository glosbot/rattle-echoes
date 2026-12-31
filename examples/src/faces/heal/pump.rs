// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gear pump housing whose faces look the wrong way, the faces of a cast-in hollow among them.

use super::damage::{exact_of, face_alone, looking, repaired, shifted, surfaces, turn_face, volume};
use crate::draw::{arrow, at, block, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Shapes, Vec3, cut, examine,
    file::{exact, faces},
    repair::{Kind, Limits, heal},
};

pub(super) const EXAMPLE: Example = Example {
    key: "pump",
    name: "Gear pump housing with turned faces",
    about: "A gear pump housing with its two gear pockets, ports, screw holes and a closed cast-in hollow comes from a \
            file in which some faces look into the material instead of out of it. The repair turns them back.",
    look_at: "Left: the faces as they came, floating apart, each with an arrow. Green arrows point away from their \
              face; red arrows point into it, as those red faces take that side for the outside. The hollow floats below. Right: the healed housing, \
              in front of it a copy cut open to show the hollow.",
    variants: &["faces that look the wrong way"],
    settings: &[
        Setting::choice("what", "What is turned", &["Some faces", "The whole body inside out"]),
        Setting::count("faces", "How many faces are turned", 5, 1, 9),
        Setting::switch("hollow", "The faces of the hollow are turned too", true),
        Setting::factor("spread", "How far the faces float apart", 0.75, 0.6, 0.9),
    ],
    build,
};

/// The sound housing: a block with two round pockets side by side, two ports, four screw holes and a closed hollow.
fn good(shapes: &mut Shapes) -> Result<exact::Body> {
    let mut borders = vec![rounded_rectangle(at(-42.0, -28.0), at(42.0, 28.0), 9.0)?];
    for (x, y) in [(-34.0, -20.0), (34.0, -20.0), (34.0, 20.0), (-34.0, 20.0)] {
        borders.push(round_hole(at(x, y), 3.5));
    }
    let body = raise(shapes, &level(0.0), &borders, 30.0)?;
    let gears = [-11.0, 11.0].map(|x| rod(shapes, Vec3::new(x, 0.0, 12.0), Vec3::new(x, 0.0, 32.0), 15.0));
    let ports = [-1.0, 1.0].map(|s| rod(shapes, Vec3::new(0.0, 31.0 * s, 21.0), Vec3::new(0.0, 8.0 * s, 21.0), 5.5));
    let core = rod(shapes, Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.0, 0.0, 9.0), 14.0)?;
    let [[one, two], [three, four]] = [gears, ports];
    let body = cut(shapes, &body, &[&one?, &two?, &three?, &four?, &core])?;
    exact_of(shapes, &body)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let whole = values.choice("what")? == "The whole body inside out";
    let (count, hollow) = (values.count("faces")? as usize, values.is_on("hollow")?);
    let spread = values.number("spread")?;

    stage.step("File", "A gear pump housing, 84 x 56 x 30 mm, comes with faces that look to the wrong side.");
    let sound = good(&mut stage.shapes)?;
    let inner: Vec<u32> = sound.shells.iter().skip(1).flat_map(|shell| shell.faces.iter().copied()).collect();
    if inner.is_empty() {
        return Err(Error::broken("the housing has no hollow"));
    }
    // The faces that one sees best are turned first
    let mut seen: Vec<(f64, usize)> = Vec::new();
    for number in (0..sound.faces.len()).filter(|n| !inner.contains(&(*n as u32))) {
        let face = face_alone(&mut stage.shapes, &sound, number)?;
        let (_, normal) = looking(&face)?;
        let area = examine(&stage.shapes, &face)?.1?.area;
        seen.push((normal.dot(Vec3::new(0.7, -1.6, 1.0)).max(0.0) * area, number));
    }
    seen.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut turned: Vec<usize> = if whole {
        (0..sound.faces.len()).collect()
    } else {
        seen.iter().take(count).map(|(_, number)| *number).collect()
    };
    if hollow && !whole {
        turned.extend(inner.iter().map(|n| *n as usize));
    }
    let mut broken = sound.clone();
    turned.iter().for_each(|&number| turn_face(&mut broken.faces[number]));

    let centre = Vec3::new(0.0, 0.0, 15.0);
    let left = Vec3::new(-104.0, 0.0, 0.0);
    let [mut right, mut wrong, mut good_arrows, mut bad_arrows] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for number in 0..broken.faces.len() {
        let face = face_alone(&mut stage.shapes, &broken, number)?;
        let (place, normal) = looking(&face)?;
        let out = if inner.contains(&(number as u32)) {
            left + Vec3::new(0.0, 0.0, -34.0)
        } else {
            left + (place - centre) * spread
        };
        let shown = shifted(&mut stage.shapes, &face, out)?;
        // The arrow stands on the side where the outside truly is: away from the face, or into it
        let (from, to) = if turned.contains(&number) { (-15.0, 0.0) } else { (0.0, 15.0) };
        let pointer = arrow(&mut stage.shapes, place + out + normal * from, place + out + normal * to, 2.2)?;
        if turned.contains(&number) {
            wrong.push(shown);
            bad_arrows.push(pointer);
        } else {
            right.push(shown);
            good_arrows.push(pointer);
        }
    }
    if let Some(body) = surfaces(&right)? {
        stage.show("Faces that look outwards", Look::Aluminium, body)?;
        stage.show("Their arrows", Look::Green, together(&good_arrows)?)?;
    }
    if let Some(body) = surfaces(&wrong)? {
        stage.show("Faces that look the wrong way", Look::Red, body)?;
        stage.show("Arrows into the material", Look::Red, together(&bad_arrows)?)?;
    }

    stage.step("Repair", "Neighbours have to agree along every edge; heal turns the faces that disagree.");
    let healed = heal(&mut stage.shapes, &broken, &Limits::car_industry(0.05))?;
    let (turns, inside_out) = (repaired(&healed, Kind::Turned), repaired(&healed, Kind::Inwards));
    let part = healed.solids()?.remove(0);
    let before = faces::body(&mut stage.shapes, &sound)?;
    let (own, was) = (volume(&stage.shapes, &part.body)?, volume(&stage.shapes, &before)?);
    stage.proof("Volume of the healed housing", own, "mm³", was);
    stage.proof("Faces of the healed housing", part.faces.faces.len() as f64, "", sound.faces.len() as f64);
    stage.proof("Shells: the outside and the hollow", part.faces.shells.len() as f64, "", 2.0);
    if whole {
        stage.proof("Bodies turned inside out, repaired", inside_out, "", 1.0);
    } else {
        stage.proof("Faces turned back", turns, "", turned.len() as f64);
    }
    let shown = shifted(&mut stage.shapes, &part.body, Vec3::new(30.0, 18.0, 0.0))?;
    stage.show("Healed housing", Look::Blue, shown)?;

    stage.step("Cut open", "A copy without its front half shows the hollow, whose faces look into it again.");
    let front = block(&mut stage.shapes, Vec3::new(-60.0, -60.0, -5.0), Vec3::new(60.0, 0.0, 40.0))?;
    let half = cut(&stage.shapes, &part.body, &[&front])?;
    let half = shifted(&mut stage.shapes, &half, Vec3::new(38.0, -58.0, 0.0))?;
    stage.show("Healed housing, cut open", Look::Steel, half)
}
