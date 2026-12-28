// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A drive spindle built from one thin shaft: collars are ribs around its axis, and its grooves are cut the same way.

use crate::draw::{at, line, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Vec3, common,
    curve::Segment,
    cut, measure, moved,
    plastic::{RoundRib, round_rib, round_slot},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "spindle",
    name: "Drive spindle with pulley and cam",
    about: "Everything on this shaft is drawn as an open line beside its axis. A full turn of one line makes the pulley, \
            another cuts the groove for a round belt into it and one for a retaining ring near the end. A part of a turn \
            makes the cam, and a part of a turn cuts the pocket for a feather key.",
    look_at: "Change how far round the cam goes and how deep the belt groove is. The rings cut out of the pulley and \
              the shaft float above, in red.",
    variants: &["around an axis, full or in part", "groove around an axis, full or in part"],
    settings: &[
        Setting::length("pulley", "Radius of the pulley", 32.0, 26.0, 40.0),
        Setting::length("groove", "Depth of the belt groove", 9.0, 4.0, 11.0),
        Setting::angle("cam", "How far round the cam goes", 140.0, 60.0, 300.0),
        Setting::angle("key", "How far round the key pocket goes", 70.0, 40.0, 140.0),
    ],
    build,
};

/// Radius and length of the shaft, which lies along x.
const SHAFT: f64 = 12.0;
const LONG: f64 = 140.0;
/// Where the pulley sits, how wide it is, and the width of the belt groove.
const PULLEY: [f64; 2] = [25.0, 30.0];
const BELT: f64 = 16.0;
/// Where the cam sits, its width and its radius.
const CAM: [f64; 3] = [82.0, 16.0, 27.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, deep) = (values.number("pulley")?, values.number("groove")?);
    let (cam, key) = (values.angle("cam")?, values.angle("key")?);
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::X };
    // The plane of the lines holds the axis: x runs along the shaft, y away from it, upwards.
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let path = |corners: &[Vec3]| -> Result<Vec<(u32, Segment)>> {
        (0..).zip(corners.windows(2)).map(|(k, two)| Ok((k, line(two[0], two[1])?))).collect()
    };
    let mut drawn = Vec::new();

    stage.step("Shaft", "A plain round bar of 24 mm.");
    let shaft = rod(&mut stage.shapes, Vec3::ZERO, Vec3::X * LONG, SHAFT)?;
    stage.before("Plain shaft", shaft.clone())?;

    stage.step("Pulley", "A line beside the axis, turned a whole turn, filled down to the shaft.");
    let [left, width] = PULLEY;
    let profile = path(&[at(left, SHAFT), at(left, radius), at(left + width, radius), at(left + width, SHAFT)])?;
    let step = RoundRib { place, line: &profile, axis, inwards: true, depth: None, angles: None, extend: false };
    let with_pulley = round_rib(&mut stage.shapes, &shaft, &step)?;
    drawn.extend(profile.iter().map(|(_, piece)| piece.clone()));
    let added = cut(&stage.shapes, &with_pulley, &[&shaft])?;
    let ring = |inner: f64, outer: f64, wide: f64| PI * (outer * outer - inner * inner) * wide;
    let volume = measure(&stage.shapes, &added)?.volume;
    stage.proof("Volume of the pulley", volume, "mm³", ring(SHAFT, radius, width));

    stage.step("Belt groove", "A V-shaped line turned a whole turn; what lies outside of it is cut away.");
    let middle = left + width / 2.0;
    let vee = [at(middle - BELT / 2.0, radius), at(middle, radius - deep), at(middle + BELT / 2.0, radius)];
    let vee = path(&vee)?;
    let knife = RoundRib { place, line: &vee, axis, inwards: false, depth: None, angles: None, extend: false };
    let grooved = round_slot(&mut stage.shapes, &with_pulley, &knife)?;
    drawn.extend(vee.iter().map(|(_, piece)| piece.clone()));
    let belt = cut(&stage.shapes, &with_pulley, &[&grooved])?;
    // The area of the V times the way of its centre of gravity.
    let pappus = BELT * deep / 2.0 * TAU * (radius - deep / 3.0);
    let volume = measure(&stage.shapes, &belt)?.volume;
    stage.proof("Volume cut out for the belt", volume, "mm³", pappus);

    stage.step("Cam", "A line turned only part of the way round.");
    let [from, wide, high] = CAM;
    let nose = path(&[at(from, SHAFT), at(from + 4.0, high), at(from + wide - 4.0, high), at(from + wide, SHAFT)])?;
    let turn = [-0.4, -0.4 + cam];
    let step = RoundRib { place, line: &nose, axis, inwards: true, depth: None, angles: Some(turn), extend: false };
    let with_cam = round_rib(&mut stage.shapes, &grooved, &step)?;
    drawn.extend(nose.iter().map(|(_, piece)| piece.clone()));
    let lobe = cut(&stage.shapes, &with_cam, &[&grooved])?;
    // A trapezium with its centre of gravity, over a part of the turn.
    let (long, short, tall) = (wide, wide - 8.0, high - SHAFT);
    let area = (long + short) / 2.0 * tall;
    let centre = SHAFT + tall * (long + 2.0 * short) / (3.0 * (long + short));
    let volume = measure(&stage.shapes, &lobe)?.volume;
    stage.proof("Volume of the cam", volume, "mm³", area * centre * cam);

    stage.step("Ring groove and key pocket", "A narrow groove all round, and a shallow one over part of the turn.");
    let slot_of =
        |at_x: f64, wide: f64, low: f64| [at(at_x, SHAFT), at(at_x, low), at(at_x + wide, low), at(at_x + wide, SHAFT)];
    let clip = path(&slot_of(LONG - 10.0, 2.5, SHAFT - 2.0))?;
    let knife = RoundRib { place, line: &clip, axis, inwards: false, depth: None, angles: None, extend: false };
    let clipped = round_slot(&mut stage.shapes, &with_cam, &knife)?;
    let pocket = path(&slot_of(105.0, 18.0, SHAFT - 4.0))?;
    let open = [0.9 - key / 2.0, 0.9 + key / 2.0];
    let step = RoundRib { line: &pocket, angles: Some(open), ..knife };
    let finished = round_slot(&mut stage.shapes, &clipped, &step)?;
    drawn.extend(clip.iter().chain(&pocket).map(|(_, piece)| piece.clone()));
    let clip_gone = cut(&stage.shapes, &with_cam, &[&clipped])?;
    let key_gone = cut(&stage.shapes, &clipped, &[&finished])?;
    let volume = measure(&stage.shapes, &clip_gone)?.volume;
    stage.proof("Volume of the ring groove", volume, "mm³", ring(SHAFT - 2.0, SHAFT, 2.5));
    let volume = measure(&stage.shapes, &key_gone)?.volume;
    stage.proof("Volume of the key pocket", volume, "mm³", ring(SHAFT - 4.0, SHAFT, 18.0) * key / TAU);

    stage.step("Finished spindle", "One part; the pulley, the cam and the shaft have their own colours.");
    let core = common(&stage.shapes, &[&finished, &shaft])?;
    let disc = common(&stage.shapes, &[&grooved, &added])?;
    stage.show("Shaft", Look::Steel, core)?;
    stage.show("Pulley", Look::Aluminium, disc)?;
    stage.show("Cam", Look::Yellow, lobe)?;
    for (name, piece) in
        [("Cut out for the belt", belt), ("Cut out for the ring", clip_gone), ("Cut out of the pocket", key_gone)]
    {
        // High enough that the ring from the belt groove stays clear of the pulley.
        let up = Matrix { origin: Vec3::Z * (2.0 * radius + 16.0), ..Matrix::IDENTITY };
        let piece: Body = moved(&mut stage.shapes, &piece, &up)?;
        stage.show(name, Look::Red, piece)?;
    }
    let lines = wires(&mut stage.shapes, drawn.iter(), 0.9)?;
    stage.tool("Lines beside the axis", lines)
}
