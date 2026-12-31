// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Walls of a thickness along a mesh, inside or outside of it or both, and meshes that are larger or smaller all around.
//!
//! 1. Every triangle moves outwards by the distance. Along an outer edge the gap is closed by a round strip and at an outer
//!    corner by a part of a ball; where the sides nearly agree, or meet in an inner edge, they meet in one point
//!    (`raw`, `lift`). Where that would fold a triangle over, all sides go around the inner edges, too. What comes out may
//!    cross itself, wherever the wall is thicker than the room for it.
//! 2. The crossings are resolved exactly ([`crate::unclean`]). A closed skin made this way goes around a place as often as
//!    the ball around that place has pieces in common with the solid, less its holes (L. Guibas, L. Ramshaw, J. Stolfi,
//!    "A kinetic framework for computational geometry", 1983). So the outside is where it goes around not at all, and
//!    false hollows are known by lying nearer than the distance.
//! 3. Where flat triangles leave a gap between a false hollow and the outside, it is filled (`fill`), and once more from 2.
//! 4. Needles that the crossings left behind go (`tidy`), so that rounding cannot make the skin cross itself again.
//! 5. The distance of the new skin from the old one is measured; a wall that is not as thick as asked is no result.

mod fill;
mod lift;
mod raw;
mod tidy;

pub(crate) use lift::lift;

use crate::reduce::ground::{Skin, long, normal};
use crate::reduce::net::{Keep, Net};
use crate::repair::reversed;
use crate::unclean::{Arranged, Groups, touches};
use body::Mesh;
use fill::Filling;
use num::{Error, Result, Vec3};
use raw::{Rounds, in_pieces, raw};
use std::f64::consts::PI;
use tidy::clean as tidied;

/// So many times places that came out too near are filled.
const FILLS: usize = 8;

/// What a new skin does at outer edges and corners. At inner ones its sides always run on until they meet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corners {
    /// It is round: every point of it is exactly as far away as asked.
    #[default]
    Round,
    /// Flat sides run on until they meet. A corner where more than three sides do not meet in one point is refused.
    Sharp,
}

/// A wall. All lengths in millimetres; at least one of the two thicknesses is above 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// How much of the wall lies inside of the mesh.
    pub inside: f64,
    /// How much of it lies outside.
    pub outside: f64,
    /// The outer edges of the new skins.
    pub corners: Corners,
    /// Round edges and corners get flat triangles that lie up to this much inside of the round, and where a skin of many
    /// small triangles bends, the wall may be twice this much thicker or thinner. Flat sides keep the thickness exactly. A
    /// hollow that is only some four times as wide as this is filled.
    pub within: f64,
}

impl Wall {
    /// A wall inside of the mesh, whose outside stays.
    pub fn inside(thickness: f64, within: f64) -> Wall {
        Wall { inside: thickness, outside: 0.0, corners: Corners::Round, within }
    }

    /// A wall around the mesh, with sharp or round outer edges.
    pub fn outside(thickness: f64, corners: Corners, within: f64) -> Wall {
        Wall { inside: 0.0, outside: thickness, corners, within }
    }
}

/// A mesh with a wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Walled {
    /// Closed. It does not cross itself.
    pub mesh: Mesh,
    /// The triangles of the old skin have their old surface numbers. Those of a new skin outside have the numbers of the
    /// triangles below them and this much more, those of a new skin inside twice as much more, and the rims of an open mesh
    /// three times.
    pub step: u32,
    /// The least and the largest distance of the new skin outside from the old one, measured at its corners and in the
    /// middle of its triangles. Sharp corners are farther away. `None` when there is none.
    pub outer: Option<[f64; 2]>,
    /// The same for the new skin inside.
    pub inner: Option<[f64; 2]>,
    /// How many separate hollows a closed mesh got, so 0 for an open one. Where a part of it is thinner than two walls, it
    /// stays solid.
    pub hollows: usize,
}

/// Gives a mesh a wall. A closed mesh becomes hollow (`inside`), or the hollow of a thicker body (`outside`), or lies in
/// the middle of its wall. An open mesh becomes a plate with straight rims, whose outside is where its triangles look.
///
/// Refused: a mesh that crosses itself or has more than two triangles at a side ([`crate::repair`] mends both), wrong
/// lengths, a wall inside that leaves no hollow, one along an open mesh that goes through itself, and sharp corners that
/// do not meet.
pub fn wall(mesh: &Mesh, how: &Wall) -> Result<Walled> {
    let sizes = [how.inside, how.outside];
    let least = sizes.into_iter().filter(|x| *x > 0.0).fold(f64::INFINITY, f64::min);
    if !sizes.iter().all(|x| *x >= 0.0 && x.is_finite()) || !(least < f64::INFINITY) {
        return Err(Error::refused("a wall needs a thickness above 0"));
    }
    if !(how.within > 0.0 && how.within < least / 2.0) {
        return Err(Error::refused("the accuracy of a wall has to be above 0 and less than half of its thickness"));
    }
    let skin = usable(mesh)?;
    let step = mesh.surfaces.iter().max().map_or(0, |most| most + 1);
    if step.checked_mul(4).is_none() {
        return Err(Error::limit("the surface numbers of the mesh are too large"));
    }
    if mesh.check().is_err() {
        return plate(mesh, &skin, how, step);
    }
    let mut parts = Vec::new();
    let (mut outer, mut inner, mut hollows) = (None, None, 0);
    if how.outside > 0.0 {
        let (made, far) = grown(mesh, &skin, how.outside, how)?;
        parts.push(renumbered(made, step));
        outer = Some(far);
    } else {
        parts.push(mesh.clone());
    }
    if how.inside > 0.0 {
        let (made, far) = grown(&reversed(mesh), &skin, how.inside, how)?;
        if made.triangles.is_empty() {
            return Err(Error::refused(format!("a wall of {} mm inside leaves no hollow", how.inside)));
        }
        hollows = pieces(&made).len();
        parts.push(renumbered(made, 2 * step));
        inner = Some(far);
    } else {
        hollows += pieces(mesh).len();
        parts.push(reversed(mesh));
    }
    Ok(Walled { mesh: heap(&parts), step, outer, inner, hollows })
}

/// The mesh of all points that are not farther than `distance` from a solid, or for a distance below 0 of all points
/// inside that are farther than that from its skin. Each triangle has the surface number of one of those that it comes
/// from. `within` and what is refused as for a [`Wall`]; nothing left of the solid is refused, too.
pub fn offset(mesh: &Mesh, distance: f64, corners: Corners, within: f64) -> Result<Mesh> {
    if !(distance != 0.0 && distance.is_finite() && within > 0.0 && within < distance.abs() / 2.0) {
        return Err(Error::refused("an offset needs a distance other than 0, and an accuracy below half of it"));
    }
    let skin = usable(mesh)?;
    mesh.check().map_err(|why| Error::refused(format!("only a closed mesh gets larger or smaller: {why}")))?;
    let how = Wall { inside: 0.0, outside: distance.abs(), corners, within };
    if distance > 0.0 {
        return Ok(grown(mesh, &skin, distance, &how)?.0);
    }
    let (made, _) = grown(&reversed(mesh), &skin, -distance, &how)?;
    if made.triangles.is_empty() {
        return Err(Error::refused(format!("nothing is left of a solid that gets {} mm smaller", -distance)));
    }
    Ok(reversed(&made))
}

/// The skin of a mesh that can get a wall.
fn usable(mesh: &Mesh) -> Result<Skin> {
    crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
    if mesh.triangles.is_empty() {
        return Err(Error::refused("an empty mesh has no wall"));
    }
    if let Some(touch) = touches(mesh)?.first() {
        let p = mesh.points[mesh.triangles[touch.triangles[0] as usize][0] as usize];
        return Err(Error::refused(format!(
            "the mesh crosses or touches itself near ({}, {}, {}); repair it first",
            p.x, p.y, p.z
        )));
    }
    if mesh.check().is_ok() && size(mesh) <= 0.0 {
        return Err(Error::refused("the mesh is inside out; turn it with `repair`"));
    }
    // Two triangles at a side run it in opposite ways
    Net::new(mesh, Keep { sharp: PI, groups: false })?;
    Skin::new(mesh)
}

/// The skin `distance` before a closed one, on the side to which it looks, and how far it lies away. It may be empty when
/// the skin looks inwards.
fn grown(mesh: &Mesh, skin: &Skin, distance: f64, how: &Wall) -> Result<(Mesh, [f64; 2])> {
    let (made, clean) = raw(mesh, distance, how.corners, how.within, Rounds::Needed)?;
    if clean {
        let (parts, far, near) = sorted(&made, skin, distance, how);
        if near.is_empty() {
            return checked(only(&made, &parts), far, distance, how);
        }
    }
    match (untangled(made, mesh, skin, distance, how), how.corners) {
        // All rounds make many more triangles, so they come only where the others do not do
        (Err(_), Corners::Round) => {
            untangled(raw(mesh, distance, how.corners, how.within, Rounds::All)?.0, mesh, skin, distance, how)
        }
        (made, _) => made,
    }
}

/// What is left of a raw skin that crosses itself.
fn untangled(made: Mesh, mesh: &Mesh, skin: &Skin, distance: f64, how: &Wall) -> Result<(Mesh, [f64; 2])> {
    let outwards = size(mesh) > 0.0;
    // Sharp corners reach farther than the distance, where the skin of the moved sides alone could miss a place
    let pieces = match how.corners {
        Corners::Round => vec![made],
        Corners::Sharp => in_pieces(mesh, distance, how.within)?.to_vec(),
    };
    let mut filling = Filling::new(mesh, skin, distance, how.within)?;
    let mut near: Vec<Vec3> = Vec::new();
    for round in 0..FILLS {
        let all: Vec<&Mesh> = pieces.iter().chain([filling.mesh()]).filter(|mesh| !mesh.triangles.is_empty()).collect();
        let solid = Arranged::new(&all)?.solid(|turns| {
            let is_near = turns[1..].iter().any(|&n| n != 0);
            if outwards { turns[0] != 0 || is_near } else { turns[0] == -1 && !is_near }
        })?;
        // What the rooms gave looks outwards from the hollow, and so away from the wall
        let solid = tidied(if outwards { solid } else { reversed(&solid) }, how.within)?;
        let (parts, far, places) = sorted(&solid, skin, distance, how);
        if places.is_empty() {
            return checked(tidied(only(&solid, &parts), how.within)?, far, distance, how);
        }
        // Where filling does not help, it is something else that is wrong
        let helps = round < 4 || places.len() < near.len();
        near = places;
        let mut is_new = false;
        for &place in &near {
            is_new |= filling.add(place)?;
        }
        if !is_new || !helps {
            break;
        }
    }
    let place = near.first().copied().unwrap_or(Vec3::ZERO);
    Err(Error::broken(format!(
        "a wall is too thin near ({}, {}, {}); another accuracy may help",
        place.x, place.y, place.z
    )))
}

/// Refuses a new skin that lies too far away.
fn checked(solid: Mesh, far: [f64; 2], distance: f64, how: &Wall) -> Result<(Mesh, [f64; 2])> {
    if how.corners == Corners::Round && far[1] > distance + loose(distance, how) {
        return Err(Error::broken(format!("a wall of {distance} mm became {} mm thick", far[1])));
    }
    Ok((solid, far))
}

/// By how much a wall may be too thin or too thick.
fn loose(distance: f64, how: &Wall) -> f64 {
    2.0 * how.within + 1e-9 * distance
}

/// The parts of a new skin that are no false hollows, their least and largest distance, and the places where they lie too
/// near.
fn sorted(solid: &Mesh, skin: &Skin, distance: f64, how: &Wall) -> (Vec<Vec<u32>>, [f64; 2], Vec<Vec3>) {
    let loose = loose(distance, how);
    let mut parts = Vec::new();
    let mut far = [f64::INFINITY, 0.0f64];
    let mut places = Vec::new();
    for part in pieces(solid) {
        let (mut near, mut area) = (0.0, 0.0);
        let mut own = [f64::INFINITY, 0.0f64];
        let mut here = Vec::new();
        for &t in &part {
            let corners = place_of(solid, t);
            let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
            let size = long(normal(corners));
            area += size;
            for (i, p) in [middle].into_iter().chain(corners).enumerate() {
                let away = skin.foot(p).distance;
                own = [own[0].min(away), own[1].max(away)];
                if away < distance - loose {
                    here.push(p);
                    near += if i == 0 { size } else { 0.0 };
                }
            }
        }
        // A false hollow lies nearer everywhere, and one that is thinner than the accuracy is none
        let room = crate::unclean::six_volumes(part.iter().map(|&t| place_of(solid, t))).abs() / 6.0;
        if near > 0.5 * area || room <= loose * area / 2.0 {
            continue;
        }
        places.extend(here);
        far = [far[0].min(own[0]), far[1].max(own[1])];
        parts.push(part);
    }
    (parts, far, places)
}

/// A wall along an open mesh.
fn plate(mesh: &Mesh, skin: &Skin, how: &Wall, step: u32) -> Result<Walled> {
    let mut all = Mesh { points: mesh.points.clone(), ..Mesh::default() };
    for (distance, own, more) in [(how.outside, mesh.clone(), step), (how.inside, reversed(mesh), 2 * step)] {
        if distance == 0.0 {
            // The old skin is this side of the plate
            all.triangles.extend(&own.triangles);
            all.surfaces.extend(&own.surfaces);
            continue;
        }
        let (mut side, _) = raw(&own, distance, how.corners, how.within, Rounds::Needed)?;
        // The border is the same for both sides; `raw` gives those points first
        let first = all.points.len() as u32;
        let old = mesh.points.len() as u32;
        let is_rim = |t: &[u32; 3]| t.iter().any(|&p| p < old);
        for (t, surface) in side.triangles.iter().zip(&mut side.surfaces) {
            *surface += if is_rim(t) { 3 * step } else { more };
        }
        let name = |p: u32| if p < old { p } else { p - old + first };
        all.points.extend(&side.points[old as usize..]);
        all.triangles.extend(side.triangles.iter().map(|t| t.map(name)));
        all.surfaces.extend(&side.surfaces);
    }
    let mut made = only(&all, &[(0..all.triangles.len() as u32).collect()]);
    if !touches(&made)?.is_empty() {
        made = tidied(Arranged::new(&[&made])?.solid(|turns| turns[0] > 0)?, how.within)?;
    }
    let mut fars = [[f64::INFINITY, 0.0f64]; 2];
    for (t, &surface) in made.triangles.iter().zip(&made.surfaces) {
        let side = match surface / step {
            1 => 0,
            2 => 1,
            _ => continue,
        };
        let distance = [how.outside, how.inside][side];
        let corners = t.map(|p| made.points[p as usize]);
        let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
        let away = skin.foot(middle).distance;
        if away < distance - 2.0 * how.within - 1e-9 * distance {
            return Err(Error::refused(format!(
                "a wall of {distance} mm along the open mesh goes through itself near ({}, {}, {})",
                middle.x, middle.y, middle.z
            )));
        }
        let all = corners.map(|p| skin.foot(p).distance);
        let (low, high) = all.into_iter().fold((away, away), |(low, high), x| (low.min(x), high.max(x)));
        fars[side] = [fars[side][0].min(low), fars[side][1].max(high)];
    }
    made.check().map_err(|why| Error::broken(format!("a wall along an open mesh is not sound: {why}")))?;
    let far = |side: usize| (fars[side][1] > 0.0).then_some(fars[side]);
    Ok(Walled { step, outer: far(0), inner: far(1), hollows: 0, mesh: made })
}

fn place_of(mesh: &Mesh, t: u32) -> [Vec3; 3] {
    mesh.triangles[t as usize].map(|p| mesh.points[p as usize])
}

/// Six times the volume.
fn size(mesh: &Mesh) -> f64 {
    crate::unclean::six_volumes(mesh.triangles.iter().map(|t| t.map(|p| mesh.points[p as usize])))
}

fn renumbered(mut mesh: Mesh, more: u32) -> Mesh {
    mesh.surfaces.iter_mut().for_each(|surface| *surface += more);
    mesh
}

/// The triangles in groups that hang together by their sides.
fn pieces(mesh: &Mesh) -> Vec<Vec<u32>> {
    let mut groups = Groups::new(mesh.triangles.len());
    for (t, beside) in crate::reduce::ground::beside(&mesh.triangles).iter().enumerate() {
        beside.iter().filter(|&&other| other != u32::MAX).for_each(|&other| groups.join(t as u32, other));
    }
    let mut parts = std::collections::BTreeMap::new();
    for t in 0..mesh.triangles.len() as u32 {
        parts.entry(groups.of(t)).or_insert_with(Vec::new).push(t);
    }
    parts.into_values().collect()
}

/// Only some triangles and their points.
fn only(mesh: &Mesh, parts: &[Vec<u32>]) -> Mesh {
    let mut names = vec![u32::MAX; mesh.points.len()];
    let mut made = Mesh::default();
    for &t in parts.iter().flatten() {
        made.triangles.push(mesh.triangles[t as usize].map(|p| {
            let name = &mut names[p as usize];
            if *name == u32::MAX {
                *name = made.points.len() as u32;
                made.points.push(mesh.points[p as usize]);
            }
            *name
        }));
        made.surfaces.push(mesh.surfaces[t as usize]);
    }
    made
}

fn heap(meshes: &[Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for mesh in meshes {
        let first = all.points.len() as u32;
        all.points.extend(&mesh.points);
        all.triangles.extend(mesh.triangles.iter().map(|t| t.map(|p| p + first)));
        all.surfaces.extend(&mesh.surfaces);
    }
    all
}
