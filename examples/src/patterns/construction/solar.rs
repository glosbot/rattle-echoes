// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small solar panel on three posts of different height: it lies in the plane through their tops.

use crate::draw::{arrow, block, dots, line, raise, rectangle, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3,
    solid::{End, cone},
};

pub(super) const EXAMPLE: Example = Example {
    key: "solar",
    name: "Solar panel on three posts",
    about: "Three posts stand on three stones, and their tops are three points. The panel is built on the one plane \
            through them, so it rests on all three whatever their lengths are. A second plane, given by a point and \
            the direction of the sun, shows how the panel would have to stand to face the sun squarely.",
    look_at: "The posts stand on their axes, the thin upright lines. Change one height: the plane turns, and panel, \
              cells and rim turn with it. The small clear square faces the sun.",
    variants: &["plane through three points", "plane by a point and a direction", "axis by a line"],
    settings: &[
        Setting::length("left", "Top of the left post", 55.0, 35.0, 70.0),
        Setting::length("right", "Top of the right post", 45.0, 35.0, 70.0),
        Setting::length("back", "Top of the back post", 105.0, 80.0, 125.0),
        Setting::angle("sun", "Height of the sun above the ground", 42.0, 20.0, 70.0),
    ],
    build,
};

/// Where the posts stand: left, right and back.
const FEET: [[f64; 2]; 3] = [[-92.0, -46.0], [92.0, -46.0], [0.0, 78.0]];
/// Width, height and thickness of the panel, and the cells across and up.
const PANEL: Vec3 = Vec3::new(156.0, 108.0, 6.0);
const CELLS: (u32, u32) = (5, 3);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let heights = [values.number("left")?, values.number("right")?, values.number("back")?];
    let elevation = values.angle("sun")?;
    let mut tops = [Vec3::ZERO; 3];
    for ((top, [x, y]), height) in tops.iter_mut().zip(FEET).zip(heights) {
        *top = Vec3::new(x, y, height);
    }

    stage.step("Posts", "Each post stands on an axis given by a line: straight up from a foot on the ground.");
    let ground = block(&mut stage.shapes, Vec3::new(-125.0, -85.0, -12.0), Vec3::new(125.0, 115.0, 0.0))?;
    stage.show("Lawn", Look::Green, ground)?;
    let (mut posts, mut stones, mut axes) = (Vec::new(), Vec::new(), Vec::new());
    for top in tops {
        let foot = Vec3::new(top.x, top.y, 0.0);
        let axis = line(foot, top + Vec3::Z * 22.0)?;
        let stone = cone(
            &mut stage.shapes,
            End { centre: foot, radius: 16.0 },
            End { centre: foot + Vec3::Z * 9.0, radius: 10.0 },
        )?;
        let post = rod(&mut stage.shapes, foot + Vec3::Z * 9.0, top - Vec3::Z * 3.0, 4.5)?;
        stones.push(stone);
        posts.push(post);
        axes.push(axis);
    }
    stage.show("Stones", Look::Grey, together(&stones)?)?;
    stage.show("Posts", Look::Wood, together(&posts)?)?;

    stage.step("Plane through the three tops", "Its first axis runs from the left top to the right one.");
    let normal = (tops[1] - tops[0]).cross(tops[2] - tops[0]);
    let middle = (tops[0] + tops[1] + tops[2]) * (1.0 / 3.0);
    let plane =
        Frame::new(middle, normal, tops[1] - tops[0]).ok_or_else(|| Error::refused("three points in a line"))?;
    for (number, top) in tops.iter().enumerate() {
        stage.proof(format!("Top {} beside the plane", number + 1), plane.local(*top).z, "mm", 0.0);
    }
    // The same plane written as a height over the ground: z = a x + b y + c.
    let (one, two) = (tops[1] - tops[0], tops[2] - tops[0]);
    let det = one.x * two.y - two.x * one.y;
    let (a, b) = ((one.z * two.y - two.z * one.y) / det, (one.x * two.z - two.x * one.z) / det);
    stage.proof("Tilt of the panel", plane.z.z.acos().to_degrees(), "deg", a.hypot(b).atan().to_degrees());
    let balls = dots(&mut stage.shapes, &tops, 9.0)?;
    stage.mark("The three points", balls)?;

    stage.step("Bars", "Three bars from top to top lie in the plane and carry the panel.");
    let mut bars = Vec::new();
    for (from, to) in [(tops[0], tops[1]), (tops[1], tops[2]), (tops[2], tops[0])] {
        bars.push(rod(&mut stage.shapes, from, to, 2.5)?);
    }
    let knots = dots(&mut stage.shapes, &tops, 8.0)?;
    let bars = echoes_kernel::join(&stage.shapes, &[&bars[0], &bars[1], &bars[2]])?;
    let bars = echoes_kernel::cut(&stage.shapes, &bars, &[&knots])?;
    stage.show("Bars", Look::Black, bars)?;

    stage.step("Panel", "A back sheet on the bars, then a rim and cells on planes beside the first one.");
    let beside = |lift: f64| Frame { origin: plane.point(Vec3::new(0.0, 0.0, lift)), ..plane };
    let half = PANEL * 0.5;
    let outline = |less: f64| {
        rectangle(Vec3::new(-half.x + less, -half.y + less, 0.0), Vec3::new(half.x - less, half.y - less, 0.0))
    };
    let back = raise(&mut stage.shapes, &beside(2.5), &[outline(0.0)?], 2.0)?;
    stage.show("Back sheet", Look::White, back)?;
    let mut opening = outline(5.0)?;
    opening.reverse();
    let hole: Vec<_> = opening.into_iter().map(|(number, piece)| (number + 4, piece.reversed())).collect();
    let rim = raise(&mut stage.shapes, &beside(4.5), &[outline(0.0)?, hole], PANEL.z - 2.0)?;
    stage.show("Rim", Look::Aluminium, rim)?;
    let size = Vec3::new((PANEL.x - 12.0) / f64::from(CELLS.0), (PANEL.y - 12.0) / f64::from(CELLS.1), 0.0);
    let mut cells = Vec::new();
    for column in 0..CELLS.0 {
        for row in 0..CELLS.1 {
            let low =
                Vec3::new(-half.x + 6.0 + size.x * f64::from(column), -half.y + 6.0 + size.y * f64::from(row), 0.0);
            let cell = rectangle(low + Vec3::new(1.0, 1.0, 0.0), low + size - Vec3::new(1.0, 1.0, 0.0))?;
            cells.push(raise(&mut stage.shapes, &beside(4.5), &[cell], 1.5)?);
        }
    }
    stage.show("Cells", Look::Blue, together(&cells)?)?;

    stage.step("Sun", "A second plane through a point in front of the panel, square to the direction of the sun.");
    // The sun stands in front, a bit to the right.
    let way = Vec3::new(0.85 * elevation.cos(), -(1.0f64 - 0.85 * 0.85).sqrt() * elevation.cos(), elevation.sin());
    let point = middle + way * 145.0;
    let target = Frame::around(point, way).ok_or_else(|| Error::refused("the sun has no direction"))?;
    let square = rectangle(Vec3::new(-28.0, -28.0, 0.0), Vec3::new(28.0, 28.0, 0.0))?;
    let square = raise(&mut stage.shapes, &target, &[square], 0.6)?;
    stage.show("Plane square to the sun", Look::Clear, square)?;
    let ray = arrow(&mut stage.shapes, point + way * 55.0, point, 4.0)?;
    stage.show("Sunlight", Look::Yellow, ray)?;
    let sight = wires(&mut stage.shapes, &[line(middle + plane.z * 9.0, point)?], 0.9)?;
    stage.mark("Line to the sun", sight)?;
    stage.note("Angle between the panel and the sun", plane.z.dot(way).clamp(-1.0, 1.0).acos().to_degrees(), "deg");
    let axes = wires(&mut stage.shapes, &axes, 1.0)?;
    stage.mark("Axes of the posts", axes)
}
