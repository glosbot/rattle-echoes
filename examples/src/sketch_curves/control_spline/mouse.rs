// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A computer mouse: three views of it are splines of degree 3, each pulled by a few points.

use super::{draw_curve, net, shifted, thin, x_dy};
use crate::draw::{at, block, level, raise, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Result, Vec3, common, cut, measure,
    sketch::{self, CurveKind, Drawing, areas},
};

pub(super) const EXAMPLE: Example = Example {
    key: "mouse",
    name: "Computer mouse",
    about: "A mouse whose whole shape comes from three sketches: seen from the side, from the front and from above. \
            Each is a spline of degree 3 that is pulled by a few points. Where the three prisms overlap is the shell, \
            with buttons and a wheel.",
    look_at: "The orange lines are the three curves with the points that pull them: the side view above the mouse, the \
              outline from above and the front view on the left. Move the hump or the waist and see the point and the \
              shape follow.",
    variants: &["degree 3 and 5, open"],
    settings: &[
        Setting::length("hump", "Height of the point at the back", 46.0, 36.0, 56.0),
        Setting::length("waist", "How far one point pulls the thumb side in", 9.0, 0.0, 14.0),
        Setting::length("nose", "Height of the point at the front", 20.0, 14.0, 30.0),
        Setting::switch("net", "Show the points and their lines", true),
    ],
    build,
};

/// The points of the side view (x along the mouse, y up). The fourth and the sixth one are moved by the settings.
fn side(hump: f64, nose: f64) -> [Vec3; 8] {
    [
        at(-60.0, 0.0),
        at(-64.0, 20.0),
        at(-50.0, hump - 4.0),
        at(-20.0, hump),
        at(8.0, 36.0),
        at(36.0, nose),
        at(62.0, 13.0),
        at(62.0, 0.0),
    ]
}

/// The two halves of the outline from above (x along the mouse, y across). The thumb is on the side of -y.
fn around(waist: f64) -> [Vec<Vec3>; 2] {
    let near = vec![
        at(-58.0, 0.0),
        at(-58.0, -22.0),
        at(-42.0, -34.0),
        at(-16.0, -33.0),
        at(6.0, -30.0 + waist),
        at(30.0, -32.0),
        at(58.0, -25.0),
        at(58.0, 0.0),
    ];
    let far = vec![
        at(58.0, 0.0),
        at(58.0, 25.0),
        at(34.0, 30.0),
        at(8.0, 29.0),
        at(-18.0, 33.0),
        at(-44.0, 33.0),
        at(-58.0, 22.0),
        at(-58.0, 0.0),
    ];
    [near, far]
}

/// The points of the front view (x across the mouse, y up).
fn front_view(hump: f64) -> [Vec3; 7] {
    [
        at(-37.0, 0.0),
        at(-37.0, 0.45 * hump),
        at(-30.0, 0.95 * hump),
        at(0.0, hump + 8.0),
        at(30.0, 0.95 * hump),
        at(37.0, 0.45 * hump),
        at(37.0, 0.0),
    ]
}

/// A spline of degree 3 through its ends, closed below by a straight line: its drawing and the numbers of the two curves.
fn closed_below(points: &[Vec3]) -> (Drawing, [u32; 2]) {
    let mut drawing = Drawing::default();
    let points: Vec<u32> = points.iter().map(|p| drawing.point(*p)).collect();
    let (start, end) = (points[points.len() - 1], points[0]);
    let spline = draw_curve(&mut drawing, CurveKind::Control { points, degree: 3, closed: false });
    let floor = draw_curve(&mut drawing, CurveKind::Line { start, end });
    (drawing, [spline, floor])
}

/// A drawing, the numbers of its two curves, and where they are shown.
type Shown<'a> = (&'a Drawing, [u32; 2], &'a dyn Fn(Vec3) -> Vec3);

/// The plane of the side view: x along the mouse, y upwards.
const UPRIGHT: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: Vec3::new(0.0, -1.0, 0.0) };

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (hump, waist, nose) = (values.number("hump")?, values.number("waist")?, values.number("nose")?);
    let (profile, section) = (side(hump, nose), front_view(hump));
    let [near, far] = around(waist);

    stage.step("Side and front", "Two splines of degree 3, each closed below by a straight line.");
    let (side_view, side_curves) = closed_below(&profile);
    let (front_side, front_curves) = closed_below(&section);
    let (side_area, front_area) = (the_area(&side_view)?, the_area(&front_side)?);

    stage.step(
        "Outline from above",
        "Two splines of degree 3, one for each side. The waist is one point pulled inwards.",
    );
    let mut plan = Drawing::default();
    let near_numbers: Vec<u32> = near.iter().map(|p| plan.point(*p)).collect();
    let mut far_numbers = vec![near_numbers[near.len() - 1]];
    far_numbers.extend(far[1..far.len() - 1].iter().map(|p| plan.point(*p)));
    far_numbers.push(near_numbers[0]);
    let halves = [near_numbers, far_numbers]
        .map(|points| draw_curve(&mut plan, CurveKind::Control { points, degree: 3, closed: false }));
    let plan_area = the_area(&plan)?;
    let second_way = (x_dy(&near, 3) + x_dy(&far, 3)).abs();
    stage.proof("Area of the outline from above", plan_area.size, "mm²", second_way);

    if values.is_on("net")? {
        // The side view floats above the mouse, the outline lies beside it and the front view stands over that one.
        let above = |p: Vec3| UPRIGHT.point(p) + Vec3::Z * 76.0;
        let beside = |p: Vec3| p + Vec3::new(-150.0, 0.0, 0.0);
        let over = |p: Vec3| UPRIGHT.point(p) + Vec3::new(-150.0, 0.0, 66.0);
        let shown: [Shown; 3] =
            [(&side_view, side_curves, &above), (&front_side, front_curves, &over), (&plan, halves, &beside)];
        let mut curves = Vec::new();
        for (drawing, numbers, place) in shown {
            for number in numbers {
                let curve = shifted(&drawing.segment(number)?, place)?;
                curves.push(thin(&mut stage.shapes, &curve, 1.6)?);
            }
        }
        stage.mark("The curves", together(&curves)?)?;
        let mut plan_points: Vec<Vec3> = near.iter().chain(&far[1..]).map(|p| beside(*p)).collect();
        plan_points.dedup();
        let rows = [profile.map(above).to_vec(), section.map(over).to_vec(), plan_points];
        net(stage, &rows, 0.5, 4.0)?;
    }

    stage.step("Shell", "The three views are pushed through each other. What lies in all three is the shape.");
    let across = raise(&mut stage.shapes, &Frame { origin: Vec3::Y * 45.0, ..UPRIGHT }, &side_area.borders, 90.0)?;
    let upward = raise(&mut stage.shapes, &level(0.0), &plan_area.borders, 80.0)?;
    let along = Frame { origin: Vec3::X * -80.0, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    let through = raise(&mut stage.shapes, &along, &front_area.borders, 160.0)?;
    stage.tool("Side view pushed across", across.clone())?;
    stage.tool("Outline pushed upwards", upward.clone())?;
    stage.tool("Front view pushed lengthways", through.clone())?;
    let shape = common(&stage.shapes, &[&across, &upward, &through])?;

    stage.step("Base and buttons", "A seam 9 mm up divides base and shell. Slots cut the shell into back and buttons.");
    let low = block(&mut stage.shapes, Vec3::new(-80.0, -50.0, -1.0), Vec3::new(80.0, 50.0, 8.0))?;
    let high = block(&mut stage.shapes, Vec3::new(-80.0, -50.0, 9.0), Vec3::new(80.0, 50.0, 90.0))?;
    let base = common(&stage.shapes, &[&shape, &low])?;
    let top = common(&stage.shapes, &[&shape, &high])?;
    let front = block(&mut stage.shapes, Vec3::new(8.0, -50.0, 0.0), Vec3::new(80.0, 50.0, 90.0))?;
    let buttons = common(&stage.shapes, &[&top, &front])?;
    let cut_at = block(&mut stage.shapes, Vec3::new(6.8, -50.0, 0.0), Vec3::new(80.0, 50.0, 90.0))?;
    let back = cut(&stage.shapes, &top, &[&cut_at])?;
    let middle = block(&mut stage.shapes, Vec3::new(8.0, -0.6, 9.0), Vec3::new(80.0, 0.6, 90.0))?;
    let well = block(&mut stage.shapes, Vec3::new(17.0, -4.5, 0.0), Vec3::new(41.0, 4.5, 90.0))?;
    let buttons = cut(&stage.shapes, &buttons, &[&middle, &well])?;
    let base_volume = measure(&stage.shapes, &base)?.volume;
    stage.note("Volume of the base", base_volume, "mm³");
    stage.show("Base", Look::Black, base)?;
    stage.show("Back of the shell", Look::Blue, back)?;
    stage.show("Buttons", Look::Aluminium, buttons)?;

    stage.step("Wheel", "A rubber wheel on its axle sits in the slot between the buttons.");
    let centre = Vec3::new(29.0, 0.0, top_at(&side_view, side_curves[0], 29.0)? - 6.0);
    let disc = |stage: &mut Stage, radius: f64, half: f64| {
        rod(&mut stage.shapes, centre - Vec3::Y * half, centre + Vec3::Y * half, radius)
    };
    let tyre = disc(stage, 10.0, 3.6)?;
    let axle = disc(stage, 2.0, 4.5)?;
    let bore = disc(stage, 2.0, 5.0)?;
    let tyre = cut(&stage.shapes, &tyre, &[&bore])?;
    stage.show("Wheel", Look::Grey, tyre)?;
    stage.show("Axle", Look::Steel, axle)?;
    Ok(())
}

fn the_area(drawing: &Drawing) -> Result<sketch::Area> {
    areas(drawing)?.into_iter().next().ok_or_else(|| Error::broken("the curves enclose nothing"))
}

/// How high the side view is at x, found by halving the curve.
fn top_at(drawing: &Drawing, spline: u32, x: f64) -> Result<f64> {
    let curve = drawing.segment(spline)?;
    let (mut low, mut high) = (curve.start, curve.end);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if curve.curve.point(middle).x < x { low = middle } else { high = middle }
    }
    Ok(curve.curve.point(low).y)
}
