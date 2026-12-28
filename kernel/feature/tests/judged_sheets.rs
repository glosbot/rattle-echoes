// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies against OpenCascade and OpenSCAD: the cases `sheets_*` of `kernel/cases/judged`.

#[path = "judged_sheets/build.rs"]
mod build;
#[path = "surface/help.rs"]
#[allow(dead_code)]
mod help;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::Patch;
use body::{Body, Shapes, topology};
use feature::surface::{
    Bend, Cutter, Keep, Lean, Meets, Ruled, Untrim, delete_faces, patch, patch_border, reverse, ruled, ruled_between,
    stitch, stitch_pieces, trim, unstitch, untrim,
};
use feature::{Knife, split};
use judged::{Ours, compare};
use num::{Matrix, Result, Vec3};

/// What `ours` measures, but with the exact box: `body::measure` documents its own as that of the facets, up to 0.002 mm
/// too small.
fn exact(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let mut ours = ours::body(shapes, body)?;
    let parts = topology(shapes, body)?;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for face in 0..parts.faces.len() {
        let bounds = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        for (i, (from, to)) in
            [(bounds.min.x, bounds.max.x), (bounds.min.y, bounds.max.y), (bounds.min.z, bounds.max.z)]
                .into_iter()
                .enumerate()
        {
            (low[i], high[i]) = (low[i].min(from), high[i].max(to));
        }
    }
    for (_, value) in ours.values.iter_mut().filter(|(name, _)| name == "box") {
        *value = [low, high].concat();
    }
    Ok(ours)
}

/// The words of a cutter by which one side is kept.
fn keep(word: &str) -> Keep<'static> {
    match word {
        "front" => Keep::Front,
        "back" => Keep::Back,
        "inside" => Keep::Inside,
        "outside" => Keep::Outside,
        other => panic!("{other} is no side to keep"),
    }
}

#[test]
fn trimmed() {
    compare("sheets_trim", |case| {
        let mut shapes = Shapes::default();
        let sheet = build::sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        let tool = build::tool(&mut shapes, case.word("tool"), &case.list("t"));
        let body = trim(&mut shapes, &sheet, &[tool.cutter()], &keep(case.word("keep")))?;
        if case.name == "hole_at_the_border" {
            let size = body::measure(&shapes, &body)?;
            let Vec3 { x, y, z } = size.centre;
            return Ok(Ours::numbers(&[("area", size.area), ("x", x), ("y", y), ("z", z)]));
        }
        exact(&shapes, &body)
    });
}

#[test]
fn stitched() {
    compare("sheets_stitch", |case| {
        let mut shapes = Shapes::default();
        let close = case.number("solid") > 0.5;
        let made = stitch_pieces(&mut shapes, &build::pieces(case), case.number("limit"), close)?;
        if case.name.starts_with("gap") || case.name.starts_with("touching") {
            let free = made.free.iter().map(|side| (side.end_point() - side.start_point()).length()).sum();
            return Ok(Ours::numbers(&[("skins", made.bodies.len() as f64), ("free", free)]));
        }
        assert!(made.bodies.iter().all(|body| body.solid == close), "{}: open or closed", case.name);
        exact(&shapes, &build::together(&made.bodies))
    });
}

#[test]
fn unstitched() {
    compare("sheets_unstitch", |case| {
        let mut shapes = Shapes::default();
        let solid = build::solid(&mut shapes, case.word("body"), &case.list("s"));
        let parts = topology(&shapes, &solid)?;
        let faces = build::chosen(&shapes, &solid, &parts, &case.rows("take"));
        let made = unstitch(&mut shapes, &solid, &parts, &faces)?;
        let (taken, rest) = made.split_at(faces.len());
        exact(&shapes, &build::together(if case.word("keep") == "taken" { taken } else { rest }))
    });
}

#[test]
fn deleted() {
    compare("sheets_delete", |case| {
        let mut shapes = Shapes::default();
        let solid = build::solid(&mut shapes, case.word("body"), &case.list("s"));
        let parts = topology(&shapes, &solid)?;
        let faces = build::chosen(&shapes, &solid, &parts, &case.rows("take"));
        let left = delete_faces(&mut shapes, &solid, &parts, &faces)?;
        exact(&shapes, &left)
    });
}

#[test]
fn reversed() {
    compare("sheets_reverse", |case| {
        let mut shapes = Shapes::default();
        let solid = build::solid(&mut shapes, case.word("body"), &case.list("s"));
        let parts = topology(&shapes, &solid)?;
        let faces = build::chosen(&shapes, &solid, &parts, &case.rows("take"));
        let taken = build::together(&unstitch(&mut shapes, &solid, &parts, &faces)?[..faces.len()]);
        let turned = reverse(&taken)?;
        let size = body::measure(&shapes, &turned)?;
        // The room between the eye and each triangle, above zero when its front looks away
        let [x, y, z] = case.three("eye");
        let corner = |i: u32| turned.mesh.points[i as usize] - Vec3::new(x, y, z);
        let room = |t: &[u32; 3]| corner(t[0]).dot(corner(t[1]).cross(corner(t[2]))) > 0.0;
        let front = room(&turned.mesh.triangles[0]);
        assert!(turned.mesh.triangles.iter().all(|t| room(t) == front), "{}: it looks to both sides", case.name);
        let Vec3 { x, y, z } = size.centre;
        Ok::<_, num::Error>(Ours::numbers(&[
            ("area", size.area),
            ("x", x),
            ("y", y),
            ("z", z),
            ("front", if front { 1.0 } else { -1.0 }),
        ]))
    });
}

#[test]
fn untrimmed() {
    compare("sheets_untrim", |case| {
        let mut shapes = Shapes::default();
        let sheet = build::sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        let numbers = case.list("t");
        let tools: Vec<_> = numbers.chunks(8).map(|t| build::tool(&mut shapes, case.word("tool"), t)).collect();
        let cutters: Vec<Cutter> = tools.iter().map(|tool| tool.cutter()).collect();
        let cut = trim(&mut shapes, &sheet, &cutters, &keep(case.word("keep")))?;
        let parts = topology(&shapes, &cut)?;
        let what = match case.word("what") {
            "holes" => Untrim::Holes,
            _ => Untrim::All { beyond: case.number("beyond") },
        };
        let body = untrim(&mut shapes, &cut, &parts, 0, &what)?;
        exact(&shapes, &body)
    });
}

#[test]
fn split_up() {
    compare("sheets_split", |case| {
        let mut shapes = Shapes::default();
        let sheet = build::sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        let tool = build::tool(&mut shapes, case.word("tool"), &case.list("t"));
        let knife = match tool.cutter() {
            Cutter::Plane(place) => Knife::Plane(place),
            Cutter::Body(body) => Knife::Body { body, extend: false },
            Cutter::Sketch { .. } => panic!("a sketch splits nothing here"),
        };
        let parts = split(&mut shapes, &sheet, knife)?;
        assert_eq!(parts.len() as f64, case.number("pieces"), "{}", case.name);
        exact(&shapes, &parts[case.number("piece") as usize])
    });
}

#[test]
fn ruled_strips() {
    compare("sheets_ruled", |case| {
        let mut shapes = Shapes::default();
        if case.word("sheet") == "between" {
            let [one, two] = ["one", "two"].map(|name| build::curve(&case.list(name)));
            let body = ruled_between(&mut shapes, &one, &two)?;
            return exact(&shapes, &body);
        }
        let mut sheet = build::sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        let cut = case.list("plane");
        if !cut.is_empty() {
            let tool = build::tool(&mut shapes, "plane", &cut);
            sheet = trim(&mut shapes, &sheet, &[tool.cutter()], &Keep::Front)?;
        }
        let parts = topology(&shapes, &sheet)?;
        let [x, y, z] = case.three("way");
        let lean = match case.word("lean") {
            "along" => Lean::Along,
            "square" => Lean::Square,
            "direction" => Lean::Direction(Vec3::new(x, y, z)),
            _ => Lean::Angle(case.number("angle")),
        };
        let bend = if case.word("bend") == "sharp" { Bend::Sharp } else { Bend::Round };
        let edges = build::edges(&parts, &case.rows("take"));
        let what = Ruled { face: 0, edges: &edges, lean, length: case.number("length"), bend };
        let made = ruled(&mut shapes, &sheet, &parts, &what)?;
        exact(&shapes, &build::together(&made))
    });
}

#[test]
fn patched() {
    compare("sheets_patch", |case| {
        let mut shapes = Shapes::default();
        if case.word("sheet") == "none" {
            let mut curves = case.rows("curves").into_iter().map(|c| build::curve(&c));
            let mut chain = |count: f64| curves.by_ref().take(count as usize).collect::<Vec<_>>();
            let chains: Vec<Vec<_>> = case.list("chains").into_iter().map(&mut chain).collect();
            let body = patch(&mut shapes, &chains[0], &chains[1..])?;
            return exact(&shapes, &body);
        }
        let mut sheet = build::sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        let cut = case.list("plane");
        if !cut.is_empty() {
            let tool = build::tool(&mut shapes, "plane", &cut);
            sheet = trim(&mut shapes, &sheet, &[tool.cutter()], &Keep::Front)?;
        }
        let parts = topology(&shapes, &sheet)?;
        let meets = if case.word("meets") == "tangent" { Meets::Tangent } else { Meets::Edge };
        let edge = build::edges(&parts, &[case.list("at")])[0];
        let made = patch_border(&mut shapes, &sheet, &parts, edge, meets)?;
        // Sewn to the sheet it is one skin whose sides all look to the front
        let whole = stitch(&mut shapes, &[&sheet, &made], 1e-6, false)?;
        assert_eq!(whole.bodies.len(), 1, "{}", case.name);
        exact(&shapes, &made)
    });
}
