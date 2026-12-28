// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Keys in rows and columns, with room left for two larger ones: a pocket calculator.

use super::signs::{DIGITS, EQUAL, SIGNS, sign};
use crate::draw::{at, block, level, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Shapes, Vec3, cut,
    edge::{Radius, Rounding, fillet},
    moved,
    pattern::{Operation, Row, Step, copies, repeated, repeated_faces, rows, without},
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "calculator",
    name: "Pocket calculator",
    about: "The keys of a calculator stand in columns and rows. One key is drawn, at the top left; the pattern places \
            the others. Where the long key and the tall one need the room of two, single copies are left out. The \
            same list of places repeats the well around the key, which is a step in the case and not a body.",
    look_at: "The keys float above their wells; bring the distance to 0 to press them in. Add rows and columns: the \
              wells, the keys and the case follow, and the two large keys stay in their corner.",
    variants: &["two directions", "single copies left out", "of features and of faces instead of bodies"],
    settings: &[
        Setting::count("columns", "Columns", 4, 4, 6),
        Setting::count("rows", "Rows", 5, 5, 7),
        Setting::length("pitch", "From key to key", 18.0, 16.0, 22.0),
        Setting::length("lift", "Height of the keys above the case", 7.0, 0.0, 30.0),
        Setting::switch("large", "Large keys", true),
    ],
    build,
};

/// Width and depth of a key, and the gap around it in its well.
const KEY: Vec3 = Vec3::new(13.0, 11.0, 0.0);
const GAP: f64 = 0.5;
/// The rows are this much closer than the columns.
const CLOSER: f64 = 2.0;
/// Thickness of the case, depth of a well, and the edge around the keys.
const CASE: f64 = 11.0;
const WELL: f64 = 4.0;
const EDGE: f64 = 8.0;
/// Room for the display and the solar cells above the keys.
const HEAD: f64 = 43.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (columns, lines) = (values.count("columns")?, values.count("rows")?);
    let pitch = Vec3::new(values.number("pitch")?, values.number("pitch")? - CLOSER, 0.0);
    let (last, bottom) = (f64::from(columns - 1), f64::from(lines - 1));
    // The middle of the first key lies in the origin; the others go to the right and down.
    let low = at(-KEY.x / 2.0 - EDGE, -bottom * pitch.y - KEY.y / 2.0 - EDGE);
    let high = at(last * pitch.x + KEY.x / 2.0 + EDGE, KEY.y / 2.0 + HEAD);

    stage.step("Case", "A flat box with round corners and a soft upper edge, and a recess for the display.");
    let case = raise(&mut stage.shapes, &level(-CASE), &[rounded_rectangle(low, high, 9.0)?], CASE)?;
    let case = soft(&mut stage.shapes, &case, 0.0, 2.0)?;
    let screen = (at(low.x + 8.0, high.y - 35.0), at(high.x - 8.0, high.y - 18.0));
    let recess = raise(&mut stage.shapes, &level(-1.5), &[rounded_rectangle(screen.0, screen.1, 2.0)?], 3.0)?;
    let case = cut(&stage.shapes, &case, &[&recess])?;
    stage.before("Case without wells", case.clone())?;

    stage.step("Places of the keys", "Two rows, one to the right and one down, with one place for each pair of them.");
    let across = Row { direction: Vec3::X, count: columns, spacing: pitch.x, symmetric: false };
    let down = Row { direction: Vec3::Y, count: lines, spacing: -pitch.y, symmetric: false };
    let all = rows(&across, Some(&down))?;
    // The second row is walked first, so a column is counted from top to bottom before the next one comes.
    let number = |column: u32, line: u32| (column * lines + line) as usize;
    let large = values.is_on("large")?;
    let gone =
        [number(0, lines - 1), number(1, lines - 1), number(columns - 1, lines - 1), number(columns - 1, lines - 2)];
    let places = if large { without(&all, &gone)? } else { all.clone() };
    stage.proof(
        "Keys of the pattern",
        places.len() as f64,
        "",
        f64::from(columns * lines) - if large { 4.0 } else { 0.0 },
    );

    stage.step(
        "Wells",
        format!("The first well is cut, then the cut is done again at the {} other places.", places.len() - 1),
    );
    let well = slab(&mut stage.shapes, Vec3::ZERO, KEY + at(2.0 * GAP, 2.0 * GAP), -WELL, 1.0)?;
    stage.tool("Cutting body of the first well", well.clone())?;
    let one = cut(&stage.shapes, &case, &[&well])?;
    let mut case = repeated(&mut stage.shapes, &one, &[Step { tool: &well, operation: Operation::Cut }], &places)?;

    stage.step("Solar cells", "The first window is known only by its faces: they are chosen, and copied in a row.");
    let first = at(high.x - 50.0, high.y - 14.0);
    let window = block(&mut stage.shapes, first - Vec3::Z * 0.8, first + Vec3::new(9.0, 8.0, 1.0))?;
    let cells = Row::over(Vec3::X, 4, 33.0, false)?;
    case = copied_by_faces(&mut stage.shapes, &case, &window, &rows(&cells, None)?)?;

    // The two large keys take the room of the four small ones that were left out.
    let wide = (at(0.5 * pitch.x, -bottom * pitch.y), KEY + at(pitch.x, 0.0));
    let tall = (at(last * pitch.x, (0.5 - bottom) * pitch.y), KEY + at(0.0, pitch.y));
    if large {
        stage.step("Wells of the large keys", "One is as wide as two keys, the other one as high as two.");
        for (middle, size) in [wide, tall] {
            let well = slab(&mut stage.shapes, middle, size + at(2.0 * GAP, 2.0 * GAP), -WELL, 1.0)?;
            case = cut(&stage.shapes, &case, &[&well])?;
        }
    }
    stage.show("Case", Look::Black, case)?;
    let glass = raise(
        &mut stage.shapes,
        &level(-1.4),
        &[rounded_rectangle(screen.0 + at(0.1, 0.1), screen.1 - at(0.1, 0.1), 1.9)?],
        1.0,
    )?;
    stage.show("Display", Look::Green, glass)?;

    stage.step("Keys", "One key with a soft edge, copied to the same places. The digits have a lighter colour.");
    let lift = values.number("lift")?;
    let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
    let key = key(&mut stage.shapes, Vec3::ZERO, KEY)?;
    let key = moved(&mut stage.shapes, &key, &up)?;
    stage.show("First key", Look::Blue, key.clone())?;
    let (mut digits, mut others) = (Vec::new(), Vec::new());
    for (place, copy) in places.iter().zip(copies(&mut stage.shapes, &key, &places)?).skip(1) {
        let is_digit = place.origin.x < 2.5 * pitch.x && place.origin.y < -(bottom - 3.5) * pitch.y;
        if is_digit { digits.push(copy) } else { others.push(copy) }
    }
    stage.show("Keys of the digits", Look::White, together(&digits)?)?;
    stage.show("Keys of the functions", Look::Grey, together(&others)?)?;
    if large {
        for (name, look, (middle, size)) in [("Long key", Look::White, wide), ("Tall key", Look::Red, tall)] {
            let body = self::key(&mut stage.shapes, middle, size)?;
            let body = moved(&mut stage.shapes, &body, &up)?;
            stage.show(name, look, body)?;
        }
    }

    stage.step("Digits and signs", "Bars as on the display: what each key does, and a number on the glass.");
    let on = |place: usize| all[place].origin + Vec3::Z * (lift + 2.0);
    let mut bars = Vec::new();
    for (key, digit) in (0..).zip(&DIGITS[1..]) {
        let (column, line) = (key % 3, lines - 2 - key / 3);
        bars.extend(sign(&mut stage.shapes, digit, on(number(column, line)), 5.0)?);
    }
    let shown = [(0, 0), (1, 0), (2, 0), (3, 0), (columns - 1, 1), (columns - 1, 2), (2, lines - 1)];
    for ((column, line), bar) in shown.into_iter().zip(SIGNS) {
        bars.extend(sign(&mut stage.shapes, bar, on(number(column, line)), 5.0)?);
    }
    let zero = if large { wide.0 } else { at(0.0, -bottom * pitch.y) };
    let equal = if large { tall.0 } else { all[all.len() - 1].origin };
    for (middle, bar) in [(zero, DIGITS[0]), (equal, EQUAL)] {
        bars.extend(sign(&mut stage.shapes, bar, middle + Vec3::Z * (lift + 2.0), 5.0)?);
    }
    for (place, digit) in [2, 7, 1, 8, 2, 8].into_iter().enumerate() {
        let on = Vec3::new(screen.1.x - 6.0 - 7.5 * (5.0 - place as f64), (screen.0.y + screen.1.y) / 2.0, -0.4);
        bars.extend(sign(&mut stage.shapes, DIGITS[digit], on, 9.0)?);
    }
    stage.show("Digits and signs", Look::Black, together(&bars)?)
}

/// A plate with slightly round corners from one height to another.
fn slab(shapes: &mut Shapes, middle: Vec3, size: Vec3, from: f64, to: f64) -> Result<Body> {
    let outline = rounded_rectangle(middle - size * 0.5, middle + size * 0.5, 2.0)?;
    raise(shapes, &level(from), &[outline], to - from)
}

/// A key that stands 2 mm above the case when it is in its well.
fn key(shapes: &mut Shapes, middle: Vec3, size: Vec3) -> Result<Body> {
    let body = slab(shapes, middle, size, GAP - WELL, 2.0)?;
    soft(shapes, &body, 2.0, 0.8)
}

/// Rounds all edges that lie at this height.
fn soft(shapes: &mut Shapes, body: &Body, height: f64, radius: f64) -> Result<Body> {
    let topology = topology(shapes, body)?;
    let level = |p: Vec3| (p.z - height).abs() < 1e-9;
    let edges = (0..).zip(&topology.edges).filter(|(_, e)| level(e.curve.start_point()) && level(e.curve.end_point()));
    let edges = edges.map(|(number, _)| number).collect();
    fillet(shapes, body, &topology, &[Rounding { edges, radius: Radius::Constant(radius), smooth: false }], true)
}

/// Cuts once, finds the new faces and copies them: nobody has to know how they were made.
fn copied_by_faces(shapes: &mut Shapes, body: &Body, tool: &Body, places: &[Matrix]) -> Result<Body> {
    let one = cut(shapes, body, &[tool])?;
    let parts = topology(shapes, &one)?;
    let is_new = |face: &echoes_kernel::Face| !body.mesh.surfaces.contains(&face.surface);
    let new: Vec<u32> = (0..).zip(&parts.faces).filter(|(_, face)| is_new(face)).map(|(number, _)| number).collect();
    repeated_faces(shapes, &one, &parts, &new, places)
}
