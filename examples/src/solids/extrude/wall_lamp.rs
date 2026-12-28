// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Outlines that do not close leave sheets: a wall lamp with a folded shade that leans outwards and a straight reflector.

use super::{PLAIN, up};
use crate::draw::{arc, at, block, border, level, line, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, cut, join, measure,
    solid::{Extrusion, extrusion, sphere},
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "wall_lamp",
    name: "Wall lamp with a folded shade",
    about: "A shade of folded paper around a bulb, open at the wall. Its outline is a zigzag that never closes, so there is \
            no area to fill: the push leaves a sheet without any thickness. All its panels lean outwards by the same angle. \
            The steel reflector behind the bulb is a second open outline, pushed straight up.",
    look_at: "Look into the lamp from above: neither sheet has a thickness, a floor or a lid. Move the lean to 0 and the \
              shade stands as straight as the reflector. The orange lines are the two outlines on the floor.",
    variants: &["open outline, gives a surface", "open outline with a taper"],
    settings: &[
        Setting::count("folds", "Folds of the shade", 10, 6, 14),
        Setting::angle("lean", "Lean of the shade", 7.0, 0.0, 10.0),
        Setting::length("height", "Height of the shade", 130.0, 100.0, 160.0),
    ],
    build,
};

/// The middle of the shade, how far its outer folds are from there, and how deep the folds are.
const MIDDLE: Vec3 = Vec3::new(0.0, -20.0, 0.0);
const OUT: f64 = 90.0;
const DEEP: f64 = 9.0;
/// Where the bulb is, how far the reflector is from there, how far it reaches to both sides, and its straight ends.
const BULB: Vec3 = Vec3::new(0.0, -45.0, 0.0);
const AROUND: f64 = 38.0;
const REACH: f64 = 65.0;
const STRAIGHT: f64 = 10.0;
/// The reflector begins here, above the arm of the bulb, and goes this far beyond the shade.
const FOOT: f64 = 15.0;
const ABOVE: f64 = 12.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (folds, lean) = (values.count("folds")?, values.angle("lean")?);
    let height = values.number("height")?;

    stage.step(
        "Outline of the shade",
        "A zigzag from the wall around the bulb and back to the wall. It stays open there.",
    );
    let corners = zigzag(folds);
    let sides = corners.windows(2).map(|two| line(two[0], two[1])).collect::<Result<Vec<_>>>()?;
    let drawn = wires(&mut stage.shapes, &sides, 1.0)?;
    stage.mark("Outline of the shade", drawn)?;

    stage.step(
        "Shade",
        format!(
            "Pushed up by {height} mm. Every panel leans outwards by {} degrees, so the folds go away from the bulb and the panels get wider.",
            lean.to_degrees().round()
        ),
    );
    let areas = [vec![border(sides)]];
    let step = Extrusion { areas: &areas, ends: up(height), taper: [0.0, lean], solid: false, ..PLAIN };
    let shade = extrusion(&mut stage.shapes, &step)?;
    let area = measure(&stage.shapes, &shade)?.area;
    stage.proof("Paper for the shade", area, "mm²", leaning(&corners, height, lean));
    stage.show("Shade", Look::Red, shade)?;

    stage.step(
        "Reflector",
        "A line, an arc and a line, pushed straight up. The sheet looks to the right of its way, which is where the bulb is.",
    );
    let reach = REACH.to_radians();
    let ends = [FRAC_PI_2 + reach, FRAC_PI_2 - reach];
    let bow = arc(BULB, AROUND, ends[0], ends[1]);
    // The arc is walked clockwise.
    let ways = ends.map(|angle| at(angle.sin(), -angle.cos()));
    let (first, last) = (bow.start_point(), bow.end_point());
    let path = [line(first - ways[0] * STRAIGHT, first)?, bow, line(last, last + ways[1] * STRAIGHT)?];
    let drawn = wires(&mut stage.shapes, &path, 1.0)?;
    stage.mark("Outline of the reflector", drawn)?;
    let tall = height + ABOVE - FOOT;
    let areas = [vec![border(path)]];
    let step = Extrusion { place: level(FOOT), areas: &areas, ends: up(tall), solid: false, ..PLAIN };
    let reflector = extrusion(&mut stage.shapes, &step)?;
    let area = measure(&stage.shapes, &reflector)?.area;
    stage.proof("Steel for the reflector", area, "mm²", (AROUND * 2.0 * reach + 2.0 * STRAIGHT) * tall);
    stage.show("Reflector", Look::Steel, reflector)?;

    stage.step("Lamp", "A board on the wall, an arm that goes below the reflector, two pins behind it, and the bulb.");
    let board = block(&mut stage.shapes, Vec3::new(-125.0, 0.0, -14.0), Vec3::new(125.0, 10.0, height + 26.0))?;
    stage.show("Board", Look::Wood, board)?;
    let foot = BULB + Vec3::Z * 6.0;
    let arm = rod(&mut stage.shapes, Vec3::Z * 6.0, foot, 4.0)?;
    let socket = rod(&mut stage.shapes, BULB, BULB + Vec3::Z * (height - 42.0), 9.0)?;
    let holder = join(&stage.shapes, &[&arm, &socket])?;
    let bulb = sphere(&mut stage.shapes, BULB + Vec3::Z * (height - 25.0), 22.0)?;
    let bulb = cut(&stage.shapes, &bulb, &[&holder])?;
    stage.show("Arm and socket", Look::Brass, holder)?;
    stage.show("Bulb", Look::Yellow, bulb)?;
    let back = Vec3::Y * (BULB.y + AROUND);
    let pin = |z: f64| [Vec3::Z * z, back + Vec3::Z * z];
    let pins = [pin(FOOT + 8.0), pin(FOOT + tall - 8.0)].map(|[a, b]| rod(&mut stage.shapes, a, b, 2.0));
    let pins = together(&pins.into_iter().collect::<Result<Vec<_>>>()?)?;
    stage.show("Pins", Look::Black, pins)
}

/// The corners of the shade, counter-clockwise from the wall to the wall. The panels at both ends are square to the wall, so
/// that they stay on it when they lean.
fn zigzag(folds: u32) -> Vec<Vec3> {
    let gap = PI / f64::from(folds + 1);
    let corner = |half_gaps: u32| {
        let radius = if half_gaps.is_multiple_of(2) { OUT } else { OUT - DEEP };
        let angle = PI + gap * f64::from(half_gaps) / 2.0;
        MIDDLE + at(angle.cos(), angle.sin()) * radius
    };
    let mut corners: Vec<Vec3> = (2..=2 * folds).map(corner).collect();
    let (first, last) = (corners[0], corners[corners.len() - 1]);
    corners.insert(0, at(first.x, 0.0));
    corners.push(at(last.x, 0.0));
    corners
}

/// The area of panels on these sides that lean outwards. Each is a trapezoid: where the outline turns by an angle, the two
/// panels beside the corner win there the tangent of half of it for each millimetre that they go out.
fn leaning(corners: &[Vec3], height: f64, lean: f64) -> f64 {
    let ways: Vec<Vec3> = corners.windows(2).map(|two| two[1] - two[0]).collect();
    let below: f64 = ways.iter().map(|way| way.length()).sum();
    let half_turn = |two: &[Vec3]| (two[0].cross(two[1]).z.atan2(two[0].dot(two[1])) / 2.0).tan();
    let won: f64 = ways.windows(2).map(half_turn).sum();
    let above = below + 2.0 * won * height * lean.tan();
    (below + above) / 2.0 * height / lean.cos()
}
