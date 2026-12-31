// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Work on the faces of a body. A face that is pushed or leans keeps its name; the inner side that a shell gives to a face is
//! `#5.in(…)`.

use super::places::{plane, with_all};
use crate::names::places;
use crate::{Kind, Mark, MarkName, Named, Operation, Setting, Use, Work};
use feature::{Around, Draft, Shell, Slant, delete_face, draft, offset_face, shell};
use geom::Frame;
use num::{Error, Result, Vec3};

pub(super) fn all() -> Vec<Operation> {
    let faces =
        |key, about, make: fn(&mut Work) -> Result<()>| {
            Operation::new(key, about, make)
                .with(Setting::new("body", "Body", Kind::Body(Use::Change)))
                .with(Setting::new("faces", "Faces", Kind::Faces))
        };
    vec![
        faces("shell", "Hollows a solid; the chosen faces are taken away.", hollow)
            .with(Setting::length("inside", "Wall into the solid", 1.0).from(0.0))
            .with(Setting::length("outside", "Wall out of the solid", 0.0).from(0.0)),
        faces("offset face", "Pushes or pulls faces along their normal.", pushed).with(Setting::new(
            "distance",
            "Out of the body, or into it below 0",
            Kind::Length,
        )),
        faces("remove face", "Takes faces away and closes the gap with their neighbours.", removed),
        with_all(
            faces("draft", "Leans walls, around the line where they meet a plane.", leant)
                .with(Setting::new("angle", "How far they lean", Kind::Angle).between(-89.0, 89.0)),
            [
                Setting::choice("plane", "Plane across the pull", &["xy", "xz", "yz"]),
                Setting::length("height", "Height of the plane", 0.0),
                Setting::switch("back", "The pull goes against its normal", false),
            ],
        ),
    ]
}

/// Places on a face with the normals out of the body there.
fn with_normals(work: &Work, body: &Named, face: u32) -> Vec<(Vec3, Vec3)> {
    let face = &body.topology.faces[face as usize];
    let surface = &work.shapes.surfaces[face.surface as usize];
    let one = |p: Vec3| {
        let foot = surface.nearest(p);
        let normal = surface.normal(foot.u, foot.v)?;
        Some((surface.point(foot.u, foot.v), if face.reversed { -normal } else { normal }))
    };
    places(&body.body, face).into_iter().filter_map(one).collect()
}

fn hollow(work: &mut Work) -> Result<()> {
    let (name, body) = work.body("body")?;
    let open = work.faces_of("faces", &name)?;
    let (inside, outside) = (work.number("inside")?, work.number("outside")?);
    let step = Shell { open: &open, inside, outside, ..Shell::default() };
    let made = shell(&mut work.shapes, &body.body, &body.topology, &step)?;
    let mut marks = Vec::new();
    for face in (0..body.names.len() as u32).filter(|face| !open.contains(face)) {
        let spots = with_normals(work, &body, face);
        let at = |far: f64| spots.iter().map(|(p, normal)| *p + *normal * far).collect::<Vec<_>>();
        let names = &body.names[face as usize];
        if inside > 0.0 {
            let role = format!("in({})", names.join("+"));
            marks.push(Mark { points: at(-inside), name: MarkName::Role(role), loose: true });
        }
        if outside > 0.0 {
            marks.push(Mark::same(names, at(outside)));
            if inside == 0.0 {
                // What was the outside is the inner skin now
                continue;
            }
        }
    }
    let made = if inside == 0.0 {
        // The old skin is the inner one, and the new one has its names: nothing may keep them by its place
        let marks: Vec<Mark> = marks
            .into_iter()
            .chain((0..body.names.len() as u32).filter(|face| !open.contains(face)).map(|face| {
                let points = with_normals(work, &body, face).into_iter().map(|(p, _)| p).collect();
                let role = format!("in({})", body.names[face as usize].join("+"));
                Mark { points, name: MarkName::Role(role), loose: true }
            }))
            .collect();
        work.fresh(made, &marks)?
    } else {
        work.after(made, &[&body], &marks)?
    };
    work.put(&name, made)
}

fn pushed(work: &mut Work) -> Result<()> {
    let (name, body) = work.body("body")?;
    let faces = work.faces_of("faces", &name)?;
    let distance = work.number("distance")?;
    if faces.is_empty() {
        return Err(Error::argument("no face was chosen"));
    }
    if distance == 0.0 {
        return work.put(&name, (*body).clone());
    }
    let step: Vec<(u32, f64)> = faces.iter().map(|face| (*face, distance)).collect();
    let made = offset_face(&mut work.shapes, &body.body, &body.topology, &step)?;
    let mark = |face: &u32| {
        let spots = with_normals(work, &body, *face);
        Mark::same(&body.names[*face as usize], spots.iter().map(|(p, normal)| *p + *normal * distance).collect())
    };
    let marks: Vec<Mark> = faces.iter().map(mark).collect();
    let made = work.after(made, &[&body], &marks)?;
    work.put(&name, made)
}

fn removed(work: &mut Work) -> Result<()> {
    let (name, body) = work.body("body")?;
    let faces = work.faces_of("faces", &name)?;
    if faces.is_empty() {
        return Err(Error::argument("no face was chosen"));
    }
    let made = delete_face(&mut work.shapes, &body.body, &body.topology, &faces)?;
    let made = work.after(made, &[&body], &[])?;
    work.put(&name, made)
}

fn leant(work: &mut Work) -> Result<()> {
    let (name, body) = work.body("body")?;
    let faces = work.faces_of("faces", &name)?;
    let angle = work.number("angle")?;
    if faces.is_empty() {
        return Err(Error::argument("no face was chosen"));
    }
    let frame = plane(work.text("plane")?);
    let frame = Frame { origin: frame.origin + frame.z * work.number("height")?, ..frame };
    let pull = if work.is_on("back")? { -frame.z } else { frame.z };
    let step = Draft { faces: &faces, pull, around: Around::Plane(&frame), slant: Slant::Whole(angle), tangent: false };
    let made = draft(&mut work.shapes, &body.body, &body.topology, &step)?;
    // Where a wall meets the plane it stays: from each place one goes there along the wall
    let mut marks = Vec::new();
    for face in &faces {
        let hinge = |(p, normal): (Vec3, Vec3)| {
            let along = pull - normal * normal.dot(pull);
            let steep = along.dot(pull);
            (steep > 1e-9).then(|| p - along * ((p - frame.origin).dot(pull) / steep))
        };
        let points: Vec<Vec3> = with_normals(work, &body, *face).into_iter().filter_map(hinge).collect();
        marks.push(Mark::same(&body.names[*face as usize], points));
    }
    let made = work.after(made, &[&body], &marks)?;
    work.put(&name, made)
}
