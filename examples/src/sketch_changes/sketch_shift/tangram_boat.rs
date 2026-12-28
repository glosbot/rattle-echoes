// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The seven pieces of a square puzzle, turned and shifted into a sailing boat.

use super::{carried, copied, raised};
use crate::draw::{at, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, measure,
    sketch::{Drawing, shapes::outline, solver::Entity},
};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "tangram_boat",
    name: "Puzzle boat",
    about: "The seven pieces of an old square puzzle make a sailing boat. Each piece is drawn once inside the \
            square. A copy of it is then turned and shifted to its place in the boat, without any change of its size.",
    look_at: "The square on the left stays as it was drawn. Find each colour again in the boat: same shape, other \
              place, other turn. Lean the boat over to turn all seven at once.",
    variants: &["copy", "turn and shift"],
    settings: &[
        Setting::angle("lean", "Lean of the boat", 0.0, -15.0, 15.0),
        Setting::length("gap", "Room beside the mast", 1.5, 1.0, 4.0),
        Setting::length("thick", "Thickness of the pieces", 4.0, 2.0, 6.0),
    ],
    build,
};

/// The side of the puzzle square.
const SIDE: f64 = 40.0;
/// Where the square lies.
const TRAY: Vec3 = Vec3 { x: -92.0, y: 0.0, z: 0.0 };

/// A piece: name, colour, its corners in the square, and where the same corners go in the boat.
type Piece = (&'static str, Look, &'static [(f64, f64)], &'static [(f64, f64)]);

/// Places in the boat are counted in units of 14.14 mm: the hull is five wide and one high, the sails two.
const PIECES: [Piece; 7] = [
    ("Main sail", Look::Red, &[(0.0, 0.0), (40.0, 0.0), (20.0, 20.0)], &[(2.0, 0.0), (0.0, 2.0), (0.0, 0.0)]),
    ("Fore sail", Look::Yellow, &[(0.0, 0.0), (20.0, 20.0), (0.0, 40.0)], &[(-2.0, 0.0), (0.0, 0.0), (0.0, 2.0)]),
    ("Hull middle", Look::Blue, &[(40.0, 40.0), (20.0, 40.0), (40.0, 20.0)], &[(3.0, 0.0), (4.0, 1.0), (2.0, 1.0)]),
    ("Hull filler", Look::Green, &[(40.0, 0.0), (40.0, 20.0), (30.0, 10.0)], &[(3.0, 0.0), (2.0, 1.0), (2.0, 0.0)]),
    (
        "Hull square",
        Look::White,
        &[(20.0, 20.0), (30.0, 10.0), (40.0, 20.0), (30.0, 30.0)],
        &[(1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0)],
    ),
    ("Bow", Look::Copper, &[(20.0, 20.0), (30.0, 30.0), (10.0, 30.0)], &[(1.0, 1.0), (0.0, 1.0), (1.0, 0.0)]),
    (
        "Stern",
        Look::Wood,
        &[(0.0, 40.0), (10.0, 30.0), (30.0, 30.0), (20.0, 40.0)],
        &[(3.0, 0.0), (4.0, 0.0), (5.0, 1.0), (4.0, 1.0)],
    ),
];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, gap, thick) = (values.angle("lean")?, values.number("gap")?, values.number("thick")?);
    let unit = SIDE / 2.0 * FRAC_1_SQRT_2;

    stage.step("Square", "Seven pieces drawn inside a square of 40 mm: five triangles, a square and a slanted piece.");
    let mut drawing = Drawing::default();
    let mut drawn = Vec::new();
    for (_, _, corners, _) in PIECES {
        let places: Vec<Vec3> = corners.iter().map(|&(x, y)| at(x, y)).collect();
        drawn.push(outline(&mut drawing, &places, true)?);
    }
    let board = rounded_rectangle(TRAY + at(-4.0, -4.0), TRAY + at(SIDE + 4.0, SIDE + 4.0), 3.0)?;
    let tray = raise(&mut stage.shapes, &level(-2.0), &[board], 2.0)?;
    stage.show("Tray under the square", Look::Grey, tray)?;

    stage.step("Copies in the square", "A copy of every piece is shifted to the tray. It keeps its shape there.");
    for ((name, look, _, _), curves) in PIECES.iter().zip(&drawn) {
        let stays = copied(&mut drawing, curves, &carried(Vec3::ZERO, TRAY, 0.0))?;
        let body = raised(&mut stage.shapes, &drawing, &stays, None, [0.0, thick])?;
        stage.show(format!("{name} in the square"), *look, body)?;
    }

    stage.step("Into the boat", "Every piece is turned and shifted to its place in the boat; then all lean together.");
    let pivot = at(0.0, unit);
    let lean_it = |p: Vec3| {
        let turn = carried(pivot, pivot, lean);
        turn.point(p)
    };
    let mut total = 0.0;
    let mut reached = 0.0;
    let mut planned = 0.0;
    for (number, ((name, look, corners, targets), curves)) in PIECES.iter().zip(&drawn).enumerate() {
        let goal = |&(x, y): &(f64, f64)| match number {
            0 => at(x * unit + gap, (y + 1.0) * unit + 1.0),
            1 => at(x * unit - gap, (y + 1.0) * unit + 1.0),
            _ => at((x - 2.5) * unit, y * unit),
        };
        let goals: Vec<Vec3> = targets.iter().map(|place| lean_it(goal(place))).collect();
        let [from, next] = [0, 1].map(|i| at(corners[i].0, corners[i].1));
        let angle = |way: Vec3| way.y.atan2(way.x);
        let turn = (angle(goals[1] - goals[0]) - angle(next - from)).rem_euclid(TAU);
        let what: Vec<Entity> = curves.iter().map(|&curve| Entity::Curve(curve as usize)).collect();
        drawing.shift(&what, &carried(from, goals[0], turn))?;
        for (&curve, goal) in curves.iter().zip(&goals) {
            reached += drawing.segment(curve)?.start_point().length();
            planned += goal.length();
        }
        let body = raised(&mut stage.shapes, &drawing, curves, None, [0.0, thick])?;
        total += measure(&stage.shapes, &body)?.volume;
        stage.show(*name, *look, body)?;
    }
    stage.proof("Corners from the middle, all added up", reached, "mm", planned);
    stage.proof("Area of the seven pieces in the boat", total / thick, "mm²", SIDE * SIDE);

    stage.step("Mast and sea", "A thin mast stands between the sails, and the hull rests on a strip of sea.");
    let foot = lean_it(at(0.0, unit));
    let tip = lean_it(at(0.0, unit + 32.0));
    let lift = Vec3::new(0.0, 0.0, thick / 2.0);
    let mast = rod(&mut stage.shapes, foot + lift, tip + lift, 0.9)?;
    stage.show("Mast", Look::Steel, mast)?;
    let sea = rounded_rectangle(at(-44.0, -14.0), at(44.0, 6.0), 8.0)?;
    let sea = raise(&mut stage.shapes, &level(-3.0), &[sea], 3.0)?;
    stage.show("Sea", Look::Blue, sea)
}
