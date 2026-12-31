// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A landscape from a formula for its height, put into the design and worked on like any other body.

use crate::draw::{at, block, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, measure, surface::sew};

pub(super) const EXAMPLE: Example = Example {
    key: "mountain",
    name: "Mountain lake for the desk",
    about: "A small landscape on a wooden board. A few lines of code work out how high the ground is at every point of a \
            grid and make a body of the triangles between them. The design takes that body in as it is, and the usual \
            steps go on with it: a lake is cut by the ground, and a hole for a flag is drilled into the top.",
    look_at: "Turn it: the landscape is one closed body, also from below. With more points it gets finer. Raise the water \
              and the shore follows the ground.",
    variants: &["a body made by a program, put into the design"],
    settings: &[
        Setting::count("points", "Points along one side", 32, 12, 48),
        Setting::length("height", "Height of the mountains", 46.0, 25.0, 60.0),
        Setting::length("water", "Height of the water", 11.0, 9.0, 16.0),
        Setting::angle("turn", "Direction of the ridge", 25.0, 0.0, 90.0),
    ],
    build,
};

/// The side of the square, and how thick the ground is where it is lowest.
const SIDE: f64 = 100.0;
const GROUND: f64 = 4.0;
/// No corner of the grid lies nearer to the water level: it would leave slivers of faces at the shore.
const SHORE: f64 = 0.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, water) = (values.count("points")?, values.number("water")?);
    let land = Land { high: values.number("height")?, turn: values.angle("turn")?, count, water };

    stage.step(
        "Ground from the program",
        format!("{} heights from a formula, and {} triangles between them.", (count + 1).pow(2), 2 * count * count),
    );
    let ground = land.body(&mut stage.shapes)?;
    let volume = measure(&stage.shapes, &ground)?.volume;
    // The body is a heap of upright prisms below the triangles: each one has the mean of its three heights.
    stage.proof("Volume of the ground", volume, "mm³", land.volume());

    stage.step("Lake", "A flat plate of water, cut by the ground. What is left has the shore as its border.");
    // It ends where the ground does: a rim further inside would pass between the corners of the grid and leave slivers.
    let plate = block(&mut stage.shapes, at(0.0, 0.0) + Vec3::Z, at(SIDE, SIDE) + Vec3::Z * water)?;
    let lake = cut(&stage.shapes, &plate, &[&ground])?;
    stage.tool("Plate of water", plate)?;
    stage.show("Water", Look::Blue, lake)?;

    stage.step("Flag", "A hole of 2.2 mm in the highest point, and a pole with a flag in it.");
    let top = land.top();
    let hole = rod(&mut stage.shapes, top - Vec3::Z * 9.0, top + Vec3::Z * 20.0, 1.1)?;
    let drilled = cut(&stage.shapes, &ground, &[&hole])?;
    stage.before("Ground as it came", ground)?;
    stage.show("Ground", Look::Green, drilled)?;
    let pole = rod(&mut stage.shapes, top - Vec3::Z * 8.5, top + Vec3::Z * 24.0, 0.9)?;
    stage.show("Pole", Look::Steel, pole)?;
    let cloth = Frame { origin: top, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let corners = crate::draw::polygon(&[at(1.0, 15.0), at(15.0, 19.0), at(1.0, 23.0)])?;
    let cloth = raise(&mut stage.shapes, &cloth, &[corners], 0.6)?;
    stage.show("Flag", Look::Red, cloth)?;

    stage.step("Board", "A wooden board carries it all, 8 mm wider on every side.");
    let board = block(&mut stage.shapes, at(-8.0, -8.0) - Vec3::Z * 9.0, at(SIDE + 8.0, SIDE + 8.0) - Vec3::Z * 0.2)?;
    stage.show("Board", Look::Wood, board)
}

/// The landscape: a ridge with two tops and a valley beside it.
struct Land {
    high: f64,
    turn: f64,
    count: u32,
    water: f64,
}

impl Land {
    /// The height of the ground at a place of the square.
    fn height(&self, x: f64, y: f64) -> f64 {
        let (x, y) = (2.0 * x / SIDE - 1.0, 2.0 * y / SIDE - 1.0);
        let (sin, cos) = self.turn.sin_cos();
        let (along, across) = (x * cos + y * sin, y * cos - x * sin);
        let hill = |a: f64, b: f64, wide: f64| (-((along - a).powi(2) + (across - b).powi(2)) / wide).exp();
        let rough = 0.05 * (9.0 * x + 4.0 * y).sin() * (7.0 * y - 3.0 * x).cos();
        let shape = hill(-0.3, 0.25, 0.09) + 0.62 * hill(0.42, 0.3, 0.07) + 0.3 * hill(0.05, 0.3, 0.35) + 0.12 + rough;
        let height = GROUND + self.high * shape.max(0.02) / 1.35;
        let above = height - self.water;
        if above.abs() < SHORE { self.water + SHORE.copysign(above) } else { height }
    }

    /// The point of the ground above a corner of the grid.
    fn point(&self, i: u32, j: u32) -> Vec3 {
        let place = |n: u32| SIDE * f64::from(n) / f64::from(self.count);
        Vec3::new(place(i), place(j), self.height(place(i), place(j)))
    }

    /// The two triangles above each square of the grid, seen from above.
    fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> {
        let squares = (0..self.count).flat_map(move |i| (0..self.count).map(move |j| (i, j)));
        squares.flat_map(move |(i, j)| {
            let [a, b, c, d] = [self.point(i, j), self.point(i + 1, j), self.point(i + 1, j + 1), self.point(i, j + 1)];
            [[a, b, c], [a, c, d]]
        })
    }

    /// The highest corner of the grid.
    fn top(&self) -> Vec3 {
        let all = self.triangles().flatten();
        all.fold(Vec3::ZERO, |top, point| if point.z > top.z { point } else { top })
    }

    fn volume(&self) -> f64 {
        let half = (SIDE / f64::from(self.count)).powi(2) / 2.0;
        self.triangles().map(|[a, b, c]| half * (a.z + b.z + c.z) / 3.0).sum()
    }

    /// The closed body: the triangles, four walls whose upper side follows them, and a flat bottom.
    fn body(&self, shapes: &mut Shapes) -> Result<Body> {
        let n = self.count;
        let mut faces: Vec<Vec<Vec<Vec3>>> = self.triangles().map(|corners| vec![corners.to_vec()]).collect();
        // Along each side, seen from outside from left to right.
        let sides: [Vec<Vec3>; 4] = [
            (0..=n).map(|i| self.point(i, 0)).collect(),
            (0..=n).map(|j| self.point(n, j)).collect(),
            (0..=n).map(|i| self.point(n - i, n)).collect(),
            (0..=n).map(|j| self.point(0, n - j)).collect(),
        ];
        let down = |p: Vec3| Vec3::new(p.x, p.y, 0.0);
        for upper in &sides {
            let mut wall = vec![down(upper[0]), down(upper[upper.len() - 1])];
            wall.extend(upper.iter().rev());
            faces.push(vec![wall]);
        }
        faces.push(vec![sides.iter().rev().map(|upper| down(upper[upper.len() - 1])).collect()]);
        sew(shapes, &faces)
    }
}
