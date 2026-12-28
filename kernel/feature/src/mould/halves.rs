// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A block divided into the two halves of a mould.

use super::parting::Parting;
use super::sheet::{compact, sheet};
use super::undercut::{Undercut, undercuts};
use body::measure::{Place, Tree};
use body::{Body, Mesh, Shapes, cut, split, topology};
use num::{Error, Result, Vec3};

/// The two halves of a mould. Together with the part they fill the block.
#[derive(Clone, Debug, PartialEq)]
pub struct Halves {
    /// The half that opens along the pull, often called the cavity.
    pub front: Body,
    /// The half that opens against it, often called the core.
    pub back: Body,
}

/// Divides a block around a part into the two halves of a mould. Let the part grow by its shrinkage before.
///
/// Without `own` the halves meet in the [`parting_surface`](super::parting_surface). `own` is a surface body that looks along the
/// pull, begins on the part or in it, and reaches to the outside of the block; it has to close the holes of the part, too. A
/// surface with which one half would hold itself on the part is refused.
pub fn split_mould(shapes: &mut Shapes, parting: &Parting, block: &Body, own: Option<&Body>) -> Result<Halves> {
    if !block.solid || block.mesh.triangles.is_empty() {
        return Err(Error::refused("a mould is made from a solid block"));
    }
    let halves = if let Some(own) = own {
        let hollow = cut(shapes, block, &[&parting.body])?;
        let [back, front] = split(shapes, &hollow, own)?;
        Halves { front, back }
    } else {
        // Faces and parting surface together are a skin that divides the whole block, once with the upper side of the part
        // and once with its lower side. So neither cut runs along a face that is there already.
        let between = sheet(shapes, parting, block)?;
        let skin = |front: bool| {
            let mut skin: Mesh = between.clone();
            let part = &parting.body.mesh;
            for (face, _) in parting.front.iter().enumerate().filter(|(_, own)| **own == front) {
                for t in &parting.topology.faces[face].triangles {
                    let [a, b, c] = part.triangles[*t as usize];
                    skin.triangles.push(if front { [a, b, c] } else { [a, c, b] });
                    skin.surfaces.push(part.surfaces[*t as usize]);
                }
            }
            Body { mesh: compact(skin), solid: false }
        };
        let [_, front] = split(shapes, block, &skin(true))?;
        let [back, _] = split(shapes, block, &skin(false))?;
        Halves { front, back }
    };
    let part = Tree::new(&parting.body.mesh)?;
    for (half, name) in [(&halves.front, "front"), (&halves.back, "back")] {
        if half.mesh.triangles.is_empty() {
            return Err(Error::refused(format!("nothing of the block is left for the {name} half")));
        }
        check(shapes, half, parting.pull, &part, name)?;
    }
    Ok(halves)
}

/// A half that lies on both sides of the part holds it. Undercuts of the block itself do not matter.
fn check(shapes: &Shapes, half: &Body, pull: Vec3, part: &Tree, name: &str) -> Result<()> {
    let faces = topology(shapes, half)?;
    let holds =
        |undercut: &&Undercut| part.place(undercut.place + pull * (undercut.gap / 2.0), 0.0) == Some(Place::Inside);
    match undercuts(shapes, half, &faces, pull)?.iter().find(holds) {
        None => Ok(()),
        Some(worst) => {
            let p = worst.place;
            let place = format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z);
            Err(Error::refused(format!("the {name} half of the mould does not open: it holds the part at {place}")))
        }
    }
}
