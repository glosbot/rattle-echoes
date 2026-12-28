// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A split keyboard: every key, every switch hole and both cases are rectangles, the thumb keys turned ones.

use crate::draw::{self, level, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3,
    curve::Segment,
    join, measure,
    sketch::{
        Drawing, areas,
        shapes::{rectangle, rectangle_about, rectangle_turned},
    },
    solid::{Extrude, extrude},
};

pub(super) const EXAMPLE: Example = Example {
    key: "split_keyboard",
    name: "Split keyboard",
    about: "A keyboard in two halves. The switches sit in square holes of a plate. The holes and keys under the fingers \
            are rectangles around their middles; the keys under the thumbs are turned rectangles, given by three \
            corners; plate and case are rectangles by two corners.",
    look_at: "The left half is pulled apart: case, plate with its switches, keys. The orange wires above the right half are \
              the sketch of its plate. Turn the thumb keys and raise the columns.",
    variants: &["by two corners", "by three corners, turned", "by its middle"],
    settings: &[
        Setting::count("columns", "Columns of keys in each half", 5, 4, 6),
        Setting::angle("thumb", "Turn from one thumb key to the next", 14.0, 0.0, 24.0),
        Setting::factor("stagger", "Stagger of the columns", 1.0, 0.0, 1.5),
        Setting::length("apart", "Distance between the layers", 26.0, 14.0, 40.0),
    ],
    build,
};

/// Distance between keys, sides of a switch hole and of a key, thickness of the plate and the height of the case.
const PITCH: f64 = 19.0;
const HOLE: f64 = 14.0;
const CAP: f64 = 17.0;
const PLATE: f64 = 2.0;
const CASE: f64 = 11.0;
/// How far each column stands forward of the first one, from the outer column inwards.
const STAGGER: [f64; 6] = [0.0, 2.0, 8.0, 5.0, 0.0, -2.0];

/// A key: its middle and its turn.
type Key = (Vec3, f64);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, thumb) = (values.count("columns")?, values.angle("thumb")?);
    let (stagger, apart) = (values.number("stagger")?, values.number("apart")?);

    stage.step(
        "Where the keys go",
        "Three rows in each column, and three thumb keys on a curve below the inner columns.",
    );
    let mut fingers: Vec<Key> = Vec::new();
    for column in 0..columns {
        let ahead = STAGGER[column as usize] * stagger;
        for row in 0..3 {
            fingers.push((Vec3::new(f64::from(column) * PITCH, f64::from(row) * PITCH + ahead, 0.0), 0.0));
        }
    }
    let mut thumbs: Vec<Key> = Vec::new();
    let mut middle = Vec3::new(f64::from(columns - 2) * PITCH, -28.0, 0.0);
    for number in 0..3 {
        thumbs.push((middle, -thumb * f64::from(number)));
        let way = -thumb * (f64::from(number) + 0.5);
        middle = middle + Vec3::new(way.cos(), way.sin(), 0.0) * 22.0;
    }
    // The plate covers all holes with a rim around them.
    let (mut low, mut high) = (Vec3::new(f64::MAX, f64::MAX, 0.0), Vec3::new(f64::MIN, f64::MIN, 0.0));
    for &(centre, turn) in fingers.iter().chain(&thumbs) {
        let reach = CAP / 2.0 * (turn.cos().abs() + turn.sin().abs()) + 3.0;
        (low.x, low.y) = (low.x.min(centre.x - reach), low.y.min(centre.y - reach));
        (high.x, high.y) = (high.x.max(centre.x + reach), high.y.max(centre.y + reach));
    }
    let size = high - low;

    for (side, name) in [(1.0, "Left"), (-1.0, "Right")] {
        // The right half is the left one seen in a mirror. The left one is pulled apart.
        let exploded = if side > 0.0 { apart } else { 0.0 };
        let place = |p: Vec3| Vec3::new(side * (p.x - high.x) - side * 8.0, p.y, p.z);
        let rim = Vec3::new(3.0, 3.0, 0.0);

        stage.step(
            format!("{name} case"),
            "Floor and wall: rectangles by two opposite corners, the wall 3 mm thick around the plate.",
        );
        let mut walls = Drawing::default();
        rectangle(&mut walls, place(low - rim), place(high + rim))?;
        let floor = slab(stage, &walls, 0.0, 3.0, 0.0)?;
        rectangle(&mut walls, place(low - Vec3::new(0.2, 0.2, 0.0)), place(high + Vec3::new(0.2, 0.2, 0.0)))?;
        let ring = slab(stage, &walls, 3.0, CASE, 0.0)?;
        let case = join(&stage.shapes, &[&floor, &ring])?;
        stage.show(format!("{name} case"), Look::Aluminium, case)?;

        stage.step(
            format!("{name} plate"),
            format!("A rectangle by two corners with a square hole of {HOLE} mm for every switch."),
        );
        let mut plate = Drawing::default();
        rectangle(&mut plate, place(low), place(high))?;
        for &(centre, _) in &fingers {
            rectangle_about(&mut plate, place(centre), place(centre) + Vec3::new(HOLE / 2.0, HOLE / 2.0, 0.0))?;
        }
        for &key in &thumbs {
            turned(&mut plate, key, HOLE, &place)?;
        }
        let height = CASE - PLATE + exploded;
        let body = slab(stage, &plate, height, height + PLATE, 0.0)?;
        let area = size.x * size.y - HOLE * HOLE * (fingers.len() + thumbs.len()) as f64;
        stage.proof(format!("Volume of the {name} plate"), measure(&stage.shapes, &body)?.volume, "mm³", area * PLATE);
        stage.show(format!("{name} plate"), Look::Steel, body)?;

        stage.step(format!("{name} switches"), "A block in every hole, turned where the hole is turned.");
        let mut switches = Vec::new();
        for &key in fingers.iter().chain(&thumbs) {
            let mut one = Drawing::default();
            turned(&mut one, key, HOLE - 0.2, &place)?;
            switches.push(slab(stage, &one, height - 4.0, height + PLATE + 4.0, 0.0)?);
        }
        stage.show(format!("{name} switches"), Look::Black, together(&switches)?)?;

        stage.step(format!("{name} keys"), "Each key is a rectangle pushed up with sides that lean inwards.");
        let base = height + PLATE + 4.0 + exploded * 1.4;
        let mut finger_caps = Vec::new();
        for &(centre, _) in &fingers {
            let mut one = Drawing::default();
            rectangle_about(&mut one, place(centre), place(centre) + Vec3::new(CAP / 2.0, CAP / 2.0, 0.0))?;
            finger_caps.push(slab(stage, &one, base, base + 7.0, -0.2)?);
        }
        stage.show(format!("{name} keys"), Look::White, together(&finger_caps)?)?;
        let mut thumb_caps = Vec::new();
        for &key in &thumbs {
            let mut one = Drawing::default();
            turned(&mut one, key, CAP, &place)?;
            thumb_caps.push(slab(stage, &one, base, base + 7.0, -0.2)?);
        }
        stage.show(format!("{name} thumb keys"), Look::Red, together(&thumb_caps)?)?;

        if side < 0.0 {
            stage.step("The sketch", "The lines of the right plate, above it.");
            let above = Vec3::Z * (CASE + 68.0 + apart);
            let seen = (0..plate.curves.len() as u32)
                .map(|n| {
                    let piece = plate.segment(n)?;
                    draw::line(piece.start_point() + above, piece.end_point() + above)
                })
                .collect::<Result<Vec<Segment>>>()?;
            let seen = wires(&mut stage.shapes, &seen, 1.1)?;
            stage.mark("Lines of the sketch", seen)?;
        }
    }
    stage.note("Width of one half", size.x + 6.0, "mm");
    Ok(())
}

/// A square around a key, turned with it, by three of its corners.
fn turned(drawing: &mut Drawing, (middle, turn): Key, side: f64, place: &impl Fn(Vec3) -> Vec3) -> Result<()> {
    let x = Vec3::new(turn.cos(), turn.sin(), 0.0) * (side / 2.0);
    let y = Vec3::new(-turn.sin(), turn.cos(), 0.0) * (side / 2.0);
    let corners = [middle - x - y, middle + x - y, middle - x + y].map(place);
    rectangle_turned(drawing, corners[0], corners[1], corners[2])?;
    Ok(())
}

/// The area with the most borders of a drawing, pushed up from one height to another, its sides leaning by `taper`.
fn slab(stage: &mut Stage, drawing: &Drawing, from: f64, to: f64, taper: f64) -> Result<Body> {
    let found = areas(drawing)?;
    let area = found.iter().max_by_key(|a| a.borders.len()).ok_or_else(|| Error::broken("no area"))?;
    let place = level(from);
    let step = Extrude { place, borders: &area.borders, start: 0.0, end: to - from, taper: [0.0, taper], solid: true };
    extrude(&mut stage.shapes, &step)
}
