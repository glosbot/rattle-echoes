// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies filled with a lattice.

use crate::Lattice;
use crate::inside::{FACETS, roughly_inside};
use crate::lattice::planes;
use crate::net::crumbs::sweep;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};

/// The lattice inside a body, with a solid skin of a thickness along its surface, 0 for none.
///
/// `lattice` is below 0 in the material. Its cells stay where they are in space; the body takes its part of them. All
/// faces of the body keep their exact surfaces and their edges, because the mesh of the lattice goes on beyond them and is
/// then cut as [`body::common`] does it. `step` and `limit` are those of [`mesh`](crate::mesh()), for the surfaces inside.
///
/// The result is closed and may hold rooms without a way out, and pieces that hang together with nothing where a lattice is
/// cut off: see [`body::pieces`]. The new surfaces are planes, one for each triangle.
///
/// The surfaces inside, and with them the thickness of the skin, are right to 1.25 times the limit: a triangle that is cut
/// has its middle where `mesh` did not measure it.
///
/// `Refused` when nothing is left of the body, the errors of `mesh`, and `Argument` for a surface body.
pub fn fill_body(
    shapes: &mut Shapes,
    body: &Body,
    lattice: &(dyn Fn(Vec3) -> f64 + Sync),
    skin: f64,
    step: f64,
    limit: f64,
) -> Result<Body> {
    if !(skin.is_finite() && skin >= 0.0) {
        return Err(Error::argument(format!("a lattice in a body: a skin of {skin} mm")));
    }
    if !(step.is_finite() && step > 0.0 && limit.is_finite() && limit > 0.0) {
        return Err(Error::argument("a lattice in a body: the step and the limit have to be above 0"));
    }
    let around = body::measure::bounds(&body.mesh, &Frame::WORLD)?;
    // Beyond the body the mesh goes on a little, but by no round number, so that no side of it lies in a side of the body.
    let margin = 0.317 * step + 2.0 * limit;
    let margin = Vec3::new(margin, margin, margin);
    let (low, high) = (around.min - margin, around.max + margin);
    let far = roughly_inside(shapes, body, limit / 4.0)?;
    let mut made = if skin > 0.0 {
        // Everything outside of the body and near its surface is solid: only the rooms inside have a surface.
        crate::mesh(&|p| lattice(p).min(-far(p) - skin), low, high, step, limit)?
    } else {
        // These triangles are cut, and a cut puts corners where none was measured.
        crate::mesh(lattice, low, high, step, 0.75 * limit)?
    };
    if made.triangles.is_empty() {
        return Err(Error::refused("a lattice in a body: the lattice has no material there"));
    }
    if skin > 2.0 * limit + 2.0 * FACETS {
        return with_rooms(shapes, body, &made, [low, high]);
    }
    clear_of(&mut made, &far, 0.01 * limit)?;
    // All of the lattice on one surface that is none of the design, as `body` knows it from the sides of tools. With a plane
    // for each triangle it would look for places where one of them touches a round face, for each of them anew.
    let plain = shapes.surfaces.len() as u32;
    let mut table = shapes.clone();
    table.surfaces.push(Surface::Plane { frame: Frame::WORLD });
    let count = made.triangles.len();
    let mesh = Mesh { points: made.points, triangles: made.triangles, surfaces: vec![plain; count] };
    let mut filled = body::common(&table, &[body, &Body { mesh, solid: true }])?;
    // A cut can leave a crumb where a corner of the lattice only just comes through a side of the body.
    sweep(&mut filled.mesh.points, &mut filled.mesh.triangles, &mut filled.mesh.surfaces, limit);
    is_in_material(&filled.mesh, plain, lattice, limit, skin, &far)?;
    filled.mesh.surfaces = planes(&filled.mesh, Some(plain), shapes)?;
    if filled.mesh.triangles.is_empty() {
        return Err(Error::refused("a lattice in a body: nothing is left of the body"));
    }
    Ok(filled)
}

/// Moves the corners of a lattice that lie closer than `off` to the surface of the body out to that distance.
///
/// Bars that meet in a side of the body have their edges in it, up to the last digits. Whether such a corner is inside or
/// outside is chance, and a cut between many of them can take the wrong side of a line.
fn clear_of(made: &mut Lattice, far: impl Fn(Vec3) -> f64, off: f64) -> Result<()> {
    for p in &mut made.points {
        let depth = far(*p);
        if depth.abs() < off {
            let up = rise(&far, *p, off).unit().ok_or_else(|| Error::broken("a body without an outside"))?;
            *p = *p + up * (off - depth);
        }
    }
    made.check().map_err(|error| Error::broken(format!("a lattice beside the surface of a body: {error}")))
}

/// How a function changes along x, y and z.
fn rise(function: impl Fn(Vec3) -> f64, p: Vec3, off: f64) -> Vec3 {
    let along = |axis: Vec3| (function(p + axis * off) - function(p - axis * off)) / (2.0 * off);
    Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z))
}

/// Checks that a cut kept only those parts of the outer faces that have material of the lattice, or of the skin.
fn is_in_material(
    mesh: &Mesh,
    plain: u32,
    lattice: &(dyn Fn(Vec3) -> f64 + Sync),
    limit: f64,
    skin: f64,
    far: impl Fn(Vec3) -> f64,
) -> Result<()> {
    for (t, _) in mesh.triangles.iter().zip(&mesh.surfaces).filter(|(_, surface)| **surface != plain) {
        let [a, b, c] = t.map(|corner| mesh.points[corner as usize]);
        let p = (a + b + c) * (1.0 / 3.0);
        let material = |p: Vec3| if skin > 0.0 { lattice(p).min(-far(p) - skin) } else { lattice(p) };
        let value = material(p);
        // Most of them lie well in the material. The others may be as far beside it as the triangles of the lattice are.
        if value > 0.0 && value > 4.0 * limit * rise(material, p, 0.01 * limit).length() {
            return Err(Error::broken(format!(
                "a lattice in a body: the cut left material at {:.3}, {:.3}, {:.3}, where the lattice has none",
                p.x, p.y, p.z
            )));
        }
    }
    Ok(())
}

/// The body with the rooms of a mesh that is solid up to the sides of its box. No room reaches the surface of the body, so
/// nothing has to be cut.
fn with_rooms(shapes: &mut Shapes, body: &Body, made: &Lattice, [low, high]: [Vec3; 2]) -> Result<Body> {
    let is_out =
        |p: Vec3| p.x == low.x || p.y == low.y || p.z == low.z || p.x == high.x || p.y == high.y || p.z == high.z;
    let mut number = vec![u32::MAX; made.points.len()];
    let mut rooms = Lattice::default();
    for t in made.triangles.iter().filter(|t| !t.iter().any(|&corner| is_out(made.points[corner as usize]))) {
        rooms.triangles.push(t.map(|corner| {
            let own = &mut number[corner as usize];
            if *own == u32::MAX {
                *own = rooms.points.len() as u32;
                rooms.points.push(made.points[corner as usize]);
            }
            *own
        }));
    }
    let rooms = rooms.body(shapes).map_err(|error| Error::broken(format!("a lattice in a body: {}", error.text)))?;
    let mut mesh = body.mesh.clone();
    let count = mesh.points.len() as u32;
    mesh.points.extend(rooms.mesh.points);
    mesh.triangles.extend(rooms.mesh.triangles.into_iter().map(|t| t.map(|corner| corner + count)));
    mesh.surfaces.extend(rooms.mesh.surfaces);
    Ok(Body { mesh, solid: true })
}

/// As [`fill_body`], but only the mesh, and the table of surfaces stays as it is.
pub fn fill(
    shapes: &Shapes,
    body: &Body,
    lattice: &(dyn Fn(Vec3) -> f64 + Sync),
    skin: f64,
    step: f64,
    limit: f64,
) -> Result<Lattice> {
    Lattice::of(&fill_body(&mut shapes.clone(), body, lattice, skin, step, limit)?)
}
