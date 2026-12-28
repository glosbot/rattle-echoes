// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What is done to the Lid and the shell of the base: a list of pieces to put on and to take away.

use crate::base::Base;
use crate::flat::both_sides;
use crate::shapes::Shape;
use crate::solids::{Bench, volume};
use cad::{BRepBody, Result, Stop};

/// One step: a piece that is put on or taken away.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    name: String,
    adds: bool,
    piece: Shape,
}

impl Change {
    /// Puts a piece on.
    pub fn add(name: impl Into<String>, piece: Shape) -> Change {
        Change { name: name.into(), adds: true, piece }
    }

    /// Takes a piece away.
    pub fn remove(name: impl Into<String>, piece: Shape) -> Change {
        Change { name: name.into(), adds: false, piece }
    }
}

/// How the pieces meet the part.
#[derive(Clone, Copy, Debug)]
pub struct Overlap {
    /// How far a cut reaches past what it takes away.
    pub margin: f64,
    /// How far a new piece reaches into what is there.
    pub fuse: f64,
}

/// Does the changes one after the other. Each has to change the volume by more than `least` in its own direction, and
/// in the end the part has to be one solid piece.
pub fn apply(bench: &Bench, part: &BRepBody, changes: &[Change], least: f64) -> Result<()> {
    for Change { name, adds, piece } in changes {
        let before = volume(part)?;
        let tool = piece.build(bench)?;
        if *adds {
            bench.join(part, &tool)?;
        } else {
            bench.cut(part, &tool)?;
        }
        let gained = volume(part)? - before;
        if if *adds { gained <= least } else { gained >= -least } {
            let expected = if *adds { "addition" } else { "removal" };
            return Err(Stop::runtime(format!(
                "IceFinder_v0 Lid op '{name}' changed the volume by {gained:.5} mm3 ({expected} expected): the tool missed"
            )));
        }
    }
    if !part.is_solid()? || part.lumps()?.count()? != 1 {
        let (solid, lumps) = (part.is_solid()?, part.lumps()?.count()?);
        let solid = if solid { "True" } else { "False" };
        return Err(Stop::runtime(format!("IceFinder_v0 Lid: result isSolid={solid} lumps={lumps}")));
    }
    Ok(())
}

/// Takes the bed of the old controller off the Lid. The new one is on a board of its own.
///
/// Along the ray and across it is exact: one side lies in a plane with a hook of the drawer's guide, which stays.
pub fn without_xiao_bed(base: &Base, margin: f64) -> Result<Change> {
    let bed = base.extra("xiao_lid")?;
    let ray = crate::flat::Ray::at(bed.number("deg")?);
    let z = [base.lid_face, bed.number("z_top")? + margin];
    let block = Shape::block(ray, bed.span("r")?, both_sides(bed.number("s_half")?), z)?;
    Ok(Change::remove("remove XIAO pad + side walls", block))
}

/// Takes the cradle of the wired MODE button off the Lid. The ring that goes into the bore stays as it is.
pub fn without_button_cradle(base: &Base, margin: f64) -> Result<[Change; 2]> {
    let cradle = base.extra("button_base_lid")?;
    let foot = cradle.number("buttress_R_foot")? - margin;
    let s = both_sides(cradle.number("cradle_s_half")? + margin);
    let [lip_inner, lip_outer] = base.lip;
    let above = [base.lip_top, cradle.number("z_top")? + margin];
    let below = [base.lid_face, base.lip_top];
    Ok([
        Change::remove(
            "remove MODE cradle above the lip top",
            Shape::block(base.mode, [foot, lip_outer + margin], s, above)?,
        ),
        Change::remove(
            "remove MODE cradle inside the lip ring",
            Shape::block_within(base.mode, [foot, lip_inner + 1.0], s, below, Some([0.0, lip_inner]))?,
        ),
    ])
}

/// Takes the raised field around the wired button off the shell, exactly down to the round outside.
pub fn without_button_field(base: &Base, margin: f64) -> Result<Change> {
    let button = base.extra("button_base_shell")?;
    let r = [base.outer - 1.0, button.number("boss_R.1")? + 1.0];
    let z = [base.shell_rear - margin, button.number("boss_z_od_top")? + margin];
    let s = both_sides(button.number("boss_D_r")? + margin);
    let field = Shape::block_within(base.mode, r, s, z, Some([base.outer, r[1]]))?;
    Ok(Change::remove("remove the base button boss (outside the OD)", field))
}
