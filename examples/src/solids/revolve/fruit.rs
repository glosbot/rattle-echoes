// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One arc makes both fruits: with its centre across the axis it gives a lemon, with its centre on this side an apple.

use super::pappus;
use crate::draw::{arc, at, border, dots, level, line, raise, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Frame, Matrix, Result, Vec3, measure, moved,
    sketch::Border,
    solid::{End, Revolve, cone, revolve},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "fruit",
    name: "Lemon and apple",
    about: "Two fruits, each made by turning one arc. A circle that crosses its axis gives two shapes. The short piece, whose \
            centre lies across the axis, makes a lemon; here a small knob takes the place of its sharp tip. The long piece, \
            with the centre on this side, makes an apple with a hollow at each end.",
    look_at: "The flat faces of the quarters in front show the outlines, and the orange circles go on around them. The \
              centre of the lemon's circle lies across the axis, that of the apple inside its outline. Move the centres and \
              see the tips and the hollows change.",
    variants: &["arc whose centre lies across the axis (lemon, apple)"],
    settings: &[
        Setting::length("lemon", "Lemon: how far the centre lies across the axis", 17.0, 10.0, 27.0),
        Setting::length("apple", "Apple: how far the centre lies from the axis", 14.0, 6.0, 20.0),
        Setting::count("pieces", "Pieces of each fruit", 5, 3, 8),
    ],
    build,
};

/// The radius of the arc of each fruit, and the height of the board.
const LEMON: f64 = 45.0;
const APPLE: f64 = 27.0;
const BOARD: f64 = 12.0;
/// How long the knob of the lemon is.
const KNOB: f64 = 5.0;

/// An arc that is turned around the y axis of a plane.
struct Fruit {
    name: &'static str,
    look: Look,
    /// How far the centre of the arc is from the axis; below 0 it lies across it.
    centre: f64,
    radius: f64,
    /// How far from the axis the arc ends in a knob and in a flat end; 0 where it goes on to the axis.
    end: f64,
    /// The plane of the outline, with the middle of the fruit as its origin.
    plane: Frame,
}

impl Fruit {
    /// Where the arc is at this distance from the axis, from the middle of the fruit.
    fn height(&self, out: f64) -> f64 {
        (self.radius.powi(2) - (out - self.centre).powi(2)).sqrt()
    }

    /// The arc up to this distance from the axis, what it ends in, and the way back along the axis.
    fn outline(&self, end: f64) -> Result<Border> {
        let (turn, tip) = (((end - self.centre) / self.radius).acos(), self.height(end));
        let mut pieces = vec![arc(at(self.centre, 0.0), self.radius, -turn, turn)];
        let knob = [at(end, tip), at(0.7 * end, tip + KNOB), at(0.0, tip + KNOB), at(0.0, -tip), at(end, -tip)];
        let ends = if end > 0.0 { &knob[..] } else { &[at(0.0, tip), at(0.0, -tip)] };
        for two in ends.windows(2) {
            pieces.push(line(two[0], two[1])?);
        }
        Ok(border(pieces))
    }

    /// An outline turned from one angle to another one, and the volume of that.
    fn turned(&self, stage: &mut Stage, outline: &Border, from: f64, to: f64) -> Result<(echoes_kernel::Body, f64)> {
        let axis = Axis { origin: self.plane.origin, direction: self.plane.y };
        let borders = std::slice::from_ref(outline);
        let step = Revolve { place: self.plane, borders, axis, start: from, end: to, solid: true };
        let body = revolve(&mut stage.shapes, &step)?;
        let volume = measure(&stage.shapes, &body)?.volume;
        Ok((body, volume))
    }

    /// The whole fruit for comparison, and its pieces with the last one moved out.
    fn sliced(&self, stage: &mut Stage, pieces: u32, apart: f64) -> Result<()> {
        let low = self.name.to_lowercase();
        let alone = self.outline(0.0)?;
        let (whole, volume) = self.turned(stage, &alone, 0.0, TAU)?;
        stage.proof(format!("The arc of the {low}, a whole turn"), volume, "mm³", pappus(&alone, TAU));
        stage.before(format!("The arc of the {low}, a whole turn"), whole)?;
        let outline = self.outline(self.end)?;
        let (wide, mut sum) = (TAU / f64::from(pieces), 0.0);
        for number in 1..=pieces {
            let end = wide * f64::from(number);
            let (mut piece, volume) = self.turned(stage, &outline, end - wide, end)?;
            sum += volume;
            if number == pieces {
                // The outline turns around y, so its x goes against z.
                let (sin, cos) = (-wide / 2.0).sin_cos();
                let out = (self.plane.x * cos - self.plane.z * sin) * apart;
                piece = moved(&mut stage.shapes, &piece, &Matrix { origin: out, ..Matrix::IDENTITY })?;
            }
            stage.show(format!("{}, piece {number}", self.name), self.look, piece)?;
        }
        stage.proof(format!("All pieces of the {low}"), sum, "mm³", pappus(&outline, TAU));
        Ok(())
    }

    /// A quarter of it, with the whole circle of its arc, the centre of that, and the axis.
    fn quarter(&self, stage: &mut Stage) -> Result<()> {
        let outline = self.outline(self.end)?;
        let (quarter, volume) = self.turned(stage, &outline, 0.0, FRAC_PI_2)?;
        let low = self.name.to_lowercase();
        stage.proof(format!("Volume of the quarter of the {low}"), volume, "mm³", pappus(&outline, FRAC_PI_2));
        stage.show(format!("Quarter of the {low}"), self.look, quarter)?;
        let Frame { origin, x, y, z } = self.plane;
        let ends = self.height(0.0) + 14.0;
        let drawn = [arc(at(self.centre, 0.0), self.radius, 0.0, TAU), line(at(0.0, -ends), at(0.0, ends))?];
        let lost = || Error::broken("the axes of the plane do not fit");
        let into = Matrix { x, y, z, origin };
        let drawn = drawn.map(|piece| piece.moved(&into).ok_or_else(lost)).into_iter().collect::<Result<Vec<_>>>()?;
        let wire = wires(&mut stage.shapes, &drawn, 0.8)?;
        stage.mark(format!("{}: its circle and the axis", self.name), wire)?;
        let point = dots(&mut stage.shapes, &[origin + x * self.centre], 4.0)?;
        stage.mark(format!("{}: centre of the circle", self.name), point)
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Board", "A board of 230 x 240 mm.");
    let outline = rounded_rectangle(at(-115.0, -105.0), at(115.0, 135.0), 20.0)?;
    let board = raise(&mut stage.shapes, &level(0.0), &[outline], BOARD)?;
    stage.show("Board", Look::Wood, board)?;

    // x comes to the front, and the axis lies along the board.
    let lying = |x: f64, y: f64, high: f64| Frame {
        origin: Vec3::new(x, y, BOARD + high),
        x: -Vec3::Y,
        y: Vec3::X,
        z: Vec3::Z,
    };
    let pieces = values.count("pieces")?;
    // Which side of the axis the centre is on makes the fruit.
    let (across, beside) = (-values.number("lemon")?, values.number("apple")?);
    let lemon = |y: f64| {
        let plane = lying(-55.0, y, LEMON + across);
        Fruit { name: "Lemon", look: Look::Yellow, centre: across, radius: LEMON, end: 4.0, plane }
    };
    let apple = |plane: Frame| Fruit { name: "Apple", look: Look::Red, centre: beside, radius: APPLE, end: 0.0, plane };

    stage.step(
        "Lemon",
        format!(
            "An arc of {LEMON} mm around a point {} mm across the axis, ending in a knob and a flat end, and \
             turned around the axis in {pieces} pieces.",
            -across
        ),
    );
    lemon(90.0).sliced(stage, pieces, 18.0)?;
    stage.note("Width of the lemon", 2.0 * (LEMON + across), "mm");
    stage.note("Length of the lemon", 2.0 * lemon(0.0).height(lemon(0.0).end) + KNOB, "mm");

    stage.step(
        "Apple",
        format!("The same with {APPLE} mm around a point {beside} mm on this side of the axis. The arc dips down to the axis."),
    );
    let foot = Vec3::new(55.0, 82.0, BOARD + APPLE);
    // The last piece comes out on the side of the viewer.
    let (sin, cos) = (TAU / f64::from(2 * pieces) - 66f64.to_radians()).sin_cos();
    let plane = Frame { origin: foot, x: at(cos, sin), y: Vec3::Z, z: at(sin, -cos) };
    let upright = apple(plane);
    upright.sliced(stage, pieces, 18.0)?;
    stage.note("Depth of its hollow", APPLE - upright.height(0.0), "mm");
    let from = End { centre: foot + Vec3::Z * upright.height(1.2), radius: 1.2 };
    let to = End { centre: from.centre + Vec3::Z * 20.0, radius: 1.8 };
    let stalk = cone(&mut stage.shapes, from, to)?;
    stage.show("Stalk", Look::Black, stalk)?;

    stage.step("Quarters", "The same outlines, turned by 90 degrees. The upper faces are the outlines themselves.");
    lemon(-48.0).quarter(stage)?;
    apple(lying(55.0, -48.0, APPLE + beside)).quarter(stage)
}
