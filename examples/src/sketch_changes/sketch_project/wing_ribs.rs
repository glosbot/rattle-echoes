// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The ribs of a model wing, each drawn from the cut of its plane through the wing.

use super::{CUT, largest, pieces, within};
use crate::draw::{at, border, circle, level, line, raise, rectangle, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Topology, Vec3, area,
    curve::{Curve, Segment, Spline},
    cut,
    sketch::{Area, Border, Corners, Drawing, Model, cut_body, offset_areas},
    solid::{Loft, Section, loft},
    topology,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "wing_ribs",
    name: "Ribs of a model wing",
    about: "The wing is made first, as one full body. Then the plane of each rib cuts it, and the curves of the cut are the \
            sketch of that rib. The same plane also cuts the two tubes that carry the wing, which gives their holes. The \
            outline moves inwards by the thickness of the skin, and only the round hole in the middle is drawn new.",
    look_at: "The yellow lines are the cuts of the planes through the wing; each rib is one skin thinner. The red skin covers \
              only the nose, so that you see the ribs. Turn the ribs: the cuts grow longer and the holes for the tubes \
              become ellipses, so that the tubes still fit.",
    variants: &[CUT],
    settings: &[
        Setting::count("ribs", "Ribs", 5, 3, 6),
        Setting::angle("turn", "How far the ribs are turned", 0.0, 0.0, 20.0),
        Setting::length("skin", "Thickness of the skin", 1.5, 1.2, 2.0),
        Setting::length("tip", "Length of the wing section at the tip", 105.0, 98.0, 135.0),
    ],
    build,
};

const ROOT: f64 = 140.0;
const SPAN: f64 = 230.0;
const RIB: f64 = 3.0;
/// Where the tubes run, as shares of the section, and their radii.
const TUBES: [(f64, f64); 2] = [(0.27, 3.5), (0.64, 2.0)];
/// The skin covers the wing up to this share of the section.
const NOSE: f64 = 0.2;
/// From here on the wing is a full strip of wood, at which the ribs end.
const TAIL: f64 = 0.85;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (skin, tip, turn) = (values.number("skin")?, values.number("tip")?, values.angle("turn")?);
    let ribs = values.count("ribs")?;

    stage.step(
        "Wing",
        format!("A full body between two sections of {ROOT} and {tip} mm, {SPAN} mm apart, and two tubes in it."),
    );
    let ends = [(0.0, ROOT), (SPAN, tip)];
    let sections = [vec![section(ROOT)?], vec![section(tip)?]];
    let wing = body(&mut stage.shapes, ends, [&sections[0], &sections[1]])?;
    let mut tubes = Vec::new();
    for (share, radius) in TUBES {
        let [from, to] = ends.map(|(y, chord)| place(y, 0.0).point(at(chord * (share - 0.5), chord * bow(share))));
        let way = (to - from) / SPAN;
        tubes.push(rod(&mut stage.shapes, from - way * 25.0, to + way * 4.0, radius)?);
    }
    stage.before("Full wing", wing.clone())?;
    let parts = topology(&stage.shapes, &wing)?;

    stage.step(
        "Cut by the planes",
        "Every plane gives the closed curves in which it goes through the wing and the tubes.",
    );
    let [a, b] = ends.map(|(y, chord)| at(chord * (TAIL - 0.5) - 0.1, y + (y - 1.0).signum()));
    let tail = crate::draw::polygon(&[a, at(ROOT, a.y), at(ROOT, b.y), b])?;
    let tail = raise(&mut stage.shapes, &level(-60.0), &[tail], 120.0)?;
    let slope = (PI / 2.0 - turn).tan();
    let [first, last] = [ROOT, tip].map(|chord| 0.52 * chord / slope + RIB + 1.0);
    let (mut lines, mut made) = (Vec::new(), Vec::new());
    for i in 0..ribs {
        let y = first + (SPAN - first - last) * f64::from(i) / f64::from(ribs - 1);
        let plane = place(y, turn);
        let around = cut_area(&stage.shapes, &wing, &parts, &plane)?;
        lines.extend(on(&plane, &pieces(&around.borders))?);
        // Where the rib is as thick as the skin is, it would touch it: a tenth of a millimetre is left for glue
        let inner = offset_areas(&[around], -(skin + 0.1), Corners::Sharp)?;
        let rib = inner.into_iter().next().ok_or_else(|| Error::broken("a rib without a middle"))?;
        let mut tools = vec![tail.clone()];
        let low = Frame { origin: plane.origin - plane.z * RIB, ..plane };
        for tube in &tubes {
            let hole = offset_areas(
                &[cut_area(&stage.shapes, tube, &topology(&stage.shapes, tube)?, &plane)?],
                0.1,
                Corners::Round,
            )?;
            tools.push(raise(&mut stage.shapes, &low, &hole[0].borders, 2.0 * RIB)?);
        }
        let chord = ROOT + (tip - ROOT) * y / SPAN;
        let round = circle(at(chord * -0.03, chord * bow(0.47)), chord * thick(0.47) - skin - 3.0);
        tools.push(raise(&mut stage.shapes, &low, &[round], 2.0 * RIB)?);
        let middle = Frame { origin: plane.origin - plane.z * (RIB / 2.0), ..plane };
        let solid = raise(&mut stage.shapes, &middle, &rib.borders, RIB)?;
        made.push(cut(&stage.shapes, &solid, &tools.iter().collect::<Vec<_>>())?);
    }
    let cuts = wires(&mut stage.shapes, &lines, 0.7)?;
    stage.show("Cuts through the wing", Look::Yellow, cuts)?;
    if turn == 0.0 {
        // All sections are alike, so their areas go with the square of their length
        let whole = cut_area(&stage.shapes, &wing, &parts, &place(SPAN / 2.0, 0.0))?.size;
        let own = within(&sections[0][0])?.size * ((ROOT + tip) / 2.0 / ROOT).powi(2);
        stage.proof("Area of the cut in the middle", whole, "mm²", own);
    }

    stage
        .step("Ribs", format!("Each cut, {skin} mm smaller all around, with the holes for the tubes and a round one."));
    stage.show("Ribs", Look::Wood, together(&made)?)?;
    stage.show("Tubes", Look::Black, together(&tubes)?)?;

    stage.step("Skin and strip", "The nose gets a skin and the back a strip of wood; the rest stays open here.");
    let [mut shells, mut strips] = [Vec::new(), Vec::new()];
    for (border, (_, chord)) in sections.iter().flatten().zip(ends) {
        let whole = within(border)?;
        let mut away = offset_areas(std::slice::from_ref(&whole), -skin, Corners::Sharp)?;
        let behind = |share: f64| rectangle(at(chord * (share - 0.5), -chord), at(chord, chord));
        away.push(within(&behind(NOSE)?)?);
        let away: Vec<Border> = away.into_iter().flat_map(|area| area.borders).collect();
        let one =
            |found: Vec<area::Area>| found.into_iter().next().ok_or_else(|| Error::broken("a part that is empty"));
        shells.push(one(area::cut(&whole.borders, &away)?)?);
        strips.push(one(area::common(&whole.borders, &[behind(TAIL)?])?)?);
    }
    let nose = body(&mut stage.shapes, ends, [&shells[0].borders, &shells[1].borders])?;
    let strip = body(&mut stage.shapes, ends, [&strips[0].borders, &strips[1].borders])?;
    stage.show("Strip at the back", Look::Wood, strip)?;
    stage.show("Skin of the nose", Look::Red, nose)
}

/// The plane across the wing at y, turned around the upright axis: its x runs to the back, its y up.
fn place(y: f64, turn: f64) -> Frame {
    let x = Vec3::new(turn.cos(), turn.sin(), 0.0);
    Frame { origin: Vec3::new(0.0, y, 0.0), x, y: Vec3::Z, z: x.cross(Vec3::Z) }
}

/// Half the thickness of the section at a share of its length, and the height of its middle line, both for a length of 1:
/// the published formula of the four-digit sections, 15 % thick and bent by 2 %.
fn thick(x: f64) -> f64 {
    0.75 * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1015 * x.powi(4))
}

fn bow(x: f64) -> f64 {
    let (from, to) = if x < 0.4 { (0.8 * x - x * x, 0.16) } else { (0.2 + 0.8 * x - x * x, 0.36) };
    0.02 * from / to
}

/// The section with its middle at the origin: one curve from the back over the upper side and the nose to the lower side.
fn section(chord: f64) -> Result<Border> {
    let count = 8;
    let share = |i: i32| 1.0 - (f64::from(i) / f64::from(count) * PI / 2.0).sin();
    // The back is cut off at 97 %, where it is thick enough to build
    let point = |i: i32, side: f64| {
        let x = 0.97 * share(i);
        at(chord * (x - 0.5), chord * (bow(x) + side * thick(x)))
    };
    let mut points: Vec<Vec3> = (0..=count).map(|i| point(i, 1.0)).collect();
    points.extend((0..count).rev().map(|i| point(i, -1.0)));
    let (first, last) = (points[0], points[points.len() - 1]);
    let curve = Spline::through_with(&points, false, &vec![None; points.len()])?;
    let (start, end) = curve.domain();
    Ok(border([Segment { curve: Curve::Spline(curve.into()), start, end }, line(last, first)?]))
}

fn body(shapes: &mut Shapes, ends: [(f64, f64); 2], borders: [&[Border]; 2]) -> Result<Body> {
    let sections = [0, 1].map(|i| Section { place: place(ends[i].0, 0.0), borders: borders[i] });
    loft(shapes, &Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true })
}

/// The area that the curves of a cut enclose.
fn cut_area(shapes: &Shapes, body: &Body, topology: &Topology, plane: &Frame) -> Result<Area> {
    let mut drawing = Drawing::default();
    cut_body(&Model { shapes, body, topology }, plane)?.draw(&mut drawing);
    largest(&drawing)
}

/// Curves of a sketch in space.
fn on(plane: &Frame, curves: &[Segment]) -> Result<Vec<Segment>> {
    let up = Matrix { x: plane.x, y: plane.y, z: plane.z, origin: plane.origin };
    curves.iter().map(|curve| curve.moved(&up).ok_or_else(|| Error::broken("a sketch without a plane"))).collect()
}
