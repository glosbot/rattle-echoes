// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The hole of a mirror in a car door, closed so that nobody sees where it was.

use super::plate;
use crate::draw::{arc, at, border, line, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment},
    cut,
    file::faces::Piece,
    intersect, moved,
    sketch::Border,
    solid::{Extrude, extrude},
    surface::{
        Cutter, Keep, SplineSurface, Surface,
        patches::{Inside, Limits, Side, Smooth, filled},
        stitch_pieces, trim,
    },
    topology,
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "mirror_hole",
    name: "Car door without its mirror",
    about: "The door of a model car that gets cameras instead of mirrors. The hole of the mirror lies in a bent panel, so \
            a flat plate would leave a dent. The patch takes the border of the hole and goes on from the door around it, \
            with the same slope or even with the same bend.",
    look_at: "The red patch floats in front of its hole; bring its distance to 0 and it closes the door. Let it only touch \
              the border and look from the side: now it is flatter than the door.",
    variants: &["any number of sides, smooth, touching the neighbours (G0, G1, G2)"],
    settings: &[
        Setting::choice(
            "smooth",
            "The patch takes from the door",
            &["Slope and bend (G2)", "Slope (G1)", "Border only (G0)"],
        ),
        Setting::length("length", "Length of the hole", 52.0, 42.0, 60.0),
        Setting::length("height", "Height of the hole", 32.0, 24.0, 38.0),
        Setting::length("apart", "Distance of the patch", 34.0, 0.0, 60.0),
    ],
    build,
};

/// The thickness of the sheet metal, and the middle of the hole.
const METAL: f64 = 1.0;
const HOLE: Vec3 = Vec3::new(52.0, 96.0, 0.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Bent panel", "One smooth surface, 250 x 230 mm, 1 mm thick. It bulges most a little below the window.");
    let skin =
        SplineSurface::near_function((-15.0, 235.0), (-10.0, 220.0), [12, 12], |x, z| Vec3::new(x, bulge(x, z), z));
    let whole = stitch_pieces(&mut stage.shapes, &[Piece::whole(skin.map_err(Error::refused)?)?], 1e-6, false)?
        .bodies
        .swap_remove(0);
    let panel = plate(&mut stage.shapes, &whole, METAL)?;
    stage.before("Whole panel", panel.clone())?;

    stage.step("Door", "Outline and window are cut out of the panel from the front. The window gets its glass.");
    let front = Frame::new(Vec3::Y * -80.0, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
    let outline =
        rounded(&[[0., 0.], [205., 0.], [220., 60.], [214., 122.], [176., 205.], [92., 205.], [0., 122.]], 11.0)?;
    let window = rounded(&[[45., 130.], [202., 130.], [168., 195.], [97., 195.]], 7.0)?;
    let outline = raise(&mut stage.shapes, &front, &[outline], -120.0)?;
    let window = raise(&mut stage.shapes, &front, &[window], -120.0)?;
    let glass = intersect(&stage.shapes, &panel, &window)?;
    stage.show("Glass", Look::Clear, glass)?;
    let door = cut(&stage.shapes, &intersect(&stage.shapes, &panel, &outline)?, &[&window])?;

    let (length, height) = (values.number("length")?, values.number("height")?);
    stage.step(
        "Hole of the mirror",
        format!("An oval of {length} x {height} mm. On the bent door its border lies in no plane."),
    );
    let oval =
        Curve::Ellipse { frame: Frame { origin: HOLE, ..Frame::WORLD }, major: length / 2.0, minor: height / 2.0 };
    let oval = [border([Segment { curve: oval, start: 0.0, end: TAU }])];
    let through = raise(&mut stage.shapes, &front, &oval, -120.0)?;
    let door = cut(&stage.shapes, &door, &[&through])?;
    stage.show("Door", Look::Blue, door)?;

    let words = values.choice("smooth")?;
    stage.step(
        "Patch",
        format!("The border of the hole is closed. The patch takes from the door: {}.", words.to_lowercase()),
    );
    let smooth = match words {
        "Slope (G1)" => Some(Smooth::Tangent),
        "Border only (G0)" => None,
        _ => Some(Smooth::Curved),
    };
    let skin = stage.shapes.surfaces[whole.mesh.surfaces[0] as usize].clone();
    // The border of the hole on the outside of the door: the skin, trimmed by the same oval.
    let piece = trim(&mut stage.shapes, &whole, &[Cutter::Sketch { place: &front, chains: &oval }], &Keep::Back)?;
    let rim = topology(&stage.shapes, &piece)?.edges.swap_remove(0).curve;
    let side = match smooth {
        Some(smooth) => Side::beside(rim, skin.clone(), smooth),
        None => Side::free(rim),
    };
    let patch = filled(&[side], &Inside::default(), None, &Limits { gap: 5e-4, ..Limits::USUAL })?;
    let own = Surface::Spline(Arc::new(patch.surface.clone()));
    let before = skin.point(HOLE.x, HOLE.y);
    stage.note("From the patch to the door as it was, in the middle", own.nearest(before).distance.abs(), "mm");
    stage.note("Largest angle of the patch to the door along the border", patch.angle.to_degrees(), "deg");
    // The surface reaches a little beyond the border. It gets its thickness first, then the oval cuts it off there.
    let sheet = stitch_pieces(&mut stage.shapes, &[Piece::whole(patch.surface)?], 1e-6, false)?.bodies.swap_remove(0);
    let behind = if topology(&stage.shapes, &sheet)?.faces[0].reversed { -1.0 } else { 1.0 };
    let foot = own.nearest(before);
    let normal = own.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a patch without a normal"))?;
    let behind = behind * normal.y.signum() * METAL;
    let metal = plate(&mut stage.shapes, &sheet, behind)?;
    let metal = intersect(&stage.shapes, &metal, &through)?;
    let way = Matrix { origin: Vec3::Y * -values.number("apart")?, ..Matrix::IDENTITY };
    let metal = moved(&mut stage.shapes, &metal, &way)?;
    stage.show("Patch", Look::Red, metal)?;

    stage.step("Handle", "It stands 3 mm in front of the door, so that one knows where front and back are.");
    let place = Frame { origin: Vec3::new(172.0, bulge(172.0, 104.0) - 3.0, 104.0), ..front };
    let grip = rounded_rectangle(at(-19.0, -4.5), at(19.0, 4.5), 4.0)?;
    let grip = Extrude { place, borders: &[grip], start: 0.0, end: 5.0, taper: [-0.25, 0.0], solid: true };
    let grip = extrude(&mut stage.shapes, &grip)?;
    stage.show("Handle", Look::Steel, grip)
}

/// How far the panel stands in front of the plane of the door.
fn bulge(x: f64, z: f64) -> f64 {
    let (across, up) = ((x - 110.0) / 160.0, (z - 88.0) / 115.0);
    34.0 * (up * up).min(4.0) * 0.9 + 14.0 * across * across - 40.0
}

/// A closed outline with straight sides and round corners, counter-clockwise.
fn rounded(corners: &[[f64; 2]], radius: f64) -> Result<Border> {
    let p = |i: usize| at(corners[i % corners.len()][0], corners[i % corners.len()][1]);
    let mut turns = Vec::new();
    for i in 0..corners.len() {
        let straight = || Error::argument("two corners at one place");
        let into = (p(i + 1) - p(i)).unit().ok_or_else(straight)?;
        let out = (p(i + 2) - p(i + 1)).unit().ok_or_else(straight)?;
        let angle = into.cross(out).z.atan2(into.dot(out));
        let start = p(i + 1) - into * (radius * (angle / 2.0).tan());
        let from = into.y.atan2(into.x) - TAU / 4.0;
        turns.push(arc(start + Vec3::Z.cross(into) * radius, radius, from, from + angle));
    }
    let mut pieces = Vec::new();
    for (i, turn) in turns.iter().enumerate() {
        pieces.push(turn.clone());
        pieces.push(line(turn.end_point(), turns[(i + 1) % turns.len()].start_point())?);
    }
    Ok(border(pieces))
}
