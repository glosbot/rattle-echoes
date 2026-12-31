// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pierced pendant whose two skins are one face each, both around the two tips of a lemon.

use super::turned::{arc, plate};
use crate::draw::{line, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Frame, Result, Vec3,
    curve::{Curve, Segment},
    examine,
    file::faces::{Piece, sew},
    solid::{sphere, torus},
    surface::{SplineSurface, Surface},
};
use std::{f64::consts::TAU, sync::Arc};

pub(super) const EXAMPLE: Example = Example {
    key: "pendant",
    name: "Pierced pendant with a stone",
    about: "A silver cage shaped like a lemon, with a red stone inside. Its outer skin is a single face that runs around \
            both pointed ends, with all the windows as holes in it; the inner skin is a second such face, and four small \
            faces line every window. All of them are sewn into one solid.",
    look_at: "Through the windows one sees the stone. The silver between them is what is left of one face around each \
              skin. Add windows or make the wall thicker and each skin stays one face.",
    variants: &["a face over almost all of a sphere, a face around both tips of a surface"],
    settings: &[
        Setting::length("width", "Radius at the widest place", 10.0, 8.5, 12.0),
        Setting::length("half", "Half of the height", 16.0, 14.0, 19.0),
        Setting::count("windows", "Windows in a row", 5, 4, 7),
        Setting::count("rows", "Rows of windows", 3, 2, 3),
        Setting::length("wall", "Thickness of the silver", 1.2, 1.0, 1.6),
    ],
    build,
};

/// An arc whose middle lies behind the axis, `out` < 0 from it, turned around the axis: the radius is `radius`.
#[derive(Clone, Copy)]
struct Lemon {
    radius: f64,
    out: f64,
}

impl Lemon {
    fn tip(self) -> f64 {
        (-self.out / self.radius).acos()
    }

    /// The arc at an angle `u` around the axis, from one angle of its own to another.
    fn meridian(self, u: f64, from: f64, to: f64) -> Segment {
        let x = Vec3::new(u.cos(), u.sin(), 0.0);
        let frame = Frame { origin: x * self.out, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        Segment { curve: Curve::Circle { frame, radius: self.radius }, start: from, end: to }
    }

    /// The radius and height of the circle at an angle of the arc.
    fn ring(self, a: f64) -> (f64, f64) {
        (self.out + self.radius * a.cos(), self.radius * a.sin())
    }

    fn point(self, u: f64, a: f64) -> Vec3 {
        let (r, z) = self.ring(a);
        Vec3::new(r * u.cos(), r * u.sin(), z)
    }

    fn surface(self) -> Surface {
        let mut curve = self.meridian(0.0, -self.tip(), self.tip()).to_spline();
        let last = curve.points.len() - 1;
        curve.points[0].x = 0.0;
        curve.points[last].x = 0.0;
        Surface::Spline(Arc::new(SplineSurface::revolved(&curve, &Frame::WORLD, 0.0, TAU)))
    }

    /// The whole skin but for these windows, each from u to u and from angle to angle.
    fn skin(self, windows: &[[f64; 4]]) -> Piece {
        let hole = |&[u0, u1, a0, a1]: &[f64; 4]| {
            let ring = |a: f64, from, to| arc(self.ring(a).1, self.ring(a).0, from, to);
            vec![self.meridian(u0, a0, a1), ring(a1, u0, u1), self.meridian(u1, a1, a0), ring(a0, u1, u0)]
        };
        Piece { surface: self.surface(), borders: windows.iter().map(hole).collect() }
    }

    /// The room inside: the discs πr² summed from tip to tip.
    fn volume(self) -> f64 {
        let (r, out) = (self.radius, self.out);
        let h = (r * r - out * out).sqrt();
        TAU * (h * r * r - h * h * h / 3.0 + out * r * r * (h / r).asin())
    }
}

/// The four faces that close the wall around a window.
fn reveal(outer: Lemon, inner: Lemon, [u0, u1, a0, a1]: [f64; 4]) -> Result<Vec<Piece>> {
    let mut all = Vec::new();
    for a in [a0, a1] {
        let (mut low, mut high) = (inner.ring(a), outer.ring(a));
        if low.1 > high.1 {
            (low, high) = (high, low);
        }
        all.push(plate(low, high, u0, u1)?);
    }
    for u in [u0, u1] {
        let x = Vec3::new(u.cos(), u.sin(), 0.0);
        let frame = Frame { origin: Vec3::ZERO, x, y: Vec3::Z, z: x.cross(Vec3::Z) };
        let border = vec![
            outer.meridian(u, a0, a1),
            line(outer.point(u, a1), inner.point(u, a1))?,
            inner.meridian(u, a1, a0),
            line(inner.point(u, a0), outer.point(u, a0))?,
        ];
        all.push(Piece { surface: Surface::Plane { frame }, borders: vec![border] });
    }
    Ok(all)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, half) = (values.number("width")?, values.number("half")?);
    let (count, rows, wall) = (values.count("windows")?, values.count("rows")?, values.number("wall")?);
    let out = (width * width - half * half) / (2.0 * width);
    let outer = Lemon { radius: width - out, out };
    let inner = Lemon { radius: outer.radius - wall, out };
    // Every second row is turned by half a window.
    let reach = 0.68 * inner.tip();
    let (tall, step) = (2.0 * reach / f64::from(rows), TAU / f64::from(count));
    let windows: Vec<[f64; 4]> = (0..rows)
        .flat_map(|row| {
            (0..count).map(move |i| {
                let u = step * (f64::from(i) + 0.5 * f64::from(row % 2) + 0.1);
                let a = -reach + tall * f64::from(row);
                [u, u + 0.68 * step, a + 0.12 * tall, a + 0.88 * tall]
            })
        })
        .collect();

    stage.step("Two skins", format!("The outer and the inner skin, {} windows cut out of each.", windows.len()));
    let mut pieces = vec![outer.skin(&windows), inner.skin(&windows)];
    stage.step("Line the windows", "Two pieces of cones and two flat pieces close the wall around each window.");
    for window in &windows {
        pieces.extend(reveal(outer, inner, *window)?);
    }
    stage.step("Sew", "All faces become one solid with a wall of even thickness.");
    let cage = sew(&mut stage.shapes, &pieces, 1e-5)?.body;
    let (faces, size) = examine(&stage.shapes, &cage)?;
    stage.proof("Faces", faces.faces.len() as f64, "", 2.0 + 4.0 * windows.len() as f64);
    let (r, s) = (outer.radius, inner.radius);
    let hole = |&[u0, u1, a0, a1]: &[f64; 4]| {
        (u1 - u0) * (out * (a1 - a0) * (r * r - s * s) / 2.0 + (a1.sin() - a0.sin()) * (r * r * r - s * s * s) / 3.0)
    };
    let metal = outer.volume() - inner.volume() - windows.iter().map(hole).sum::<f64>();
    stage.proof("Silver of the cage", size?.volume, "mm³", metal);
    stage.show("Cage", Look::Aluminium, cage)?;

    stage.step(
        "Stone and chain",
        "A red stone on two pins, an eye on the upper tip with a link of the chain, a bead below.",
    );
    let stone = width * 0.45;
    let ball = sphere(&mut stage.shapes, Vec3::ZERO, stone)?;
    stage.show("Stone", Look::Red, ball)?;
    let top = (inner.radius.powi(2) - (0.5 - out).powi(2)).sqrt();
    let lower = rod(&mut stage.shapes, -Vec3::Z * top, -Vec3::Z * (stone - 0.3), 0.5)?;
    let upper = rod(&mut stage.shapes, Vec3::Z * (stone - 0.3), Vec3::Z * top, 0.5)?;
    stage.show("Lower pin", Look::Steel, lower)?;
    stage.show("Upper pin", Look::Steel, upper)?;
    let eye = Axis { origin: Vec3::Z * (half + 2.6), direction: Vec3::Y };
    let eye = torus(&mut stage.shapes, &eye, 2.6, 0.7)?;
    stage.show("Eye", Look::Steel, eye)?;
    let link = Axis { origin: Vec3::Z * (half + 6.6), direction: Vec3::X };
    let link = torus(&mut stage.shapes, &link, 3.0, 0.7)?;
    stage.show("Link", Look::Steel, link)?;
    let bead = sphere(&mut stage.shapes, -Vec3::Z * (half + 1.6), 2.2)?;
    stage.show("Bead", Look::Blue, bead)?;
    Ok(())
}
