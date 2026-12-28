// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Offsets of sketches and areas: `cargo run --release -p show --example sketch_offset FOLDER`. The old outline is a
//! plate, the new curves are rods on it and around it. Middle lines are rods too, and roofs are bodies.

use body::{Body, Shapes};
use feature::{Extrude, extrude, sew};
use num::{Result, Vec3};
use show::Show;
use sketch::{
    Area, Border, Corners, Curve, CurveKind, Drawing, Ends, areas, medial_axis, offset_areas, offset_both, offset_with,
    outline_around, roof,
};
use std::collections::HashSet;

/// Outside of every outline here.
const OUTSIDE: Vec3 = Vec3 { x: -4321.0, y: 54321.0, z: 0.0 };
/// Half the width of a rod, in millimetres.
const ROD: f64 = 0.25;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    show.from(Vec3::new(0.2, -0.7, 1.6));
    curves(&mut show)?;
    corners(&mut show)?;
    grown(&mut show)?;
    middles(&mut show)?;
    show.from(Vec3::new(-0.25, -0.8, 1.0));
    roofs(&mut show)?;
    Ok(())
}

/// One picture: plates and rods.
#[derive(Default)]
struct Picture {
    shapes: Shapes,
    bodies: Vec<Body>,
}

impl Picture {
    fn plate(&mut self, area: &Area, [low, high]: [f64; 2]) -> Result<()> {
        let borders = &area.borders;
        let step = Extrude { place: area.place, borders, start: low, end: high, taper: [0.0; 2], solid: true };
        self.bodies.push(extrude(&mut self.shapes, &step)?);
        Ok(())
    }

    fn plates(&mut self, areas: &[Area], range: [f64; 2]) -> Result<()> {
        areas.iter().try_for_each(|area| self.plate(area, range))
    }

    /// A rod along each of these curves.
    fn rods(&mut self, drawing: &Drawing, curves: &[u32]) -> Result<()> {
        for &curve in curves {
            let mut alone = drawing.clone();
            let new = outline_around(&mut alone, &[curve], OUTSIDE, [ROD; 2], Corners::Sharp, Ends::Flat)?;
            self.plates(&within(&alone, &new)?, [0.0, 1.6])?;
        }
        Ok(())
    }

    fn show(self, show: &mut Show, operation: &str, variant: &str) -> Result<()> {
        show.add(operation, variant, &self.shapes, &self.bodies.iter().collect::<Vec<_>>())
    }
}

/// The areas between these curves, without what lies in their holes.
fn within(drawing: &Drawing, curves: &[u32]) -> Result<Vec<Area>> {
    let curves = curves.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
    let all = areas(&Drawing { curves, ..drawing.clone() })?;
    let used = |border: &Border| border.iter().map(|(curve, _)| *curve).collect::<HashSet<u32>>();
    let holes: Vec<_> = all.iter().flat_map(|area| area.borders[1..].iter().map(used)).collect();
    Ok(all.into_iter().filter(|area| !holes.contains(&used(&area.borders[0]))).collect())
}

fn at(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}

fn lines(drawing: &mut Drawing, places: &[[f64; 2]], closed: bool) -> Vec<u32> {
    let points: Vec<u32> = places.iter().map(|&[x, y]| drawing.point(at(x, y))).collect();
    let count = points.len() - usize::from(!closed);
    let line = |i: usize| CurveKind::Line { start: points[i], end: points[(i + 1) % points.len()] };
    (0..count).map(|i| add(drawing, line(i))).collect()
}

fn circle(drawing: &mut Drawing, centre: Vec3, radius: f64) -> u32 {
    let centre = drawing.point(centre);
    add(drawing, CurveKind::Circle { centre, radius })
}

fn ellipse(drawing: &mut Drawing, centre: Vec3, major: Vec3, minor: f64) -> u32 {
    let centre = drawing.point(centre);
    add(drawing, CurveKind::Ellipse { centre, major, minor, ends: None })
}

fn spline(drawing: &mut Drawing, places: &[[f64; 2]], closed: bool) -> u32 {
    let points = places.iter().map(|&[x, y]| drawing.point(at(x, y))).collect();
    add(drawing, CurveKind::Fitted { points, closed, directions: [None, None] })
}

/// Two rooms with a passage between them.
fn rooms(drawing: &mut Drawing) -> Vec<u32> {
    let half = [[0.0, 0.0], [24.0, 0.0], [24.0, 9.0], [36.0, 9.0], [36.0, 0.0], [60.0, 0.0]];
    let other = half.iter().rev().map(|&[x, y]| [x, 24.0 - y]);
    let all: Vec<_> = half.iter().copied().chain(other).collect();
    lines(drawing, &all, true)
}

fn curves(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    let mut drawing = Drawing::default();
    let one = ellipse(&mut drawing, at(0.0, 0.0), at(20.0, 0.0), 11.0);
    let bean = [[45.0, -12.0], [66.0, -8.0], [62.0, 4.0], [72.0, 14.0], [48.0, 16.0], [38.0, 2.0]];
    let other = spline(&mut drawing, &bean, true);
    for old in [one, other] {
        picture.plates(&within(&drawing, &[old])?, [0.0, 1.0])?;
        for distance in [2.5, 5.0, -2.5, -5.0] {
            let new = offset_with(&mut drawing, &[old], OUTSIDE, distance, Corners::Round)?;
            picture.rods(&drawing, &new)?;
        }
    }
    picture.show(show, "sketch_offset", "ellipses and splines")?;

    let mut picture = Picture::default();
    let mut drawing = Drawing::default();
    let old = rooms(&mut drawing);
    picture.plates(&within(&drawing, &old)?, [0.0, 1.0])?;
    for distance in [-1.5, -4.5, -8.0, -13.0] {
        let new = offset_with(&mut drawing, &old, OUTSIDE, distance, Corners::Sharp)?;
        picture.rods(&drawing, &new)?;
    }
    picture.show(show, "sketch_offset", "where the outline falls apart or nothing is left")?;

    // A short side beside an arc, an open run with a short side, and a groove whose walls meet.
    let mut picture = Picture::default();
    let mut drawing = Drawing::default();
    let points = [[0.0, 0.0], [30.0, 0.0], [30.0, 18.0], [20.0, 28.0], [16.0, 28.0], [0.0, 28.0]];
    let corner = points.map(|[x, y]| drawing.point(at(x, y)));
    let centre = drawing.point(at(20.0, 18.0));
    let mut old = vec![add(&mut drawing, CurveKind::Line { start: corner[0], end: corner[1] })];
    old.push(add(&mut drawing, CurveKind::Line { start: corner[1], end: corner[2] }));
    old.push(add(&mut drawing, CurveKind::Arc { centre, start: corner[2], end: corner[3] }));
    let notch = [[20.0, 28.0], [17.0, 24.0], [13.0, 24.0], [10.0, 28.0], [0.0, 28.0]];
    let on: Vec<u32> =
        notch.iter().enumerate().map(|(i, &[x, y])| if i == 0 { corner[3] } else { drawing.point(at(x, y)) }).collect();
    for i in 0..4 {
        old.push(add(&mut drawing, CurveKind::Line { start: on[i], end: on[i + 1] }));
    }
    old.push(add(&mut drawing, CurveKind::Line { start: on[4], end: corner[0] }));
    picture.plates(&within(&drawing, &old)?, [0.0, 1.0])?;
    for distance in [3.0, 6.0, -11.0] {
        let new = offset_with(&mut drawing, &old, OUTSIDE, distance, Corners::Sharp)?;
        picture.rods(&drawing, &new)?;
    }
    let step = lines(&mut drawing, &[[45.0, 0.0], [60.0, 0.0], [60.0, 4.0], [80.0, 4.0]], false);
    let run = outline_around(&mut drawing, &step, OUTSIDE, [0.8; 2], Corners::Sharp, Ends::Flat)?;
    picture.plates(&within(&drawing, &run)?, [0.0, 1.0])?;
    for distance in [4.0, 10.0, 17.0] {
        let new = offset_with(&mut drawing, &step, at(50.0, 20.0), distance, Corners::Sharp)?;
        picture.rods(&drawing, &new)?;
    }
    picture.show(show, "sketch_offset", "where a side vanishes beside an arc, in an open run or opposite another")
}

/// A corner of 60 degrees, one of 120 and an inner one.
const KITE: [[f64; 2]; 5] = [[0.0, 0.0], [30.0, 0.0], [36.0, 22.0], [18.0, 12.0], [0.0, 24.0]];

fn corners(show: &mut Show) -> Result<()> {
    let all =
        [("round corners", Corners::Round), ("sharp corners", Corners::Sharp), ("corners that are cut", Corners::Cut)];
    for (variant, corners) in all {
        let mut picture = Picture::default();
        let mut drawing = Drawing::default();
        let old = lines(&mut drawing, &KITE, true);
        picture.plates(&within(&drawing, &old)?, [0.0, 1.0])?;
        for distance in [3.0, 6.0, -3.0] {
            let new = offset_with(&mut drawing, &old, OUTSIDE, distance, corners)?;
            picture.rods(&drawing, &new)?;
        }
        picture.show(show, "sketch_offset", variant)?;
    }

    let mut picture = Picture::default();
    let mut drawing = Drawing::default();
    let old = lines(&mut drawing, &KITE, true);
    picture.rods(&drawing, &old)?;
    let sides = offset_both(&mut drawing, &old, OUTSIDE, [5.0, 2.5], Corners::Round)?;
    picture.plates(&within(&drawing, &sides.concat())?, [0.0, 0.8])?;
    let wave = spline(&mut drawing, &[[50.0, 0.0], [60.0, 14.0], [74.0, 8.0], [84.0, 24.0]], false);
    picture.rods(&drawing, &[wave])?;
    for new in offset_both(&mut drawing, &[wave], at(50.0, 20.0), [4.0, 2.0], Corners::Round)? {
        picture.rods(&drawing, &new)?;
    }
    picture.show(show, "sketch_offset", "to both sides at once")?;

    let mut picture = Picture::default();
    for (i, ends) in [Ends::Flat, Ends::Round, Ends::Square].into_iter().enumerate() {
        let mut drawing = Drawing::default();
        let x = 34.0 * i as f64;
        let wave = [[x, 0.0], [x + 4.0, 14.0], [x + 16.0, 12.0], [x + 18.0, 30.0]];
        let old = spline(&mut drawing, &wave, false);
        let new = outline_around(&mut drawing, &[old], OUTSIDE, [3.5; 2], Corners::Round, ends)?;
        picture.plates(&within(&drawing, &new)?, [0.0, 1.0])?;
        picture.rods(&drawing, &[old])?;
    }
    picture.show(show, "sketch_offset", "slot around a curve with flat, round and square ends")
}

fn grown(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    let all = [(4.0, Corners::Sharp), (4.0, Corners::Round), (4.0, Corners::Cut), (-3.2, Corners::Round)];
    for (i, (distance, corners)) in all.into_iter().enumerate() {
        let mut drawing = Drawing::default();
        let (x, y) = (64.0 * (i % 2) as f64, -48.0 * (i / 2) as f64);
        let outline = [[0.0, 0.0], [50.0, 0.0], [50.0, 14.0], [36.0, 14.0], [36.0, 30.0], [0.0, 30.0]];
        let mut old = lines(&mut drawing, &outline.map(|[a, b]| [a + x, b + y]), true);
        old.push(circle(&mut drawing, at(x + 9.0, y + 9.0), 5.0));
        old.push(circle(&mut drawing, at(x + 26.0, y + 20.0), 3.0));
        old.push(ellipse(&mut drawing, at(x + 36.0, y + 6.5), at(7.0, 0.0), 3.5));
        let areas = within(&drawing, &old)?;
        let (thick, thin) = ([0.0, 1.6], [0.0, 0.8]);
        picture.plates(&areas, if distance > 0.0 { thick } else { thin })?;
        picture.plates(&offset_areas(&areas, distance, corners)?, if distance > 0.0 { thin } else { thick })?;
    }
    picture.show(show, "area_offset", "sharp, round and bevelled corners; areas that split or vanish; holes")
}

/// The L with a round hole and an ellipse, and a bean.
fn with_middles(drawing: &mut Drawing) -> Result<Vec<Area>> {
    let mut found = Vec::new();
    let mut old =
        lines(drawing, &[[0.0, 0.0], [60.0, 0.0], [60.0, 22.0], [30.0, 22.0], [30.0, 46.0], [0.0, 46.0]], true);
    old.push(circle(drawing, at(14.0, 13.0), 5.0));
    old.push(ellipse(drawing, at(42.0, 11.0), at(9.0, 0.0), 4.0));
    found.extend(within(drawing, &old)?);
    let bean = [[80.0, 0.0], [106.0, 4.0], [98.0, 20.0], [110.0, 40.0], [76.0, 44.0], [84.0, 24.0]];
    let bean = spline(drawing, &bean, true);
    found.extend(within(drawing, &[bean])?);
    Ok(found)
}

/// Its lines as curves of a drawing.
fn middle(drawing: &mut Drawing, area: &Area) -> Result<Vec<u32>> {
    let axis = medial_axis(area)?;
    let line = |edge: sketch::AxisEdge| {
        let (start, end) = (drawing.point(edge.curve.start_point()), drawing.point(edge.curve.end_point()));
        add(drawing, CurveKind::Exact { curve: edge.curve, start, end })
    };
    Ok(axis.edges.into_iter().map(line).collect())
}

const HOUSE: [[f64; 2]; 10] = [
    [0.0, 0.0],
    [24.0, 0.0],
    [24.0, 14.0],
    [52.0, 14.0],
    [52.0, 0.0],
    [70.0, 0.0],
    [76.0, 34.0],
    [40.0, 34.0],
    [40.0, 46.0],
    [0.0, 46.0],
];

fn middles(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    let mut drawing = Drawing::default();
    for area in with_middles(&mut drawing)? {
        picture.plate(&area, [0.0, 1.0])?;
        let mut alone = Drawing::default();
        let new = middle(&mut alone, &area)?;
        picture.rods(&alone, &new)?;
    }
    picture.show(show, "medial_axis", "middle line of areas with holes, arcs and splines")
}

fn roofs(show: &mut Show) -> Result<()> {
    let mut picture = Picture::default();
    // To the left the middle line of a house, then its roof, and one around a yard.
    let mut drawing = Drawing::default();
    let old = lines(&mut drawing, &HOUSE, true);
    for area in within(&drawing, &old)? {
        picture.plate(&area, [0.0, 1.0])?;
        let mut alone = Drawing::default();
        let new = middle(&mut alone, &area)?;
        picture.rods(&alone, &new)?;
    }
    let mut drawing = Drawing::default();
    let old = lines(&mut drawing, &HOUSE.map(|[x, y]| [x + 88.0, y + 30.0]), true);
    let mut yard = lines(&mut drawing, &[[0.0, 60.0], [70.0, 60.0], [70.0, 106.0], [0.0, 106.0]], true);
    yard.extend(lines(&mut drawing, &[[20.0, 76.0], [48.0, 73.0], [45.0, 92.0]], true));
    for area in within(&drawing, &[old, yard].concat())? {
        let faces = roof(&area)?.solid(40_f64.to_radians())?;
        picture.bodies.push(sew(&mut picture.shapes, &faces)?);
    }
    picture.show(
        show,
        "medial_axis",
        "all places equally far from two sides (medial axis), straight roof over an outline",
    )
}
