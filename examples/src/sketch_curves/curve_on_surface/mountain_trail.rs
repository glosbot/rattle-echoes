// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A curve on a free surface: a trail from the map, laid onto a model of the land.

use super::card;
use crate::draw::{at, block, dots, line, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    file::faces::{Piece, sew},
    join,
    solid::{self, PathCorners, Pipe, PipeSection, cone, pipe},
    surface::{SplineSurface, Surface},
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "mountain_trail",
    name: "Mountain model with a trail",
    about: "A relief of a mountain for the wall of a hut. The trail is drawn on the flat map, from the car park through \
            the bends to the summit, and laid onto the free surface of the land. It goes up and down with the ground \
            without anybody having drawn a height.",
    look_at: "The clear map floats above the land with the same trail on it. Look straight from above: the two lie on top \
              of each other. Make the mountain higher or the bends wider.",
    variants: &["drawn in the parameters of the surface"],
    settings: &[
        Setting::length("height", "Height of the mountain", 38.0, 15.0, 45.0),
        Setting::factor("swing", "Width of the bends", 1.0, 0.3, 1.2),
        Setting::length("trail", "Width of the trail", 2.0, 1.0, 3.0),
        Setting::length("map", "Height of the map above the land", 92.0, 60.0, 110.0),
    ],
    build,
};

/// The land from west to east and from south to north, and the thickness below its lowest place.
const WIDE: f64 = 140.0;
const LONG: f64 = 100.0;
const BASE: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let height = values.number("height")?;

    stage.step(
        "Land",
        format!("One free surface of 140 x 100 mm with a mountain of about {height} mm, closed to a block."),
    );
    let top =
        SplineSurface::near_function((0.0, WIDE), (0.0, LONG), [28, 20], |x, y| Vec3::new(x, y, land(x, y, height)));
    let top = top.map_err(Error::refused)?;
    let ground = Surface::Spline(Arc::new(top.clone()));
    let relief = closed(&mut stage.shapes, top)?;
    stage.before("Land without the trail", relief.clone())?;

    stage.step(
        "Map",
        "The trail, drawn flat: a smooth curve through eleven places of the map. A stream runs down on the other side.",
    );
    let flat = trail(values.number("swing")?)?;
    let sky = Frame { origin: Vec3::Z * values.number("map")?, ..Frame::WORLD };
    let water = stream()?;
    let drawn = [flat.clone(), water.clone()];
    let (paper, ink) = card(&mut stage.shapes, &sky, [Vec3::ZERO, at(WIDE, LONG)], &drawn, 1.6)?;
    stage.show("Map", Look::Clear, paper)?;
    stage.mark("Trail and stream on the map", ink)?;

    let width = values.number("trail")?;
    stage.step("Trail", format!("The same curve on the land, as a red cord of {width} mm in a groove that fits it."));
    let path = ground.drawn(&flat, 1e-5)?;
    let brook = ground.drawn(&water, 1e-5)?;
    let along = |path, size| Pipe {
        path: std::slice::from_ref(path),
        section: PipeSection::Round,
        size,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let cord = pipe(&mut stage.shapes, &along(&path, width))?;
    let blue = pipe(&mut stage.shapes, &along(&brook, 2.6))?;
    let relief = cut(&stage.shapes, &relief, &[&cord, &blue])?;
    stage.show("Stream", Look::Blue, blue)?;
    stage.show("Trail", Look::Red, cord)?;
    stage.note("Length of the trail on the land", path.length(), "mm");
    stage.proof("Its length seen from above, as on the map", from_above(&path), "mm", flat.length());

    stage.step("Hut and summit", "A hut where the trail begins, and a flag where it ends.");
    let (start, summit) = (path.start_point(), path.end_point());
    let house = hut(&mut stage.shapes, start + Vec3::new(-7.0, -2.0, 0.0))?;
    let relief = cut(&stage.shapes, &relief, &[&house])?;
    stage.show("Land", Look::Green, relief)?;
    stage.show("Hut", Look::Wood, house)?;
    let foot = summit + Vec3::Z * (width / 2.0 + 0.3);
    let pole = rod(&mut stage.shapes, foot, foot + Vec3::Z * 16.0, 0.6)?;
    let ball = dots(&mut stage.shapes, &[foot + Vec3::Z * 17.5], 2.6)?;
    let cloth = block(&mut stage.shapes, foot + Vec3::new(0.8, -0.3, 9.5), foot + Vec3::new(10.0, 0.3, 15.5))?;
    stage.show("Flag", Look::Yellow, together(&[pole, ball, cloth])?)
}

/// The height of the land: one summit with a shoulder, a lower hill, and a valley between them.
fn land(x: f64, y: f64, height: f64) -> f64 {
    let hill = |cx: f64, cy: f64, wx: f64, wy: f64| (-((x - cx) / wx).powi(2) - ((y - cy) / wy).powi(2)).exp();
    let ripple = (x / 9.0).sin() * (y / 7.0).cos() * 0.025;
    BASE + height
        * (hill(92.0, 62.0, 26.0, 24.0)
            + 0.45 * hill(56.0, 74.0, 22.0, 18.0)
            + 0.3 * hill(120.0, 22.0, 20.0, 18.0)
            + ripple
            + 0.03)
}

/// The trail on the map: it swings from side to side on its way to the summit.
fn trail(swing: f64) -> Result<Segment> {
    let (from, to) = (at(22.0, 16.0), at(92.0, 62.0));
    let way = to - from;
    let across = at(-way.y, way.x) * (1.0 / way.length());
    let place = |step: u32| {
        let part = f64::from(step) / 10.0;
        // The bends get narrower towards the summit.
        from + way * part + across * (swing * 15.0 * (1.0 - 0.45 * part) * (part * 2.5 * TAU).sin())
    };
    smooth(&(0..=10).map(place).collect::<Vec<_>>())
}

/// The stream on the map, from below the summit to the south.
fn stream() -> Result<Segment> {
    smooth(&[at(113.0, 58.0), at(108.0, 46.0), at(100.0, 36.0), at(101.0, 24.0), at(92.0, 13.0), at(94.0, 2.0)])
}

/// A smooth curve through places of the map.
fn smooth(places: &[Vec3]) -> Result<Segment> {
    let curve = Spline::through(places, None, None).map_err(Error::refused)?;
    let (start, end) = curve.domain();
    Ok(Segment { curve: Curve::Spline(Arc::new(curve)), start, end })
}

/// The block between a surface over a rectangle and the ground.
fn closed(shapes: &mut Shapes, top: SplineSurface) -> Result<Body> {
    let corners = [at(0.0, 0.0), at(WIDE, 0.0), at(WIDE, LONG), at(0.0, LONG)];
    let ways = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y];
    let roof = Piece::whole(top)?;
    let mut floor = Vec::new();
    let mut pieces = Vec::new();
    for side in 0..4 {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let above = roof.borders[0][side].clone();
        let below = line(from, to)?;
        let border =
            vec![below.clone(), line(to, above.end_point())?, above.reversed(), line(above.start_point(), from)?];
        let frame = Frame::new(from, ways[side].cross(Vec3::Z), ways[side]).ok_or_else(|| Error::broken("a side"))?;
        pieces.push(Piece { surface: Surface::Plane { frame }, borders: vec![border] });
        floor.push(below);
    }
    let floor = floor.iter().rev().map(Segment::reversed).collect();
    let down = Frame::new(Vec3::ZERO, -Vec3::Z, Vec3::X).ok_or_else(|| Error::broken("a floor"))?;
    pieces.push(Piece { surface: Surface::Plane { frame: down }, borders: vec![floor] });
    pieces.push(roof);
    Ok(sew(shapes, &pieces, 1e-6)?.body)
}

/// The length of a curve seen from above, in many short steps.
fn from_above(curve: &Segment) -> f64 {
    const STEPS: u32 = 100_000;
    let place = |step: u32| {
        let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(step) / f64::from(STEPS));
        at(p.x, p.y)
    };
    (0..STEPS).map(|step| (place(step + 1) - place(step)).length()).sum()
}

/// A small house with a pointed roof, sunk into the ground.
fn hut(shapes: &mut Shapes, place: Vec3) -> Result<Body> {
    let walls = block(shapes, place + Vec3::new(-4.0, -4.0, -3.0), place + Vec3::new(4.0, 4.0, 6.0))?;
    let eaves = solid::End { centre: place + Vec3::Z * 5.5, radius: 6.5 };
    let roof = cone(shapes, eaves, solid::End { centre: place + Vec3::Z * 12.0, radius: 0.0 })?;
    join(shapes, &[&walls, &roof])
}
