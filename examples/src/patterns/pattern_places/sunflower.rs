// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A sunflower: seeds on the points of a golden spiral, growing and turning, and petals turned into frames.

use crate::draw::{at, border, circle, polygon, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::Segment,
    measure,
    pattern::{Change, copies, onto_frames, onto_points, varied},
    solid::{Extrude, extrude},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "sunflower",
    name: "Sunflower",
    about: "The head of a sunflower. One seed is drawn in the middle. The others are copies on the points of a golden \
            spiral, each a little larger and turned further than the one before. One petal is copied into frames that \
            point outwards and lean forwards, and the two leaves are copied into frames too.",
    look_at: "The seeds grow from the middle to the edge, without touching. Change their number, how much they grow, \
              how far each is turned, or how the petals lean.",
    variants: &[
        "on given points",
        "turned into given frames",
        "size changes from copy to copy",
        "angle changes from copy to copy",
    ],
    settings: &[
        Setting::count("seeds", "Seeds", 150, 60, 240),
        Setting::factor("growth", "Outer seed beside the middle one", 1.8, 1.6, 2.4),
        Setting::angle("turn", "Each seed turned further by", 23.0, 0.0, 59.0),
        Setting::count("petals", "Petals in each ring", 17, 12, 21),
        Setting::angle("lean", "Petals lean forwards by", 18.0, 0.0, 35.0),
    ],
    build,
};

/// Radius of the head, and of the field of seeds.
const HEAD: f64 = 52.0;
const FIELD: f64 = 48.0;
/// The golden angle: a turn that never comes back to the same direction.
const GOLDEN: f64 = 2.399_963_229_728_653;
/// The head faces the front.
const OUT: Vec3 = Vec3::new(0.0, -1.0, 0.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (seeds, growth) = (values.count("seeds")?, values.number("growth")?);
    let (turn, petals) = (values.angle("turn")?, values.count("petals")?);
    let lean = values.angle("lean")?;

    stage.step("Head", "A round disc, facing the front.");
    let face = upright(Vec3::ZERO);
    let back = upright(Vec3::Y * 9.0);
    let disc = raise(&mut stage.shapes, &back, &[circle(Vec3::ZERO, HEAD)], 9.0)?;
    stage.show("Head", Look::Wood, disc)?;

    stage.step(
        "Points of the spiral",
        format!(
            "{seeds} points: each turned by the golden angle, the distance growing as the square root of its number."
        ),
    );
    let spread = FIELD / f64::from(seeds).sqrt();
    let points: Vec<Vec3> = (0..seeds)
        .map(|k| {
            let (r, a) = (spread * f64::from(k).sqrt(), GOLDEN * f64::from(k));
            face.point(Vec3::new(r * a.cos(), r * a.sin(), 0.0))
        })
        .collect();

    stage.step("One seed", "A six-sided grain with sides that lean in, standing on the first point.");
    let large = spread * 0.78;
    let small = large / growth;
    let seed = grain(&mut stage.shapes, &face, small)?;
    stage.before("First seed", seed.clone())?;

    stage.step(
        "Copies on the points",
        format!(
            "Each copy is a little larger than the one before and turned {:.0} degrees further.",
            turn.to_degrees()
        ),
    );
    let places = onto_points(points[0], &points)?;
    let grow = (growth - 1.0) / f64::from(seeds - 1);
    let places = varied(&places, &Change { centre: points[0], growth: grow, axis: OUT, angle: turn })?;
    let all = copies(&mut stage.shapes, &seed, &places)?;
    let last = measure(&stage.shapes, &all[all.len() - 1])?.volume;
    let first = measure(&stage.shapes, &seed)?.volume;
    stage.proof("Volume of the last seed", last, "mm³", first * growth.powi(3));
    stage.proof("Seeds", all.len() as f64, "", f64::from(seeds));
    let third = all.len() / 3;
    for (name, look, part) in [
        ("Seeds in the middle", Look::Black, &all[..third]),
        ("Seeds between", Look::Copper, &all[third..2 * third]),
        ("Outer seeds", Look::Yellow, &all[2 * third..]),
    ] {
        stage.show(name, look, together(part)?)?;
    }

    stage.step("Petals", "One petal, copied into frames around the head. A second ring lies behind, in the gaps.");
    for (name, look, shift, deep, tilt) in
        [("Front petals", Look::Yellow, 0.0, 2.0, lean), ("Back petals", Look::Copper, 0.5, 6.0, lean * 0.4)]
    {
        let frames: Vec<Frame> = (0..petals)
            .map(|k| around((f64::from(k) + shift) * TAU / f64::from(petals) + PI / 2.0, deep, tilt))
            .collect::<Result<_>>()?;
        let width = (TAU * HEAD / f64::from(petals)).min(19.0);
        let petal = leaf(&mut stage.shapes, &frames[0], 50.0, width)?;
        let places = onto_frames(&frames[0], &frames)?;
        let ring = copies(&mut stage.shapes, &petal, &places)?;
        stage.show(name, look, together(&ring)?)?;
    }

    stage.step("Stem and leaves", "A stem below the head, and one leaf copied to a second frame on the other side.");
    let stem = rod(&mut stage.shapes, Vec3::new(0.0, 12.0, -20.0), Vec3::new(0.0, 12.0, -175.0), 5.0)?;
    stage.show("Stem", Look::Green, stem)?;
    let mut frames = Vec::new();
    for (side, height) in [(-1.0, -135.0), (1.0, -108.0)] {
        // The leaf points to its side and up, and shows its face to the front and up.
        let (along, normal) = (Vec3::new(side, -0.25, 0.45), Vec3::new(0.0, -0.8, 0.6));
        let start = Vec3::new(side * 6.0, 12.0, height);
        frames.push(Frame::new(start, normal, along).ok_or_else(|| Error::broken("a leaf has no frame"))?);
    }
    let blade = leaf(&mut stage.shapes, &frames[0], 62.0, 30.0)?;
    let places = onto_frames(&frames[0], &frames)?;
    let leaves = copies(&mut stage.shapes, &blade, &places)?;
    stage.show("Leaves", Look::Green, together(&leaves)?)
}

/// The upright plane through a point, seen from the front.
fn upright(origin: Vec3) -> Frame {
    Frame { origin, x: Vec3::X, y: Vec3::Z, z: OUT }
}

/// The frame of a petal: at the edge of the head, x pointing outwards and leaning to the front.
fn around(angle: f64, deep: f64, lean: f64) -> Result<Frame> {
    let out = Vec3::new(angle.cos(), 0.0, angle.sin());
    let x = out * lean.cos() + OUT * lean.sin();
    let z = OUT * lean.cos() - out * lean.sin();
    let origin = out * (HEAD - 2.0) + Vec3::Y * deep;
    Frame::new(origin, z, x).ok_or_else(|| Error::broken("a petal has no frame"))
}

/// A flat pointed leaf along the x axis of a frame: two arcs from its foot to its tip.
fn leaf(shapes: &mut Shapes, frame: &Frame, long: f64, wide: f64) -> Result<Body> {
    let (foot, tip) = (at(0.0, 0.0), at(long, 0.0));
    let under = Segment::arc_through([foot, at(long * 0.45, -wide / 2.0), tip])?;
    let over = Segment::arc_through([tip, at(long * 0.45, wide / 2.0), foot])?;
    raise(shapes, frame, &[border([under, over])], 1.6)
}

/// A six-sided grain whose sides lean in towards its top.
fn grain(shapes: &mut Shapes, face: &Frame, radius: f64) -> Result<Body> {
    let corners: Vec<Vec3> = (0..6).map(|k| f64::from(k) * TAU / 6.0).map(|a| at(a.cos(), a.sin()) * radius).collect();
    let outline = [polygon(&corners)?];
    let step =
        Extrude { place: *face, borders: &outline, start: 0.0, end: radius * 1.3, taper: [0.0, -0.4], solid: true };
    extrude(shapes, &step)
}
