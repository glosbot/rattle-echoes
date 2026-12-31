// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Round between faces.

mod bearing_block;
mod heat_sink;
mod shelf_bracket;

use crate::{Example, Look, Stage};
use echoes_kernel::{Body, Error, Matrix, Result, Shapes, Topology, Vec3, face::open_face, moved, topology};
use std::ops::Range;

pub(super) const ABOUT: &str = "Rounds faces instead of single edges: a whole face becomes round, a ball lies between two \
                                faces over whatever is between them, or a rule says which edges are meant.";

pub(super) const EXAMPLES: &[Example] = &[heat_sink::EXAMPLE, shelf_bracket::EXAMPLE, bearing_block::EXAMPLE];

/// The number of the flat face that looks in this direction and lies at this distance from the origin along it.
fn flat(shapes: &Shapes, topology: &Topology, out: Vec3, level: f64) -> Result<u32> {
    let fits = |face: &echoes_kernel::Face| {
        let surface = &shapes.surfaces[face.surface as usize];
        let foot = surface.nearest(face.centre);
        let normal = surface.normal(foot.u, foot.v).unwrap_or(Vec3::ZERO);
        let normal = if face.reversed { -normal } else { normal };
        normal.dot(out) > 0.999_999 && (face.centre.dot(out) - level).abs() < 1e-6
    };
    let found = (0..).zip(&topology.faces).find(|(_, face)| fits(face));
    found.map(|(number, _)| number).ok_or_else(|| Error::argument(format!("no flat face at {level}")))
}

/// Shows a copy of a body beside it as loose skins, so that each set of faces has its own colour. A set takes the faces
/// whose surfaces were made while the count of surfaces went through its range; all others get the look `rest`.
fn painted(
    stage: &mut Stage,
    name: &str,
    body: &Body,
    by: Vec3,
    rest: Look,
    sets: &[(&str, Look, Range<usize>)],
) -> Result<()> {
    let faces = topology(&stage.shapes, body)?;
    let mut left: Vec<u32> = (0..faces.faces.len() as u32).collect();
    let mut skins = Vec::new();
    for (what, look, range) in sets {
        let new = |face: &u32| range.contains(&(faces.faces[*face as usize].surface as usize));
        let (own, other) = left.into_iter().partition(new);
        skins.push((*what, *look, own));
        left = other;
    }
    skins.push(("other faces", rest, left));
    for (what, look, own) in skins {
        let others: Vec<u32> = (0..faces.faces.len() as u32).filter(|face| !own.contains(face)).collect();
        let skin = open_face(body, &faces, &others)?;
        let aside = Matrix { origin: by, ..Matrix::IDENTITY };
        let skin = moved(&mut stage.shapes, &skin, &aside)?;
        stage.show(format!("{name}: {what}"), look, skin)?;
    }
    Ok(())
}
