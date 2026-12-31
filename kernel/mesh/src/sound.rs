// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether the numbers of a mesh can be followed.

use body::Mesh;

/// What is wrong with the numbers, as the end of a sentence: every triangle needs a surface and three corners that are
/// there, every point three finite numbers.
pub(crate) fn sound(mesh: &Mesh) -> Result<(), String> {
    if mesh.triangles.len() != mesh.surfaces.len() {
        return Err(format!("has {} triangles, but {} surfaces for them", mesh.triangles.len(), mesh.surfaces.len()));
    }
    let count = mesh.points.len();
    if let Some(i) = mesh.triangles.iter().position(|t| t.iter().any(|&corner| corner as usize >= count)) {
        return Err(format!("has a corner in triangle {i} that is not there"));
    }
    // Beyond 1e150 products of three numbers have no end
    match mesh.points.iter().position(|p| ![p.x, p.y, p.z].iter().all(|x| x.abs() < 1e150)) {
        Some(i) => Err(format!("has a point {i} that is no place")),
        None => Ok(()),
    }
}
