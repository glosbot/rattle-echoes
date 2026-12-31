// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A grain hopper: a bin that runs together into a small outlet, which lies beside its middle.

use crate::draw::{at, block, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved,
    solid::{Wedge, half_space, wedge},
};

pub(super) const EXAMPLE: Example = Example {
    key: "hopper",
    name: "Grain hopper",
    about: "A steel bin whose funnel leads to a small outlet at one side. The funnel is a wedge with a larger upper end \
            that is shifted against the lower one, hollowed out by a second wedge. The legs are wedges as well, and the \
            heap of grain is one that ends in a tip.",
    look_at: "Beside the hopper stands the same one cut open: the grain follows the slanted walls. Shift the outlet until \
              one wall stands upright, and change its size.",
    variants: &["box whose upper end is smaller or shifted"],
    settings: &[
        Setting::length("width", "Length of the bin", 300.0, 240.0, 360.0),
        Setting::length("outlet", "Width of the outlet", 60.0, 40.0, 110.0),
        Setting::length("shift", "Outlet beside the middle", 70.0, 0.0, 120.0),
        Setting::length("height", "Height of the funnel", 190.0, 130.0, 260.0),
    ],
    build,
};

/// Depth of the bin, its height above the funnel, the thickness of the steel, and how high the outlet hangs.
const DEPTH: f64 = 220.0;
const BIN: f64 = 110.0;
const STEEL: f64 = 5.0;
const FLOOR: f64 = -170.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, outlet) = (values.number("width")?, values.number("outlet")?);
    let (shift, height) = (values.number("shift")?, values.number("height")?);
    // The outlet hangs above the origin; the bin lies beside it.
    let middle = Vec3::X * shift;
    let funnel = |more: f64| Wedge {
        bottom: [outlet + more, outlet + more],
        top: [width + more, DEPTH + more],
        shift: [shift, 0.0],
        height,
    };
    let bin = |shapes: &mut Shapes, more: f64, top: f64| {
        let half = at(width + more, DEPTH + more) * 0.5;
        block(shapes, middle - half + Vec3::Z * height, middle + half + Vec3::Z * top)
    };
    let spout = |shapes: &mut Shapes, more: f64, low: f64| {
        let half = at(outlet + more, outlet + more) * 0.5;
        block(shapes, -half + Vec3::Z * low, half)
    };

    stage.step("Funnel", format!("From {outlet} x {outlet} mm up to {width} x {DEPTH} mm, {shift} mm to the side."));
    let outside = wedge(&mut stage.shapes, &Frame::WORLD, &funnel(2.0 * STEEL))?;
    stage.before("Funnel, still solid", outside.clone())?;
    let hollow = wedge(&mut stage.shapes, &Frame::WORLD, &funnel(0.0))?;
    // The area between two rectangles, taken over the height: h (2ab + 2cd + ad + bc) / 6.
    let (a, c, d) = (outlet, width, DEPTH);
    let formula = height * (2.0 * a * a + 2.0 * c * d + a * d + a * c) / 6.0;
    stage.proof("Room in the funnel", measure(&stage.shapes, &hollow)?.volume, "mm³", formula);
    stage.tool("Second wedge that hollows it out", hollow.clone())?;

    stage.step("Bin and legs", "The upright walls, a rim, a short spout, and four legs that are thinner at the floor.");
    let top = height + BIN;
    let walls = bin(&mut stage.shapes, 2.0 * STEEL, top)?;
    let half = at(width + 34.0, DEPTH + 34.0) * 0.5;
    let rim = block(&mut stage.shapes, middle - half + Vec3::Z * (top - 10.0), middle + half + Vec3::Z * top)?;
    let mut parts = vec![outside, walls, rim, spout(&mut stage.shapes, 2.0 * STEEL, -30.0)?];
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        // Its upper end stays at the corner of the bin while the foot stands a little farther out.
        let foot = middle + Vec3::new(x * (width / 2.0 + 14.0), y * (DEPTH / 2.0 + 14.0), FLOOR);
        let leg =
            Wedge { bottom: [18.0; 2], top: [30.0; 2], shift: [-x * 11.0, -y * 11.0], height: height + 60.0 - FLOOR };
        parts.push(wedge(&mut stage.shapes, &Frame { origin: foot, ..Frame::WORLD }, &leg)?);
    }
    let raw = join(&stage.shapes, &parts.iter().collect::<Vec<_>>())?;
    let inside = [bin(&mut stage.shapes, 0.0, top + 1.0)?, spout(&mut stage.shapes, 0.0, -31.0)?];
    let steel = cut(&stage.shapes, &raw, &[&hollow, &inside[0], &inside[1]])?;
    stage.show("Hopper", Look::Steel, steel.clone())?;

    stage.step("Grain", "It fills the funnel and half of the bin, and its heap is a wedge that ends in a tip.");
    let level = height + BIN / 2.0;
    let fill = bin(&mut stage.shapes, 0.0, level)?;
    let heap = Wedge { bottom: [width, DEPTH], top: [0.0; 2], shift: [0.0; 2], height: 45.0 };
    let heap = wedge(&mut stage.shapes, &Frame { origin: middle + Vec3::Z * level, ..Frame::WORLD }, &heap)?;
    let grain = join(&stage.shapes, &[&hollow, &fill, &heap])?;
    let whole = formula + c * d * (BIN / 2.0 + 45.0 / 3.0);
    stage.proof("Grain", measure(&stage.shapes, &grain)?.volume, "mm³", whole);
    stage.show("Grain", Look::Yellow, grain.clone())?;

    stage.step("Cut open", "The same hopper without its front half, moved to the side.");
    let aside = Matrix { origin: Vec3::X * (width + 190.0), ..Matrix::IDENTITY };
    let plane = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let mut behind = |body: &Body| -> Result<Body> {
        let half = half_space(&mut stage.shapes, &plane, &[body])?;
        let half = echoes_kernel::intersect(&stage.shapes, body, &half)?;
        moved(&mut stage.shapes, &half, &aside)
    };
    let (steel, grain) = (behind(&steel)?, behind(&grain)?);
    stage.show("Hopper, cut open", Look::Blue, together(&[steel])?)?;
    stage.show("Grain, cut open", Look::Yellow, grain)
}
