// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A roof truss from a crooked drawing. One more height in the drawing is either said twice or cannot be.

use super::{card, farthest, flat, inset, space, triangle, upright};
use crate::draw::{block, circle, line, raise, rod, round_hole, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Vec2, Vec3,
    sketch::solver::{Along, Constraint, Size, Sketch, Trouble},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "roof_truss",
    name: "Roof truss",
    about: "The drawing of a roof truss gives the span, the pitch of the roof and where the posts stand. It also \
            writes the height of the middle post on it, which follows already from the rest. When the written height \
            is wrong, the solver names the contradiction and leaves the drawing as it was.",
    look_at: "The card shows the crooked drawing. With the wrong height an orange bar stands where the ridge would \
              have to be; choose the right height and it is only said twice.",
    variants: &[
        "points move as little as possible until all rules hold",
        "says what is free, said twice or contradictory",
    ],
    settings: &[
        Setting::length("span", "Span between the walls", 130.0, 110.0, 160.0),
        Setting::angle("pitch", "Pitch of the roof", 33.0, 22.0, 45.0),
        Setting::choice(
            "written",
            "What the drawing also says",
            &["a height that is 9 mm too much", "the right height once more", "nothing more"],
        ),
    ],
    build,
};

/// Half the width of the timber.
const HALF: f64 = 2.5;
/// How far behind the front truss the back one stands.
const BACK: f64 = 42.0;

/// The points: both eaves, the ridge, the foot of the middle post and the middles of the two rafters.
struct Truss {
    sketch: Sketch,
    at: [usize; 6],
    tie: usize,
    rafter: [usize; 2],
    post: usize,
}

fn rough(span: f64) -> Truss {
    let mut sketch = Sketch::default();
    let s = span / 130.0;
    let at = [
        sketch.fixed_point(0.0, 0.0),
        sketch.point(121.0 * s, 8.0),
        sketch.point(72.0 * s, 52.0),
        sketch.point(58.0 * s, -3.0),
        sketch.point(30.0 * s, 31.0),
        sketch.point(100.0 * s, 33.0),
    ];
    let [e0, e1, apex, foot, p0, p1] = at;
    let tie = sketch.line(e0, e1);
    let rafter = [sketch.line(e0, apex), sketch.line(e1, apex)];
    let post = sketch.line(foot, apex);
    sketch.line(foot, p0);
    sketch.line(foot, p1);
    Truss { sketch, at, tie, rafter, post }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (span, pitch) = (values.number("span")?, values.angle("pitch")?);
    let written = values.choice("written")?;
    let height = span / 2.0 * pitch.tan();

    stage.step("Rough drawing", "Seven lines drawn by eye: the tie beam, two rafters, a middle post and two struts.");
    let drawn = rough(span);
    let mut truss = rough(span);
    card(
        stage,
        &drawn.sketch,
        [Vec2::new(-10.0, -12.0), Vec2::new(span + 8.0, 62.0)],
        [0.0, height + 30.0],
        BACK + 14.0,
    )?;

    stage.step(
        "Rules",
        format!("A level tie of {span} mm, the middle post upright, the roof at {:.0} degrees.", pitch.to_degrees()),
    );
    let [e0, e1, apex, foot, p0, p1] = truss.at;
    let sketch = &mut truss.sketch;
    sketch.constrain(Constraint::Horizontal(truss.tie));
    sketch.constrain(Constraint::MidPoint(foot, truss.tie));
    sketch.constrain(Constraint::Vertical(truss.post));
    for (point, rafter) in [(p0, truss.rafter[0]), (p1, truss.rafter[1])] {
        sketch.constrain(Constraint::MidPoint(point, rafter));
    }
    sketch.dimension(Size::Distance { from: e0, to: e1, along: Along::Aligned }, span);
    sketch.dimension(Size::AngleAt { corner: e0, from: e1, to: apex }, pitch);

    let extra = match written {
        "a height that is 9 mm too much" => Some(height + 9.0),
        "the right height once more" => Some(height),
        _ => None,
    };
    let mut refused = None;
    let mut state = None;
    if let Some(value) = extra {
        stage.step("Written height", format!("The drawing also says that the middle post is {value:.1} mm high."));
        let number = sketch.dimension(Size::Distance { from: foot, to: apex, along: Along::Vertical }, value);
        let before = sketch.clone();
        match sketch.solve() {
            Ok(found) => state = Some(found),
            Err(Trouble::Contradiction { links, gap }) => {
                let kept = if *sketch == before { 1.0 } else { 0.0 };
                stage.proof("Drawing left as it was by the contradiction", kept, "", 1.0);
                stage.note("Rules in the contradiction", links.len() as f64, "");
                stage.note("What is missing at the best compromise", gap, "mm");
                sketch.dimensions.remove(number);
                refused = Some(value);
            }
            Err(other) => return Err(other.into()),
        }
    }
    let state = match state {
        Some(state) => state,
        None => sketch.solve().map_err(Error::from)?,
    };
    let at = |point: usize| sketch.points[point].at;
    let twice = if written == "the right height once more" { 1.0 } else { 0.0 };
    stage.proof("Height of the middle post", (at(apex) - at(foot)).y, "mm", height);
    stage.proof("Length of a rafter", (at(apex) - at(e1)).length(), "mm", span / 2.0 / pitch.cos());
    stage.proof("Length of a strut", (at(p0) - at(foot)).length(), "mm", span / 4.0 / pitch.cos());
    stage.proof("Rules that are said twice", state.repeated.len() as f64, "", twice);
    stage.proof("Directions that can still move", state.free as f64, "", 0.0);
    stage.note("Farthest a point went from the drawing", farthest(&drawn.sketch, sketch), "mm");

    let [a, b, c, m, q0, q1] = [e0, e1, apex, foot, p0, p1].map(at);
    stage.step("Timber", "The solved lines become beams of 5 mm: the outline pushed out, the openings pushed in.");
    let mut outline = vec![triangle(inset([a, b, c], -HALF), false)?];
    for opening in [[a, m, q0], [q0, m, c], [c, m, q1], [q1, m, b]] {
        outline.push(triangle(inset(opening, HALF), true)?);
    }
    let front = raise(&mut stage.shapes, &upright(0.0), &outline, 5.0)?;
    stage.show("Front truss", Look::Wood, front)?;
    let back = raise(&mut stage.shapes, &upright(BACK), &outline, 5.0)?;
    stage.show("Back truss", Look::Wood, back)?;

    stage.step(
        "Walls and purlins",
        "Two walls carry the trusses, and round purlins run from one roof frame to the other.",
    );
    let mut walls = Vec::new();
    for x in [-3.0, span - 7.0] {
        let low = Vec3::new(x, -9.0, -34.0);
        walls.push(block(&mut stage.shapes, low, Vec3::new(x + 10.0, BACK + 2.0, -HALF - 0.1))?);
    }
    stage.show("Walls", Look::White, together(&walls)?)?;
    let mut purlins = Vec::new();
    let ridge = c + Vec2::new(0.0, HALF / pitch.cos() + 2.6);
    purlins.push(rod(&mut stage.shapes, space(ridge, -9.0), space(ridge, BACK + 4.0), 2.2)?);
    for (end, side) in [(a, -1.0), (b, 1.0)] {
        let out = Vec2::new(side * pitch.sin(), pitch.cos()) * (HALF + 2.3);
        for share in [0.22, 0.5, 0.78] {
            let place = end + (c - end) * share + out;
            purlins.push(rod(&mut stage.shapes, space(place, -9.0), space(place, BACK + 4.0), 2.2)?);
        }
    }
    stage.show("Purlins", Look::Brass, together(&purlins)?)?;

    stage.step("Gusset plates", "A round steel plate with three bolts holds each corner.");
    let mut plates = Vec::new();
    for joint in [a, b, c, m] {
        let middle =
            joint + (((a + b + c) * (1.0 / 3.0)) - joint) * (4.0 / ((a + b + c) * (1.0 / 3.0) - joint).length());
        let mut outline = vec![circle(flat(middle), 5.5)];
        for k in 0..3 {
            let turn = TAU * f64::from(k) / 3.0 + 1.0;
            outline.push(round_hole(flat(middle + Vec2::new(turn.cos(), turn.sin()) * 3.0), 1.0));
        }
        plates.push(raise(&mut stage.shapes, &upright(-5.05), &outline, 1.0)?);
    }
    stage.show("Gusset plates", Look::Steel, together(&plates)?)?;

    if let Some(value) = refused {
        stage.step("Contradiction", "The orange bar is where the ridge would have to be for the written height.");
        let bar = line(flat(Vec2::new(c.x - 14.0, value)), flat(Vec2::new(c.x + 14.0, value)))?;
        let place = echoes_kernel::Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(0.0, -10.0, 0.0) };
        let bar = bar.moved(&place).ok_or_else(|| Error::broken("a bar without a plane"))?;
        let body: Body = wires(&mut stage.shapes, &[bar], 2.0)?;
        stage.mark("Written height, refused", body)?;
    }
    Ok(())
}
