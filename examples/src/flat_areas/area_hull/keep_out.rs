// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Where the foot of a robot may stand on a table full of fixtures: every fixture grown by the shape of the foot.

use crate::draw::{at, circle, level, polygon, raise, rectangle, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Error, Result, Vec3, area, sketch::Border};

pub(super) const EXAMPLE: Example = Example {
    key: "keep_out",
    name: "Where a robot foot can stand",
    about: "A work table with a vise, two posts, an angle bracket and a ring. The centre of the foot may not come closer to \
            any of them than the foot reaches: each fixture plus the outline of the foot is its keep-out area. What the \
            table has left is the area in which the foot can be set down.",
    look_at: "The red areas are the fixtures grown by the foot; the green area is free. Switch the foot between round and \
              square, make it larger, and watch the narrow gaps close and the hole of the ring fill.",
    variants: &["Minkowski sum of two areas", "convex hull of areas"],
    settings: &[
        Setting::length("foot", "Width of the foot", 30.0, 16.0, 56.0),
        Setting::switch("round", "Round foot", false),
        Setting::length("gap", "Gap between the two posts", 50.0, 20.0, 80.0),
    ],
    build,
};

/// The table: its width and depth.
const WIDE: f64 = 320.0;
const DEEP: f64 = 220.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (width, round, gap) = (values.number("foot")?, values.is_on("round")?, values.number("gap")?);

    stage.step("Table", "The plate on which the fixtures stand.");
    let table = rounded_rectangle(at(0.0, 0.0), at(WIDE, DEEP), 12.0)?;
    let body = raise(&mut stage.shapes, &level(-10.0), std::slice::from_ref(&table), 10.0)?;
    stage.show("Table", Look::Steel, body)?;

    stage.step("Fixtures", "A vise, two round posts, an L bracket and a ring with a free middle.");
    let posts = [Vec3::new(160.0, 40.0, 0.0), Vec3::new(160.0 + gap + 24.0, 40.0, 0.0)];
    let bracket = [(40.0, 130.0), (110.0, 130.0), (110.0, 150.0), (60.0, 150.0), (60.0, 190.0), (40.0, 190.0)];
    let ring = Vec3::new(245.0, 145.0, 0.0);
    let fixtures: Vec<(&str, Vec<Border>, f64)> = vec![
        ("Vise", vec![rectangle(at(45.0, 45.0), at(105.0, 80.0))?], 30.0),
        ("Left post", vec![circle(posts[0], 12.0)], 45.0),
        ("Right post", vec![circle(posts[1], 12.0)], 45.0),
        ("Bracket", vec![polygon(&bracket.map(|(x, y)| at(x, y)))?], 25.0),
        ("Ring", vec![circle(ring, 44.0), round_hole(ring, 28.0)], 18.0),
    ];
    for (name, borders, height) in &fixtures {
        let body = raise(&mut stage.shapes, &level(0.0), borders, *height)?;
        stage.show(*name, Look::Blue, body)?;
    }

    stage.step("Foot", "The outline of the foot, a square with round corners or a disc, centred on itself.");
    let half = width / 2.0;
    let foot = if round {
        circle(Vec3::ZERO, half)
    } else {
        // Its corners are round: the hull of four small discs.
        let corner = half - 3.0;
        let discs: Vec<_> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .flat_map(|&(x, y)| circle(Vec3::new(x * corner, y * corner, 0.0), 3.0))
            .collect();
        area::hull(&discs, &[])?
    };
    // Between the bracket and the ring, where even the widest foot touches nothing
    let shown = polygon_at(&foot, Vec3::new(155.0, 150.0, 0.0))?;
    let body = raise(&mut stage.shapes, &level(0.0), &[shown], 12.0)?;
    stage.show("Foot", Look::Black, body)?;

    stage.step("Keep-out areas", "All fixtures together plus the foot.");
    let all: Vec<Border> = fixtures.iter().flat_map(|f| f.1.clone()).collect();
    let grown = area::minkowski(&all, std::slice::from_ref(&foot))?;
    stage.note("Separate keep-out areas", grown.len() as f64, "");
    let closed: Vec<Border> = grown.iter().flat_map(|a| a.borders.clone()).collect();
    for (i, keep) in grown.iter().enumerate() {
        let body = raise(&mut stage.shapes, &level(0.0), &keep.borders, 1.0)?;
        stage.show(format!("Keep-out area {}", i + 1), Look::Red, body)?;
    }

    stage.step("Free area", "The table less the margin of half the foot at its edge, less the keep-out areas.");
    let inner = rectangle(at(half, half), at(WIDE - half, DEEP - half))?;
    let free = area::cut(&[inner], &closed)?;
    let size: f64 = free.iter().map(|a| a.size).sum();
    stage.note("Free area for the centre of the foot", size, "mm²");
    for (i, part) in free.iter().enumerate() {
        let body = raise(&mut stage.shapes, &level(0.0), &part.borders, 0.4)?;
        stage.show(format!("Free area {}", i + 1), Look::Green, body)?;
    }
    if free.is_empty() {
        return Err(Error::broken("there is no room for the foot"));
    }
    Ok(())
}

/// The border moved to a place, to show it on the table.
fn polygon_at(border: &Border, to: Vec3) -> Result<Border> {
    let matrix = echoes_kernel::Matrix { origin: to, ..echoes_kernel::Matrix::IDENTITY };
    border
        .iter()
        .map(|(n, s)| Ok((*n, s.moved(&matrix).ok_or_else(|| Error::argument("a piece cannot be moved"))?)))
        .collect()
}
