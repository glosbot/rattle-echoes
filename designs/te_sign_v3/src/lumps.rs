// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A body that a cut left in more than one lump.

use crate::body::is_piece_of;
use cad::*;

/// The lumps that carry the name of a body, or that name with a number that Fusion put behind it.
#[track_caller]
pub fn lumps(component: &Component, name: &str) -> Result<Vec<BRepBody>> {
    let mut lumps = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if is_piece_of(&body, name)? {
            lumps.push(body);
        }
    }
    Ok(lumps)
}

/// The same lumps with their volumes, the largest first.
#[track_caller]
pub fn by_volume(lumps: Vec<BRepBody>) -> Result<Vec<(f64, BRepBody)>> {
    let mut sorted = Vec::new();
    for lump in lumps {
        sorted.push((lump.volume()?, lump));
    }
    sorted.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(sorted)
}

/// Removes all lumps of a body but this one, which gets the name for itself. A feature removes them, because a body cannot
/// be deleted in a design with a history. None when the lump is gone too.
#[track_caller]
pub fn keep_only(component: &Component, name: &str, keep: &BRepBody) -> Result<Option<BRepBody>> {
    let kept = format!("{name}__keep__");
    keep.set_name(&kept)?;
    let removes = component.features()?.remove_features()?;
    // Each removal makes the list of the bodies anew.
    while let Some(other) = lumps_but(component, name, &kept)?.first() {
        removes.add(other)?;
    }
    let mut found = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if body.name()? == kept {
            found.push(body);
        }
    }
    let found = found.into_iter().next();
    if let Some(body) = &found {
        body.set_name(name)?;
    }
    Ok(found)
}

#[track_caller]
fn lumps_but(component: &Component, name: &str, kept: &str) -> Result<Vec<BRepBody>> {
    let mut others = Vec::new();
    for body in component.b_rep_bodies()?.items()? {
        if is_piece_of(&body, name)? && body.name()? != kept {
            others.push(body);
        }
    }
    Ok(others)
}
