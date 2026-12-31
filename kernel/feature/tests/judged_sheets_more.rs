// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies moved, repeated and cut like solids: the cases `sheets_move` and `sheets_cut` of
//! `kernel/cases/judged`, and what has to be refused.

#[path = "judged_sheets/build.rs"]
#[allow(dead_code)]
mod build;
#[path = "surface/help.rs"]
#[allow(dead_code)]
mod help;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::{Patch, Tree};
use body::{Body, Mesh, Shapes, topology};
use feature::surface::{Cutter, Keep, trim};
use feature::{Axis, Row, circle, mirror, moved, rows, scale, turn};
use geom::Frame;
use help::{at, flat, plane, raised, rectangle, refused};
use judged::{Case, Ours, compare};
use num::{Error, Matrix, Result, Vec3};

/// What `ours` measures, but with the exact box, as in `judged_sheets.rs`.
fn exact(shapes: &Shapes, body: &Body) -> Result<Ours> {
    let mut ours = ours::body(shapes, body)?;
    if body.mesh.triangles.is_empty() {
        return Ok(ours);
    }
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

/// The sheets of `judged_sheets/build.rs`, and three more that have a hand.
fn sheet(shapes: &mut Shapes, kind: &str, s: &[f64]) -> Body {
    match kind {
        "holed" => {
            let hole = help::circle([s[2], s[3]], s[4]);
            flat(shapes, Frame::WORLD, &rectangle([0.0, 0.0], [s[0], s[1]]), &[hole])
        }
        "outline" => {
            let corners: Vec<[f64; 2]> = s.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
            flat(shapes, Frame::WORLD, &help::lines(&corners, true), &[])
        }
        "tube_part" => {
            let arc = help::arc([0.0, 0.0], s[0], 0.0, s[2].to_radians());
            raised(shapes, Frame::WORLD, arc, s[1], false)
        }
        _ => build::sheet(shapes, kind, s),
    }
}

fn step(row: &[f64]) -> Result<Matrix> {
    let three = |i: usize| at(row[i], row[i + 1], row[i + 2]);
    let unit = |v: Vec3| v.unit().expect("a direction");
    Ok(match row[0] as u32 {
        1 => turn(&Axis { origin: three(1), direction: unit(three(4)) }, row[7].to_radians())?,
        2 => mirror(&plane(three(1), three(4)))?,
        3 => scale(three(1), row[4])?,
        _ => Matrix { origin: three(1), ..Matrix::IDENTITY },
    })
}

/// Where the copies go: by rows, about an axis, or only the one.
fn places(case: &Case) -> Result<Vec<Matrix>> {
    let row = |r: &Vec<f64>| Row {
        direction: at(r[0], r[1], r[2]),
        count: r[3] as u32,
        spacing: r[4],
        symmetric: r[5] > 0.5,
    };
    let lines: Vec<Vec<f64>> = case.rows("row").into_iter().filter(|r| r.len() > 1).collect();
    if let Some(first) = lines.first() {
        return rows(&row(first), lines.get(1).map(row).as_ref());
    }
    let r = case.list("around");
    if r.len() > 1 {
        let direction = at(r[3], r[4], r[5]).unit().expect("a direction");
        let axis = Axis { origin: at(r[0], r[1], r[2]), direction };
        return circle(&axis, r[6] as u32, r[7].to_radians(), r[8] > 0.5);
    }
    Ok(vec![Matrix::IDENTITY])
}

/// The front of the sheet is where the case says: the triangles turn that way, and every face says of itself the same
/// as its triangles.
fn front(shapes: &Shapes, body: &Body, looks: &[Vec<f64>]) -> Result<()> {
    let corners = |t: usize| body.mesh.triangles[t].map(|i| body.mesh.points[i as usize]);
    let winding = |t: usize| {
        let [a, b, c] = corners(t);
        (b - a).cross(c - a)
    };
    let parts = topology(shapes, body)?;
    for face in &parts.faces {
        let surface = &shapes.surfaces[face.surface as usize];
        for &t in &face.triangles {
            let [a, b, c] = corners(t as usize);
            let foot = surface.nearest((a + b + c) / 3.0);
            let Some(normal) = surface.normal(foot.u, foot.v) else { continue };
            let normal = if face.reversed { -normal } else { normal };
            if winding(t as usize).dot(normal) <= 0.0 {
                return Err(Error::broken(format!("a triangle of a face turns against the face at {a:?}")));
            }
        }
    }
    let tree = Tree::new(&body.mesh)?;
    for row in looks {
        let (p, n) = (at(row[0], row[1], row[2]), at(row[3], row[4], row[5]));
        let near = tree.nearest(p);
        let own = winding(near.triangle as usize).unit().ok_or_else(|| Error::broken("a triangle without a normal"))?;
        if near.distance > 0.01 || own.dot(n) < 0.9 {
            let away = near.distance;
            return Err(Error::broken(format!("at {p:?} the sheet looks to {own:?}, not {n:?}; {away} mm away")));
        }
    }
    Ok(())
}

#[test]
fn moved_and_repeated() {
    compare("sheets_move", |case| {
        let mut shapes = Shapes::default();
        let mut body = sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        for row in case.rows("moves").iter().filter(|row| row.len() > 1) {
            body = moved(&mut shapes, &body, &step(row)?)?;
        }
        let mut copies = Vec::new();
        for place in places(case)? {
            copies.push(moved(&mut shapes, &body, &place)?);
        }
        let all = build::together(&copies);
        if all.solid {
            return Err(Error::broken("a moved sheet became a solid"));
        }
        front(&shapes, &all, &case.rows("looks"))?;
        exact(&shapes, &all)
    });
}

/// A tool of `ops/sheets_cut.py`: its kind and its numbers.
fn cutting(shapes: &mut Shapes, row: &[f64]) -> build::Tool {
    let n = &row[1..];
    match row[0] as u32 {
        0 => build::tool(shapes, "block", n),
        1 => build::tool(shapes, "drill", n),
        2 => build::tool(shapes, "ball", n),
        3 => {
            let place = plane(at(n[0], n[1], n[2]), at(n[3], n[4], n[5]));
            build::Tool::Body(flat(shapes, place, &rectangle([-n[6], -n[6]], [n[6], n[6]]), &[]))
        }
        _ => build::tool(shapes, "drill_skin", n),
    }
}

#[test]
fn cut_by_tools() {
    compare("sheets_cut", |case| {
        let mut shapes = Shapes::default();
        let mut body = sheet(&mut shapes, case.word("sheet"), &case.list("s"));
        let tools: Vec<_> = case.rows("tools").iter().map(|row| cutting(&mut shapes, row)).collect();
        let keeps: Vec<Keep> = case
            .list("keeps")
            .iter()
            .map(|word| match *word as u32 {
                0 => Keep::Outside,
                1 => Keep::Inside,
                2 => Keep::Front,
                _ => Keep::Back,
            })
            .collect();
        if case.word("mode") == "together" {
            let cutters: Vec<Cutter> = tools.iter().map(|tool| tool.cutter()).collect();
            body = trim(&mut shapes, &body, &cutters, &keeps[0])?;
        } else {
            for (tool, keep) in tools.iter().zip(&keeps) {
                body = trim(&mut shapes, &body, &[tool.cutter()], keep)?;
            }
        }
        assert!(!body.solid, "{}: a cut sheet became a solid", case.name);
        exact(&shapes, &body)
    });
}

fn plate(shapes: &mut Shapes) -> Body {
    flat(shapes, Frame::WORLD, &rectangle([-10.0, -8.0], [10.0, 8.0]), &[])
}

fn block(shapes: &mut Shapes, low: Vec3, size: f64) -> Body {
    let place = Frame { origin: low, ..Frame::WORLD };
    raised(shapes, place, rectangle([0.0, 0.0], [size, size]), size, true)
}

#[test]
fn booleans_of_solids_refuse_sheets() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let solid = block(&mut shapes, at(-2.0, -2.0, -2.0), 4.0);
    let is = "surface body";
    refused(body::cut(&shapes, &sheet, &[&solid]), is);
    refused(body::cut(&shapes, &solid, &[&sheet]), is);
    refused(body::cut(&shapes, &sheet, &[]), is);
    refused(body::join(&shapes, &[&sheet, &sheet]), is);
    refused(body::join(&shapes, &[&solid, &sheet]), is);
    refused(body::join(&shapes, &[&sheet]), is);
    refused(body::intersect(&shapes, &sheet, &solid), is);
    refused(body::intersect(&shapes, &solid, &sheet), is);
    refused(body::contact(&shapes, &solid, &sheet), is);
    refused(body::split(&shapes, &sheet, &sheet), is);
    refused(body::split(&shapes, &solid, &solid), "not a surface body");
    refused(body::measure::inertia(&sheet), "no mass");
}

#[test]
fn trim_refuses_what_it_cannot_do() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let solid = block(&mut shapes, at(-2.0, -2.0, -2.0), 4.0);
    let other = flat(&mut shapes, plane(Vec3::ZERO, Vec3::X), &rectangle([-20.0, -20.0], [20.0, 20.0]), &[]);
    let empty = Body { mesh: Mesh::default(), solid: false };
    let cut = [Cutter::Body(&solid)];
    refused(trim(&mut shapes, &solid, &cut, &Keep::Outside), "solid cannot be trimmed");
    refused(trim(&mut shapes, &sheet, &[Cutter::Body(&other)], &Keep::Inside), "only a solid");
    refused(trim(&mut shapes, &sheet, &[Cutter::Body(&other)], &Keep::Outside), "only a solid");
    refused(trim(&mut shapes, &sheet, &[], &Keep::Outside), "only a solid");
    refused(trim(&mut shapes, &empty, &cut, &Keep::Outside), "empty");
    refused(trim(&mut shapes, &sheet, &[Cutter::Body(&empty)], &Keep::Back), "empty");
    refused(trim(&mut shapes, &sheet, &cut, &Keep::At(&[])), "no point");
    let flattened = Frame { z: Vec3::ZERO, ..Frame::WORLD };
    refused(trim(&mut shapes, &sheet, &[Cutter::Plane(&flattened)], &Keep::Back), "normal");
    // A sheet that ends inside of the plate parts nothing into two sides
    let short = flat(&mut shapes, plane(Vec3::ZERO, Vec3::X), &rectangle([-3.0, -3.0], [3.0, 3.0]), &[]);
    refused(trim(&mut shapes, &sheet, &[Cutter::Body(&short)], &Keep::Back), "ends inside");
}

/// `trim` says in its description that the result can be empty: nothing left is a body without triangles, and not an
/// error. A second cut of it is refused.
#[test]
fn nothing_left_is_an_empty_body() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let solid = block(&mut shapes, at(-20.0, -20.0, -20.0), 40.0);
    let gone = trim(&mut shapes, &sheet, &[Cutter::Body(&solid)], &Keep::Outside).expect("an answer");
    assert!(gone.mesh.triangles.is_empty() && !gone.solid);
    refused(trim(&mut shapes, &gone, &[Cutter::Body(&solid)], &Keep::Inside), "empty");
}

#[test]
fn moves_and_patterns_that_are_refused() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let tube = raised(&mut shapes, Frame::WORLD, help::circle([0.0, 0.0], 5.0), 20.0, false);
    let stretched = Matrix { x: Vec3::X * 2.0, ..Matrix::IDENTITY };
    refused(moved(&mut shapes, &sheet, &stretched), "stretched");
    let flattened = Matrix { z: Vec3::ZERO, ..Matrix::IDENTITY };
    refused(moved(&mut shapes, &sheet, &flattened), "stretched");
    refused(scale(Vec3::ZERO, 0.0), "scaled");
    refused(scale(Vec3::ZERO, -1.0), "scaled");
    let row = Row { direction: Vec3::X, count: 3, spacing: 0.0, symmetric: false };
    refused(rows(&row, None), "same place");
    refused(rows(&Row { count: 0, ..row }, None), "at least the original");
    // Refused until round bodies could get finer facets; now it is a tube of radius 15 and height 60
    let grown = moved(&mut shapes, &tube, &scale(Vec3::ZERO, 3.0).expect("a matrix")).expect("a larger tube");
    assert!(!grown.solid && grown.mesh.triangles.len() > tube.mesh.triangles.len());
    let area = body::measure(&shapes, &grown).expect("a measure").area;
    assert!((area / (std::f64::consts::TAU * 15.0 * 60.0) - 1.0).abs() < 1e-6, "{area}");
}

/// Copies side by side come apart again, each with its front.
#[test]
fn copies_are_pieces_of_their_own() {
    let mut shapes = Shapes::default();
    let sheet = plate(&mut shapes);
    let row = Row { direction: Vec3::X, count: 3, spacing: 30.0, symmetric: false };
    let copies: Vec<Body> = rows(&row, None)
        .expect("a row")
        .iter()
        .map(|place| moved(&mut shapes, &sheet, place).expect("a copy"))
        .collect();
    let pieces = body::pieces(&build::together(&copies)).expect("pieces");
    assert_eq!(pieces.len(), 3);
    for piece in &pieces {
        assert!(!piece.solid);
        help::area(&shapes, piece, 320.0);
        front(&shapes, piece, &[]).expect("fronts");
    }
}
