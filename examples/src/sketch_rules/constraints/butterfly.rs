// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A butterfly: the right half is drawn right, the left half roughly, and mirroring rules make the two alike.

use super::butterfly_sketch::rough;
use super::{drawing, flat, nearest, oval, pt, segment};
use crate::draw::{at, border, circle, line, raise, rod, together, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec2, Vec3,
    curve::Segment,
    sketch::solver::{Along, Constraint, Entity, Shape, Size, Sketch},
};

pub(super) const EXAMPLE: Example = Example {
    key: "butterfly",
    name: "Butterfly brooch",
    about: "A butterfly for a wall or a coat. Only its right half is drawn with care; the left one is a rough copy. \
            Rules mirror splines, ellipses and the outline with its hole, keep the wing edge smooth and put the white \
            dots at one distance from the edge of the lower wing.",
    look_at: "The orange drawing floating at the left is what was drawn: its left wing is lopsided. Widen the wings or \
              the eye spots and both sides change together; move the dots further from the edge.",
    variants: &[
        "symmetric to a line",
        "symmetric: splines and ellipses",
        "symmetric: an outline with a hole",
        "smooth (same bend) between splines",
        "smooth: equal curvature",
        "a point on a spline",
        "points at one distance from a curve",
        "tangent: a spline at its end",
        "middle of a line, an arc, a piece of an ellipse or a spline",
    ],
    settings: &[
        Setting::length("span", "Reach of the upper wing", 40.0, 34.0, 46.0),
        Setting::length("spot", "Length of the eye spots", 9.0, 6.0, 10.0),
        Setting::length("edge", "How far the dots lie from the edge", 3.5, 2.5, 4.0),
        Setting::angle("feeler", "Slope of the feelers where they start", 62.0, 45.0, 80.0),
    ],
    build,
};

/// The points of a spline, in order.
fn pulls(sketch: &Sketch, curve: usize) -> Vec<usize> {
    sketch.curves[curve].shape.points()
}

/// How much a cubic piece bends at its end: from that end, its neighbour and the one after.
fn bend(end: Vec2, next: Vec2, after: Vec2) -> f64 {
    let edge = next - end;
    2.0 / 3.0 * edge.cross(after - end).abs() / edge.length().powi(3)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (span, spot, edge) = (values.number("span")?, values.number("spot")?, values.number("edge")?);
    let feeler = values.angle("feeler")?;

    stage
        .step("Rough drawing", "Two wings, spots, holes and feelers; the left half was copied by eye and is lopsided.");
    let drawn = rough();
    let standing = |x: f64, y: f64| Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(x, y, 0.0) };
    let shown = drawing(stage, &drawn.sketch, &standing(-106.0, 0.0), 0.9)?;
    stage.mark("Rough drawing", shown)?;
    let before = drawing(stage, &drawn.sketch, &standing(0.0, 12.0), 0.7)?;
    stage.before("Rough drawing behind the butterfly", before)?;

    stage.step("Rules", "Every left curve mirrors its right one; the wing edge runs through smoothly.");
    let mut wings = rough();
    let sketch = &mut wings.sketch;
    let (low, high) = (sketch.fixed_point(0.0, -30.0), sketch.fixed_point(0.0, 30.0));
    let axis = sketch.line(low, high);
    let [upper, outer, lower, spots, holes, feelers] = wings.curves;
    let [bead, joint, half] = wings.beads;
    // What the right half is given: all its points but the two beside the joint, which the smooth edge moves.
    for curve in [upper[0], outer[0], lower[0], feelers[0]] {
        for (k, point) in pulls(sketch, curve).into_iter().enumerate() {
            let free = (curve == upper[0] && k == 2) || (curve == outer[0] && k < 2) || point == joint;
            sketch.points[point].fixed = !free && !(curve == feelers[0] && k < 2);
        }
    }
    let hole_at = pulls(sketch, holes[0])[0];
    let spot_at = pulls(sketch, spots[0])[0];
    sketch.points[hole_at].fixed = true;
    sketch.points[spot_at].fixed = true;
    // The two edges share their joint, on each side.
    for side in 0..2 {
        let (end, start) = (pulls(sketch, upper[side])[3], pulls(sketch, outer[side])[0]);
        sketch.constrain(Constraint::Coincident(start, Entity::Point(end)));
    }
    for pair in [upper, outer, lower, spots, holes, feelers] {
        sketch.constrain(Constraint::Symmetric(Entity::Curve(pair[0]), Entity::Curve(pair[1]), axis));
    }
    sketch.constrain(Constraint::Smooth(upper[0], outer[0]));
    let top = sketch.fixed_point(0.0, 14.0);
    let stub = sketch.line(top, pulls(sketch, feelers[0])[0]);
    sketch.constrain(Constraint::Tangent(feelers[0], stub));
    let root = pulls(sketch, feelers[0])[0];
    sketch.dimension(Size::Distance { from: top, to: root, along: Along::Aligned }, 4.0);
    sketch.dimension(Size::Distance { from: low, to: joint, along: Along::Horizontal }, span);
    sketch.dimension(Size::Slope(stub), feeler);
    sketch.dimension(Size::FirstRadius(spots[0]), spot);
    sketch.dimension(Size::SecondRadius(spots[0]), 0.62 * spot);
    sketch.dimension(Size::Radius(holes[0]), 4.5);
    sketch.constrain(Constraint::Coincident(bead, Entity::Curve(outer[0])));
    sketch.constrain(Constraint::MidPoint(half, feelers[0]));
    let aside = sketch.constrain(Constraint::Aside { curve: lower[0], points: wings.dots.clone() });
    sketch.dimension(Size::OffsetOf(aside), edge);
    sketch.solve().map_err(Error::from)?;

    let point = |i: usize| sketch.points[i].at;
    let mirrored = |one: usize, other: usize| {
        let pairs = pulls(sketch, one).into_iter().zip(pulls(sketch, other));
        pairs.map(|(a, b)| (Vec2::new(-point(a).x, point(a).y) - point(b)).length()).fold(0.0, f64::max)
    };
    let worst = [upper, outer, lower, spots].iter().map(|p| mirrored(p[0], p[1])).fold(0.0, f64::max);
    stage.proof("Farthest a left point is from the mirror of its right one", worst, "mm", 0.0);
    let (one, two) = (pulls(sketch, upper[0]), pulls(sketch, outer[0]));
    let bends = [bend(point(one[3]), point(one[2]), point(one[1])), bend(point(two[0]), point(two[1]), point(two[2]))];
    stage.proof("Bend of the outer edge at the joint, per mm", bends[1], "", bends[0]);
    let lower_edge = segment(sketch, lower[0])?;
    let first_dot = nearest(&lower_edge, pt(sketch, wings.dots[0])).0;
    stage.proof("Way from the first dot to the edge of the lower wing", first_dot, "mm", edge);
    let start = pulls(sketch, feelers[0]);
    let out = point(start[1]) - point(start[0]);
    stage.proof("Slope of the feeler where it starts", out.y.atan2(out.x).to_degrees(), "deg", feeler.to_degrees());

    stage.step("Wings", "The solved splines become plates, with the spots and holes cut out of them.");
    let lift = |depth: f64| Frame { origin: Vec3::new(0.0, depth, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let reversed = |s: Segment| Segment { start: s.end, end: s.start, ..s };
    let (mut fore, mut hind, mut eyes, mut pips) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for side in 0..2 {
        let curve = |c: [usize; 2]| segment(sketch, c[side]);
        let (a, b, c) = (curve(upper)?, curve(outer)?, curve(lower)?);
        let close = |s: &Segment, e: &Segment| line(e.end_point(), s.start_point());
        let mut top = vec![a.clone(), b.clone(), close(&a, &b)?];
        let mut bottom = vec![c.clone(), close(&c, &c)?];
        // The outline runs one way on the right and the other way in the mirror.
        if side == 0 {
            top = top.into_iter().rev().map(reversed).collect();
            bottom = bottom.into_iter().rev().map(reversed).collect();
        }
        let eye = curve(spots)?;
        let hole = curve(holes)?;
        fore.push(raise(&mut stage.shapes, &lift(-2.1), &[border(top), border([reversed(eye.clone())])], 2.0)?);
        hind.push(raise(&mut stage.shapes, &lift(0.0), &[border(bottom), border([reversed(hole.clone())])], 2.0)?);
        let Shape::Ellipse { centre, direction, first, second, .. } = sketch.curves[spots[side]].shape else {
            return Err(Error::broken("a spot that is not an ellipse"));
        };
        let middle = pt(sketch, centre);
        let ring = border([oval(middle, direction, first - 0.2, second - 0.2)]);
        let pupil = border([reversed(oval(middle, direction, first * 0.45, second * 0.45))]);
        eyes.push(raise(&mut stage.shapes, &lift(-2.1), &[ring, pupil], 2.4)?);
        pips.push(raise(
            &mut stage.shapes,
            &lift(0.0),
            &[circle(pt(sketch, pulls(sketch, holes[side])[0]), 4.3)],
            2.3,
        )?);
    }
    stage.show("Upper wings", Look::Blue, together(&fore)?)?;
    stage.show("Lower wings", Look::Yellow, together(&hind)?)?;
    stage.show("Eye spots", Look::White, together(&eyes)?)?;
    stage.show("Red spots", Look::Red, together(&pips)?)?;

    stage.step("Body and dots", "A black body with its head and feelers, white dots and two beads on the edge.");
    let body = [oval(at(0.0, -4.0), std::f64::consts::FRAC_PI_2, 15.0, 3.6)];
    let body = raise(&mut stage.shapes, &lift(2.0), &[border(body)], 8.0)?;
    let head = raise(&mut stage.shapes, &lift(1.0), &[circle(at(0.0, 14.5), 3.4)], 6.0)?;
    stage.show("Body", Look::Black, together(&[body, head])?)?;
    let mut hairs = Vec::new();
    for feeler in feelers {
        let place = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::new(0.0, -2.0, 0.0) };
        let hair = segment(sketch, feeler)?.moved(&place).ok_or_else(|| Error::broken("a feeler"))?;
        hairs.push(wires(&mut stage.shapes, [&hair], 1.1)?);
    }
    stage.show("Feelers", Look::Black, together(&hairs)?)?;
    let mirror = |p: Vec2| Vec2::new(-p.x, p.y);
    let mut white = Vec::new();
    for &dot in &wings.dots {
        for place in [point(dot), mirror(point(dot))] {
            white.push(raise(&mut stage.shapes, &lift(-2.05), &[circle(flat(place), 1.0)], 0.8)?);
        }
    }
    stage.show("White dots", Look::White, together(&white)?)?;
    let mut beads = Vec::new();
    for place in [point(bead), mirror(point(bead))] {
        beads.push(rod(&mut stage.shapes, Vec3::new(place.x, -4.2, place.y), Vec3::new(place.x, -6.0, place.y), 1.4)?);
    }
    for place in [point(half), mirror(point(half))] {
        beads.push(rod(&mut stage.shapes, Vec3::new(place.x, -0.9, place.y), Vec3::new(place.x, -3.1, place.y), 1.6)?);
    }
    stage.show("Beads", Look::Brass, together(&beads)?)
}
