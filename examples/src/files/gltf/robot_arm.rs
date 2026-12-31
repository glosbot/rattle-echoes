// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A robot arm read from a glTF file, in which every joint hangs on the one before it.

use super::robot_file::{COLOURS, LINKS, write};
use crate::draw::{dots, line, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, file::glb, meshes, moved};

pub(super) const EXAMPLE: Example = Example {
    key: "robot_arm",
    name: "Robot arm from a glTF file",
    about: "An industrial arm as other programs store it: a glTF file in metres with y up, its numbers in a second file, and a \
            chain of nodes in which each link stands in the coordinates of the one before. The reader follows the chain \
            and gives every link its place in millimetres with z up.",
    look_at: "Turn the joints: only four small numbers in the file change, and the whole arm behind the joint moves. The \
              orange line runs through the joints as a formula gives them, and always meets the axes of the links.",
    variants: &["read"],
    settings: &[
        Setting::angle("base", "Turn of the base", 35.0, -170.0, 170.0),
        Setting::angle("shoulder", "Shoulder", 30.0, -40.0, 80.0),
        Setting::angle("elbow", "Elbow", 75.0, 10.0, 130.0),
        Setting::angle("wrist", "Wrist", 50.0, -90.0, 90.0),
        Setting::switch("line", "Line through the joints", true),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let base = values.angle("base")?;
    let bends = [values.angle("shoulder")?, values.angle("elbow")?, values.angle("wrist")?];
    let (text, numbers) = write(base, bends)?;

    stage.step(
        "Read the files",
        format!(
            "The text of {} bytes names a second file of {} bytes with the points and triangles.",
            text.len(),
            numbers.len()
        ),
    );
    let model = glb::read(text.as_bytes(), &|name| (name == "robot arm.bin").then(|| numbers.clone()))?;
    stage.proof("Bodies at their places", model.items.len() as f64, "", 13.0);

    stage.step(
        "Where the joints are",
        "Sines and cosines of the four angles give the same places as the chain in the file.",
    );
    // The arm bends in an upright plane that turns with the base; each bend leans it further forwards
    let forwards = Vec3::new(base.cos(), base.sin(), 0.0);
    let mut joints = vec![Vec3::Z * LINKS[0]];
    let mut lean = 0.0;
    for (bend, long) in bends.iter().zip(&LINKS[1..]) {
        lean += bend;
        joints.push(joints[joints.len() - 1] + (forwards * f64::sin(lean) + Vec3::Z * f64::cos(lean)) * *long);
    }
    for (name, joint) in [("Upper arm", 0), ("Forearm", 1), ("Hand", 2)] {
        let found = model.items.iter().find(|item| item.name == name).and_then(|item| item.place);
        let found = found.ok_or_else(|| Error::argument(format!("the file has no {name}")))?.origin;
        stage.proof(format!("{name}: forwards"), found.dot(forwards), "mm", joints[joint].dot(forwards));
        stage.proof(format!("{name}: height"), found.z, "mm", joints[joint].z);
    }

    stage.step(
        "The arm",
        "Each body of triangles once, at every place where a node asks for it, in the colour of the file.",
    );
    for item in &model.items {
        let part = &model.parts[item.part];
        let body = meshes::to_body::flat(&mut stage.shapes, &part.mesh(), 1e-3)?;
        let body = match item.place {
            Some(place) => moved(&mut stage.shapes, &body, &place)?,
            None => body,
        };
        let colour = part.look.and_then(|look| model.looks.get(look)).map(|look| look.color.name.as_str());
        let look = COLOURS.iter().find(|(name, _, _)| Some(*name) == colour).map_or(Look::Grey, |known| known.2);
        stage.show(&item.name, look, body)?;
    }

    if values.is_on("line")? {
        // Beside the arm, so that one sees it
        let beside = Vec3::new(base.sin(), -base.cos(), 0.0) * 125.0;
        let points: Vec<Vec3> = joints.iter().map(|joint| *joint + beside).collect();
        let lines = points.windows(2).map(|pair| line(pair[0], pair[1])).collect::<Result<Vec<_>>>()?;
        let lines = wires(&mut stage.shapes, &lines, 7.0)?;
        stage.mark("Lines between the joints", lines)?;
        let joints = dots(&mut stage.shapes, &points, 24.0)?;
        stage.mark("Joints", joints)?;
    }
    Ok(())
}
