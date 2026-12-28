// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rack for test tubes: a grid of holes, a row of pegs and a ring of small holes, all placed by rules.

use super::tube_rack_sketch::{centre, rough, rules};
use super::{drawing, flat, pt};
use crate::draw::{at, circle, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Error, Frame, Matrix, Result, Vec2, Vec3, sketch::solver::Shape};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "tube_rack",
    name: "Test tube rack",
    about: "A rack for test tubes with pegs for drying them and a round station for a beaker and its stirring rods. \
            The plate is drawn crooked and only the first of each kind of hole is given a place: rows, a grid and a \
            ring of copies put the others where they belong, and the edges are made square and level.",
    look_at: "The sheet lying in front shows the crooked drawing. Add columns or rows, or change the pitch: every \
              hole and peg follows the first one, and the station stays level with the middle of the left edge.",
    variants: &[
        "parallel, perpendicular",
        "parallel, perpendicular, horizontal, vertical, collinear",
        "horizontal, vertical",
        "collinear",
        "middle of a line",
        "points level or upright to each other",
        "row of copies",
        "grid of copies",
        "ring of copies",
        "rectangular and circular pattern",
    ],
    settings: &[
        Setting::count("columns", "Tubes side by side", 4, 3, 5),
        Setting::count("rows", "Rows of tubes", 2, 2, 3),
        Setting::length("pitch", "Distance from tube to tube", 22.0, 20.0, 26.0),
        Setting::length("tube", "Radius of a tube hole", 7.5, 6.0, 8.5),
    ],
    build,
};

pub(super) const MARGIN: f64 = 14.0;
pub(super) const RING: f64 = 14.0;
pub(super) const PIPETTES: usize = 6;
const THICK: f64 = 4.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, rows) = (values.count("columns")? as usize, values.count("rows")? as usize);
    let (pitch, tube) = (values.number("pitch")?, values.number("tube")?);
    let wide = MARGIN + pitch * (columns - 1) as f64 + 46.0;
    let deep = MARGIN + pitch * (rows - 1) as f64 + 26.0;

    stage.step("Rough drawing", "A crooked plan of the shelf, with holes and pegs scattered about their places.");
    let drawn = rough(columns, rows, pitch, wide, deep);
    let front = Vec3::new(-14.0, -deep - 36.0, -34.0);
    let lying = |origin: Vec3| Matrix { origin, ..Matrix::IDENTITY };
    let sheet = rounded_rectangle(at(-14.0, -12.0), at(wide + 14.0, deep * 1.12 + 12.0), 5.0)?;
    let under = echoes_kernel::Frame { origin: front - Vec3::Z * 1.8, ..Frame::WORLD };
    let sheet = raise(&mut stage.shapes, &under, &[sheet], 1.2)?;
    stage.show("Sheet with the rough drawing", Look::White, sheet)?;
    let shown = drawing(stage, &drawn.sketch, &lying(front), 0.9)?;
    stage.mark("Rough drawing", shown)?;
    let above = drawing(stage, &drawn.sketch, &lying(Vec3::new(0.0, 0.0, 30.0)), 0.6)?;
    stage.before("Rough drawing above the rack", above)?;

    stage.step("Rules", format!("A square level plate, {columns} by {rows} holes {pitch} mm apart, pegs and a ring."));
    let mut rack = rough(columns, rows, pitch, wide, deep);
    rules(&mut rack, pitch, tube, wide, deep);
    let sketch = &mut rack.sketch;
    let state = sketch.solve().map_err(Error::from)?;
    let place = |curve: usize| sketch.points[centre(sketch, curve)].at;
    let last = place(rack.holes[rows - 1][columns - 1]);
    let expected = |n: usize| MARGIN + pitch * (n - 1) as f64;
    stage.proof("Last hole from the left edge", last.x, "mm", expected(columns));
    stage.proof("Last hole from the front edge", last.y, "mm", expected(rows));
    stage.proof("Last peg from the left edge", place(rack.pegs[columns - 1]).x, "mm", expected(columns));
    let station = sketch.points[rack.station].at;
    let third = place(rack.ring[2]) - station;
    stage.proof("Third small hole, above the station", third.y, "mm", RING * (TAU / 3.0).sin());
    stage.proof("Station above the front edge", station.y, "mm", deep / 2.0);
    let back = sketch.points[sketch.curves[rack.edges[2]].shape.points()[0]].at;
    stage.proof("Back right corner from the front", back.y, "mm", deep);
    stage.note("Directions that can still move", state.free as f64, "");

    stage.step("Shelves", "The solved plan as two plates: the upper one with all the holes, the lower one plain.");
    let edge = rounded_rectangle(flat(Vec2::ZERO), flat(Vec2::new(wide, deep)), 6.0)?;
    let mut outline = vec![edge.clone()];
    for &hole in rack.holes.iter().flatten().chain(&rack.ring) {
        let Shape::Circle { radius, .. } = sketch.curves[hole].shape else { continue };
        outline.push(round_hole(flat(place(hole)), radius));
    }
    outline.push(round_hole(flat(station), 7.0));
    let upper = raise(&mut stage.shapes, &level(-THICK), &outline, THICK)?;
    stage.show("Upper shelf", Look::Wood, upper)?;
    let lower = raise(&mut stage.shapes, &level(-34.0), &[edge], THICK)?;
    stage.show("Lower shelf", Look::Wood, lower)?;
    let mut legs = Vec::new();
    for (x, y) in [(4.0, deep - 4.0), (wide - 4.0, 4.0), (wide - 4.0, deep - 4.0), (4.0, 4.0)] {
        legs.push(rod(&mut stage.shapes, Vec3::new(x, y, -29.95), Vec3::new(x, y, -4.05), 2.4)?);
    }
    stage.show("Legs", Look::Aluminium, together(&legs)?)?;
    let mut strips = Vec::new();
    for strip in rack.strips {
        let ends = sketch.curves[strip].shape.points();
        let (a, b) = (pt(sketch, ends[0]), pt(sketch, ends[1]));
        let way = (b - a).unit().ok_or_else(|| Error::broken("a strip without length"))?;
        let across = at(-way.y, way.x) * 1.6;
        let outline = crate::draw::polygon(&[a - across, b - across, b + across, a + across])?;
        strips.push(raise(&mut stage.shapes, &level(0.05), &[outline], 0.8)?);
    }
    stage.show("Label strips", Look::Brass, together(&strips)?)?;

    stage.step("Glass and pegs", "Tubes with coloured water stand in the grid, pegs behind them, rods in the ring.");
    let mut glass = Vec::new();
    let mut water: [Vec<Body>; 3] = Default::default();
    for (j, row) in rack.holes.iter().enumerate() {
        for (i, &hole) in row.iter().enumerate() {
            let c = flat(place(hole));
            let outside = tube - 0.3;
            let wall = [circle(c, outside), round_hole(c, outside - 1.0)];
            let wall = raise(&mut stage.shapes, &level(-28.5), &wall, 48.0)?;
            let floor = raise(&mut stage.shapes, &level(-29.95), &[circle(c, outside)], 1.5)?;
            glass.push(echoes_kernel::join(&stage.shapes, &[&wall, &floor])?);
            let high = 14.0 + ((i * 2 + j * 3) % 5) as f64 * 5.0;
            let drink = raise(&mut stage.shapes, &level(-28.35), &[circle(c, outside - 1.2)], high)?;
            water[(i + j) % 3].push(drink);
        }
    }
    stage.show("Tubes", Look::Clear, together(&glass)?)?;
    for (bodies, (name, look)) in
        water.into_iter().zip([("Red water", Look::Red), ("Green water", Look::Green), ("Blue water", Look::Blue)])
    {
        stage.show(name, look, together(&bodies)?)?;
    }
    let mut pegs = Vec::new();
    for &peg in &rack.pegs {
        let c = flat(place(peg));
        pegs.push(rod(&mut stage.shapes, c + Vec3::Z * 0.05, c + Vec3::Z * 34.0, 2.0)?);
    }
    stage.show("Drying pegs", Look::Brass, together(&pegs)?)?;
    let mut sticks = Vec::new();
    for &hole in &rack.ring {
        let c = flat(place(hole));
        sticks.push(rod(&mut stage.shapes, c - Vec3::Z * 29.9, c + Vec3::Z * 26.0, 1.4)?);
    }
    stage.show("Stirring rods", Look::Steel, together(&sticks)?)?;
    let c = flat(station);
    let beaker = [circle(c, 6.6), round_hole(c, 5.6)];
    let beaker = raise(&mut stage.shapes, &level(-29.9), &beaker, 46.0)?;
    stage.show("Beaker", Look::Clear, beaker)
}
