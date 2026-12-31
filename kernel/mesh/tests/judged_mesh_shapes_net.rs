// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fewer, even and smoother triangles, and the distance between two meshes, against OpenCascade and OpenSCAD. The meshes
//! are read from the case file. What has flat sides becomes a body with flat faces, which is measured.
//! `judged.rs` finds the case files by CARGO_MANIFEST_DIR; our build sets it for tests whose own folder names it, as here.

use body::{Mesh, Shapes};
use judged::{Case, Ours};
use mesh::even::{Even, even, quality};
use mesh::reduce::{Reduce, apart, reduce};
use mesh::smooth::{Smooth, Way, smooth};
use mesh::to_body::flat;
use num::{Error, Result, Vec3};
use std::collections::{HashMap, HashSet};

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

fn mesh_of(case: &Case, points: &str, triangles: &str) -> Mesh {
    let points = case.rows(points).iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let triangles: Vec<[u32; 3]> = case.rows(triangles).iter().map(|t| [t[0], t[1], t[2]].map(|i| i as u32)).collect();
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

/// Every triangle in four, by the middles of its sides.
fn halved(mesh: &Mesh) -> Mesh {
    let mut made = Mesh { points: mesh.points.clone(), ..Mesh::default() };
    let mut middles = HashMap::new();
    for t in &mesh.triangles {
        let m = [0, 1, 2].map(|k| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *middles.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                made.points.push((mesh.points[a as usize] + mesh.points[b as usize]) / 2.0);
                made.points.len() as u32 - 1
            })
        });
        made.triangles.extend([[t[0], m[0], m[2]], [m[0], t[1], m[1]], [m[2], m[1], t[2]], m]);
    }
    made.surfaces = vec![0; made.triangles.len()];
    made
}

/// Moves the points in the middle of flat sides out and in, by turns, so that no volume is won or lost: on each side as
/// many out as in, and all have triangles of one size around them.
fn bumpy(mesh: &Mesh, high: f64) -> Mesh {
    let mut ups = vec![Some(Vec3::ZERO); mesh.points.len()];
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let across = (b - a).cross(c - a);
        for &p in t {
            let up = &mut ups[p as usize];
            // The sum of all directions, as long as they are the same one
            *up = up
                .filter(|old| old.cross(across).length() < 1e-6 * old.length() * across.length() || *old == Vec3::ZERO);
            *up = up.map(|old| old + across);
        }
    }
    let mut made = mesh.clone();
    // One that waits for a partner on the same side with triangles of the same size
    let mut waiting: Vec<(Vec3, f64, usize)> = Vec::new();
    for (i, up) in ups.iter().enumerate() {
        let Some((up, unit)) = up.and_then(|up| Some((up, up.unit()?))) else { continue };
        let height = unit.dot(mesh.points[i]);
        let same = |(other, high, _): &(Vec3, f64, usize)| {
            (*other - up).length() < 1e-6 * up.length() && (high - height).abs() < 1e-6 * up.length().sqrt()
        };
        match waiting.iter().position(same) {
            Some(at) => {
                let (_, _, partner) = waiting.swap_remove(at);
                made.points[i] = made.points[i] + unit * high;
                made.points[partner] = made.points[partner] - unit * high;
            }
            None => waiting.push((up, height, i)),
        }
    }
    made
}

/// The mesh as a body with flat faces, measured.
fn measured(mesh: &Mesh, near: f64) -> Result<Ours> {
    mesh.check().map_err(|why| Error::broken(format!("the mesh is not sound: {why}")))?;
    let mut shapes = Shapes::default();
    let body = flat(&mut shapes, mesh, near)?;
    ours::body(&shapes, &body)
}

fn way_of(case: &Case) -> Result<Way> {
    match case.word("manner") {
        "gentle" => Ok(Way::Gentle),
        "strong" => Ok(Way::Strong),
        "flats" => Ok(Way::Flats),
        word => Err(Error::argument(format!("an unknown way: {word}"))),
    }
}

/// An operation that did not do its work is a fault, although the body may be the right one.
fn need(is_so: bool, what: String) -> Result<()> {
    if is_so { Ok(()) } else { Err(Error::broken(what)) }
}

fn made(case: &Case) -> Result<Ours> {
    if case.word("op") == "apart_empty" {
        let empty = Mesh::default();
        return apart(&empty, &empty, 1e-3).map(|_| Ours::default());
    }
    let mut mesh = mesh_of(case, "points", "tris");
    if case.word("op") == "apart" {
        let found = apart(&mesh, &mesh_of(case, "points2", "tris2"), 1e-7)?;
        return Ok(Ours::numbers(&[("there", found.there), ("back", found.back)]));
    }
    for _ in 0..case.number("halves") as usize {
        mesh = halved(&mesh);
    }
    let sharp = case.number("sharp").to_radians();
    match case.word("op") {
        "reduce" => {
            let within = case.number("within");
            let made = reduce(&mesh, &Reduce { sharp, ..Reduce::within(within) })?;
            let (count, fewest) = (made.mesh.triangles.len(), case.number("fewest") as usize);
            need(count == fewest, format!("{count} triangles are left where {fewest} do"))?;
            need(made.apart.most() <= within, format!("{:?} is too far", made.apart))?;
            measured(&made.mesh, case.number("flat"))
        }
        "even" => {
            let (length, within) = (case.number("length"), case.number("within"));
            let made = even(&mesh, &Even { sharp, ..Even::new(length, within) })?;
            let good = quality(&made.mesh)?;
            need(made.apart.most() <= within, format!("{:?} is too far", made.apart))?;
            need(good.least >= case.number("least").to_radians(), format!("an angle is too small: {good:?}"))?;
            need(good.sides[1] <= 1.8 * length && good.mean <= 1.25 * length, format!("sides are too long: {good:?}"))?;
            measured(&made.mesh, case.number("flat"))
        }
        "smooth" => {
            let high = case.number("high");
            let given = if high > 0.0 { bumpy(&mesh, high) } else { mesh.clone() };
            let moved: HashSet<usize> = (0..mesh.points.len()).filter(|&i| given.points[i] != mesh.points[i]).collect();
            need(high == 0.0 || moved.len() * 3 > mesh.points.len(), format!("only {} bumps", moved.len()))?;
            let how = Smooth { way: way_of(case)?, sharp, ..Smooth::new(case.number("rounds") as usize) };
            measured(&smooth(&given, &how)?.mesh, case.number("flat"))
        }
        "volume" => {
            let how = Smooth { way: way_of(case)?, sharp, ..Smooth::new(case.number("rounds") as usize) };
            let made = smooth(&mesh, &how)?;
            let [before, after] = made.rough;
            need(after <= case.number("calm") && after < 0.9 * before, format!("still rough: {before} then {after}"))?;
            let of = |t: &[u32; 3]| {
                let [a, b, c] = t.map(|i| made.mesh.points[i as usize]);
                a.dot(b.cross(c)) / 6.0
            };
            Ok(Ours::numbers(&[("volume", made.mesh.triangles.iter().map(of).sum())]))
        }
        word => Err(Error::argument(format!("an unknown operation: {word}"))),
    }
}

#[test]
fn mesh_shapes_net() {
    judged::compare("mesh-shapes-net", made);
}
