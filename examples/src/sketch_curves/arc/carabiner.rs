// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A carabiner: one bar bent along arcs that go on without a corner, a gate, and a rope that loops around it.

use super::tube;
use crate::draw::{at, block, dots, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Matrix, Result, Vec3,
    curve::{self, Segment},
    cut, join, measure, moved,
    sketch::{self, CurveKind, Drawing, paths, shapes},
    turn,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "carabiner",
    name: "Carabiner on an eye bolt",
    about: "A climbing hook must be smooth, because a corner would cut the rope and break first. Its bar is one line \
            followed by arcs that each go on without a corner. The rope is looped around it with an arc that stands \
            off the plane of the sketch.",
    look_at: "The orange sketch on the left shows the line, the arcs and a dot where two of them meet. Open the gate, \
              make the bar thicker or the straight back longer: the arcs follow and stay smooth.",
    variants: &["going on from a curve without a corner", "off the plane of the sketch"],
    settings: &[
        Setting::angle("gate", "Opening of the gate", 16.0, 0.0, 28.0),
        Setting::length("back", "Half length of the straight back", 30.0, 22.0, 40.0),
        Setting::length("bar", "Diameter of the bar", 11.0, 8.0, 12.0),
    ],
    build,
};

/// The diameter of the rope and of the wire of the eye.
const ROPE: f64 = 10.0;
const EYE: f64 = 8.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (open, half, bar) = (values.angle("gate")?, values.number("back")?, values.number("bar")?);

    stage.step("Back", "A straight line, the side that carries the load.");
    let mut sketch = Drawing::default();
    let back = shapes::line(&mut sketch, at(-30.0, half), at(-30.0, -half))?;

    stage.step(
        "Arcs",
        "Each arc begins where the curve before it ends and leaves in the same direction, so there is no corner. Two \
         go down from the line to the pivot of the gate and two go up to its nose.",
    );
    let low = shapes::arc_onwards(&mut sketch, back, at(-30.0, -half), at(-6.0, -half - 24.0))?;
    let pivot = at(24.0, -half - 7.0);
    let heel = shapes::arc_onwards(&mut sketch, low, at(-6.0, -half - 24.0), pivot)?;
    let high = shapes::arc_onwards(&mut sketch, back, at(-30.0, half), at(3.0, half + 33.0))?;
    let nose = at(34.0, half + 10.0);
    let hook = shapes::arc_onwards(&mut sketch, high, at(3.0, half + 33.0), nose)?;
    let border = paths(&sketch, &[hook, high, back, low, heel])?.remove(0);
    let path: Vec<Segment> = border.into_iter().map(|(_, piece)| piece).collect();
    stage.note("Corners between the pieces", corners(&path), "deg");

    stage.step("Bar", "A round bar along the line and the arcs, one piece from the nose to the pivot of the gate.");
    // The sketch stands upright: its x is across and its y is up.
    let upright = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO };
    let lift = |p: Vec3| upright.point(p);
    let bent = tube(&mut stage.shapes, &path, bar)?;
    let bent = moved(&mut stage.shapes, &bent, &upright)?;
    let length: f64 = path.iter().map(length).sum();
    let volume = measure(&stage.shapes, &bent)?.volume;
    stage.proof("Volume of the bar", volume, "mm³", length * PI / 4.0 * bar * bar);
    let pin = rod(
        &mut stage.shapes,
        lift(pivot) - Vec3::Y * (bar / 2.0 + 2.0),
        lift(pivot) + Vec3::Y * (bar / 2.0 + 2.0),
        2.5,
    )?;
    let bent = join(&stage.shapes, &[&bent, &pin])?;
    stage.show("Bar", Look::Red, bent)?;

    stage.step("Gate", "A straight rod that swings inwards about the pin, with a sleeve that locks it.");
    let way = (lift(nose) - lift(pivot)) / (lift(nose) - lift(pivot)).length();
    let long = (lift(nose) - lift(pivot)).length();
    let end = 4.0;
    let gate = rod(&mut stage.shapes, lift(pivot) + way * end, lift(pivot) + way * (long - end), bar / 2.0 - 1.0)?;
    let spin = turn(&Axis { origin: lift(pivot), direction: -Vec3::Y }, open)?;
    let gate = moved(&mut stage.shapes, &gate, &spin)?;
    stage.show("Gate", Look::Aluminium, gate)?;
    let from = lift(pivot) + way * (long * 0.62);
    let sleeve = rod(&mut stage.shapes, from, from + way * 22.0, bar / 2.0 + 1.0)?;
    let mut grooves = vec![rod(&mut stage.shapes, from - way, from + way * 23.0, bar / 2.0 - 1.0)?];
    for number in 0..5 {
        let level = from + way * (3.0 + 4.0 * f64::from(number));
        let ring = rod(&mut stage.shapes, level, level + way * 1.5, bar / 2.0 + 3.0)?;
        let core = rod(&mut stage.shapes, level - way, level + way * 3.0, bar / 2.0 + 0.3)?;
        grooves.push(cut(&stage.shapes, &ring, &[&core])?);
    }
    let sleeve = cut(&stage.shapes, &sleeve, &grooves.iter().collect::<Vec<_>>())?;
    let sleeve = moved(&mut stage.shapes, &sleeve, &spin)?;
    stage.show("Locking sleeve", Look::Black, sleeve)?;

    stage.step("Rope", "It comes up, goes over the bar in a half circle that stands across the sketch, and goes down.");
    let under = lift(at(-6.0, -half - 24.0));
    let reach = (bar + ROPE) / 2.0 + 0.1;
    let over = Segment::arc_through([under - Vec3::Y * reach, under + Vec3::Z * reach, under + Vec3::Y * reach])?;
    let drop = Vec3::Z * 50.0;
    let loop_ends = [over.start_point(), over.end_point()];
    let mut rope = Drawing::default();
    let ends = loop_ends.map(|p| rope.point(p));
    let kind = CurveKind::Exact { curve: over, start: ends[0], end: ends[1] };
    rope.curves.push(sketch::Curve { kind, construction: false, reference: false });
    shapes::line(&mut rope, loop_ends[0] - drop, loop_ends[0])?;
    shapes::line(&mut rope, loop_ends[1], loop_ends[1] - drop)?;
    let route: Vec<Segment> = paths(&rope, &[1, 0, 2])?.remove(0).into_iter().map(|(_, piece)| piece).collect();
    let body = tube(&mut stage.shapes, &route, ROPE)?;
    stage.show("Rope", Look::Yellow, body)?;

    stage.step("Eye bolt", "The carabiner hangs in the eye of a bolt that is screwed to the rock above.");
    let top = lift(at(3.0, half + 33.0));
    let centre = top + Vec3::Z * (14.0 - (bar + EYE) / 2.0 - 0.05);
    let ring = |a: f64| centre + Vec3::new(0.0, a.sin(), a.cos()) * 14.0;
    let halves = [[0.0, 0.5, 1.0], [1.0, 1.5, 2.0]].map(|h| Segment::arc_through(h.map(|a: f64| ring(a * PI))));
    let halves = halves.into_iter().collect::<Result<Vec<_>>>()?;
    let eye = tube(&mut stage.shapes, &halves, EYE)?;
    let neck = rod(&mut stage.shapes, centre + Vec3::Z * 16.0, centre + Vec3::Z * 28.0, 4.5)?;
    let eye = join(&stage.shapes, &[&eye, &neck])?;
    stage.show("Eye bolt", Look::Steel, eye)?;
    let base = centre.z + 28.0;
    let plate = block(
        &mut stage.shapes,
        Vec3::new(centre.x - 22.0, -16.0, base),
        Vec3::new(centre.x + 22.0, 16.0, base + 7.0),
    )?;
    stage.show("Rock plate", Look::Grey, plate)?;
    let under = |side: f64| Vec3::new(centre.x + side * 14.0, 0.0, base);
    let heads = [-1.0, 1.0].map(|side| rod(&mut stage.shapes, under(side) - Vec3::Z * 4.0, under(side), 5.0));
    let heads = heads.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Rock bolts", Look::Black, crate::draw::together(&heads)?)?;

    // The sketch floats to the left, with the rope route and a dot where two pieces meet.
    let aside = Matrix { origin: Vec3::X * -110.0, ..upright };
    let drawn: Result<Vec<Segment>> = (0..sketch.curves.len()).map(|n| sketch.segment(n as u32)).collect();
    let flat = wires(&mut stage.shapes, &drawn?, 1.8)?;
    let flat = moved(&mut stage.shapes, &flat, &aside)?;
    stage.mark("Sketch of the bar", flat)?;
    let beside = Matrix { origin: Vec3::X * -110.0, ..Matrix::IDENTITY };
    let around = wires(&mut stage.shapes, &route, 1.8)?;
    let around = moved(&mut stage.shapes, &around, &beside)?;
    stage.mark("Route of the rope", around)?;
    let joints: Vec<Vec3> = path.iter().skip(1).map(|p| aside.point(p.start_point())).collect();
    let joints = dots(&mut stage.shapes, &joints, 4.5)?;
    stage.mark("Where two pieces meet", joints)
}

fn length(piece: &Segment) -> f64 {
    (piece.end - piece.start).abs()
        * match piece.curve {
            curve::Curve::Circle { radius, .. } => radius,
            _ => 1.0,
        }
}

/// The largest angle between the direction in which a piece arrives and the one in which the next leaves.
fn corners(path: &[Segment]) -> f64 {
    let way = |piece: &Segment, t: f64| {
        let tangent = piece.curve.tangent(t).unwrap_or(Vec3::Z);
        if piece.end < piece.start { -tangent } else { tangent }
    };
    let angles = path.windows(2).map(|two| way(&two[0], two[0].end).dot(way(&two[1], two[1].start)));
    angles.map(|cosine| cosine.min(1.0).acos().to_degrees()).fold(0.0, f64::max)
}
