// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A stand for pens that lean: the openings of its upper plate come from the edges of its base.

use super::{EDGE, on_face};
use crate::draw::{at, border, level, line, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Topology, Vec3,
    curve::{Curve, Segment, Spline},
    cut,
    sketch::{Border, Drawing, Model, Taken, project_edges, straight},
    topology,
    view::Look as Light,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "pen_stand",
    name: "Pen stand with a plate above its base",
    about: "The base has a sloping top with holes square to it, so the pens lean. The plate above is drawn from the edges of \
            the base. The wavy outline and the four round posts are projected straight up. The rims of the pen holes are \
            projected along the pens: slanted circles become ellipses there, and every pen goes through both parts.",
    look_at: "The yellow lines on the plate are the projected edges: lines, a free curve in front, circles around the posts, \
              ellipses around the pens. Seen from above they lie exactly over the outline of the base. Lean the pens more: \
              the ellipses grow longer and move to the front.",
    variants: &[EDGE],
    settings: &[
        Setting::angle("lean", "How far the pens lean", 24.0, 12.0, 30.0),
        Setting::count("pens", "Pens", 4, 3, 5),
        Setting::length("hole", "Radius of the pen holes", 7.5, 6.5, 9.0),
        Setting::length("height", "Height of the plate", 78.0, 66.0, 90.0),
    ],
    build,
};

const WIDE: f64 = 150.0;
const DEEP: f64 = 92.0;
/// The front of the base is level up to here, at this height; behind it the top rises.
const FRONT: f64 = 34.0;
const LOW: f64 = 20.0;
/// Where the holes for the pens begin, from the front.
const ROW: f64 = 62.0;
const POST: f64 = 4.0;
const PLATE: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, hole, height) = (values.angle("lean")?, values.number("hole")?, values.number("height")?);
    let pens = values.count("pens")?;
    let up = Vec3::new(0.0, -lean.sin(), lean.cos());
    let rim = |i: u32| {
        let step = (WIDE - 44.0) / f64::from(pens);
        Vec3::new(22.0 + step * (f64::from(i) + 0.5), ROW, LOW + (ROW - FRONT) * lean.tan())
    };
    let posts = [at(11.0, 16.0), at(WIDE - 11.0, 16.0), at(WIDE - 11.0, DEEP - 11.0), at(11.0, DEEP - 11.0)];

    stage.step("Base", "A block with a wavy front. Its top is level in front and rises behind, square to the pens.");
    let block = raise(&mut stage.shapes, &level(0.0), &[outline()?], 80.0)?;
    let far = DEEP + 20.0;
    let over =
        [at(-20.0, LOW), at(FRONT, LOW), at(far, LOW + (far - FRONT) * lean.tan()), at(far, 120.0), at(-20.0, 120.0)];
    let side = Frame::new(-Vec3::X, Vec3::X, Vec3::Y).ok_or_else(|| Error::broken("a side"))?;
    let mut tools = vec![raise(&mut stage.shapes, &side, &[crate::draw::polygon(&over)?], WIDE + 2.0)?];
    for i in 0..pens {
        let from = rim(i);
        // The bottom of the hole stays 7 mm above the table
        let deep = (from.z - 7.0 - hole * lean.sin()) / lean.cos();
        tools.push(rod(&mut stage.shapes, from + up * 20.0, from - up * deep, hole)?);
    }
    for post in posts {
        tools.push(rod(&mut stage.shapes, post + Vec3::Z * 8.0, post + Vec3::Z * 90.0, POST)?);
    }
    let base = cut(&stage.shapes, &block, &tools.iter().collect::<Vec<_>>())?;
    stage.show("Base", Look::Wood, base.clone())?;

    stage.step("Project the edges", "The outline and the posts straight up, the rims of the pen holes along the pens.");
    let place = level(height);
    let parts = topology(&stage.shapes, &base)?;
    let model = Model { shapes: &stage.shapes, body: &base, topology: &parts };
    let taken = project_edges(&model, &upright_edges(&parts), &place, straight(&place))?;
    let slanted = project_edges(&model, &rims(&parts, up), &place, Light::Along(up))?;
    let sizes = |taken: &Taken| taken.curves.iter().filter_map(|piece| ellipse(&piece.shape)).collect::<Vec<_>>();
    let ellipses = sizes(&slanted);
    stage.note("Ellipses from slanted circles", ellipses.len() as f64, "");
    let (major, minor) = *ellipses.first().ok_or_else(|| Error::broken("a rim that is no ellipse"))?;
    stage.proof("Half length of an opening", major, "mm", hole / lean.cos());
    stage.proof("Half width of an opening", minor, "mm", hole);
    let taken = taken.with(slanted);
    let curves: Vec<Segment> = taken.curves.iter().map(|piece| piece.shape.clone()).collect();

    stage.step(
        "Plate",
        format!("The projected edges enclose the plate; it becomes {PLATE} mm thick, half above and half below."),
    );
    let mut drawing = Drawing::default();
    taken.draw(&mut drawing);
    let area = super::largest(&drawing)?;
    let bare = super::within(&outline()?)?.size - 4.0 * PI * POST * POST;
    let openings = f64::from(pens) * PI * hole * hole / lean.cos();
    stage.proof("Area of the plate", area.size, "mm²", bare - openings);
    let plate = raise(&mut stage.shapes, &level(height - PLATE / 2.0), &area.borders, PLATE)?;
    stage.show("Plate", Look::Blue, plate)?;
    let lines = on_face(&mut stage.shapes, &level(height + PLATE / 2.0), &curves, 0.8)?;
    stage.show("Projected edges", Look::Yellow, lines)?;

    stage.step("Posts and pens", "Four round posts carry the plate, and the pens go through it into the base.");
    let mut bars = Vec::new();
    for post in posts {
        bars.push(rod(&mut stage.shapes, post + Vec3::Z * 8.1, post + Vec3::Z * (height + 6.0), POST - 0.15)?);
    }
    stage.show("Posts", Look::Steel, together(&bars)?)?;
    let looks = [Look::Red, Look::Green, Look::Black, Look::Brass, Look::White];
    for (i, look) in (0..pens).zip(looks) {
        let pen = pen(&mut stage.shapes, rim(i), up, hole - 1.8)?;
        stage.show(format!("Pen {}", i + 1), look, pen)?;
    }
    Ok(())
}

/// The base from above: three straight sides and a free curve in front.
fn outline() -> Result<Border> {
    let wave = [at(0.0, 6.0), at(35.0, 0.0), at(75.0, 7.0), at(115.0, 0.0), at(WIDE, 6.0)];
    let curve = Spline::through_with(&wave, false, &[None; 5])?;
    let (start, end) = curve.domain();
    Ok(border([
        Segment { curve: Curve::Spline(curve.into()), start, end },
        line(at(WIDE, 6.0), at(WIDE, DEEP))?,
        line(at(WIDE, DEEP), at(0.0, DEEP))?,
        line(at(0.0, DEEP), at(0.0, 6.0))?,
    ]))
}

/// The edges on the table, and the bottoms of the holes for the posts.
fn upright_edges(parts: &Topology) -> Vec<u32> {
    let is_level = |curve: &Segment, z: f64| {
        let (low, high) = curve.bounds();
        (low.z - z).abs() < 1e-6 && (high.z - z).abs() < 1e-6
    };
    let wanted = |curve: &Segment| is_level(curve, 0.0) || is_level(curve, 8.0);
    (0..).zip(&parts.edges).filter(|(_, edge)| wanted(&edge.curve)).map(|(number, _)| number).collect()
}

/// The upper rims of the pen holes: circles around the direction of the pens that lie on the slope.
fn rims(parts: &Topology, up: Vec3) -> Vec<u32> {
    let foot = Vec3::new(0.0, FRONT, LOW);
    let is_rim = |curve: &Segment| match curve.curve {
        Curve::Circle { frame, .. } => frame.z.cross(up).length() < 1e-9 && (frame.origin - foot).dot(up).abs() < 1e-6,
        _ => false,
    };
    (0..).zip(&parts.edges).filter(|(_, edge)| is_rim(&edge.curve)).map(|(number, _)| number).collect()
}

fn ellipse(curve: &Segment) -> Option<(f64, f64)> {
    let Curve::Ellipse { major, minor, .. } = curve.curve else { return None };
    Some((major, minor))
}

/// A pen that stands in its hole, with a tip at the upper end.
fn pen(shapes: &mut Shapes, rim: Vec3, up: Vec3, radius: f64) -> Result<Body> {
    use echoes_kernel::{
        join,
        solid::{End, cone},
    };
    let neck = rim + up * 92.0;
    let shaft = rod(shapes, rim - up * 9.0, neck, radius)?;
    let tip = cone(shapes, End { centre: neck, radius }, End { centre: neck + up * 14.0, radius: 0.8 })?;
    join(shapes, &[&shaft, &tip])
}
