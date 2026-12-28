// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lid of a small electronics box, drawn on the rim of the box.

use super::{OUTLINE, largest, lifted, on_face, pieces, sketch_on};
use crate::draw::{arc, at, border, circle, level, line, raise, rectangle, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, cut,
    sketch::{
        self, Border,
        shapes::{circle as whole, rectangle as frame_of},
    },
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "box_lid",
    name: "Lid for an electronics box",
    about: "A small box for a sensor, with a lid for its display. The sketch of the lid lies on the rim of the box and \
            begins with the outline of that face, screw holes and all. So the lid has its holes exactly over the posts, \
            without a single size being typed twice. Only the window and the buttons are drawn new.",
    look_at: "The yellow line on the rim is what the sketch took from the box. The lid above has the same outline and \
              holes; the orange lines are the window and buttons drawn into the sketch. Change the box: the lid \
              follows.",
    variants: &[OUTLINE],
    settings: &[
        Setting::length("wide", "Width of the box", 90.0, 70.0, 110.0),
        Setting::length("deep", "Depth of the box", 58.0, 48.0, 70.0),
        Setting::length("round", "Radius of the outer corners", 9.0, 5.0, 12.0),
        Setting::count("buttons", "Buttons", 3, 1, 4),
    ],
    build,
};

const HIGH: f64 = 24.0;
const WALL: f64 = 4.0;
const POST: f64 = 8.0;
const SCREW: f64 = 2.0;
const LID: f64 = 3.0;
const LIFT: f64 = 34.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, deep) = (values.number("wide")?, values.number("deep")?);
    let (round, buttons) = (values.number("round")?, values.count("buttons")?);
    let outer = at(wide / 2.0, deep / 2.0);
    let (x, y) = (outer.x - WALL, outer.y - WALL);
    // The screws sit a little towards the middle from the corner of the inside.
    let (hx, hy) = (x - 2.5, y - 2.5);
    let posts = [at(hx, -hy), at(hx, hy), at(-hx, hy), at(-hx, -hy)];

    stage.step("Box", format!("A box of {wide} x {deep} x {HIGH} mm with a screw post in each corner of the inside."));
    let shell = rounded_rectangle(-outer, outer, round)?;
    let block = raise(&mut stage.shapes, &level(0.0), &[shell], HIGH)?;
    let inside = raise(&mut stage.shapes, &level(3.0), &[cavity(x, y)?], HIGH)?;
    let mut tools = vec![inside];
    for post in posts {
        tools.push(raise(&mut stage.shapes, &level(HIGH - 12.0), &[circle(post, SCREW)], 14.0)?);
    }
    let block = cut(&stage.shapes, &block, &tools.iter().collect::<Vec<_>>())?;
    let slot = rectangle(at(-10.0, 8.0), at(10.0, 16.0))?;
    let side = Frame::new(Vec3::new(-outer.x - 1.0, 0.0, 0.0), Vec3::X, Vec3::Y);
    let side = side.ok_or_else(|| Error::broken("a side"))?;
    let slot = raise(&mut stage.shapes, &side, &[slot], WALL + 2.0)?;
    let block = cut(&stage.shapes, &block, &[&slot])?;
    stage.show("Box", Look::Grey, block.clone())?;

    stage.step("Sketch on the rim", "A sketch on the top face of the box begins with the outline of that face.");
    let (mut drawing, place, face) = sketch_on(&stage.shapes, &block, Vec3::Z, Vec3::new(0.0, 0.0, HIGH))?;
    let rim = outer_area(wide, deep, round) - cavity_area(x, y) - 4.0 * PI * SCREW * SCREW;
    stage.proof("Area of the rim that was taken", face.size, "mm²", rim);
    let taken = on_face(&mut stage.shapes, &place, &pieces(&face.borders), 0.9)?;
    stage.show("Outline taken from the face", Look::Yellow, taken)?;

    stage.step("Draw the lid", "The inner curve of the rim is left out; a window and round buttons are drawn new.");
    // The lid needs only the outer outline and the screw holes: the line around the cavity goes.
    let inner: Vec<usize> =
        face.borders.iter().skip(1).filter(|b| b.len() > 1).flat_map(|b| indices(&face.borders, b)).collect();
    for &number in &inner {
        drawing.erase(sketch::solver::Entity::Curve(number), &[])?;
    }
    let window = (x - POST - 2.0).min(30.0);
    let first = drawing.curves.len();
    frame_of(&mut drawing, at(-window, -2.0), at(window, y - 4.0))?;
    let step = 2.0 * window / f64::from(buttons);
    for k in 0..buttons {
        whole(&mut drawing, at(-window + step * (f64::from(k) + 0.5), -y + 10.0), 4.5)?;
    }
    let drawn: Vec<_> = (first..drawing.curves.len()).map(|k| drawing.segment(k as u32)).collect::<Result<_>>()?;
    let lid = largest(&drawing)?;

    stage.step("Lid", format!("The sketch pushed up to a lid of {LID} mm, held above the box."));
    let above = lifted(&place, LIFT);
    let body = raise(&mut stage.shapes, &above, &lid.borders, LID)?;
    stage.show("Lid", Look::Blue, body)?;
    let holes = 4.0 * PI * SCREW * SCREW + 2.0 * window * (y - 2.0) + f64::from(buttons) * PI * 4.5 * 4.5;
    stage.proof("Area of the lid", lid.size, "mm²", outer_area(wide, deep, round) - holes);
    let drawn = on_face(&mut stage.shapes, &lifted(&above, LID), &drawn, 0.9)?;
    stage.mark("Drawn new: window and buttons", drawn)?;

    stage.step("Screws and buttons", "Four screws and the buttons sit in their holes.");
    let top = HIGH + LIFT + LID;
    let mut screws = Vec::new();
    for post in posts {
        let head = post + Vec3::Z * (top + 0.05);
        screws.push(rod(&mut stage.shapes, head, head + Vec3::Z * 2.5, 3.4)?);
    }
    stage.show("Screws", Look::Steel, together(&screws)?)?;
    let mut keys = Vec::new();
    for k in 0..buttons {
        let foot = at(-window + step * (f64::from(k) + 0.5), -y + 10.0) + Vec3::Z * (HIGH + LIFT);
        keys.push(rod(&mut stage.shapes, foot - Vec3::Z * 2.0, foot + Vec3::Z * 6.0, 4.2)?);
    }
    stage.show("Buttons", Look::Red, together(&keys)?)?;
    let glass = rectangle(at(-window + 0.1, -1.9), at(window - 0.1, y - 4.1))?;
    let glass = raise(&mut stage.shapes, &lifted(&above, 0.5), &[glass], 1.0)?;
    stage.show("Display", Look::Black, glass)
}

/// Which curves of the drawing came from one border of the face: the borders were traced one after the other.
fn indices(all: &[Border], wanted: &Border) -> Vec<usize> {
    let mut first = 0;
    for border in all {
        if std::ptr::eq(border, wanted) {
            break;
        }
        first += border.len();
    }
    (first..first + wanted.len()).collect()
}

/// The inside of the box: a rectangle whose corners are cut out around the posts.
fn cavity(x: f64, y: f64) -> Result<Border> {
    let q = FRAC_PI_2;
    Ok(border([
        line(at(-x + POST, -y), at(x - POST, -y))?,
        arc(at(x, -y), POST, 2.0 * q, q),
        line(at(x, -y + POST), at(x, y - POST))?,
        arc(at(x, y), POST, 3.0 * q, 2.0 * q),
        line(at(x - POST, y), at(-x + POST, y))?,
        arc(at(-x, y), POST, 4.0 * q, 3.0 * q),
        line(at(-x, y - POST), at(-x, -y + POST))?,
        arc(at(-x, -y), POST, q, 0.0),
    ]))
}

fn cavity_area(x: f64, y: f64) -> f64 {
    4.0 * x * y - PI * POST * POST
}

fn outer_area(wide: f64, deep: f64, round: f64) -> f64 {
    wide * deep - (4.0 - PI) * round * round
}
