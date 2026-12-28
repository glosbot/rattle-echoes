// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Letters that follow any curve: around the corner of a gable, over an ellipse and along a wave, in three fonts.

use super::{about, by_font, covered, face, fonts, letters, plates, upright};
use crate::draw::{at, border, line, polygon, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::{Curve, Segment, Spline},
    measure,
    sketch::letters::{Align, Fit, Place, TextAlong, TextPath},
};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "cafe_sign",
    name: "Sign of a harbour café",
    about: "A wooden sign in the shape of a gable. One line of letters climbs the roof, goes around its corner and down \
            again. The name stands over an oval plate, and what the café offers swims along a wave. Each line has \
            another font, and pairs such as ff and fi become one letter where the font has that.",
    look_at: "The thin orange lines are the paths that the letters stand on. Make the wave higher, and every letter \
              turns with it but keeps its own shape.",
    variants: &[
        "along lines and around corners",
        "along a spline or an ellipse",
        "along an arc or a line",
        "ligatures, pairs and accents",
        "bold and italic fonts, spacing",
        "fonts of every kind",
    ],
    settings: &[
        Setting::length("wave", "Height of the wave", 5.0, 0.0, 7.0),
        Setting::angle("roof", "Slope of the roof", 28.0, 15.0, 32.0),
        Setting::length("thick", "Thickness of the letters", 1.5, 0.5, 4.0),
        Setting::switch("lines", "Show the paths", true),
    ],
    build,
};

/// Half the width of the board, the height of its sides, and its thickness.
const HALF: f64 = 70.0;
const SIDE: f64 = 62.0;
const BOARD: f64 = 6.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let library = fonts()?;
    let front = upright(Vec3::ZERO, 0.0);
    let thick = values.number("thick")?;
    let slope = values.angle("roof")?.tan();
    let top = SIDE + HALF * slope;

    stage.step("Board", format!("A board of 140 mm with a gable, {top:.0} mm high, and a dark oval plate on it."));
    let gable = [at(-HALF, 0.0), at(HALF, 0.0), at(HALF, SIDE), at(0.0, top), at(-HALF, SIDE)];
    let board = raise(&mut stage.shapes, &front, &[polygon(&gable)?], -BOARD)?;
    stage.show("Board", Look::Wood, board)?;
    let middle = Frame { origin: at(0.0, 44.0), ..Frame::WORLD };
    let oval = Curve::Ellipse { frame: middle, major: 34.0, minor: 14.0 };
    let oval = border([Segment { curve: oval, start: 0.0, end: TAU }]);
    let above = Frame { origin: front.origin + front.z * 0.05, ..front };
    let plate = raise(&mut stage.shapes, &above, &[oval], 1.5)?;
    stage.show("Oval plate", Look::Blue, plate)?;

    stage.step("Paths", "Two lines with a corner, half of an ellipse, and a wave through seven points.");
    // The roof line lies 11 mm lower and stops before the edges.
    let (down, side) = (Vec3::Y * 11.0, at(7.0, 7.0 * slope));
    let roof = vec![
        line(gable[4] - down + side, gable[3] - down)?,
        line(gable[3] - down, gable[2] - down + at(-side.x, side.y))?,
    ];
    let over = Curve::Ellipse { frame: middle, major: 37.0, minor: 17.0 };
    let over = vec![Segment { curve: over, start: PI, end: 0.0 }];
    let wave = vec![wave(values.number("wave")?)?];

    stage.step("Letters", format!("Each text on its own path and in its own font, {thick} mm thick."));
    let along = |path: &[Segment], fit| {
        let on = TextPath { path: path.to_vec(), above: true, across: Align::Middle };
        Place::Along(TextAlong { on, fit, mirrored: false, upside_down: false })
    };
    let sans = face(&library, &["DejaVu Sans", "Liberation Sans", "Arial"], true, false)?;
    let serif = face(&library, &["DejaVu Serif", "Liberation Serif", "Times New Roman"], false, false)?;
    let italic = face(&library, &["DejaVu Serif", "Liberation Serif", "Times New Roman"], true, true)?;
    let set = by_font();
    let texts = [
        (
            "Roof line",
            Look::White,
            letters("FRESH FISH DAILY FROM OUR BOAT", 5.0, along(&roof, Fit::Spaces), &set, &sans)?,
            0.05,
        ),
        (
            "Line over the oval",
            Look::Yellow,
            letters("At the Old Harbour", 4.5, along(&over, Fit::Refuse), &set, &serif)?,
            0.05,
        ),
        ("Name", Look::Yellow, letters("Café Affinity", 7.5, about(0.0, 44.0), &set, &italic)?, 1.6),
        (
            "Offer",
            Look::White,
            letters("coffee · waffles · fish soufflé", 5.5, along(&wave, Fit::Spaces), &set, &serif)?,
            0.05,
        ),
    ];
    for (name, look, areas, from) in texts {
        let body = plates(&mut stage.shapes, &front, &areas, from, from + thick)?;
        stage.proof(format!("{name}, volume"), measure(&stage.shapes, &body)?.volume, "mm³", covered(&areas) * thick);
        stage.show(name, look, body)?;
    }
    if values.is_on("lines")? {
        let put = Matrix { x: front.x, y: front.y, z: front.z, origin: front.z * 0.5 };
        // Just below the feet of the letters.
        let drop = Matrix { origin: Vec3::Y * -1.2, ..Matrix::IDENTITY };
        for (name, path) in [("Path of the roof", &roof), ("Path over the oval", &over), ("Path of the wave", &wave)] {
            let moved = path.iter().map(|piece| piece.moved(&drop.then(&put)).ok_or_else(|| Error::broken("a path")));
            let body = wires(&mut stage.shapes, &moved.collect::<Result<Vec<_>>>()?, 0.7)?;
            stage.mark(name, body)?;
        }
    }
    Ok(())
}

/// Two waves across the lower part of the board.
fn wave(high: f64) -> Result<Segment> {
    let point = |step: u32| {
        let part = f64::from(step) / 16.0;
        at(-60.0 + 120.0 * part, 11.0 + high * (part * 2.0 * TAU).sin())
    };
    let curve = Spline::through(&(0..=16).map(point).collect::<Vec<_>>(), None, None).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}
