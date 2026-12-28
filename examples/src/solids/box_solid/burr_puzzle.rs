// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wooden puzzle of six bars that lock each other. Every notch is a box.

use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, cut, intersect, measure, moved, solid::cuboid};

pub(super) const EXAMPLE: Example = Example {
    key: "burr_puzzle",
    name: "Six-piece wooden puzzle",
    about: "Six square bars that lock each other in the shape of a star. Every bar is a box, and every notch is made with \
            one more box. Only the smooth yellow bar can move at first; the others come out one after the other in one \
            fixed order.",
    look_at: "Take the pieces out one by one with the first setting and look at their notches. At 0 the puzzle is closed \
              and has no gaps inside.",
    variants: &["along any axes"],
    settings: &[
        Setting::count("out", "Pieces taken out", 3, 0, 5),
        Setting::length("unit", "Half the thickness of a bar", 10.0, 6.0, 14.0),
        Setting::factor("length", "Length of a bar, in thicknesses", 4.0, 3.0, 6.0),
        Setting::length("play", "Play between the pieces", 0.0, 0.0, 1.0),
    ],
    build,
};

/// A box by two opposite corners, counted in half thicknesses of a bar from the middle of the puzzle.
type Notch = ([f64; 3], [f64; 3]);

/// One bar: its name and look, along which axis it lies (0 is x), on which side of the middle, its notches, and the way on
/// which it leaves the puzzle when all bars before it are gone.
type Bar = (&'static str, Look, usize, f64, &'static [Notch], Vec3);

/// In the order in which they come out.
const BARS: [Bar; 6] = [
    ("Key", Look::Yellow, 0, 1.0, &[], Vec3::X),
    ("Second", Look::Red, 2, -1.0, &[([-1., -1., -2.], [0., 1., 2.]), ([-2., 0., -1.], [-1., 1., 1.])], Vec3::Y),
    (
        "Third",
        Look::Wood,
        1,
        -1.0,
        &[([-1., -1., -1.], [1., 2., 0.]), ([0., -1., -2.], [1., 1., -1.]), ([0., -2., -1.], [1., -1., 0.])],
        Vec3::Z,
    ),
    ("Fourth", Look::Blue, 1, 1.0, &[([-1., -2., 0.], [1., 2., 1.]), ([0., 0., 1.], [1., 1., 2.])], MINUS_X),
    (
        "Fifth",
        Look::Green,
        0,
        -1.0,
        &[
            ([-2., -1., -1.], [-1., 0., 1.]),
            ([0., -1., 0.], [2., 0., 1.]),
            ([-1., -2., -1.], [0., -1., 0.]),
            ([1., -1., -1.], [2., 0., 0.]),
        ],
        MINUS_Y,
    ),
    (
        "Last",
        Look::White,
        2,
        1.0,
        &[([0., 0., -1.], [2., 1., 1.]), ([0., -1., -1.], [1., 0., 0.]), ([0., -1., 1.], [1., 0., 2.])],
        Vec3::ZERO,
    ),
];
const MINUS_X: Vec3 = Vec3::new(-1.0, 0.0, 0.0);
const MINUS_Y: Vec3 = Vec3::new(0.0, -1.0, 0.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (unit, out) = (values.number("unit")?, values.count("out")?);
    let (half, play) = (values.number("length")?, values.number("play")?);
    let mut closed = Vec::new();
    let (mut raw, mut notches) = (Vec::new(), Vec::new());

    stage.step("Bars", format!("Six boxes of {0} x {0} x {1} mm, two along each axis.", 2.0 * unit, 2.0 * half * unit));
    for (_, _, axis, side, _, _) in &BARS {
        // Beside the middle the pair lies along the next axis: the bars along x lie side by side along y.
        let (mut middle, mut size) = ([0.0; 3], [2.0 * unit - play; 3]);
        middle[(axis + 1) % 3] = side * unit;
        size[*axis] = 2.0 * half * unit;
        raw.push(cuboid(&mut stage.shapes, &straight(middle), point(size))?);
    }

    stage.step(
        "Notches",
        "Two to four boxes are taken out of every bar but the key, which stays whole to lock the others.",
    );
    for (bar, whole) in BARS.iter().zip(&raw) {
        let mut tools = Vec::new();
        for notch in bar.4 {
            tools.push(taken(&mut stage.shapes, notch, unit, play)?);
        }
        closed.push(cut(&stage.shapes, whole, &tools.iter().collect::<Vec<_>>())?);
        notches.push(tools);
    }

    stage.step("Together", "Closed, the notches of each bar are filled by the other bars.");
    let (mut wood, mut shared) = (0.0, 0.0);
    for (number, one) in closed.iter().enumerate() {
        wood += measure(&stage.shapes, one)?.volume;
        for other in &closed[number + 1..] {
            let both = intersect(&stage.shapes, one, other)?;
            shared += if both.mesh.triangles.is_empty() { 0.0 } else { measure(&stage.shapes, &both)?.volume };
        }
    }
    stage.proof("Room that two pieces both want", shared, "mm³", 0.0);
    if play == 0.0 {
        // The six bars, without what they would share in the middle: 24 small cubes twice and 8 three times.
        let star = (6.0 * 4.0 * 2.0 * half - 24.0 - 2.0 * 8.0) * unit.powi(3);
        stage.proof("Wood, as much as the closed star holds", wood, "mm³", star);
    }

    stage.step("Taken apart", format!("{out} of the pieces have left, each on the straight way that was free for it."));
    for (number, ((name, look, _, _, _, way), one)) in BARS.iter().zip(&closed).enumerate() {
        let gone = (number as u32) < out;
        let far = if gone { (2.0 * half + 2.5) * unit } else { 0.0 };
        let place = Matrix { origin: *way * far, ..Matrix::IDENTITY };
        let seen = moved(&mut stage.shapes, one, &place)?;
        stage.show(format!("{name} piece"), *look, seen)?;
        let before = moved(&mut stage.shapes, &raw[number], &place)?;
        stage.before(format!("{name} piece without notches"), before)?;
        for (count, tool) in notches[number].iter().enumerate() {
            let tool = moved(&mut stage.shapes, tool, &place)?;
            stage.tool(format!("{name} piece, box {}", count + 1), tool)?;
        }
    }
    Ok(())
}

/// The box that makes a notch, larger by half the play on every side.
fn taken(shapes: &mut Shapes, (low, high): &Notch, unit: f64, play: f64) -> Result<Body> {
    let (low, high) = (point(*low) * unit, point(*high) * unit);
    let middle = (low + high) * 0.5;
    cuboid(shapes, &straight([middle.x, middle.y, middle.z]), high - low + Vec3::new(play, play, play))
}

fn point([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The axes of space, with their origin here: the place of a box that stands straight.
fn straight(middle: [f64; 3]) -> Frame {
    Frame { origin: point(middle), ..Frame::WORLD }
}
