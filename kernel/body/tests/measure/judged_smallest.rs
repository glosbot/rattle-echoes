// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The smallest box, ball and cylinder, and the box along any axes, against OpenCascade and formulas.

use crate::judged::{Case, Ours};
use body::measure::{Least, LeastRound, Reach};
use body::{Body, Shapes};
use feature::{Axis, End, cone, cuboid, moved, pyramid, sphere, torus, turn};
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::{PI, SQRT_2};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The two turns and the shift of `judges/ops/measure_smallest.py`.
fn placed(case: &Case) -> Result<Matrix> {
    let about = |degrees: f64, direction: Vec3| {
        let direction = direction.unit().ok_or_else(|| Error::argument("no direction"))?;
        turn(&Axis { origin: Vec3::ZERO, direction }, degrees.to_radians())
    };
    let [x, y, z] = case.three("shift");
    let shift = Matrix { origin: v(x, y, z), ..Matrix::IDENTITY };
    Ok(about(40.0, v(1.0, 2.0, -0.5))?.then(&about(109.0, v(-0.3, 0.1, 1.0))?).then(&shift))
}

/// The parts of the body that a case names, not yet placed.
fn parts(shapes: &mut Shapes, case: &Case) -> Result<Vec<Body>> {
    let size = case.list("size");
    let end = |z: f64, radius: f64| End { centre: v(0.0, 0.0, z), radius };
    let ball = |shapes: &mut Shapes, centre: Vec3, radius: f64| sphere(shapes, centre, radius);
    Ok(match case.word("body") {
        "box" => vec![cuboid(shapes, &Frame::WORLD, v(size[0], size[1], size[2]))?],
        "tetrahedron" => {
            let a = size[0];
            vec![pyramid(shapes, &Frame::WORLD, 3, [a / 3.0f64.sqrt(), 0.0], a * (2.0f64 / 3.0).sqrt())?]
        }
        "octahedron" => {
            // Two pyramids with their bases on each other, corners on the axes.
            let half = size[0] / SQRT_2;
            let diagonal = Frame { x: v(1.0, 0.0, 0.0), y: v(0.0, -1.0, 0.0), z: v(0.0, 0.0, -1.0), ..Frame::WORLD };
            let top = pyramid(shapes, &Frame::WORLD, 4, [half, 0.0], half)?;
            vec![top, pyramid(shapes, &diagonal, 4, [half, 0.0], half)?]
        }
        "prism" => vec![pyramid(shapes, &Frame::WORLD, size[0] as u32, [size[1], size[1]], size[2])?],
        "sphere" => vec![ball(shapes, Vec3::ZERO, size[0])?],
        "cylinder" => vec![cone(shapes, end(-size[1] / 2.0, size[0]), end(size[1] / 2.0, size[0]))?],
        "cone" => vec![cone(shapes, end(0.0, size[0]), end(size[1], 0.0))?],
        "torus" => vec![torus(shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, size[0], size[1])?],
        "capsule" => {
            let (r, long) = (size[0], size[1]);
            vec![
                cone(shapes, end(-long / 2.0, r), end(long / 2.0, r))?,
                ball(shapes, v(0.0, 0.0, long / 2.0), r)?,
                ball(shapes, v(0.0, 0.0, -long / 2.0), r)?,
            ]
        }
        "balls" => vec![ball(shapes, Vec3::ZERO, size[0])?, ball(shapes, v(size[2], size[3], 0.0), size[1])?],
        other => return Err(Error::argument(format!("no body {other}"))),
    })
}

fn ours(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    if case.name == "flat_box_refused" {
        parts(&mut shapes, case)?;
        return Ok(Ours::default());
    }
    let bodies = parts(&mut shapes, case)?;
    let place = placed(case)?;
    // The turns are put into the bodies themselves for the last case, to go both ways.
    let put: Vec<(Body, Matrix)> = if case.name == "box_far" {
        bodies.iter().map(|b| Ok((moved(&mut shapes, b, &place)?, Matrix::IDENTITY))).collect::<Result<_>>()?
    } else {
        bodies.into_iter().map(|b| (b, place)).collect()
    };
    let refs: Vec<(&Body, Matrix)> = put.iter().map(|(b, m)| (b, *m)).collect();
    let reach = Reach::placed(&shapes, &refs)?;
    let name = case.name.as_str();
    if name.starts_with("along_") {
        let ([a, b, c], [d, e, f]) = (case.three("axis"), case.three("xaxis"));
        let frame = Frame::new(v(1.0, 2.0, 3.0), v(a, b, c), v(d, e, f)).ok_or_else(|| Error::argument("frame"))?;
        let found = reach.box_along(&frame)?;
        return Ok(Ours::numbers(&[
            ("low_x", found.min.x),
            ("low_y", found.min.y),
            ("low_z", found.min.z),
            ("high_x", found.max.x),
            ("high_y", found.max.y),
            ("high_z", found.max.z),
        ]));
    }
    if name.starts_with("ball_of") {
        return Ok(Ours::numbers(&[("radius", reach.smallest_ball()?.radius)]));
    }
    if name.starts_with("rod_") {
        let least = if case.word("least") == "radius" { LeastRound::Radius } else { LeastRound::Volume };
        let found = reach.smallest_cylinder(least)?;
        let exact = PI * found.radius * found.radius * found.height;
        assert!((found.volume - exact).abs() <= 1e-9 * exact);
        return Ok(Ours::numbers(&[("radius", found.radius), ("height", found.height)]));
    }
    let found = reach.smallest_box(Least::Volume)?;
    let size = found.size;
    Ok(Ours::numbers(&[("volume", found.volume), ("a", size.x), ("b", size.y), ("c", size.z)]))
}

#[test]
fn measure_smallest() {
    crate::judged::compare("measure_smallest", ours);
}
