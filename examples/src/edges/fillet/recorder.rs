// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The head of a recorder: the beak is ground aslant, and what is left of its rim, an arc, gets a round lip.

use super::{edges, round, same};
use crate::draw::{at, level, polygon, raise, rectangle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Axis, Body, Frame, Matrix, Result, Vec3, cut, join, measure, moved, turn};

pub(super) const EXAMPLE: Example = Example {
    key: "recorder",
    name: "Mouthpiece of a recorder",
    about: "The head joint of a recorder. The player takes the beak between the lips: it is a round bar that was ground \
            aslant, so only an arc of its rim is left. That arc is made round. The rounding does not stop short of the \
            slanted face: it runs into it and ends there, as if the rim had been rounded before the beak was ground.",
    look_at: "Look at the large tip in front: the round lip runs out into the slanted face, without a step or a gap. \
              Grind the beak flatter or steeper, or take more of the rim away, and follow the end of the arc. The grey \
              head behind has the sharp rim.",
    variants: &["arc whose rounding ends in a slanted face"],
    settings: &[
        Setting::length("lip", "Radius of the lip", 2.0, 0.5, 2.5),
        Setting::angle("slope", "Slant of the beak", 50.0, 35.0, 62.0),
        Setting::length("keep", "Where the slanted cut meets the end, behind the middle", 1.0, -2.0, 5.0),
    ],
    build,
};

/// Radius and length of the head, the radius of its bore, and the ring at its lower end.
const HEAD: f64 = 13.0;
const LONG: f64 = 75.0;
const BORE: f64 = 8.0;
const RING: f64 = 15.0;
/// How much of the end is shown enlarged.
const DEEP: f64 = 16.0;

/// The head with the sharp rim before the beak is ground: a bar with a ring at its foot.
fn blank(stage: &mut Stage) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let bar = rod(shapes, Vec3::ZERO, Vec3::Z * LONG, HEAD)?;
    let ring = rod(shapes, Vec3::ZERO, Vec3::Z * 9.0, RING)?;
    join(shapes, &[&bar, &ring])
}

/// The upper end alone, `times` as large as in the head, with its foot at height 0.
fn end(stage: &mut Stage, times: f64, keep: f64, slope: f64, lip: f64) -> Result<Body> {
    let high = DEEP * times;
    let bar = rod(&mut stage.shapes, Vec3::ZERO, Vec3::Z * high, HEAD * times)?;
    let bar = ground(stage, &bar, keep * times, high, slope)?;
    let rim = |p: Vec3| same(p.z, high) && same(p.x.hypot(p.y), HEAD * times);
    let bar = round(&mut stage.shapes, &bar, &[(&rim, lip * times)])?;
    let way = rectangle(at(-4.5 * times, -7.0 * times), at(4.5 * times, -5.4 * times))?;
    let way = raise(&mut stage.shapes, &level(-1.0), &[way], high + 2.0)?;
    cut(&stage.shapes, &bar, &[&way])
}

/// Grinds the beak: takes away what lies beyond a slanted plane.
fn ground(stage: &mut Stage, body: &Body, keep: f64, height: f64, slope: f64) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let out = Vec3::new(0.0, slope.sin(), slope.cos());
    let place = Frame::around(Vec3::new(0.0, keep, height), out)
        .ok_or_else(|| echoes_kernel::Error::broken("no frame for the cut"))?;
    let outline = rectangle(at(-100.0, -100.0), at(100.0, 100.0))?;
    let off = raise(shapes, &place, &[outline], 100.0)?;
    cut(shapes, body, &[&off])
}

/// The bore, the window with its sharp lip, and the narrow windway that leads from the beak to it.
fn voice(stage: &mut Stage, body: &Body) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let bore = rod(shapes, -Vec3::Z, Vec3::Z * (LONG - 17.0), BORE)?;
    // Seen from the right: y to the back, z up. The lower side rises to the sharp edge that splits the air.
    let side = Frame { origin: Vec3::X * -4.5, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let window =
        polygon(&[at(-20.0, LONG - 32.0), at(-5.4, LONG - 24.0), at(-5.4, LONG - 17.0), at(-20.0, LONG - 17.0)])?;
    let window = raise(shapes, &side, &[window], 9.0)?;
    let way = rectangle(at(-4.5, -7.0), at(4.5, -5.4))?;
    let way = raise(shapes, &level(LONG - 18.0), &[way], 30.0)?;
    cut(shapes, body, &[&bore, &window, &way])
}

/// The rim at the end of the bar: a circle, or the arc that the grinding leaves of it.
fn rim(p: Vec3) -> bool {
    same(p.z, LONG) && same(p.x.hypot(p.y), HEAD)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lip, slope, keep) = (values.number("lip")?, values.angle("slope")?, values.number("keep")?);

    stage.step("Bar", "A bar of 26 mm with a ring of 30 mm at its foot, 75 mm long.");
    let blank = blank(stage)?;
    stage.step("Beak", "The back of the upper end is ground aslant. Of the circle at the end an arc is left.");
    let beak = ground(stage, &blank, keep, LONG, slope)?;
    stage.before("Beak with a sharp rim", beak.clone())?;

    stage.step("Lip", format!("The arc gets {lip} mm. Its rounding ends in the slanted face."));
    let soft = round(&mut stage.shapes, &beak, &[(&rim, lip)])?;
    // The second way: round the whole circle first and grind afterwards
    let whole = round(&mut stage.shapes, &blank, &[(&rim, lip)])?;
    let whole = ground(stage, &whole, keep, LONG, slope)?;
    let lost = measure(&stage.shapes, &beak)?.volume - measure(&stage.shapes, &soft)?.volume;
    let other = measure(&stage.shapes, &beak)?.volume - measure(&stage.shapes, &whole)?.volume;
    stage.proof("Material that the lip loses, against rounding first and grinding after", lost, "mm³", other);
    stage.note("Arcs round at the beak", edges(&echoes_kernel::topology(&stage.shapes, &beak)?, rim).len() as f64, "");

    stage.step(
        "Voice",
        "A bore of 16 mm, a window with a sharp edge below, and a windway of 9 x 1.6 mm up to the beak.",
    );
    let head = voice(stage, &soft)?;
    stage.show("Head joint", Look::Wood, head.clone())?;

    stage.step(
        "Tip, enlarged",
        "The upper end alone, two and a half times as large, turned so that one looks at the slant.",
    );
    let tip = end(stage, 2.5, keep, slope, lip)?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let tip = moved(&mut stage.shapes, &tip, &turn(&axis, 2.6)?)?;
    let aside = Matrix { origin: Vec3::new(72.0, -5.0, 0.0), ..Matrix::IDENTITY };
    let tip = moved(&mut stage.shapes, &tip, &aside)?;
    stage.show("Tip, two and a half times as large", Look::Wood, tip)?;

    stage.step("Sharp one behind", "The same head with the sharp rim, to compare.");
    let sharp = voice(stage, &beak)?;
    let aside = Matrix { origin: Vec3::new(-42.0, 10.0, 0.0), ..Matrix::IDENTITY };
    let sharp = moved(&mut stage.shapes, &sharp, &aside)?;
    stage.show("Head joint with a sharp lip", Look::Grey, sharp)
}
