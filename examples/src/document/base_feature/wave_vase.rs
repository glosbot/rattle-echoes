// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A twisted vase from a formula in two sizes: the smaller one is cut out of the larger one.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved, surface::sew};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "wave_vase",
    name: "Twisted vase with waves",
    about: "The skin of this vase exists only as a formula: a radius for every angle and height, with waves that wind \
            around it. The program works out rings of points and closes them to a body. A second, smaller body from the \
            same formula is the hollow; the foot is an ordinary round plate that is joined to it.",
    look_at: "The copy beside it is cut open: the wall follows the waves on both sides. Change the waves and the twist, \
              and both bodies come anew.",
    variants: &["a body made by a program, put into the design"],
    settings: &[
        Setting::count("waves", "Waves around it", 7, 3, 12),
        Setting::length("depth", "Depth of the waves", 3.0, 0.5, 5.0),
        Setting::angle("twist", "Twist from bottom to top", 100.0, 0.0, 180.0),
        Setting::length("height", "Height", 110.0, 70.0, 140.0),
        Setting::length("wall", "Wall", 3.0, 2.0, 5.0),
    ],
    build,
};

/// Rings from bottom to top, and points in a ring for each wave.
const RINGS: u32 = 28;
const PER_WAVE: u32 = 10;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (height, wall) = (values.number("height")?, values.number("wall")?);
    let (waves, depth, twist) = (values.count("waves")?, values.number("depth")?, values.angle("twist")?);
    let skin = Skin { waves: f64::from(waves), depth, twist, height, smaller: 0.0 };
    let points = waves * PER_WAVE;

    stage.step("Outside", format!("{RINGS} rings of {points} points each, from the formula, closed to a body."));
    let outside = skin.body(&mut stage.shapes, 0.0, height, points)?;
    let volume = measure(&stage.shapes, &outside)?.volume;
    stage.proof("Volume inside the outer skin", volume, "mm³", skin.volume(0.0, height, points));
    stage.before("Outside, still full", outside.clone())?;

    stage.step(
        "Hollow",
        format!("The same formula, {wall} mm smaller. It goes out at the top and stops above the bottom."),
    );
    let inner = Skin { smaller: wall, ..skin };
    let hollow = inner.body(&mut stage.shapes, wall + 1.0, height + 2.0, points)?;
    let vase = cut(&stage.shapes, &outside, &[&hollow])?;
    stage.tool("Hollow", hollow)?;

    stage.step("Foot", "A round plate, joined to the body from the program.");
    let foot = rod(&mut stage.shapes, Vec3::Z * -4.0, Vec3::Z * 1.0, skin.radius(0.0, 0.0) + depth + 3.0)?;
    let vase = join(&stage.shapes, &[&vase, &foot])?;
    stage.show("Vase", Look::Blue, vase.clone())?;

    stage.step("Cut open", "The same vase without its front half, moved aside.");
    let front = block(&mut stage.shapes, Vec3::new(-80.0, -80.0, -10.0), Vec3::new(80.0, 0.0, height + 10.0))?;
    let half = cut(&stage.shapes, &vase, &[&front])?;
    let aside = Matrix { origin: Vec3::X * 95.0, ..Matrix::IDENTITY };
    let half = moved(&mut stage.shapes, &half, &aside)?;
    stage.show("Vase, cut open", Look::White, half)
}

/// The formula of the vase.
#[derive(Clone, Copy)]
struct Skin {
    waves: f64,
    depth: f64,
    twist: f64,
    height: f64,
    /// How much smaller all radii are.
    smaller: f64,
}

impl Skin {
    /// How far the skin is from the axis, by the angle and the height.
    fn radius(&self, angle: f64, z: f64) -> f64 {
        let up = z / self.height;
        let belly = 24.0 + 9.0 * (PI * (1.15 * up + 0.1)).sin();
        belly + self.depth * (self.waves * (angle - self.twist * up)).cos() - self.smaller
    }

    fn ring(&self, z: f64, points: u32) -> Vec<Vec3> {
        let point = |number| {
            let angle = TAU * f64::from(number) / f64::from(points);
            Vec3::new(angle.cos(), angle.sin(), 0.0) * self.radius(angle, z) + Vec3::Z * z
        };
        (0..points).map(point).collect()
    }

    /// The triangles of the skin, seen from outside, and the two lids.
    fn faces(&self, low: f64, high: f64, points: u32) -> Vec<Vec<Vec3>> {
        let rings: Vec<Vec<Vec3>> =
            (0..=RINGS).map(|i| self.ring(low + (high - low) * f64::from(i) / f64::from(RINGS), points)).collect();
        let mut faces = Vec::new();
        for pair in rings.windows(2) {
            for (i, next) in (0..points as usize).map(|i| (i, (i + 1) % points as usize)) {
                faces.push(vec![pair[0][i], pair[0][next], pair[1][next]]);
                faces.push(vec![pair[0][i], pair[1][next], pair[1][i]]);
            }
        }
        faces.push(rings[0].iter().rev().copied().collect());
        faces.push(rings[RINGS as usize].clone());
        faces
    }

    fn body(&self, shapes: &mut Shapes, low: f64, high: f64, points: u32) -> Result<Body> {
        let faces: Vec<_> = self.faces(low, high, points).into_iter().map(|corners| vec![corners]).collect();
        sew(shapes, &faces)
    }

    /// Each face and the origin span a pyramid; the sum of them all, with their signs, is the volume.
    fn volume(&self, low: f64, high: f64, points: u32) -> f64 {
        let pyramid = |face: &Vec<Vec3>| -> f64 {
            face[1..].windows(2).map(|pair| face[0].dot(pair[0].cross(pair[1])) / 6.0).sum()
        };
        self.faces(low, high, points).iter().map(pyramid).sum()
    }
}
