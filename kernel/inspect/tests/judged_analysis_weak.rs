// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The numbers of a check, compared with OpenCascade: faces, edges, the smallest of each and the free borders.
//! `judged.rs` reads its file below CARGO_MANIFEST_DIR; `build.py` sets it only where a file of this folder names it.

use body::{Body, Shapes, cut, faces, topology};
use feature::{Axis, End, cone, cuboid, torus};
use geom::Frame;
use inspect::Subject;
use num::{Result, Vec3};

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "shared/prism.rs"]
mod shared;

use judged::{Case, Ours};

fn block(shapes: &mut Shapes, at: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

fn three(case: &Case, name: &str) -> Vec3 {
    let [x, y, z] = case.three(name);
    Vec3::new(x, y, z)
}

fn end(x: f64, y: f64, z: f64, radius: f64) -> End {
    End { centre: Vec3::new(x, y, z), radius }
}

/// The body with only the faces that `keep` takes, as a surface body.
fn part_of(shapes: &Shapes, body: &Body, keep: impl Fn(Vec3) -> bool) -> Result<Body> {
    let parts = topology(shapes, body)?;
    let mut open = body.clone();
    let mut kept: Vec<u32> = parts.faces.iter().filter(|f| keep(f.centre)).flat_map(|f| f.triangles.clone()).collect();
    kept.sort_unstable();
    open.mesh.triangles = kept.iter().map(|&t| body.mesh.triangles[t as usize]).collect();
    open.mesh.surfaces = kept.iter().map(|&t| body.mesh.surfaces[t as usize]).collect();
    open.solid = false;
    Ok(open)
}

fn made(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    match case.name.as_str() {
        "cube" => block(shapes, Vec3::ZERO, three(case, "size")),
        "far_and_small" => block(shapes, three(case, "at"), three(case, "size")),
        "plate_with_thin_step" | "corner_notch" => {
            let body = block(shapes, Vec3::ZERO, three(case, "size"))?;
            let tool = block(shapes, three(case, "at"), three(case, "cut"))?;
            cut(shapes, &body, &[&tool])
        }
        "drilled" | "hole_near_the_side" => {
            let (size, [x, y]) = (three(case, "size"), case.two("at"));
            let body = block(shapes, Vec3::ZERO, size)?;
            let radius = case.number("r");
            let bar = cone(shapes, end(x, y, -1.0, radius), end(x, y, size.z + 1.0, radius))?;
            cut(shapes, &body, &[&bar])
        }
        "torus" => {
            torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, case.number("ring"), case.number("tube"))
        }
        "frustum" => {
            let height = case.number("height");
            cone(shapes, end(0.0, 0.0, 0.0, case.number("r")), end(0.0, 0.0, height, case.number("top")))
        }
        "open_box" => {
            let size = three(case, "size");
            let body = block(shapes, Vec3::ZERO, size)?;
            part_of(shapes, &body, |centre| (centre.z - size.z).abs() > 1e-6)
        }
        "open_tube" => {
            let (r, height) = (case.number("r"), case.number("height"));
            let body = cone(shapes, end(0.0, 0.0, 0.0, r), end(0.0, 0.0, height, r))?;
            part_of(shapes, &body, |centre| centre.z > 1e-6 && centre.z < height - 1e-6)
        }
        _ => {
            let (xs, ys) = (case.list("xs"), case.list("ys"));
            let corners: Vec<[f64; 2]> = xs.iter().zip(&ys).map(|(&x, &y)| [x, y]).collect();
            faces::body(shapes, &shared::prism(&corners, case.number("height")))
        }
    }
}

#[test]
fn analysis_weak() {
    judged::compare("analysis_weak", |case| {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, case)?;
        let parts = topology(&shapes, &body)?;
        let subject = Subject::new(&shapes, &body, &parts)?;
        let smallest = |found: Vec<inspect::Smallness>| found.first().map_or(0.0, |own| own.size);
        let mut narrowest = f64::INFINITY;
        for face in 0..parts.faces.len() as u32 {
            narrowest = narrowest.min(subject.face_width(face)?.mean);
        }
        let narrowest = if narrowest.is_finite() { narrowest } else { 0.0 };
        let borders = subject.free_borders();
        Ok::<Ours, num::Error>(Ours::numbers(&[
            ("face_count", parts.faces.len() as f64),
            ("edge_count", parts.edges.len() as f64),
            ("shortest", smallest(subject.shortest_edges(1))),
            ("smallest_area", smallest(subject.smallest_faces(1))),
            ("narrowest", narrowest),
            ("free_loops", borders.iter().filter(|chain| chain.closed).count() as f64),
            ("free_length", borders.iter().map(|chain| chain.length).sum()),
        ]))
    });
}
