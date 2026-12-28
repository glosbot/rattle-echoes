// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A lounge chair in one wave: four spline faces that meet in sharp folds, thickened in one step.

use crate::draw::{block, border, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Matrix, Result, Vec3,
    curve::Spline,
    cut, measure, moved,
    solid::{Extrude, extrude},
    surface::{patches::whole, thicken},
};

pub(super) const EXAMPLE: Example = Example {
    key: "wave_lounger",
    name: "Lounge chair in one wave",
    about: "A garden lounger whose lying surface is one bent board: head rest, back, knee hump and foot lip. It is drawn \
            as a thin surface, four curves pushed sideways, with a sharp fold where one curve meets the next. One step \
            gives it a wall. A thin strip cut from the side floats in front.",
    look_at: "The strip shows the wall from the side, and the orange line on it is the thin surface. Choose to which \
              side the wall grows: the line runs below it, above it or in its middle.",
    variants: &["one side, both sides", "closed or open sheets of several free faces with sharp folds"],
    settings: &[
        Setting::length("knee", "Height of the knee hump", 22.0, 10.0, 26.0),
        Setting::length("wall", "Thickness of the board", 4.5, 2.0, 6.0),
        Setting::choice("side", "Where the wall grows", &["upwards", "downwards", "half to each side"]),
        Setting::length("width", "Width of the chair", 66.0, 50.0, 100.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (knee, wall, width) = (values.number("knee")?, values.number("wall")?, values.number("width")?);
    // The side view: x along the chair, y up. Head rest, back and seat, knee hump, foot lip.
    let at = |x: f64, y: f64| Vec3::new(x, y, 0.0);
    let arches = [
        [at(0.0, 70.0), at(4.0, 84.0), at(16.0, 88.0), at(26.0, 76.0)],
        [at(26.0, 76.0), at(30.0, 52.0), at(48.0, 16.0), at(90.0, 30.0)],
        [at(90.0, 30.0), at(104.0, 32.0 + knee), at(130.0, 34.0 + knee), at(154.0, 34.0)],
        [at(154.0, 34.0), at(166.0, 36.0), at(178.0, 34.0), at(188.0, 24.0)],
    ];
    let spline = |points: [Vec3; 4]| {
        let knots = [vec![0.0; 4], vec![1.0; 4]].concat();
        whole(Spline { degree: 3, knots, points: points.to_vec(), weights: Vec::new() })
    };
    let half = width / 2.0;

    stage.step("Thin board", format!("Four curves end to end, pushed sideways by {width} mm, as a surface."));
    let upright = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let outline = [border(arches.map(spline))];
    let step = Extrude { place: upright, borders: &outline, start: -half, end: half, taper: [0.0; 2], solid: false };
    let sheet = extrude(&mut stage.shapes, &step)?;
    stage.before("Thin board", sheet.clone())?;

    let side = values.choice("side")?;
    stage.step("Thicken", format!("A wall of {wall} mm, {side}. At each fold the two walls go on until they meet."));
    // The front of this surface looks down, as the outline runs from left to right. The wall reaches from `low` to
    // `high`, measured from the surface upwards.
    let (board, low, high) = match side {
        "upwards" => (thicken(&mut stage.shapes, &sheet, -wall, false)?, 0.0, wall),
        "downwards" => (thicken(&mut stage.shapes, &sheet, wall, false)?, -wall, 0.0),
        _ => (thicken(&mut stage.shapes, &sheet, wall / 2.0, true)?, -wall / 2.0, wall / 2.0),
    };
    let section = gauss(low, high, 4, |s| parallel_length(&arches, s));
    stage.note("Length of the side view", parallel_length(&arches, 0.0), "mm");
    let volume = measure(&stage.shapes, &board)?.volume;
    stage.proof("Volume of the board, and layer by layer from the curves", volume, "mm³", width * section);
    stage.show("Board", Look::Blue, board.clone())?;

    stage.step("Strip", "A strip of 8 mm is cut from the same board and set in front: the wall seen from the side.");
    let rest = block(&mut stage.shapes, Vec3::new(-20.0, 8.0 - half, -20.0), Vec3::new(220.0, half + 20.0, 140.0))?;
    let strip = cut(&stage.shapes, &board, &[&rest])?;
    let aside = -36.0;
    let forward = Matrix { origin: Vec3::Y * aside, ..Matrix::IDENTITY };
    let strip = moved(&mut stage.shapes, &strip, &forward)?;
    stage.show("Strip cut from the board", Look::Yellow, strip)?;
    let front = |p: Vec3| Vec3::new(p.x, aside - half - 0.1, p.y);
    let line: Vec<_> = arches.map(|points| spline(points.map(front))).to_vec();
    let line = wires(&mut stage.shapes, &line, 1.0)?;
    stage.mark("The thin surface, seen on the strip", line)?;

    stage.step(
        "Frame and roll",
        "Two wooden runners, posts and three cross bars under the board, and a roll for the neck.",
    );
    let mut wood = Vec::new();
    let mut bars = Vec::new();
    // A cross bar touches the lower side of the board: its middle lies 3 mm below the lower skin.
    for (arch, t) in [(1, 0.16), (1, 0.74), (2, 0.82)] {
        let (place, _) = beside(&arches[arch], t, low - 3.0);
        bars.push(rod(
            &mut stage.shapes,
            Vec3::new(place.x, 4.0 - half, place.y),
            Vec3::new(place.x, half - 4.0, place.y),
            3.0,
        )?);
        for y in [8.0 - half, half - 8.0] {
            wood.push(rod(&mut stage.shapes, Vec3::new(place.x, y, 5.0), Vec3::new(place.x, y, place.y - 3.0), 2.5)?);
        }
    }
    for y in [8.0 - half, half - 8.0] {
        wood.push(block(&mut stage.shapes, Vec3::new(8.0, y - 3.5, 0.0), Vec3::new(178.0, y + 3.5, 5.0))?);
    }
    stage.show("Runners and posts", Look::Wood, together(&wood)?)?;
    stage.show("Cross bars", Look::Steel, together(&bars)?)?;
    let (neck, _) = beside(&arches[0], 0.55, high + 7.0);
    let roll =
        rod(&mut stage.shapes, Vec3::new(neck.x, 5.0 - half, neck.y), Vec3::new(neck.x, half - 5.0, neck.y), 7.0)?;
    stage.show("Neck roll", Look::White, roll)
}

type Arch = [Vec3; 4];

/// Place, first and second derivative of a curve. Beyond its ends a surface goes on as a parabola with the same
/// direction and bend (`SplineSurface::longer`).
fn way(p: &Arch, t: f64) -> [Vec3; 3] {
    let end = t.clamp(0.0, 1.0);
    let (u, h) = (1.0 - end, t - end);
    let place =
        p[0] * (u * u * u) + p[1] * (3.0 * u * u * end) + p[2] * (3.0 * u * end * end) + p[3] * (end * end * end);
    let [a, b, c] = [p[1] - p[0], p[2] - p[1], p[3] - p[2]];
    let speed = (a * (u * u) + b * (2.0 * u * end) + c * (end * end)) * 3.0;
    let bend = ((b - a) * u + (c - b) * end) * 6.0;
    [place + speed * h + bend * (h * h / 2.0), speed + bend * h, bend]
}

/// The place at the distance `s` to the left of the curve, which is above it, and the direction to the left there.
fn beside(p: &Arch, t: f64, s: f64) -> (Vec3, Vec3) {
    let [place, speed, _] = way(p, t);
    let normal = Vec3::new(-speed.y, speed.x, 0.0) / speed.length();
    (place + normal * s, normal)
}

/// Where the parallel curves at the distance `s` of two arches that follow each other cross, by Newton's method: the
/// parameter on the first one and on the second one.
fn meet(one: &Arch, two: &Arch, s: f64) -> (f64, f64) {
    let (mut a, mut b) = (1.0, 0.0);
    for _ in 0..40 {
        let gap = beside(one, a, s).0 - beside(two, b, s).0;
        let run = |p: &Arch, t: f64| {
            let [_, speed, bend] = way(p, t);
            speed * (1.0 - s * speed.cross(bend).z / speed.length().powi(3))
        };
        let (da, db) = (run(one, a), run(two, b));
        let across = da.cross(db).z;
        a -= gap.cross(db).z / across;
        b -= gap.cross(da).z / across;
    }
    (a, b)
}

/// The length of the parallel curve at the distance `s` to the left of all four arches, cut and lengthened where they
/// meet. The two free ends are square.
fn parallel_length(arches: &[Arch; 4], s: f64) -> f64 {
    let (mut from, mut length) = (0.0, 0.0);
    for (i, arch) in arches.iter().enumerate() {
        let (to, next) = match arches.get(i + 1) {
            Some(after) => meet(arch, after, s),
            None => (1.0, 0.0),
        };
        length += gauss(from, to, 100, |t| {
            let [_, speed, bend] = way(arch, t);
            speed.length() - s * speed.cross(bend).z / speed.dot(speed)
        });
        from = next;
    }
    length
}

/// The sum under a function, from small steps with the rule of Gauss: a second way beside the kernel.
fn gauss(from: f64, to: f64, parts: u32, value: impl Fn(f64) -> f64) -> f64 {
    let step = (to - from) / f64::from(parts);
    let node = (0.6f64).sqrt() / 2.0;
    (0..parts)
        .map(|i| {
            let m = from + (f64::from(i) + 0.5) * step;
            (5.0 * value(m - node * step) + 8.0 * value(m) + 5.0 * value(m + node * step)) * step / 18.0
        })
        .sum()
}
