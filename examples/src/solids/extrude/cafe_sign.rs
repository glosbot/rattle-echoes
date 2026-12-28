// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Letters, a face pushed up once more, and thin walls along open curves: the sign of a café.

use super::{PLAIN, up};
use crate::draw::{arc, at, border, line, polygon};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    curve::{Curve, Segment, Spline},
    cut, join, measure,
    sketch::{Border, area_of_face},
    solid::{Extrusion, Start, Thin, Until, extrusion},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "cafe_sign",
    name: "Hanging sign of a café",
    about: "A sign for the street. The board and its rim come from one ellipse, the letters are pushed out of the \
            board in one step, and the cup is a face that is pushed out a second time with leaning sides. The steam and \
            the iron arm are thin walls along open curves.",
    look_at: "Turn it to the side to see how far each part stands out. Make the letters higher and lean their sides, or \
              make the rim wider.",
    variants: &[
        "to two sides, or symmetric",
        "from a plane beside the sketch",
        "outline with an ellipse",
        "outline with splines",
        "letters",
        "several areas at once",
        "of a face of a body",
        "thin walls along an outline, open or closed, to one or both sides",
    ],
    settings: &[
        Setting::length("letters", "Height of the letters", 5.0, 1.0, 12.0),
        Setting::angle("lean", "Lean of the letters", 6.0, 0.0, 12.0),
        Setting::length("rim", "Width of the rim", 5.0, 2.0, 9.0),
        Setting::length("cup", "Second push of the cup", 5.0, 1.0, 9.0),
    ],
    build,
};

/// Half the length, half the height and half the thickness of the board, and how far the rim stands to each side.
const LONG: f64 = 100.0;
const HIGH: f64 = 62.0;
const THICK: f64 = 4.0;
const RIM: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    // The sketch stands upright in the middle of the board and looks to the front.
    let front = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or_else(|| Error::broken("the plane of the sign"))?;
    let on_front = Extrusion { place: front, start: Start::At(THICK), ..PLAIN };
    let both = |half| [Some(Until::At(half)), Some(Until::At(half))];

    stage.step("Board", "An ellipse, 200 x 124 mm, pushed 4 mm to both sides of the sketch.");
    // The ellipse begins at the top, where the middle hook goes in later: made/faults/extrude.md says why.
    let turned = Frame { x: Vec3::Y, y: -Vec3::X, ..Frame::WORLD };
    let round = Curve::Ellipse { frame: turned, major: HIGH, minor: LONG };
    let oval = [vec![border([Segment { curve: round, start: 0.0, end: TAU }])]];
    let board = extrusion(&mut stage.shapes, &Extrusion { place: front, areas: &oval, ends: both(THICK), ..PLAIN })?;
    stage.proof("Volume of the board", measure(&stage.shapes, &board)?.volume, "mm³", PI * LONG * HIGH * 2.0 * THICK);
    stage.show("Board", Look::Green, board.clone())?;

    let rim = values.number("rim")?;
    stage.step("Rim", format!("A wall of {rim} mm around the same ellipse, 8 mm to both sides."));
    let thin = Some(Thin { inwards: 0.0, outwards: rim });
    let frame =
        extrusion(&mut stage.shapes, &Extrusion { place: front, areas: &oval, ends: both(RIM), thin, ..PLAIN })?;
    // The area beside a closed curve: its length times the width, and a whole circle around all its corners.
    let ring = (circumference() * rim + PI * rim * rim) * 2.0 * RIM;
    stage.proof("Volume of the rim", measure(&stage.shapes, &frame)?.volume, "mm³", ring);
    stage.show("Rim", Look::Brass, frame.clone())?;

    stage.step(
        "Letters",
        "Five areas in one step, one of them with a hole. They begin 4 mm beside the sketch, on the board.",
    );
    let areas = letters(at(-50.0, -43.0))?;
    let taper = [0.0, -values.angle("lean")?];
    let ends = up(values.number("letters")?);
    let word = extrusion(&mut stage.shapes, &Extrusion { areas: &areas, ends, taper, ..on_front })?;
    stage.show("Letters", Look::White, word)?;

    stage.step(
        "Cup",
        "Two splines for its sides, a saucer from half an ellipse, and a handle: a wall along an open arc.",
    );
    let side = spline(&[at(11.0, 6.0), at(18.0, 13.0), at(21.0, 28.0)])?;
    let other = spline(&[at(-21.0, 28.0), at(-18.0, 13.0), at(-11.0, 6.0)])?;
    let bowl = border([line(at(-11.0, 6.0), at(11.0, 6.0))?, side, line(at(21.0, 28.0), at(-21.0, 28.0))?, other]);
    let cup = extrusion(&mut stage.shapes, &Extrusion { areas: &[vec![bowl]], ends: up(3.0), ..on_front })?;
    let half = Curve::Ellipse { frame: Frame { origin: at(0.0, 6.0), ..Frame::WORLD }, major: 33.0, minor: 5.0 };
    let half = Segment { curve: half, start: PI, end: TAU };
    let saucer = [vec![border([line(half.end_point(), half.start_point())?, half])]];
    let saucer = extrusion(&mut stage.shapes, &Extrusion { areas: &saucer, ends: up(3.0), ..on_front })?;
    let handle = [vec![border([arc(at(20.0, 18.5), 7.0, -1.9, 1.35)])]];
    let thin = Some(Thin { inwards: 1.5, outwards: 1.5 });
    let handle = extrusion(&mut stage.shapes, &Extrusion { areas: &handle, ends: up(3.0), thin, ..on_front })?;
    let cup = join(&stage.shapes, &[&cup, &handle])?;
    stage.before("Cup after one push", cup.clone())?;
    stage.show("Saucer", Look::Red, saucer)?;

    stage.step("Push the cup once more", "Its front face is the outline now. No new sketch is needed.");
    let faces = topology(&stage.shapes, &cup)?;
    let depth = |face: &echoes_kernel::Face| -face.centre.y;
    let is_front = |face: &&echoes_kernel::Face| (depth(face) - THICK - 3.0).abs() < 1e-6;
    let number =
        faces.faces.iter().position(|face| is_front(&face)).ok_or_else(|| Error::broken("the cup has no front"))?;
    let (place, area) = area_of_face(&stage.shapes, &faces, number as u32)?;
    let ends = up(values.number("cup")?);
    let step = Extrusion { place, areas: &[area.borders], ends, taper: [0.0, -0.12], ..PLAIN };
    let more = extrusion(&mut stage.shapes, &step)?;
    let cup = join(&stage.shapes, &[&cup, &more])?;
    stage.show("Cup", Look::Red, cup)?;

    stage.step("Steam", "Three open splines. A wall of 2.4 mm along each of them, half to both sides.");
    let wave = |x: f64| spline(&[at(x, 32.0), at(x + 3.0, 37.0), at(x - 1.0, 43.0), at(x + 2.0, 49.0)]);
    let steam = [-12.0, -1.0, 10.0].map(|x| Ok(vec![border([wave(x)?])]));
    let steam = steam.into_iter().collect::<Result<Vec<_>>>()?;
    let thin = Some(Thin { inwards: 1.2, outwards: 1.2 });
    let steam = extrusion(&mut stage.shapes, &Extrusion { areas: &steam, ends: up(3.0), thin, ..on_front })?;
    stage.show("Steam", Look::White, steam)?;

    stage.step(
        "Arm",
        "Flat iron to hang it from: thin walls along a line and along a curved brace, 5 mm to both sides.",
    );
    let top = HIGH + 26.0;
    let hooks = [-62.0, 0.0, 62.0].map(|x: f64| {
        let foot = HIGH * (1.0 - (x / LONG).powi(2)).sqrt() - 8.0;
        Ok(vec![border([line(at(x, foot), at(x, top))?])])
    });
    let mut iron = vec![vec![border([line(at(-118.0, top), at(92.0, top))?])]];
    iron.extend(hooks.into_iter().collect::<Result<Vec<_>>>()?);
    iron.push(vec![border([line(at(-118.0, 30.0), at(-118.0, top + 40.0))?])]);
    iron.push(vec![border([spline(&[
        at(-118.0, top + 34.0),
        at(-80.0, top + 22.0),
        at(-30.0, top + 16.0),
        at(20.0, top),
    ])?])]);
    let thin = Some(Thin { inwards: 2.0, outwards: 2.0 });
    let arm = extrusion(&mut stage.shapes, &Extrusion { place: front, areas: &iron, ends: both(5.0), thin, ..PLAIN })?;
    let (board, frame) = (cut(&stage.shapes, &board, &[&arm])?, cut(&stage.shapes, &frame, &[&arm])?);
    stage.change("Board", board)?;
    stage.change("Rim", frame)?;
    stage.show("Arm", Look::Black, arm)
}

/// C, A, F, E and the stroke above it, 26 mm high.
fn letters(from: Vec3) -> Result<Vec<Vec<Border>>> {
    let put = |x: f64, corners: &[(f64, f64)]| {
        polygon(&corners.iter().map(|(right, high)| from + at(x + right, *high)).collect::<Vec<_>>())
    };
    let (middle, open) = (from + at(13.0, 13.0), PI / 4.0);
    let (outer, inner) = (arc(middle, 13.0, open, TAU - open), arc(middle, 7.0, TAU - open, open));
    let (first, last) = (line(outer.end_point(), inner.start_point())?, line(inner.end_point(), outer.start_point())?);
    let c = border([outer, first, inner, last]);
    let a = [(0.0, 0.0), (6.5, 0.0), (8.5, 6.0), (15.5, 6.0), (17.5, 0.0), (24.0, 0.0), (15.5, 26.0), (8.5, 26.0)];
    let hole = [(10.0, 11.0), (12.0, 17.5), (14.0, 11.0)];
    let f = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 10.0),
        (15.0, 10.0),
        (15.0, 16.0),
        (6.0, 16.0),
        (6.0, 20.0),
        (18.0, 20.0),
        (18.0, 26.0),
        (0.0, 26.0),
    ];
    let mut e = vec![(0.0, 0.0), (18.0, 0.0), (18.0, 6.0), (6.0, 6.0)];
    e.extend(&f[2..]);
    let stroke = [(6.0, 29.0), (11.0, 29.0), (15.0, 35.0), (9.0, 35.0)];
    Ok(vec![
        vec![c],
        vec![put(26.0, &a)?, put(26.0, &hole)?],
        vec![put(56.0, &f)?],
        vec![put(81.0, &e)?],
        vec![put(81.0, &stroke)?],
    ])
}

/// The length of the ellipse around the board, as the mean of its speed at 64 places. For a whole turn that is exact.
fn circumference() -> f64 {
    let speed = |i: u32| (LONG * (TAU * f64::from(i) / 64.0).sin()).hypot(HIGH * (TAU * f64::from(i) / 64.0).cos());
    (0..64).map(speed).sum::<f64>() * TAU / 64.0
}

fn spline(points: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through_with(points, false, &vec![None; points.len()])?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(curve.into()), start, end })
}
