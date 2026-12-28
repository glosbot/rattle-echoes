// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set of spanners on a rail: one is drawn, the others are scaled copies about the middle of its ring.

use crate::draw::{at, block, circle, polygon, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, measure, moved, scale};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "spanners",
    name: "Set of spanners",
    about: "Spanners of growing sizes, each with its own nut, hang on a wooden rail. One spanner with its nut is drawn. \
            Every other one is that pair scaled about the middle of the ring, then moved to its peg. Widths, lengths and \
            thickness all change by the same factor.",
    look_at: "The ring of each spanner stays on the line of the pegs, because it is the point that stays. Change the \
              factor from one to the next, or the size of the first one, which may be up to 1.25 times as large as drawn.",
    variants: &["evenly, smaller, or up to 1.25 times as large"],
    settings: &[
        Setting::factor("first", "Size of the first spanner, as drawn is 1", 1.2, 0.8, 1.25),
        Setting::factor("factor", "Size of a spanner beside the one to its left", 0.85, 0.7, 0.9),
        Setting::count("spanners", "Spanners", 5, 3, 7),
    ],
    build,
};

/// Thickness of the drawn spanner, and the width between the jaws.
const THICK: f64 = 8.0;
const WIDTH: f64 = 22.0;
/// How far below the ring the middle of the jaws lies.
const LONG: f64 = 130.0;
/// Half of the widest part.
const HALF: f64 = 20.0;
/// The jaws are tilted by this against the shank.
const TILT: f64 = -0.26;
/// The colours in the grooves, one after the other.
const CODE: [Look; 7] = [Look::Red, Look::Yellow, Look::Green, Look::Blue, Look::Copper, Look::White, Look::Black];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (first, factor) = (values.number("first")?, values.number("factor")?);
    let count = values.count("spanners")?;

    stage.step(
        "The drawn spanner",
        format!(
            "A ring, a shank with a groove and jaws {WIDTH} mm apart that hold a nut on two flats, {THICK} mm thick."
        ),
    );
    let spanner = spanner(&mut stage.shapes)?;
    let nut = nut(&mut stage.shapes)?;
    let strip = strip(&mut stage.shapes)?;
    stage.before("Spanner as drawn", spanner.clone())?;

    stage.step(
        "Sizes",
        format!("The first one is scaled by {first}, every further one by {factor} of the one before, about the ring."),
    );
    let sizes: Vec<f64> = (0..count).map(|k| first * factor.powi(k as i32)).collect();
    let whole = measure(&stage.shapes, &spanner)?;
    let mut places = Vec::new();
    let mut x = 0.0;
    for (k, size) in sizes.iter().enumerate() {
        if k > 0 {
            x += HALF * (sizes[k - 1] + size) + 6.0;
        }
        places.push(x);
    }
    let (mut spanners, mut strips, mut nuts, mut pegs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, (size, x)) in sizes.iter().zip(&places).enumerate() {
        // Scaled about the middle of the ring, which lies in the origin, and then moved along the rail.
        let place = scale(Vec3::ZERO, *size)?.then(&Matrix { origin: Vec3::X * *x, ..Matrix::IDENTITY });
        let one = moved(&mut stage.shapes, &spanner, &place)?;
        let measured = measure(&stage.shapes, &one)?;
        stage.proof(format!("Volume of spanner {}", k + 1), measured.volume, "mm³", whole.volume * size.powi(3));
        stage.proof(format!("Its centre below the ring, {}", k + 1), measured.centre.z, "mm", whole.centre.z * size);
        spanners.push(one);
        nuts.push(moved(&mut stage.shapes, &nut, &place)?);
        strips.push(moved(&mut stage.shapes, &strip, &place)?);
        // The peg is as thick as the hole of its spanner allows.
        pegs.push(rod(
            &mut stage.shapes,
            Vec3::new(*x, 16.0, 0.0),
            Vec3::new(*x, -0.6 * THICK * size - 3.0, 0.0),
            7.0 * size,
        )?);
    }
    stage.show("Spanners", Look::Aluminium, together(&spanners)?)?;
    for (k, (strip, look)) in strips.into_iter().zip(CODE).enumerate() {
        stage.show(format!("Colour of size {}", k + 1), look, strip)?;
    }
    stage.show("Nuts", Look::Brass, together(&nuts)?)?;

    stage.step("Rail", "A board behind the spanners, with a peg through each ring.");
    let end = places.last().copied().unwrap_or_default() + HALF * sizes.last().copied().unwrap_or(1.0);
    let rail =
        block(&mut stage.shapes, Vec3::new(-HALF * first - 14.0, 12.0, -24.0), Vec3::new(end + 14.0, 26.0, 28.0))?;
    stage.show("Rail", Look::Wood, rail)?;
    stage.show("Pegs", Look::Black, together(&pegs)?)
}

/// Upright, facing the front: x of an outline is x, and its y is the height. The plate reaches from the back forwards.
fn upright(thick: f64) -> Frame {
    Frame { origin: Vec3::Y * (thick / 2.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

/// The corners of a hexagon `across` the flats, turned by `turn` radians.
fn hexagon(middle: Vec3, across: f64, turn: f64) -> Vec<Vec3> {
    let radius = across / 3f64.sqrt();
    let corner = |k: u32| turn + f64::from(k) * TAU / 6.0;
    (0..6).map(|k| middle + at(corner(k).cos(), corner(k).sin()) * radius).collect()
}

fn spanner(shapes: &mut Shapes) -> Result<Body> {
    let jaws = at(0.0, -LONG);
    let ring = raise(shapes, &upright(THICK), &[circle(Vec3::ZERO, 18.0)], THICK)?;
    let head = raise(shapes, &upright(THICK), &[circle(jaws, HALF)], THICK)?;
    let shank = polygon(&[at(-6.0, -LONG + 10.0), at(6.0, -LONG + 10.0), at(9.0, -10.0), at(-9.0, -10.0)])?;
    let shank = raise(shapes, &upright(THICK - 1.0), &[shank], THICK - 1.0)?;
    let whole = join(shapes, &[&ring, &shank, &head])?;
    // The opening between the jaws runs down and to the side, and ends in a point that takes a corner of the nut.
    let (along, side) = directions();
    let back = jaws - along * (WIDTH / 2.0 / 3f64.sqrt());
    let slot = [
        back + side,
        jaws - along * (WIDTH / 3f64.sqrt() + 0.1),
        back - side,
        back - side + along * 40.0,
        back + side + along * 40.0,
    ];
    let slot = raise(shapes, &upright(20.0), &[polygon(&slot)?], 20.0)?;
    let hole = raise(shapes, &upright(20.0), &[polygon(&hexagon(Vec3::ZERO, WIDTH * 0.8, 0.0))?], 20.0)?;
    let groove = groove(shapes, 0.0)?;
    cut(shapes, &whole, &[&slot, &hole, &groove])
}

/// Along the jaws, and half the width to the side of it.
fn directions() -> (Vec3, Vec3) {
    let along = at(TILT.sin(), -TILT.cos());
    (along, at(TILT.cos(), TILT.sin()) * (WIDTH / 2.0))
}

/// A flat bar with round ends in the front of the shank, narrower by `less` on every side.
fn groove(shapes: &mut Shapes, less: f64) -> Result<Body> {
    let outline = rounded_rectangle(at(-3.0 + less, -105.0 + less), at(3.0 - less, -25.0 - less), 2.9 - less)?;
    let place = Frame { origin: -Vec3::Y * (THICK / 2.0 - 2.0), ..upright(0.0) };
    raise(shapes, &place, &[outline], 3.0)
}

/// The coloured strip that lies in the groove.
fn strip(shapes: &mut Shapes) -> Result<Body> {
    let inner = groove(shapes, 0.1)?;
    let front = block(shapes, Vec3::new(-9.0, -THICK / 2.0 - 5.0, -120.0), Vec3::new(9.0, -THICK / 2.0 + 0.8, 0.0))?;
    cut(shapes, &inner, &[&front])
}

/// The nut in the jaws: two of its flats lie on them, and it is thicker than the spanner.
fn nut(shapes: &mut Shapes) -> Result<Body> {
    let (along, _) = directions();
    let middle = at(0.0, -LONG);
    let outline = polygon(&hexagon(middle, WIDTH - 0.3, along.y.atan2(along.x)))?;
    let hex = raise(shapes, &upright(12.0), &[outline], 12.0)?;
    let bore = raise(shapes, &upright(30.0), &[circle(middle, 6.5)], 30.0)?;
    cut(shapes, &hex, &[&bore])
}
