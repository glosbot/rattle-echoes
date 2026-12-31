// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Moulded rubber caps for pointed fence posts: sharp inside as the post, round outside.

use super::back_half;
use crate::draw::{block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3,
    face::{Corners, Shell, shell},
    measure, moved,
    surface::sew,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "post_caps",
    name: "Rubber caps for fence posts",
    about: "The head of a square post with a pointed tip is shelled outwards with round corners. Inside, the cap is as \
            sharp as the post and fits on it; outside, every edge is a piece of a cylinder and every corner a piece of \
            a ball, also the tip where four faces meet.",
    look_at: "One post wears its cap, above the other one the cap is just being put on, and to the right is a cap cut in \
              two. Switch on the cap with sharp corners to see how far its tip would stick out.",
    variants: &["round outer edges", "inwards, outwards, both"],
    settings: &[
        Setting::length("wall", "Thickness of the rubber", 6.0, 3.0, 9.0),
        Setting::length("tip", "Height of the pointed tip", 40.0, 25.0, 70.0),
        Setting::length("width", "Width of the post", 70.0, 60.0, 90.0),
    ],
    build,
};

/// How deep the post stands in the cap, how long the posts are below that, and how far apart.
const DEPTH: f64 = 45.0;
const BELOW: f64 = 230.0;
const SPAN: f64 = 260.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, tip, width) = (values.number("wall")?, values.number("tip")?, values.number("width")?);

    stage.step("Posts and rails", "Two square posts with four-sided tips, and two boards between them.");
    let post = pointed(stage, width, -BELOW, tip)?;
    let second = placed(stage, &post, Vec3::X * SPAN)?;
    stage.show("Posts", Look::Wood, together(&[post, second])?)?;
    let mut rails = Vec::new();
    for low in [-190.0, -80.0] {
        let from = Vec3::new(-60.0, -width / 2.0 - 16.0, low);
        rails.push(block(&mut stage.shapes, from, Vec3::new(SPAN + 60.0, -width / 2.0, low + 55.0))?);
    }
    stage.show("Rails", Look::Wood, together(&rails)?)?;

    stage.step("Head of the post", format!("Only its upper {DEPTH} mm and the tip: this is what the cap covers."));
    let head = pointed(stage, width, 0.0, tip)?;
    stage.tool("Head of the post", head.clone())?;

    stage.step("Sharp cap", "With sharp corners the two sides of the skin go on until they cross.");
    let parts = echoes_kernel::topology(&stage.shapes, &head)?;
    let floor: Vec<u32> =
        (0..).zip(&parts.faces).filter(|(_, face)| face.centre.z.abs() < 0.1).map(|(i, _)| i).collect();
    let step = Shell { open: &floor, outside: wall, ..Shell::default() };
    let sharp = shell(&mut stage.shapes, &head, &parts, &step)?;
    let sharp = placed(stage, &sharp, Vec3::new(SPAN / 2.0, 140.0, 0.0))?;
    stage.before("Cap with sharp corners", sharp)?;

    stage.step("Round cap", format!("The floor is taken away, the other faces get {wall} mm outwards, round."));
    let step = Shell { corners: Corners::Round, ..step };
    let cap = shell(&mut stage.shapes, &head, &parts, &step)?;
    let volume = measure(&stage.shapes, &cap)?.volume;
    stage.proof("Rubber in one cap", volume, "mm³", rubber(width, tip, wall));
    stage.show("Cap on its post", Look::Black, cap.clone())?;

    stage.step("Put on and cut", "The second cap hovers above its post. A third one is cut in two and shows its wall.");
    let above = placed(stage, &cap, Vec3::new(SPAN, 0.0, tip + 50.0))?;
    stage.show("Cap going on", Look::Black, above)?;
    let half = back_half(&mut stage.shapes, &cap)?;
    stage.proof("Rubber in half a cap", measure(&stage.shapes, &half)?.volume, "mm³", volume / 2.0);
    let half = placed(stage, &half, Vec3::new(SPAN + 190.0, -width / 2.0, -90.0))?;
    stage.show("Cap cut in two", Look::Red, half)
}

/// A square post from the height `low` up to `DEPTH`, with a tip of this height on it.
fn pointed(stage: &mut Stage, width: f64, low: f64, tip: f64) -> Result<Body> {
    let w = width / 2.0;
    let ring = |z: f64| [[-w, -w], [w, -w], [w, w], [-w, w]].map(|[x, y]| Vec3::new(x, y, z));
    let (foot, top) = (ring(low), ring(DEPTH));
    let point = Vec3::new(0.0, 0.0, DEPTH + tip);
    let mut faces = vec![vec![vec![foot[3], foot[2], foot[1], foot[0]]]];
    for i in 0..4 {
        let j = (i + 1) % 4;
        faces.push(vec![vec![foot[i], foot[j], top[j], top[i]]]);
        faces.push(vec![vec![top[i], top[j], point]]);
    }
    sew(&mut stage.shapes, &faces)
}

/// By Steiner's formula: everything within `t` of the head, above its floor, without the head itself. The upright part
/// grows like a square with round corners; the tip is a pyramid with all that is within `t` of it, less the part of that
/// below its floor.
fn rubber(s: f64, p: f64, t: f64) -> f64 {
    let pyramid = s * s * p / 3.0;
    let slope = p.hypot(s / 2.0);
    let area = s * s + 2.0 * s * slope;
    // The angles between the normals: at the four sides of the floor, and along the four slanted edges
    let foot = FRAC_PI_2 + (s / 2.0).atan2(p);
    let flank = (s * s / 4.0 / (slope * slope)).acos();
    let bend = (4.0 * s * foot + 4.0 * p.hypot(s / 2f64.sqrt()) * flank) / 2.0;
    let around = pyramid + area * t + bend * t * t + 4.0 / 3.0 * PI * t.powi(3);
    let under = s * s * t + PI * t * t * s + 2.0 / 3.0 * PI * t.powi(3);
    let upright = DEPTH * (s * s + 4.0 * s * t + PI * t * t);
    upright + around - under - s * s * DEPTH - pyramid
}

fn placed(stage: &mut Stage, body: &Body, by: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: by, ..Matrix::IDENTITY })
}
