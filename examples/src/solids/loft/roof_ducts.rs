// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two air ducts on a roof. A frame that stands the wrong way in the front one makes its walls go through each other.

use crate::draw::{at, block, dots, line, polygon, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3, crosses_itself,
    curve::Segment,
    cut, measure,
    sketch::Border,
    solid::{Loft, LoftWays, Section, loft_with},
};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

pub(super) const EXAMPLE: Example = Example {
    key: "roof_ducts",
    name: "Air ducts on a roof",
    about: "Two ducts of sheet metal come out of a roof and bend to the side. Each is a straight loft through five \
            frames. In the front duct somebody turned the third frame: when its walls would go through each other, \
            the loft makes no body but says so, with a place and the frames between which it happens.",
    look_at: "The rear duct is right. In the front one the red frames are those that the loft named, the yellow ball is \
              the place, and the thin lines are the edges that the duct would have had. Turn the third frame up to 45 \
              degrees, and the duct is made.",
    variants: &["says when the skin crosses itself between two outlines", "with holes"],
    settings: &[
        Setting::angle("tilt", "Tilt of the third frame of the front duct", -50.0, -60.0, 60.0),
        Setting::length("wide", "Width of the ducts", 60.0, 40.0, 70.0),
        Setting::length("high", "Height of the ducts", 40.0, 30.0, 46.0),
    ],
    build,
};

/// The radius of the bend, the height at which it begins, the thickness of the sheet, and the ducts beside the middle.
const BEND: f64 = 60.0;
const FOOT: f64 = 45.0;
const SHEET: f64 = 2.0;
const ASIDE: f64 = 60.0;

type Frames = Vec<(Frame, [Border; 2])>;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (wide, high) = (values.number("wide")?, values.number("high")?);
    let tilt = values.angle("tilt")?;
    stage.step("Roof", "A flat roof with an opening under each duct.");
    let roof = block(&mut stage.shapes, Vec3::new(-60.0, -120.0, -12.0), Vec3::new(130.0, 120.0, 0.0))?;
    let mut openings = Vec::new();
    for y in [-ASIDE, ASIDE] {
        let half = Vec3::new(high / 2.0 - SHEET, wide / 2.0 - SHEET, 20.0);
        openings.push(block(&mut stage.shapes, Vec3::Y * y - half, Vec3::Y * y + half)?);
    }
    let roof = cut(&stage.shapes, &roof, &openings.iter().collect::<Vec<_>>())?;
    stage.show("Roof", Look::Grey, roof)?;

    stage.step("Rear duct", "Five frames: two upright, one in the middle of the bend, two behind it.");
    let right = frames(ASIDE, wide, high, 45_f64.to_radians())?;
    let duct = duct(&mut stage.shapes, &right)?;
    stage.note("Volume of the rear duct", measure(&stage.shapes, &duct)?.volume, "mm³");
    stage.show("Rear duct", Look::Aluminium, duct)?;

    stage.step("Front duct", format!("The same frames, but the third one stands at {:.0} degrees.", tilt.to_degrees()));
    let other = frames(-ASIDE, wide, high, tilt)?;
    match self::duct(&mut stage.shapes, &other) {
        Ok(duct) => {
            stage.proof(
                "Places where the front duct crosses itself",
                crosses_itself(&stage.shapes, &duct)?.len() as f64,
                "",
                0.0,
            );
            stage.show("Front duct", Look::Blue, duct)
        }
        Err(why) => refused(stage, &other, &why),
    }
}

/// Shows what the loft said: the two frames between which its skin crosses itself, and the place.
fn refused(stage: &mut Stage, frames: &Frames, why: &Error) -> Result<()> {
    // "the skin crosses itself near X Y Z, between section A and B"
    let text = why.to_string();
    let words: Vec<&str> = text.split([' ', ',']).filter(|word| !word.is_empty()).collect();
    let behind = |word: &str| words.iter().position(|own| *own == word).map_or(words.len(), |place| place + 1);
    let numbers = |from: usize| words[from..].iter().map_while(|word| word.parse::<f64>().ok()).collect::<Vec<_>>();
    let (place, first) = (numbers(behind("near")), numbers(behind("section")));
    let (&[x, y, z], &[first, ..]) = (place.as_slice(), first.as_slice()) else { return Err(why.clone()) };
    stage.note("The skin crosses itself behind frame", first, "");
    let first = first as usize - 1;
    let outlines = frames.iter().map(outer).collect::<Result<Vec<_>>>()?;
    for (name, look, named) in
        [("Front duct: other frames", Look::Blue, false), ("Front duct: named frames", Look::Red, true)]
    {
        let chosen = outlines.iter().enumerate().filter(|(i, _)| (first..first + 2).contains(i) == named);
        let drawn = wires(&mut stage.shapes, chosen.flat_map(|(_, sides)| sides), 2.4)?;
        stage.show(name, look, drawn)?;
    }
    let edge = |(a, b): (&Segment, &Segment)| line(a.start_point(), b.start_point());
    let edges = outlines.windows(2).flat_map(|pair| pair[0].iter().zip(&pair[1]).map(edge));
    let edges = edges.collect::<Result<Vec<_>>>()?;
    let edges = wires(&mut stage.shapes, &edges, 1.0)?;
    stage.show("Front duct: edges it would have had", Look::Black, edges)?;
    let place = dots(&mut stage.shapes, &[Vec3::new(x, y, z)], 7.0)?;
    stage.show("Front duct: named place", Look::Yellow, place)
}

/// The outer border of a frame in space.
fn outer((place, borders): &(Frame, [Border; 2])) -> Result<Vec<Segment>> {
    borders[0].iter().map(|(_, side)| line(place.point(side.start_point()), place.point(side.end_point()))).collect()
}

/// The five frames of a duct, the third one with a tilt of its own. Each has the outside and the inside of the sheet.
fn frames(y: f64, wide: f64, high: f64, tilt: f64) -> Result<Frames> {
    let middle = BEND * FRAC_1_SQRT_2;
    let places = [
        (0.0, 0.0, 0.0),
        (0.0, FOOT, 0.0),
        (BEND - middle, FOOT + middle, tilt),
        (BEND, FOOT + BEND, FRAC_PI_2),
        (BEND + 45.0, FOOT + BEND, FRAC_PI_2),
    ];
    let border = |x: f64, y: f64, inside: bool| {
        let mut corners = [at(-x, -y), at(x, -y), at(x, y), at(-x, y)];
        if inside {
            corners.reverse();
        }
        polygon(&corners)
    };
    let frame = |(x, z, tilt): (f64, f64, f64)| {
        let (sin, cos) = tilt.sin_cos();
        let place =
            Frame { origin: Vec3::new(x, y, z), x: Vec3::new(cos, 0.0, -sin), y: Vec3::Y, z: Vec3::new(sin, 0.0, cos) };
        let (x, y) = (high / 2.0, wide / 2.0);
        Ok((place, [border(x, y, false)?, border(x - SHEET, y - SHEET, true)?]))
    };
    places.into_iter().map(frame).collect()
}

fn duct(shapes: &mut Shapes, frames: &Frames) -> Result<Body> {
    let sections: Vec<Section> = frames.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    loft_with(shapes, &step, &LoftWays { ruled: true, ..LoftWays::default() })
}
