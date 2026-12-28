// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The room that moving solids pass through against OpenCascade, OpenSCAD and formulas: the cases
//! `kernel/cases/judged/sweep_solid.txt`. `judges/ops/sweep_solid.py` says how bodies and paths are written as numbers.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "sweeps/shapes.rs"]
mod shapes;

use body::{Body, Shapes, cut, join};
use feature::{End, Extrude, SweepSolid, cone, cuboid, extrude, sphere, sweep_solid};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Result, Vec3};
use shapes::{line, path, vector};

fn part(shapes: &mut Shapes, row: &[f64]) -> Result<Body> {
    let at = |from: usize| vector(&row[from..from + 3]);
    let end = |height: f64, radius: f64| End { centre: at(1) + Vec3::Z * height, radius };
    match row[0] as usize {
        0 => cuboid(shapes, &Frame { origin: at(1), ..Frame::WORLD }, at(4)),
        1 => cone(shapes, end(0.0, row[4]), end(row[5], row[4])),
        2 => cone(shapes, end(0.0, row[4]), end(row[6], row[5])),
        3 => sphere(shapes, at(1), row[4]),
        _ => {
            let corners: Vec<Vec3> = row[2..].chunks_exact(2).map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            let sides = corners.iter().zip(corners.iter().cycle().skip(1));
            let border = sides.enumerate().map(|(i, (a, b))| (i as u32, line(*a, *b))).collect();
            let borders = [border];
            let step = Extrude {
                place: Frame::WORLD,
                borders: &borders,
                start: 0.0,
                end: row[1],
                taper: [0.0; 2],
                solid: true,
            };
            extrude(shapes, &step)
        }
    }
}

fn filled(rows: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    rows.into_iter().filter(|row| !row.is_empty()).collect()
}

fn parts(shapes: &mut Shapes, rows: &[Vec<f64>]) -> Result<Vec<Body>> {
    rows.iter().map(|row| part(shapes, row)).collect()
}

fn swept(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let solids = parts(&mut shapes, &filled(case.rows("body")))?;
    let mut body = join(&shapes, &solids.iter().collect::<Vec<_>>())?;
    let holes = parts(&mut shapes, &filled(case.rows("holes")))?;
    if !holes.is_empty() {
        body = cut(&shapes, &body, &holes.iter().collect::<Vec<_>>())?;
    }
    if case.name == "sheet_body" {
        body.solid = false;
    }
    let path = path(&filled(case.rows("path")));
    let step = SweepSolid { body: &body, path: &path, keeps_direction: case.number("keeps") != 0.0 };
    let room = sweep_solid(&mut shapes, &step)?;
    ours::body(&shapes, &room)
}

#[test]
fn sweep_solid_as_judged() {
    compare("sweep_solid", swept);
}
