// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moves of parts of a cage against OpenCascade and OpenSCAD. What the parameters mean stands in
//! `cases/judges/ops/forms_pull.py`.

#[path = "../../cases/judged.rs"]
mod judged;
mod judging;
#[path = "../../cases/ours.rs"]
mod ours;

use form::{Cage, Falloff, along_normals, move_edges, move_faces, move_points, pull_soft, pull_surface};
use judged::Case;
use judging::{cage, chosen, pairs, smoothed, vector};
use num::{Matrix, Result, Vec3};

fn matrix(case: &Case) -> Matrix {
    let rows = case.rows("matrix");
    let at = |i: usize| vector(&rows[i]);
    Matrix { x: at(0), y: at(1), z: at(2), origin: at(3) }
}

fn places(case: &Case) -> Vec<(u32, Vec3)> {
    chosen(case, "chosen").into_iter().zip(case.rows("places").iter().map(|p| vector(p))).collect()
}

fn falloff(case: &Case) -> Falloff {
    match case.word("falloff") {
        "linear" => Falloff::Linear,
        "smooth" => Falloff::Smooth,
        "round" => Falloff::Round,
        other => panic!("{other} is no falloff"),
    }
}

/// The function that a case is about, told by its parameters.
fn made(case: &Case, start: &Cage) -> Result<Cage> {
    let name = case.name.as_str();
    if name.starts_with("soft") || name == "reach_zero" {
        return pull_soft(start, &chosen(case, "chosen"), &matrix(case), case.number("reach"), falloff(case));
    }
    if name.starts_with("normals") || name == "distance_zero" {
        return along_normals(start, &chosen(case, "chosen"), case.number("distance"));
    }
    if name.starts_with("pull") || name == "two_places" {
        return pull_surface(start, &places(case));
    }
    if name.starts_with("through") {
        return start.through();
    }
    if name.starts_with("refined") {
        return start.refined(case.number("steps") as u32);
    }
    match case.word("how") {
        "points" => move_points(start, &chosen(case, "chosen"), &matrix(case)),
        "faces" => move_faces(start, &chosen(case, "chosen"), &matrix(case)),
        "edges" => move_edges(start, &pairs(case, "chosen"), &matrix(case)),
        other => panic!("{other} is no move"),
    }
}

#[test]
fn forms_pull() {
    judged::compare("forms_pull", |case| smoothed(&made(case, &cage(case)?)?));
}
