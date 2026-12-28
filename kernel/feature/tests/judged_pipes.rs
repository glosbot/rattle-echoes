// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Our pipes and frames against OpenCascade, OpenSCAD and formulas: the cases `kernel/cases/judged/sweep_pipe.txt`
//! and `sweep_evolved.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "sweeps/shapes.rs"]
mod shapes;

use body::Shapes;
use feature::{Evolved, PathCorners, Pipe, PipeSection, evolved, pipe};
use judged::{Case, Ours, compare};
use num::Result;
use shapes::{path, ring};
use sketch::Border;

fn corners(case: &Case) -> PathCorners {
    if case.word("corners") == "round" { PathCorners::Rounded } else { PathCorners::Cut }
}

fn piped(case: &Case) -> Result<Ours> {
    let way = path(&case.rows("path"));
    let section = match case.word("section") {
        "round" => PipeSection::Round,
        "square" => PipeSection::Square,
        _ => PipeSection::Triangle,
    };
    let wall = case.number("wall");
    let step = Pipe {
        path: &way,
        section,
        size: case.number("size"),
        wall: (wall > 0.0).then_some(wall),
        corners: corners(case),
        part: case.number("part"),
    };
    let mut shapes = Shapes::default();
    let body = pipe(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

#[test]
fn pipes() {
    compare("sweep_pipe", piped);
}

fn outline(rows: &[Vec<f64>]) -> Border {
    path(rows).into_iter().enumerate().map(|(i, s)| (i as u32, s)).collect()
}

fn framed(case: &Case) -> Result<Ours> {
    let border = outline(&case.rows("outline"));
    let section: Vec<_> = case.rows("section").iter().enumerate().map(|(k, r)| ring(r, k > 0)).collect();
    let step = Evolved {
        place: shapes::place(&case.list("place")),
        outline: &border,
        section: &section,
        corners: corners(case),
    };
    let mut shapes = Shapes::default();
    let body = evolved(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

#[test]
fn frames() {
    compare("sweep_evolved", framed);
}
