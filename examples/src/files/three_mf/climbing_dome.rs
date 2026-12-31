// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A climbing dome out of a 3MF file that says little more than where its knots are and which of them have a bar.

use super::dome_file::write;
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result,
    file::{
        self,
        threemf::{self, Content, Group, Pick},
    },
    meshes, moved,
    solid::sphere,
};

pub(super) const EXAMPLE: Example = Example {
    key: "climbing_dome",
    name: "Climbing dome of beams",
    about: "The dome of a playground as a 3MF file with a beam lattice: a list of knots, the pairs of them that a bar \
            joins, and one radius each for bars and balls. The coloured panels are closed bodies of triangles, and one foot \
            stands in the file once and is used again under each knot on the ground.",
    look_at: "Take more steps along each side and the dome gets rounder. Bars, balls, panels and feet are all made from what \
              the reader found in the bytes of the file; nothing else knows the dome.",
    variants: &["read"],
    settings: &[
        Setting::count("steps", "Steps along each side", 2, 1, 3),
        Setting::length("radius", "Radius of the dome", 1500.0, 1100.0, 1900.0),
        Setting::length("bar", "Thickness of the bars", 42.0, 32.0, 54.0),
        Setting::switch("panels", "Coloured panels", true),
    ],
    build,
};

/// Colours of the file, and how they look here.
pub(super) const COLOURS: [(&str, &str, Look); 4] = [
    ("red", "#BE2828", Look::Red),
    ("yellow", "#ECBE1E", Look::Yellow),
    ("blue", "#205AA8", Look::Blue),
    ("rubber", "#1E1E20", Look::Black),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (steps, radius, bar) = (values.count("steps")?, values.number("radius")?, values.number("bar")?);
    let data = write(steps, radius, bar, values.is_on("panels")?)?;

    stage.step("Read the file", format!("A 3MF file of {} bytes, written by a script of a few lines.", data.len()));
    let file = threemf::read_package(&data, 100_000_000)?;
    stage.note("Objects in the file", file.objects.len() as f64, "");
    // The colour that the file gives to an object
    let look = |pick: Option<Pick>| {
        let Some(Pick { group, entries }) = pick else { return Look::Grey };
        let Some(Group::Base(looks)) = file.groups.get(group) else { return Look::Grey };
        let name = looks.get(entries[0]).map(|look| look.color.name.as_str());
        COLOURS.iter().find(|colour| Some(colour.0) == name).map_or(Look::Grey, |colour| colour.2)
    };

    let mut others: Vec<(Look, Vec<Body>)> = Vec::new();
    for item in &file.items {
        let thing = &file.objects[item.object];
        let Content::Mesh { points, triangles, lattice, .. } = &thing.content else {
            return Err(Error::argument("the file has an assembly"));
        };
        if let Some(lattice) = lattice {
            stage.step(
                "Bars and balls",
                "Each beam of the file is a round bar and each ball sits on a knot. The bars reach a little way into the balls.",
            );
            let size = |end: u32| lattice.balls.iter().find(|ball| ball.point == end).map_or(0.0, |ball| ball.radius);
            let mut bars = Vec::new();
            for beam in &lattice.beams {
                let [from, to] = beam.ends.map(|end| points[end as usize]);
                let way = (to - from) * (1.0 / (to - from).length());
                let [first, last] = beam.ends.map(|end| 0.8 * size(end));
                bars.push(rod(&mut stage.shapes, from + way * first, to - way * last, beam.radii[0])?);
            }
            let balls = lattice.balls.iter();
            let balls = balls.map(|ball| sphere(&mut stage.shapes, points[ball.point as usize], ball.radius));
            let balls = together(&balls.collect::<Result<Vec<_>>>()?)?;
            // Euler: a dome has one face less than a closed ball
            let faces = lattice.beams.len() as f64 - points.len() as f64 + 1.0;
            stage.note("Bars", lattice.beams.len() as f64, "");
            stage.note("Knots", lattice.balls.len() as f64, "");
            stage.proof("Triangles between the bars", faces, "", f64::from(triangles_of(steps)));
            stage.show("Bars", Look::Aluminium, together(&bars)?)?;
            stage.show("Balls", look(lattice.pick.or(thing.pick)), balls)?;
            continue;
        }
        let mesh =
            file::Triangles { points: points.clone(), triangles: triangles.clone(), ..file::Triangles::default() };
        let body = meshes::to_body::flat(&mut stage.shapes, &mesh.mesh(), 1e-3)?;
        let body = moved(&mut stage.shapes, &body, &item.place.unwrap_or(Matrix::IDENTITY))?;
        let look = look(thing.pick);
        match others.iter_mut().find(|other| other.0 == look) {
            Some(other) => other.1.push(body),
            None => others.push((look, vec![body])),
        }
    }

    stage.step(
        "Feet and panels",
        "Closed bodies of triangles, in the colours and at the places that the file gives them.",
    );
    for (look, bodies) in others {
        let name = if look == Look::Black { "Feet".to_string() } else { format!("Panels, {look:?}").to_lowercase() };
        stage.show(name, look, together(&bodies)?)?;
    }
    Ok(())
}

/// How many triangles the dome has: the whole ball has 20 for one step, 80 for two and 180 for three.
fn triangles_of(steps: u32) -> u32 {
    [5, 40, 105][steps as usize - 1]
}
