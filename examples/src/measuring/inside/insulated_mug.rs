// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A field of dots through a mug with double walls: each dot asks whether it lies in the material.

use crate::draw::{at, block, dots, rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    cut, join,
    measures::{Place, Thing, Tree, exact_place},
    solid::{PathCorners, Pipe, PipeSection, Revolve, pipe, revolve},
    topology,
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "insulated_mug",
    name: "Mug with double walls, tested by dots",
    about: "A mug that keeps tea hot has two walls with an empty room between them, which nobody sees from outside. A \
            field of dots stands in the plane through its middle, on one half of it, and the operation answers for each one: yellow dots \
            lie in the material, red ones exactly on its skin, and blue ones in the air. The closed room between the \
            walls counts as air, although it is all around closed.",
    look_at: "The front half of the mug is cut away, so that you see its walls behind the dots. Shift the dots by a \
              fraction and the red ones turn yellow or blue, because they no longer lie on the skin.",
    variants: &["in a body"],
    settings: &[
        Setting::length("apart", "Distance between two dots", 4.0, 4.0, 10.0),
        Setting::length("shift", "Dots shifted to the side", 0.0, 0.0, 2.0),
        Setting::length("wall", "Thickness of each wall", 8.0, 4.0, 9.0),
        Setting::switch("handle", "Handle", true),
    ],
    build,
};

/// The mug from outside: its radius and height. The room between the walls is this wide.
const OUTER: f64 = 48.0;
const HIGH: f64 = 104.0;
const GAP: f64 = 8.0;
/// The handle: how far out its middle lies, the radius of its bow, and that of its section.
const BOW: Vec3 = Vec3::new(44.0, 0.0, 54.0);
const REACH: f64 = 28.0;
const GRIP: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wall, has_handle) = (values.number("wall")?, values.is_on("handle")?);

    stage.step("Mug", format!("Two walls of {wall} mm with 8 mm of nothing between them, 104 mm high."));
    let mug = mug(&mut stage.shapes, wall, has_handle)?;
    stage.before("Whole mug", mug.clone())?;

    stage.step(
        "Ask every dot",
        "Each dot of the field gets one of three answers: in the material, on the skin, outside.",
    );
    let (apart, shift) = (values.number("apart")?, values.number("shift")?);
    let faces = topology(&stage.shapes, &mug)?;
    let tree = Tree::new(&mug.mesh)?;
    let thing = Thing::Body { shapes: &stage.shapes, mesh: &mug.mesh, topology: &faces, tree: &tree };
    let (mut inside, mut on) = (Vec::new(), Vec::new());
    let (mut tea, mut between, mut above, mut below) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut expected = [0u32; 2];
    for column in 0..=(78.0 / apart) as i32 {
        for row in 0..=((HIGH + 8.0) / apart) as i32 {
            let place = Vec3::new(f64::from(column) * apart + shift, 0.0, f64::from(row) * apart);
            match exact_place(&thing, place, 0.0)?.ok_or_else(|| Error::broken("the mug has no inside"))? {
                Place::Inside => inside.push(place),
                Place::On => on.push(place),
                // For the eye only: where the air is.
                Place::Outside if place.x < radii(wall)[1] && place.z > wall && place.z < HIGH => tea.push(place),
                Place::Outside if place.x < OUTER && place.z > 0.0 && place.z < HIGH => between.push(place),
                Place::Outside if place.z > BOW.z => above.push(place),
                Place::Outside => below.push(place),
            }
            // By hand: the drawing of the mug, once with a skin that is a little thicker, once a little thinner.
            let [wider, tighter] = [1e-6, -1e-6].map(|more| by_hand(place, wall, has_handle, more));
            expected[0] += u32::from(tighter);
            expected[1] += u32::from(wider && !tighter);
        }
    }
    stage.proof("Dots in the material", inside.len() as f64, "", f64::from(expected[0]));
    stage.proof("Dots on the skin", on.len() as f64, "", f64::from(expected[1]));
    stage.note("Dots in the air", (tea.len() + between.len() + above.len() + below.len()) as f64, "");

    stage.step("Cut open", "The front half of the mug goes away, so that one sees the dots and the walls behind them.");
    let front = block(&mut stage.shapes, Vec3::new(-60.0, -60.0, -1.0), Vec3::new(90.0, 0.0, HIGH + 1.0))?;
    let half = cut(&stage.shapes, &mug, &[&front])?;
    stage.show("Mug, cut open", Look::White, half)?;
    let answers = [
        ("In the material", Look::Yellow, inside, 2.4),
        ("On the skin", Look::Red, on, 2.4),
        ("In the air, where the tea is", Look::Blue, tea, 1.6),
        ("In the air, between the walls", Look::Blue, between, 1.6),
        ("In the air, upper half", Look::Blue, above, 1.6),
        ("In the air, lower half", Look::Blue, below, 1.6),
    ];
    for (name, look, places, size) in answers {
        if !places.is_empty() {
            let field = dots(&mut stage.shapes, &places, size)?;
            stage.show(name, look, field)?;
        }
    }
    Ok(())
}

/// The outer radius of the inner wall and that of the room for the tea.
fn radii(wall: f64) -> [f64; 2] {
    [OUTER - wall - GAP, OUTER - 2.0 * wall - GAP]
}

fn mug(shapes: &mut Shapes, wall: f64, has_handle: bool) -> Result<Body> {
    let place = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let mut turned = |low: Vec3, high: Vec3| {
        let outline = rectangle(low, high)?;
        revolve(shapes, &Revolve { place, borders: &[outline], axis, start: 0.0, end: TAU, solid: true })
    };
    let [between, tea] = radii(wall);
    let whole = turned(at(0.0, 0.0), at(OUTER, HIGH))?;
    let room = turned(at(0.0, 2.0 * wall + GAP), at(tea, HIGH + 1.0))?;
    let hollow = turned(at(0.0, wall), at(OUTER - wall, HIGH - wall))?;
    let inner = turned(at(0.0, wall + GAP), at(between, HIGH))?;
    let mut parts = vec![whole];
    if has_handle {
        let frame = Frame { origin: Vec3::new(BOW.x, 0.0, BOW.z), ..place };
        let bow = Segment { curve: Curve::Circle { frame, radius: REACH }, start: -FRAC_PI_2, end: FRAC_PI_2 };
        let step = Pipe {
            path: &[bow],
            section: PipeSection::Round,
            size: 2.0 * GRIP,
            wall: None,
            corners: PathCorners::Cut,
            part: 1.0,
        };
        parts.push(pipe(shapes, &step)?);
    }
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let whole = cut(shapes, &whole, &[&hollow])?;
    let whole = join(shapes, &[&whole, &cut(shapes, &inner, &[&room])?])?;
    cut(shapes, &whole, &[&room])
}

/// Whether a place in the plane of the dots belongs to the drawing of the mug, with a skin that is `more` thicker.
fn by_hand(place: Vec3, wall: f64, has_handle: bool, more: f64) -> bool {
    let (r, z) = (place.x.abs(), place.z);
    let [between, tea] = radii(wall);
    let outside = r <= OUTER + more && z >= -more && z <= HIGH + more;
    let in_tea = r < tea - more && z > 2.0 * wall + GAP + more;
    let in_hollow = r < OUTER - wall - more && z > wall + more && z < HIGH - wall - more;
    let in_inner = r <= between + more && z >= wall + GAP - more;
    let from_bow = ((place.x - BOW.x).hypot(z - BOW.z) - REACH).abs();
    let in_handle = has_handle && place.x >= BOW.x - more && from_bow <= GRIP + more;
    outside && !in_tea && (!in_hollow || in_inner) || in_handle
}
