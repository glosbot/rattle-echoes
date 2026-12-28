// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set of heart shaped dishes: one heart drawn once, copied smaller and longer.

use super::{copied, raised, sized};
use crate::draw::{at, level, raise, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    measure,
    sketch::{
        Drawing,
        shapes::{arc, line},
    },
};

pub(super) const EXAMPLE: Example = Example {
    key: "heart_dishes",
    name: "Set of heart dishes",
    about: "Three or four dishes for sweets, all from one drawing of a heart. Each smaller dish is a scaled copy of \
            the one before, and the wall of a dish is the gap to a copy a little smaller. The set can also be drawn \
            longer.",
    look_at: "Compare the dishes: the same heart in other sizes. Stretch the set and the round lobes turn into \
              ellipses.",
    variants: &["copy", "scale"],
    settings: &[
        Setting::factor("shrink", "Size of a dish beside the one before", 0.75, 0.65, 0.85),
        Setting::factor("stretch", "Stretch along the length", 1.0, 0.8, 1.3),
        Setting::count("dishes", "Dishes", 3, 2, 4),
        Setting::length("deep", "Depth of the largest dish", 8.0, 5.0, 12.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (shrink, stretch) = (values.number("shrink")?, values.number("stretch")?);
    let (dishes, deep) = (values.count("dishes")?, values.number("deep")?);

    stage.step("Heart", "A heart of 40 x 36 mm: two round lobes and two straight sides to the point below.");
    let mut drawing = Drawing::default();
    let heart = heart(&mut drawing)?;
    let flat = raised(&mut stage.shapes, &drawing, &heart, None, [0.0, 2.0])?;
    let area = measure(&stage.shapes, &flat)?.volume / 2.0;
    stage.before("Heart as drawn", flat)?;

    stage.step("Copies", "Each dish is a copy of the heart, made smaller from dish to dish and stretched as chosen.");
    let looks = [Look::Red, Look::Copper, Look::Yellow, Look::White];
    let mut size = 1.0;
    let mut left = 0.0;
    let mut small = Vec::new();
    for number in 0..dishes {
        let factors = [size, size * stretch];
        // Side by side: each begins 4 mm beyond the one before.
        let middle = at(left + 20.0 * size, 0.0);
        left += 40.0 * size + 4.0;
        let outer = copied(&mut drawing, &heart, &sized(Vec3::ZERO, middle, factors))?;
        let inner = sized(Vec3::ZERO, middle, [factors[0] * 0.86, factors[1] * 0.86]);
        let inner = copied(&mut drawing, &heart, &inner)?;
        let floor = raised(&mut stage.shapes, &drawing, &outer, None, [0.0, 2.0])?;
        let grown = measure(&stage.shapes, &floor)?.volume / 2.0;
        let name = format!("Dish {}", number + 1);
        stage.proof(format!("Floor of dish {}", number + 1), grown, "mm²", area * factors[0] * factors[1]);
        stage.show(format!("{name} floor"), looks[number as usize], floor)?;
        let wall = [outer, inner].concat();
        let wall = raised(&mut stage.shapes, &drawing, &wall, None, [2.0, 2.0 + deep * size])?;
        stage.show(format!("{name} wall"), looks[number as usize], wall)?;
        if number > 0 {
            let around_one = sized(Vec3::ZERO, Vec3::ZERO, factors);
            small.extend(copied(&mut drawing, &heart, &around_one)?);
        }
        size *= shrink;
    }

    stage.step(
        "Card",
        "The card behind shows the drawing in orange and each smaller copy in black, all around one middle.",
    );
    let place = Frame { origin: Vec3::new(left / 2.0 - 2.0, 44.0, 28.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let paper = rounded_rectangle(at(-28.0, -26.0), at(28.0, 26.0), 5.0)?;
    let paper = raise(&mut stage.shapes, &place, &[paper], -1.5)?;
    stage.show("Card", Look::White, paper)?;
    let stand = Matrix { x: place.x, y: place.y, z: place.z, origin: place.origin + place.z * 0.5 };
    let moved = |curves: &[u32]| -> Result<Vec<Segment>> {
        let one =
            |&curve: &u32| drawing.segment(curve)?.moved(&stand).ok_or_else(|| Error::broken("a card without a plane"));
        curves.iter().map(one).collect()
    };
    let red = moved(&heart)?;
    let black = moved(&small)?;
    let red = wires(&mut stage.shapes, &red, 0.8)?;
    stage.mark("Drawing on the card", red)?;
    let black = wires(&mut stage.shapes, &black, 0.8)?;
    stage.show("Smaller copies", Look::Black, black)?;

    stage.step("Board", "All dishes stand on a wooden board.");
    let half = 22.0 * stretch + 4.0;
    let board = rounded_rectangle(at(-6.0, -half), at(left + 2.0, half), 6.0)?;
    let board = raise(&mut stage.shapes, &level(-3.0), &[board], 3.0)?;
    stage.show("Board", Look::Wood, board)
}

/// A heart around its middle, the point downwards.
fn heart(d: &mut Drawing) -> Result<Vec<u32>> {
    let (tip, dent): (Vec3, Vec3) = (at(0.0, -18.0), at(0.0, 10.0));
    let mut curves = vec![line(d, tip, at(17.0, 0.0))?];
    curves.push(arc(d, at(17.0, 0.0), at(13.0, 17.0), dent)?);
    curves.push(arc(d, dent, at(-13.0, 17.0), at(-17.0, 0.0))?);
    curves.push(line(d, at(-17.0, 0.0), tip)?);
    Ok(curves)
}
