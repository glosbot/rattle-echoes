// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Two circles that overlap: what they enclose, one cut by the other, and that in triangles.

use echoes_kernel::{
    Error, Frame, Result, Vec2, Vec3,
    area::{Area, cut, enclosed, triangulate},
    curve::{Curve, Segment},
};
use std::f64::consts::TAU;

/// A circle of the radius 1, moved along x.
pub fn circle(x: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(x, 0.0, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius: 1.0 }, start: 0.0, end: TAU }
}

/// What the second circle leaves of the first one.
pub fn moon() -> Result<Area> {
    let left = cut(&[vec![(1, circle(0.0))]], &[vec![(2, circle(1.0))]])?;
    left.into_iter().next().ok_or(Error::broken("nothing is left of the circle"))
}

fn main() -> Result<()> {
    for area in enclosed(&[(1, circle(0.0)), (2, circle(1.0))])? {
        let numbers: Vec<u32> = area.borders[0].iter().map(|(number, _)| *number).collect();
        println!("{:.6} mm2 around {:?}, between pieces of the circles {numbers:?}", area.size, area.centre);
    }

    let moon = moon()?;
    let mut points: Vec<Vec2> = Vec::new();
    for (_, piece) in &moon.borders[0] {
        let at = |i: usize| piece.curve.point(piece.start + (piece.end - piece.start) * i as f64 / 32.0);
        points.extend((0..32).map(at).map(|p| Vec2::new(p.x, p.y)));
    }
    let triangles = triangulate(&points, &[(0..points.len() as u32).collect()])?.triangles;
    println!("a moon of {:.6} mm2 in {} triangles", moon.size, triangles.len());
    Ok(())
}
