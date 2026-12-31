// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies from meshes against OpenCascade and OpenSCAD: one flat face for each triangle, the known surfaces found
//! again, and free surfaces laid over the rest. Our side reads only the points, the triangles and how the body is asked
//! for; the judges build the body that was meant from its sizes.
//! `judged.rs` finds the case files by CARGO_MANIFEST_DIR; our build sets it for tests whose own folder names it, as here.

use body::measure::Tree;
use body::{Mesh, Shapes};
use judged::{Case, Ours};
use mesh::to_body::{Made, Rest, ToBody, body, flat, free};
use num::{Error, Result, Vec3};

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

/// The mesh of a case: its points and its triangles.
fn mesh_of(case: &Case) -> Mesh {
    let points = case.rows("points").iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect();
    let triangles: Vec<[u32; 3]> = case.rows("tris").iter().map(|t| [t[0], t[1], t[2]].map(|i| i as u32)).collect();
    let surfaces = vec![0; triangles.len()];
    Mesh { points, triangles, surfaces }
}

#[test]
fn mesh_bodies_flat() {
    judged::compare("mesh-bodies-flat", |case| {
        let mut shapes = Shapes::default();
        let made = flat(&mut shapes, &mesh_of(case), case.number("near"))?;
        ours::body(&shapes, &made)
    });
}

#[test]
fn mesh_bodies_to_body() {
    judged::compare("mesh-bodies-to-body", |case| {
        let rest = match case.word("rest") {
            "refuse" => Rest::Refuse,
            "flat" => Rest::Flat,
            word => return Err(Error::argument(format!("an unknown kind of rest: {word}"))),
        };
        let how = ToBody { near: case.number("near"), bend: case.number("bend").to_radians(), rest };
        let mut shapes = Shapes::default();
        let made = body(&mut shapes, &mesh_of(case), &how)?;
        ours::body(&shapes, &made.body)
    });
}

/// By how much a list of our numbers lies farther from the true ones than it may, and what part of that it uses.
fn beyond(ours: &[f64], true_ones: &[f64], may: f64) -> [f64; 2] {
    assert_eq!(ours.len(), true_ones.len());
    let apart = ours.iter().zip(true_ones).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    [(apart - may).max(0.0), apart / may]
}

/// The largest distance of some points from the surfaces of our body: each from the surface of the nearest triangle.
fn farthest(shapes: &Shapes, made: &Made, points: &[Vec<f64>]) -> Result<f64> {
    let tree = Tree::new(&made.body.mesh)?;
    let mut farthest: f64 = 0.0;
    for p in points {
        let p = Vec3::new(p[0], p[1], p[2]);
        let Some(near) = tree.nearest_within(p, f64::INFINITY) else {
            return Err(Error::broken("a body without triangles"));
        };
        let surface = &shapes.surfaces[made.body.mesh.surfaces[near.triangle as usize] as usize];
        farthest = farthest.max(surface.nearest(p).distance.abs());
    }
    Ok(farthest)
}

/// Laid surfaces only come near the true skin: the case file holds the true sizes and how far ours may lie from them (see
/// `ops/mesh-bodies-free.py`), and what is compared is by how much we are beyond that.
#[test]
fn mesh_bodies_free() {
    judged::compare("mesh-bodies-free", |case| {
        let (mesh, within, bend) = (mesh_of(case), case.number("within"), case.number("bend").to_radians());
        let mut shapes = Shapes::default();
        let time = std::time::Instant::now();
        let made = match case.word("what") {
            "free" => free(&mut shapes, &mesh, within, bend)?,
            "body" => body(&mut shapes, &mesh, &ToBody { rest: Rest::Laid(within), bend, ..ToBody::default() })?,
            word => return Err(Error::argument(format!("an unknown entrance: {word}"))),
        };
        let took = time.elapsed();
        let closed = case.number("closed") != 0.0;
        if made.body.solid != closed {
            return Err(Error::broken("a solid where a surface was meant, or the other way round"));
        }
        let measured = ours::body(&shapes, &made.body)?;
        let mut values = Vec::new();
        let mut used = Vec::new();
        let names: &[&str] =
            if closed { &["volume", "area", "centre", "box", "inertia"] } else { &["area", "box", "centre"] };
        for &name in names {
            let own = measured.values.iter().find(|value| value.0 == name);
            let Some((_, own)) = own else {
                return Err(Error::broken(format!("our side does not measure {name}")));
            };
            let [over, part] = beyond(own, &case.list(name), case.number(&format!("{name}_may")));
            values.push((format!("{name}_over"), vec![over]));
            used.push(format!("{name} {part:.3}"));
        }
        // The true skin passes near ours at the sample points, and ours passes near the corners of the mesh
        let off = farthest(&shapes, &made, &case.rows("on"))?;
        let corners = farthest(&shapes, &made, &case.rows("points"))?;
        values.push(("points_over".into(), vec![(off - case.number("off_may")).max(0.0)]));
        values.push(("corners_over".into(), vec![(corners - within).max(0.0)]));
        println!(
            "free {}: {took:.1?}, kinds {:?}, parts of what is allowed: {}, true points {off:.2e} of {:.2e} mm, \
             corners {corners:.2e} of {within:.2e} mm",
            case.name,
            made.kinds,
            used.join(", "),
            case.number("off_may")
        );
        Ok(Ours { values, ..Ours::default() })
    });
}
