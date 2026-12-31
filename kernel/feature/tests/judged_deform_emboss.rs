// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Emboss against OpenCascade, OpenSCAD and formulas: on flat, round and free faces.

#[path = "judged_deform_wrap/bases.rs"]
#[allow(dead_code)]
mod bases;
#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use bases::{areas, base, face_at, has, measured, relief, vector};
use body::{Body, Shapes, cut, join};
use feature::deform::{Emboss, Stamp, emboss};
use feature::{End, Relief, Seat, cone, cuboid};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Result, Vec3};

/// The largest distance to the exact shape that is asked for, in millimetres.
const WITHIN: f64 = 1e-5;

/// A relief that is put together from blocks and a hole: rows [x, y, z, sx, sy, sz] and [x, y, r].
fn stepped(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let mut parts = Vec::new();
    for b in case.rows("blocks") {
        let (at, size) = (vector(&b), vector(&b[3..]));
        parts.push(cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)?);
    }
    let mut body = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    if has(case, "bore") {
        let b = case.three("bore");
        let end = |z: f64| End { centre: Vec3::new(b[0], b[1], z), radius: b[2] };
        let hole = cone(shapes, end(-20.0), end(20.0))?;
        body = cut(shapes, &body, &[&hole])?;
    }
    Ok(body)
}

fn stamped(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = base(&mut shapes, case)?;
    let seat = Seat { point: vector(&case.three("seat")), direction: vector(&case.three("dir")) };
    let way = if case.word("relief") == "cut" { Relief::Cut } else { Relief::Raised };
    let face = face_at(&shapes, &body, seat.point)?;
    let found = if has(case, "areas") { areas(case) } else { Vec::new() };
    let solid = if has(case, "blocks") {
        Some(stepped(&mut shapes, case)?)
    } else if has(case, "frustum") || has(case, "dome") {
        let up = if way == Relief::Raised { 1.0 } else { -1.0 };
        Some(relief(&mut shapes, case, up)?)
    } else {
        None
    };
    let stamp = match &solid {
        Some(solid) => Stamp::Solid(solid),
        None => {
            let slope = if has(case, "slope") { case.number("slope").to_radians() } else { 0.0 };
            Stamp::Areas { areas: &found, height: case.number("height"), slope }
        }
    };
    let new = emboss(&mut shapes, &body, &Emboss { face, seat, stamp, relief: way }, WITHIN)?;
    measured(&shapes, &new.body)
}

#[test]
fn on_flat_faces() {
    compare("deform_emboss_flat", stamped);
}

#[test]
fn on_round_faces() {
    compare("deform_emboss_round", stamped);
}

#[test]
fn on_free_faces() {
    compare("deform_emboss_free", stamped);
}
