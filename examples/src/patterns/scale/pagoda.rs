// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A pagoda whose storeys are scaled copies of the lowest one, all about one point high above it.

use crate::draw::{at, block, dots, level, line, polygon, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, cut, join, measure, moved, scale,
    solid::{End, Extrude, cone, extrude},
};

pub(super) const EXAMPLE: Example = Example {
    key: "pagoda",
    name: "Pagoda",
    about: "A tower whose storeys grow smaller towards the top. The lowest storey is drawn. Every other one is that \
            storey scaled about one point high above the tower, the tip of the spire. Scaling about this point puts \
            each storey exactly on the one below, without moving it.",
    look_at: "The four lines run from the corners of the lowest roof to the tip, the point that stays: every roof corner \
              lies on them. Change the factor and the point moves up or down.",
    variants: &["evenly, smaller, or up to 1.25 times as large"],
    settings: &[
        Setting::factor("factor", "Size of a storey beside the one below", 0.75, 0.65, 0.85),
        Setting::count("storeys", "Storeys", 5, 3, 7),
        Setting::switch("lines", "Lines to the point that stays", true),
    ],
    build,
};

/// Height of one storey as drawn, and where its roof begins.
const HIGH: f64 = 40.0;
const WALLS: f64 = 28.0;
/// Half the width of the walls, of the roof at its edge, at its break and at its top.
const WIDE: [f64; 4] = [27.0, 48.0, 36.0, 24.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (factor, storeys) = (values.number("factor")?, values.count("storeys")?);
    // The storey above has its floor at the height of this roof when the fixed point lies here.
    let tip = Vec3::Z * (HIGH / (1.0 - factor));

    stage.step("Walls", "A square room with a door on each side and a red post at each corner.");
    let (walls, doors, posts) = room(&mut stage.shapes)?;
    stage.step("Roof", "A flat lower slope and a steep upper one, with a golden hook at each corner.");
    let (roof, hooks) = roof(&mut stage.shapes)?;
    let drawn = [
        ("walls", Look::White, walls),
        ("doors", Look::Black, doors),
        ("posts", Look::Red, posts),
        ("roof", Look::Green, roof),
        ("hooks", Look::Yellow, hooks),
    ];
    stage.before("Lowest roof", drawn[3].2.clone())?;

    stage.step(
        "Storeys",
        format!("Storey {storeys} is the lowest one scaled by {factor} to the power {}, about one point.", storeys - 1),
    );
    let places: Vec<_> = (0..storeys).map(|k| scale(tip, factor.powi(k as i32))).collect::<Result<_>>()?;
    let whole = measure(&stage.shapes, &drawn[3].2)?;
    let mut last = whole;
    for (name, look, part) in &drawn {
        let mut all = Vec::new();
        for (k, place) in places.iter().enumerate() {
            let copy = moved(&mut stage.shapes, part, place)?;
            if *name == "roof" && k > 0 {
                let size = factor.powi(k as i32);
                last = measure(&stage.shapes, &copy)?;
                stage.proof(format!("Volume of roof {}", k + 1), last.volume, "mm³", whole.volume * size.powi(3));
                stage.proof(format!("Half width of roof {}", k + 1), last.high.x, "mm", WIDE[1] * size);
            }
            all.push(copy);
        }
        stage.show(format!("Storeys: {name}"), *look, together(&all)?)?;
    }
    let top = tip.z * (1.0 - factor.powi(storeys as i32));
    stage.proof("Top of the highest roof", last.high.z, "mm", top);

    stage.step("Spire", "A cone on the top roof whose point is the point that stays.");
    let spire = cone(
        &mut stage.shapes,
        End { centre: Vec3::Z * top, radius: WIDE[3] * 0.35 * factor.powi(storeys as i32 - 1) },
        End { centre: tip, radius: 0.0 },
    )?;
    stage.show("Spire", Look::Yellow, spire)?;
    let ground = block(&mut stage.shapes, Vec3::new(-58.0, -58.0, -8.0), Vec3::new(58.0, 58.0, 0.0))?;
    stage.show("Stone floor", Look::Grey, ground)?;

    if values.is_on("lines")? {
        stage.step("Lines", "From the corners of the lowest roof to the point that stays.");
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let mut lines = Vec::new();
        for (x, y) in corners {
            lines.push(line(Vec3::new(x * WIDE[1], y * WIDE[1], WALLS), tip)?);
        }
        let lines = wires(&mut stage.shapes, &lines, 0.8)?;
        stage.mark("Lines to the point", lines)?;
        let point = dots(&mut stage.shapes, &[tip], 6.0)?;
        stage.mark("Point that stays", point)?;
    }
    Ok(())
}

fn room(shapes: &mut Shapes) -> Result<(Body, Body, Body)> {
    let half = WIDE[0];
    let mut walls = block(shapes, Vec3::new(-half, -half, 0.0), Vec3::new(half, half, WALLS))?;
    // One recess on every side, and a door leaf at its back.
    let mut leaves = Vec::new();
    for (low, high, inner) in [
        ([-9.0, -half - 1.0], [9.0, -half + 3.0], [[-9.0, -half + 2.0], [9.0, -half + 3.0]]),
        ([-9.0, half - 3.0], [9.0, half + 1.0], [[-9.0, half - 3.0], [9.0, half - 2.0]]),
        ([-half - 1.0, -9.0], [-half + 3.0, 9.0], [[-half + 2.0, -9.0], [-half + 3.0, 9.0]]),
        ([half - 3.0, -9.0], [half + 1.0, 9.0], [[half - 3.0, -9.0], [half - 2.0, 9.0]]),
    ] {
        let recess = block(shapes, Vec3::new(low[0], low[1], -1.0), Vec3::new(high[0], high[1], 20.0))?;
        walls = cut(shapes, &walls, &[&recess])?;
        let leaf = block(shapes, Vec3::new(inner[0][0], inner[0][1], 0.0), Vec3::new(inner[1][0], inner[1][1], 20.0))?;
        leaves.push(leaf);
    }
    let mut posts = Vec::new();
    for (x, y) in [(-half, -half), (half, -half), (half, half), (-half, half)] {
        posts.push(rod(shapes, Vec3::new(x, y, 0.0), Vec3::new(x, y, WALLS), 3.5)?);
    }
    let posts = together(&posts)?;
    let walls = cut(shapes, &walls, &[&posts])?;
    Ok((walls, together(&leaves)?, posts))
}

fn roof(shapes: &mut Shapes) -> Result<(Body, Body)> {
    // A square pushed up with its sides leaning inwards.
    let slope = |shapes: &mut Shapes, from: f64, to: f64, wide: f64, narrow: f64| -> Result<Body> {
        let outline = [polygon(&[at(-wide, -wide), at(wide, -wide), at(wide, wide), at(-wide, wide)])?];
        let lean = -((wide - narrow) / (to - from)).atan();
        let step = Extrude {
            place: level(from),
            borders: &outline,
            start: 0.0,
            end: to - from,
            taper: [0.0, lean],
            solid: true,
        };
        extrude(shapes, &step)
    };
    let edge = slope(shapes, WALLS, WALLS + 1.5, WIDE[1], WIDE[1])?;
    let low = slope(shapes, WALLS + 1.5, WALLS + 6.0, WIDE[1], WIDE[2])?;
    let high = slope(shapes, WALLS + 6.0, HIGH, WIDE[2], WIDE[3])?;
    let roof = join(shapes, &[&edge, &low, &high])?;
    let mut hooks = Vec::new();
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let from = Vec3::new(x * (WIDE[1] - 1.0), y * (WIDE[1] - 1.0), WALLS + 0.5);
        let to = from + Vec3::new(x * 6.0, y * 6.0, 8.0);
        hooks.push(cone(shapes, End { centre: from, radius: 2.4 }, End { centre: to, radius: 0.4 })?);
    }
    let hooks = together(&hooks)?;
    let hooks = cut(shapes, &hooks, &[&roof])?;
    Ok((roof, hooks))
}
