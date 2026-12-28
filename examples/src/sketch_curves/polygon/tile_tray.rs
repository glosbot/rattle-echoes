// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A tray of tiles: hexagons, squares and triangles, each drawn on the side of its neighbour, in a many-sided tray.

use crate::draw::{self, level, raise, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec3,
    curve::Segment,
    join,
    sketch::{
        Border, Drawing, areas,
        shapes::{Size, polygon, polygon_on_side},
    },
    solid::{Extrude, extrude},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "tile_tray",
    name: "Tile puzzle",
    about: "A puzzle of hexagons, squares and triangles that fill a flower without a gap. The first hexagon is drawn \
            from one of its sides, and every other tile from a side that it shares with a neighbour, so all sides are \
            equally long and fit.",
    look_at: "The orange wires above the tray are the sketch of all tiles. Three tiles are lifted out, one of each \
              kind. Change the length of the sides and the sides of the tray.",
    variants: &["by one side", "around or inside a circle, any number of sides"],
    settings: &[
        Setting::length("side", "Length of every side", 18.0, 14.0, 22.0),
        Setting::count("tray", "Sides of the tray", 12, 6, 14),
        Setting::length("lift", "Height of the lifted tiles", 22.0, 0.0, 35.0),
        Setting::length("gap", "Play between the tiles", 0.8, 0.4, 1.6),
    ],
    build,
};

/// Height of a tile, of the rim of the tray above its floor, and the thickness of floor and rim.
const TILE: f64 = 6.0;
const RIM: f64 = 4.0;
const FLOOR: f64 = 3.0;

/// The drawings of the tiles by kind: the first hexagon, the other hexagons, squares and triangles.
type Tiles = [Vec<Drawing>; 4];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (a, tray) = (values.number("side")?, values.count("tray")?);
    let (lift, gap) = (values.number("lift")?, values.number("gap")?);
    let root = 3f64.sqrt();

    stage.step("First tile", format!("A hexagon from one side of {a} mm: it lies to the left of that side."));
    let first = on_side(Vec3::new(-a / 2.0, -a * root / 2.0, 0.0), Vec3::new(a / 2.0, -a * root / 2.0, 0.0), 6)?;
    let ring = corners(&first)?;
    let mut tiles: Tiles = [vec![first], Vec::new(), Vec::new(), Vec::new()];

    stage.step("Squares and triangles", "A square on each side of the hexagon, and a triangle in each corner between.");
    let mut squares = Vec::new();
    for k in 0..6 {
        let square = on_side(ring[(k + 1) % 6], ring[k], 4)?;
        squares.push(corners(&square)?);
        tiles[2].push(square);
    }
    let mut triangles = Vec::new();
    for k in 0..6 {
        // A square runs from its given side to the two outer corners.
        let (corner, next) = (ring[(k + 1) % 6], (k + 1) % 6);
        let triangle = on_side(corner, squares[k][3], 3)?;
        triangles.push([squares[k][3], squares[next][2]]);
        tiles[3].push(triangle);
    }

    stage.step("Outer tiles", "A hexagon on each square and a square on each triangle: the flower is closed.");
    for k in 0..6 {
        let hexagon = on_side(squares[k][3], squares[k][2], 6)?;
        let middle = corners(&hexagon)?.into_iter().fold(Vec3::ZERO, |sum, p| sum + p) / 6.0;
        let far = a * (root + 1.0);
        stage.proof(format!("Middle of outer hexagon {} from the middle", k + 1), middle.length(), "mm", far);
        tiles[1].push(hexagon);
        tiles[2].push(on_side(triangles[k][1], triangles[k][0], 4)?);
    }
    let kinds = [(6.0, &tiles[1][0]), (4.0, &tiles[2][0]), (3.0, &tiles[3][0])];
    for (count, drawing) in kinds {
        let size = areas(drawing)?.first().map(|area| area.size).ok_or_else(|| Error::broken("no tile"))?;
        let expected = count * a * a / 4.0 / (PI / count).tan();
        stage.proof(format!("Area of a tile with {count} sides"), size, "mm²", expected);
    }

    stage.step(
        "Tray",
        format!(
            "A floor and a rim: two polygons of {tray} sides, the inner one around the circle that holds the flower."
        ),
    );
    // The farthest corner of the flower, and a little room.
    let reach = (a * (root + 1.0 + root / 2.0)).hypot(a / 2.0) + 1.5;
    let turn = -FRAC_PI_2;
    let mut inside = Drawing::default();
    polygon(&mut inside, Vec3::ZERO, tray, Size::Around(reach), turn)?;
    let mut rim = inside.clone();
    polygon(&mut rim, Vec3::ZERO, tray, Size::Around(reach + FLOOR), turn)?;
    let outline = areas(&rim)?.into_iter().max_by_key(|x| x.borders.len()).ok_or_else(|| Error::broken("no rim"))?;
    let walls = raise(&mut stage.shapes, &level(0.0), &outline.borders, RIM)?;
    let mut floor = Drawing::default();
    polygon(&mut floor, Vec3::ZERO, tray, Size::Around(reach + FLOOR), turn)?;
    let floor = areas(&floor)?.into_iter().flat_map(|x| x.borders).collect::<Vec<Border>>();
    let floor = raise(&mut stage.shapes, &level(-FLOOR), &floor, FLOOR)?;
    let body = join(&stage.shapes, &[&floor, &walls])?;
    stage.show("Tray", Look::Grey, body)?;

    stage.step(
        "Tiles",
        format!("Every tile is its polygon drawn in by {gap} mm, with slanted sides. Three are lifted."),
    );
    // One tile of each kind at the back is lifted out.
    let lifted = [usize::MAX, 3, 9, 3];
    let names =
        [("Middle hexagon", Look::Red), ("Hexagon", Look::Wood), ("Square", Look::Blue), ("Triangle", Look::Yellow)];
    for (kind, ((name, look), drawings)) in names.into_iter().zip(&tiles).enumerate() {
        for (number, drawing) in drawings.iter().enumerate() {
            let up = if lifted[kind] == number { lift } else { 0.0 };
            let body = tile(stage, drawing, gap, up)?;
            stage.show(format!("{name} {}", number + 1), look, body)?;
        }
    }

    stage.step("The sketch", "The polygons of all tiles, above the tray.");
    let above = Vec3::Z * (1.35 * reach + 22.0);
    let mut seen: Vec<Segment> = Vec::new();
    for drawing in tiles.iter().flatten() {
        for number in 0..drawing.curves.len() as u32 {
            let line = drawing.segment(number)?;
            let (from, to) = (line.start_point() + above, line.end_point() + above);
            // A side that two tiles share is shown once.
            let same = |s: &Segment| ((s.start_point() + s.end_point()) - (from + to)).length() < 0.01;
            if !seen.iter().any(same) {
                seen.push(draw::line(from, to)?);
            }
        }
    }
    let seen = wires(&mut stage.shapes, &seen, 1.1)?;
    stage.mark("Lines of the sketch", seen)
}

/// A drawing of one polygon from the two ends of a side.
fn on_side(start: Vec3, end: Vec3, count: u32) -> Result<Drawing> {
    let mut drawing = Drawing::default();
    polygon_on_side(&mut drawing, start, end, count)?;
    Ok(drawing)
}

/// The corners of the polygon of a drawing in their order; the first two are those of the given side.
fn corners(drawing: &Drawing) -> Result<Vec<Vec3>> {
    (0..drawing.curves.len() as u32).map(|n| Ok(drawing.segment(n)?.start_point())).collect()
}

/// The tile inside a drawn polygon: smaller all round by half the play.
fn tile(stage: &mut Stage, drawing: &Drawing, gap: f64, up: f64) -> Result<Body> {
    let points = corners(drawing)?;
    let count = points.len() as f64;
    let middle = points.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / count;
    let apothem = (points[1] - points[0]).length() / 2.0 / (PI / count).tan();
    let smaller = (apothem - gap / 2.0) / apothem;
    let inset: Vec<Vec3> = points.iter().map(|p| middle + (*p - middle) * smaller).collect();
    let outline = [draw::polygon(&inset)?];
    let step = Extrude { place: level(up), borders: &outline, start: 0.0, end: TILE, taper: [0.0, -0.1], solid: true };
    extrude(&mut stage.shapes, &step)
}
