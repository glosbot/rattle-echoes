// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lever handle of a door: its upper edges are slim at the hub and full where the hand lies.

use super::{edges, round, same};
use crate::draw::{at, block, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved, turn};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "lever",
    name: "Lever handle of a door",
    about: "The handle of a door. Where the hand lies, the two side faces lean inwards under it, so that the fingers find \
            a hold, and the upper edges are very round. Near the neck the sides stand upright and the edges are slim. \
            Each upper edge is one straight line with one face beside it here and another one there, and it takes two \
            radii. Both roundings end flat where they meet: a small step that one can feel.",
    look_at: "The large piece in front is the place where the grip begins: the sharp little triangle below is the \
              shoulder where the upright side ends, and above it the slim rounding goes over into the full one in a flat \
              step. Move the start of the grip and both radii.",
    variants: &[
        "different radii on edges that go on into each other",
        "end where one face beside the edge goes on into another, or in a face along the edge",
    ],
    settings: &[
        Setting::length("slim", "Radius near the neck", 1.5, 1.0, 2.5),
        Setting::length("full", "Radius where the hand lies", 6.0, 3.5, 6.0),
        Setting::length("lean", "How far the sides go in under the grip", 5.0, 2.0, 6.0),
        Setting::length("start", "Where the grip begins", 40.0, 25.0, 60.0),
    ],
    build,
};

/// The lever: its two ends, half its width, its lower and upper face.
const BUTT: f64 = -13.0;
const TIP: f64 = 120.0;
const WIDE: f64 = 12.0;
const LOW: f64 = 40.0;
const TOP: f64 = 54.0;

/// The lever between two places along it, `times` as large, with its upper edges sharp.
fn bar(shapes: &mut Shapes, times: f64, ends: [f64; 2], start: f64, lean: f64) -> Result<Body> {
    let [butt, tip, start, wide, lean, low, top] =
        [ends[0], ends[1], start, WIDE, lean, LOW, TOP].map(|size| size * times);
    let near = block(shapes, Vec3::new(butt, -wide, low), Vec3::new(start, wide, top))?;
    let across = Frame { origin: Vec3::X * start, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let trapezium = polygon(&[at(-wide + lean, low), at(wide - lean, low), at(wide, top), at(-wide, top)])?;
    let grip = raise(shapes, &across, &[trapezium], tip - start)?;
    join(shapes, &[&near, &grip])
}

/// Rounds both upper edges of such a bar, one radius before the shoulder and another one behind it.
fn soften(shapes: &mut Shapes, body: &Body, times: f64, start: f64, radii: [f64; 2]) -> Result<Body> {
    let upper = |p: Vec3| same(p.z, TOP * times) && same(p.y.abs(), WIDE * times);
    let thin = |p: Vec3| upper(p) && p.x < start * times;
    let thick = |p: Vec3| upper(p) && p.x > start * times;
    round(shapes, body, &[(&thin, radii[0] * times), (&thick, radii[1] * times)])
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (slim, full) = (values.number("slim")?, values.number("full")?);
    let (lean, start) = (values.number("lean")?, values.number("start")?);

    stage.step("Lever", format!("A bar of 24 x 14 mm. Beyond {start} mm both sides lean in by {lean} mm below."));
    let sharp = bar(&mut stage.shapes, 1.0, [BUTT, TIP], start, lean)?;
    stage.before("Lever with sharp edges", sharp.clone())?;

    stage.step("Two radii", format!("{slim} mm on both upper edges up to the shoulder, {full} mm from there on."));
    let soft = soften(&mut stage.shapes, &sharp, 1.0, start, [slim, full])?;
    // By hand: cross-section times length, for the right angle near the neck and the sharper one at the grip
    let square = (1.0 - PI / 4.0) * slim * slim;
    let inside = ((TOP - LOW) / lean).atan();
    let half = inside / 2.0;
    let steep = full * full * (1.0 / half.tan() - (PI - inside) / 2.0);
    let taken = measure(&stage.shapes, &sharp)?.volume - measure(&stage.shapes, &soft)?.volume;
    let by_hand = 2.0 * ((start - BUTT) * square + (TIP - start) * steep);
    stage.proof("Material that the lever loses", taken, "mm³", by_hand);
    let faces = echoes_kernel::topology(&stage.shapes, &sharp)?;
    let upper = |p: Vec3| same(p.z, TOP) && same(p.y.abs(), WIDE);
    stage.note("Upper edges with one radius or the other", edges(&faces, upper).len() as f64, "");

    stage.step("Neck and rosette", "A round neck under the lever and a rose with two screw holes, rounded at its rim.");
    let shapes = &mut stage.shapes;
    let rose = rod(shapes, Vec3::ZERO, Vec3::Z * 9.0, 27.0)?;
    let neck = rod(shapes, Vec3::Z * 8.0, Vec3::Z * (LOW + 1.0), 10.0)?;
    let foot = join(shapes, &[&rose, &neck])?;
    let ring = |p: Vec3| same(p.z, 9.0);
    let foot = round(shapes, &foot, &[(&ring, 3.0)])?;
    let drills = [-19.0, 19.0].map(|y| rod(shapes, Vec3::new(0.0, y, -1.0), Vec3::new(0.0, y, 12.0), 2.5));
    let [one, two] = drills;
    let foot = cut(shapes, &foot, &[&one?, &two?])?;
    let body = join(shapes, &[&foot, &soft])?;
    stage.show("Handle", Look::Aluminium, body)?;

    stage.step("The step, enlarged", "The piece where the grip begins, made three times as large.");
    let times = 3.0;
    let shapes = &mut stage.shapes;
    let piece = bar(shapes, times, [start - 8.0, start + 9.0], start, lean)?;
    let piece = soften(shapes, &piece, times, start, [slim, full])?;
    // Its near side turned a little towards the one who looks
    let axis = Axis { origin: Vec3::X * (start * times), direction: Vec3::Z };
    let piece = moved(shapes, &piece, &turn(&axis, -FRAC_PI_2 / 6.0)?)?;
    let to = Matrix { origin: Vec3::new(115.0 - start * times, -135.0, -LOW * (times - 1.0)), ..Matrix::IDENTITY };
    let piece = moved(shapes, &piece, &to)?;
    stage.show("Where the grip begins, enlarged", Look::Blue, piece)
}
