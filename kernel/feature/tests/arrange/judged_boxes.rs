// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Packed boxes against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/measure_boxes.txt`. Our layout is
//! built as real boxes, moved there with the matrix of the answer, and joined; `judges/ops/measure_boxes.py` says how
//! the judges build the same.

use crate::judged::{Case, Ours, compare};
use body::{Body, Shapes, join};
use feature::{Arrangement, Box3, Container, Packing, Poses, arrange_boxes, cuboid, moved};
use geom::Frame;
use num::{Matrix, Result, Vec3};

fn input(case: &Case) -> (Vec<Box3>, Vec<Container>, Packing) {
    let vector = |r: &[f64]| Vec3::new(r[0], r[1], r[2]);
    let boxes = case.rows("boxes");
    let boxes = boxes.iter().map(|r| Box3 {
        size: vector(r),
        count: r[3] as u32,
        poses: [Poses::All, Poses::Upright, Poses::Fixed][r[4] as usize],
        fragile: false,
    });
    let containers = case.rows("containers");
    let containers = containers.iter().map(|r| Container {
        size: vector(r),
        count: r[3] as u32,
        open: (r[4] >= 0.0).then_some(r[4] as usize),
    });
    let options = Packing { gap: case.number("gap"), wall: case.number("wall"), support: case.number("support") };
    (boxes.collect(), containers.collect(), options)
}

/// The boxes as bodies where the answer puts them; containers side by side along x, 10 mm apart.
fn built(shapes: &mut Shapes, result: &Arrangement, boxes: &[Box3], containers: &[Container]) -> Result<Vec<Body>> {
    let mut bodies = Vec::new();
    for piece in &result.placed {
        let size = boxes[piece.item].size;
        let at_origin = cuboid(shapes, &Frame { origin: size * 0.5, ..Frame::WORLD }, size)?;
        let before: f64 = result.containers[..piece.container].iter().map(|c| containers[c.kind].size.x + 10.0).sum();
        let shift = Matrix { origin: Vec3::X * before, ..Matrix::IDENTITY };
        bodies.push(moved(shapes, &at_origin, &piece.place.then(&shift))?);
    }
    Ok(bodies)
}

/// Volume, area and number of the placed boxes, and the smallest gap between two that share a height. Stacked ones
/// touch.
fn numbers(result: &Arrangement) -> Ours {
    let p = &result.placed;
    let volume: f64 = p.iter().map(|a| a.size.x * a.size.y * a.size.z).sum();
    let area: f64 = p.iter().map(|a| 2.0 * (a.size.x * a.size.y + a.size.y * a.size.z + a.size.z * a.size.x)).sum();
    let mut distance = f64::INFINITY;
    for (i, a) in p.iter().enumerate() {
        for b in p.iter().skip(i + 1).filter(|b| b.container == a.container) {
            let apart = |al: f64, asize: f64, bl: f64, bsize: f64| (bl - al - asize).max(al - bl - bsize);
            let z = apart(a.at.z, a.size.z, b.at.z, b.size.z);
            if z < -1e-6 {
                let x = apart(a.at.x, a.size.x, b.at.x, b.size.x).max(0.0);
                let y = apart(a.at.y, a.size.y, b.at.y, b.size.y).max(0.0);
                distance = distance.min(x.hypot(y));
            }
        }
    }
    let count = p.len() as f64;
    Ours::numbers(&[("volume", volume), ("area", area), ("bodies", count), ("distance", distance)])
}

#[test]
fn measure_boxes() {
    compare("measure_boxes", |case| {
        let (boxes, containers, options) = input(case);
        let result = arrange_boxes(&boxes, &containers, &options)?;
        if case.kind == "numbers" {
            return Ok(numbers(&result));
        }
        let mut shapes = Shapes::default();
        let bodies = built(&mut shapes, &result, &boxes, &containers)?;
        let all: Vec<&Body> = bodies.iter().collect();
        let union = join(&shapes, &all)?;
        crate::ours::body(&shapes, &union)
    });
}
