// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model railway mountain: joined from two peaks, bored through for the track, and parted into rock and snow.

use super::facet::{block, ngon, prism, rings};
use crate::draw::together;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, common, cut, join, measure, moved, scale};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "mountain",
    name: "Model railway mountain with a tunnel",
    about: "A mountain for a model railway, made of flat facets. Two peaks are joined into one mountain, a tunnel is cut \
            through it for the track, and a jagged cloud splits it: what the two share is snow, what is left is rock.",
    look_at: "Look into the tunnel mouth behind the engine: the cut leaves a clean opening. The white snow is the common \
              part of mountain and cloud. Widen the tunnel or lower the snow line.",
    variants: &["flat facets"],
    settings: &[
        Setting::length("width", "Width of the tunnel", 13.0, 10.0, 16.0),
        Setting::length("height", "Height of the tunnel", 17.0, 14.0, 21.0),
        Setting::length("snow", "Height of the snow line", 30.0, 24.0, 38.0),
        Setting::length("track", "Track to the side", -5.0, -9.0, 3.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Join the peaks", "Two rough peaks of triangles that reach into each other become one mountain.");
    let main = peak(&mut stage.shapes, Vec3::new(-4.0, 4.0, 0.0), 40.0, 56.0, 0.4)?;
    let side = peak(&mut stage.shapes, Vec3::new(24.0, -4.0, 0.0), 24.0, 36.0, 2.3)?;
    let mountain = join(&stage.shapes, &[&main, &side])?;
    stage.before("Mountain before the tunnel", mountain.clone())?;

    stage.step("Cut the tunnel", "An arch of flat strips is cut right through, from the front to the back.");
    let tool = arch(&mut stage.shapes, values.number("track")?, values.number("width")?, values.number("height")?)?;
    stage.tool("Tunnel tool", tool.clone())?;
    let bored = cut(&stage.shapes, &mountain, &[&tool])?;
    let removed = common(&stage.shapes, &[&mountain, &tool])?;

    stage.step("Snow and rock", "Common with a jagged cloud gives the snow cap; the cloud cut away leaves the rock.");
    let cloud = cloud(&mut stage.shapes, values.number("snow")?)?;
    stage.tool("Snow cloud", cloud.clone())?;
    let snow = common(&stage.shapes, &[&bored, &cloud])?;
    let rock = cut(&stage.shapes, &bored, &[&cloud])?;
    let [whole, after, gone, cap, base] =
        [&mountain, &bored, &removed, &snow, &rock].map(|body| measure(&stage.shapes, body).map(|size| size.volume));
    let (after, cap) = (after?, cap?);
    stage.proof("Snow and rock together", cap + base?, "mm³", after);
    stage.proof("Mountain with the tunnel", after, "mm³", whole? - gone?);
    stage.note("Triangles of the mountain", bored.mesh.triangles.len() as f64, "");
    stage.show("Rock", Look::Grey, rock)?;
    stage.show("Snow", Look::White, snow)?;

    stage.step("Layout", "A board, the track through the tunnel, an engine with a wagon, and some firs.");
    scenery(stage, values.number("track")?)
}

/// A rough peak: rings of thirteen points that grow narrower, each corner a bit off by a fixed wave.
fn peak(shapes: &mut Shapes, foot: Vec3, radius: f64, height: f64, seed: f64) -> Result<Body> {
    let levels = [(0.0, 1.0), (0.16, 0.86), (0.36, 0.66), (0.57, 0.45), (0.78, 0.27)];
    let mut all: Vec<Vec<Vec3>> = levels
        .iter()
        .enumerate()
        .map(|(level, &(up, wide))| {
            (0..13)
                .map(|i| {
                    let turn = TAU * f64::from(i) / 13.0 + 0.13 * level as f64;
                    let wave = (3.0 * turn + seed + 1.7 * level as f64).sin();
                    let ripple = (7.0 * turn + 2.0 * seed + 3.1 * level as f64).sin();
                    let out = radius * wide * (1.0 + 0.13 * wave + 0.09 * ripple);
                    let lift = if level == 0 { 0.0 } else { height * 0.05 * ripple };
                    foot + Vec3::new(out * turn.cos(), out * turn.sin(), height * up + lift)
                })
                .collect()
        })
        .collect();
    all.push(vec![foot + Vec3::new(2.0, 1.0, height)]);
    rings(shapes, &all)
}

/// The tunnel tool: flat floor, straight walls and a round arch of six strips, long enough for any mountain.
fn arch(shapes: &mut Shapes, x: f64, width: f64, height: f64) -> Result<Body> {
    let half = width / 2.0;
    let spring = height - half;
    let mut outline = vec![Vec3::new(x - half, -70.0, -1.0), Vec3::new(x + half, -70.0, -1.0)];
    for i in 0..=6 {
        let turn = TAU / 2.0 * f64::from(i) / 6.0;
        outline.push(Vec3::new(x + half * turn.cos(), -70.0, spring + half * turn.sin()));
    }
    // Seen from +y the outline runs the other way round.
    outline.reverse();
    prism(shapes, &outline, Vec3::Y * 140.0)
}

/// What is above the snow line: flat on top, with a zigzag underside.
fn cloud(shapes: &mut Shapes, line: f64) -> Result<Body> {
    let ring = |z: f64, zig: f64| -> Vec<Vec3> {
        (0..14)
            .map(|i| {
                let turn = TAU * f64::from(i) / 14.0;
                let drop = if i % 2 == 0 { zig } else { -zig };
                Vec3::new(80.0 * turn.cos(), 80.0 * turn.sin(), z + drop)
            })
            .collect()
    };
    rings(shapes, &[vec![Vec3::new(0.0, 0.0, line + 1.0)], ring(line, 5.0), ring(90.0, 0.0)])
}

fn scenery(stage: &mut Stage, x: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let board = block(shapes, Vec3::new(-52.0, -66.0, -5.0), Vec3::new(52.0, 48.0, -0.6))?;
    let mut track = Vec::new();
    for side in [-3.85, 3.85] {
        track.push(block(shapes, Vec3::new(x + side - 0.6, -65.0, 0.6), Vec3::new(x + side + 0.6, 47.0, 1.8))?);
    }
    let mut sleepers = Vec::new();
    for i in 0..22 {
        let y = -64.0 + 5.0 * f64::from(i);
        sleepers.push(block(shapes, Vec3::new(x - 6.0, y, -0.6), Vec3::new(x + 6.0, y + 2.2, 0.6))?);
    }
    let mut firs = Vec::new();
    for (fx, fy, size) in
        [(-42.0, -34.0, 1.2), (-32.0, -50.0, 0.9), (28.0, -46.0, 1.1), (42.0, -30.0, 0.9), (16.0, -56.0, 0.8)]
    {
        let foot = Vec3::new(fx, fy, -0.6);
        let ring = |z: f64, r: f64| ngon(foot + Vec3::Z * z, r * size, 7, 0.3);
        let tree = rings(shapes, &[ring(0.0, 1.5), ring(3.0 * size, 1.5)])?;
        let low = rings(shapes, &[ring(3.0 * size, 6.0), vec![foot + Vec3::Z * 12.0 * size]])?;
        let high = rings(shapes, &[ring(8.0 * size, 4.5), vec![foot + Vec3::Z * 17.0 * size]])?;
        firs.push(join(shapes, &[&tree, &low, &high])?);
    }
    stage.show("Board", Look::Green, board)?;
    stage.show("Rails", Look::Steel, together(&track)?)?;
    stage.show("Sleepers", Look::Wood, together(&sleepers)?)?;
    stage.show("Firs", Look::Green, together(&firs)?)?;
    engine(stage, Vec3::new(x, -46.0, 1.8))
}

/// A small engine that stands on the rails in front of the tunnel, made of joined and cut facet bodies.
fn engine(stage: &mut Stage, at: Vec3) -> Result<()> {
    let shapes = &mut stage.shapes;
    let frame = block(shapes, Vec3::new(-4.5, -12.0, 2.0), Vec3::new(4.5, 9.0, 3.8))?;
    let boiler: Vec<Vec3> = ngon(Vec3::ZERO, 3.6, 12, 0.0).iter().map(|p| Vec3::new(p.x, -11.0, 6.6 - p.y)).collect();
    let boiler = prism(shapes, &boiler, Vec3::Y * 12.5)?;
    let cab = block(shapes, Vec3::new(-4.5, 1.0, 3.2), Vec3::new(4.5, 9.0, 14.0))?;
    let window = block(shapes, Vec3::new(-6.0, 2.5, 8.5), Vec3::new(6.0, 7.5, 12.0))?;
    let cab = cut(shapes, &cab, &[&window])?;
    let roof = block(shapes, Vec3::new(-5.2, 0.2, 13.4), Vec3::new(5.2, 9.8, 15.4))?;
    let funnel = |z: f64, r: f64| ngon(Vec3::new(0.0, -8.0, z), r, 10, 0.0);
    let funnel = rings(shapes, &[funnel(9.0, 1.3), funnel(14.0, 1.3), funnel(16.0, 2.4)])?;
    let body = join(shapes, &[&frame, &boiler, &cab, &roof, &funnel])?;
    let mut wheels = Vec::new();
    for y in [-8.0, -1.0, 6.0] {
        for side in [-5.5, 5.5] {
            let disc: Vec<Vec3> =
                ngon(Vec3::ZERO, 2.4, 12, 0.0).iter().map(|p| Vec3::new(side - 0.8, y + p.x, 2.4 + p.y)).collect();
            wheels.push(prism(shapes, &disc, Vec3::X * 1.6)?);
        }
    }
    let place = Matrix { origin: at, ..scale(Vec3::ZERO, 0.7)? };
    let body = moved(shapes, &body, &place)?;
    let wheels = moved(shapes, &together(&wheels)?, &place)?;
    stage.show("Engine", Look::Red, body)?;
    stage.show("Wheels", Look::Black, wheels)
}
