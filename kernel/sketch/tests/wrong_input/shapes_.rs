// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ready shapes and touching circles and lines.

use crate::{BAD, refused, untouched, v};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::shapes::touch::{Demand, LineDemand, centres, circles, lines};
use sketch::shapes::*;

#[test]
fn table() {
    let (o, a, b, c) = (Vec3::ZERO, v(1.0, 1.0, 0.0), v(7.0, 2.0, 0.0), v(3.0, 9.0, 0.0));
    for bad in BAD {
        let p = v(bad, 2.0, 0.0);
        untouched("line", "", |d| line(d, a, p));
        untouched("line by its middle", "", |d| line_by_middle(d, a, p));
        untouched("outline", "", |d| outline(d, &[a, b, p], true));
        untouched("rectangle", "", |d| rectangle(d, a, p));
        untouched("turned rectangle", "", |d| rectangle_turned(d, a, b, p));
        untouched("rectangle about", "", |d| rectangle_about(d, a, p));
        untouched("polygon size", "", |d| polygon(d, o, 5, Size::Inside(bad), 0.0));
        untouched("polygon on a side", "", |d| polygon_on_side(d, a, p, 5));
        untouched("circle", "", |d| circle(d, o, bad));
        untouched("circle centre", "", |d| circle(d, p, 2.0));
        untouched("circle across", "", |d| circle_across(d, a, p));
        untouched("circle through", "", |d| circle_through(d, [a, b, p]));
        untouched("arc", "", |d| arc(d, a, b, p));
        untouched("arc by centre", "", |d| arc_by_centre(d, p, a, b));
        untouched("arc swept from", "", |d| arc_swept(d, p, a, 1.0));
        untouched("arc swept by", "", |d| arc_swept(d, o, a, bad));
        untouched("arc onwards to", "", |d| arc_onwards(d, 0, v(10.0, 0.0, 0.0), p));
        untouched("arc onwards near", "", |d| arc_onwards(d, 0, p, v(14.0, 6.0, 0.0)));
        untouched("ellipse axis", "", |d| ellipse(d, o, v(bad, 0.0, 0.0), 2.0));
        untouched("ellipse minor", "", |d| ellipse(d, o, v(5.0, 0.0, 0.0), bad));
        untouched("ellipse swept", "", |d| ellipse_swept(d, o, v(5.0, 0.0, 0.0), 2.0, 0.0, bad));
        untouched("ellipse between", "", |d| ellipse_between(d, o, v(5.0, 0.0, 0.0), 2.0, [a, p]));
        untouched("conic", "", |d| conic(d, a, b, p, 0.5));
        untouched("conic fullness", "", |d| conic(d, a, b, c, bad));
        untouched("slot width", "", |d| slot(d, a, b, bad));
        untouched("slot end", "", |d| slot(d, a, p, 2.0));
        untouched("slot overall", "", |d| slot_overall(d, a, b, bad));
        untouched("slot about", "", |d| slot_about(d, a, p, 2.0));
        untouched("slot along", "", |d| slot_along(d, a, b, p, 2.0));
        untouched("bent slot angle", "", |d| slot_bent(d, o, a, bad, 0.5));
        untouched("bent slot width", "", |d| slot_bent(d, o, a, 1.0, bad));
    }
    untouched("outline of nothing", "needs", |d| outline(d, &[], true));
    untouched("outline of one place twice", "side", |d| outline(d, &[a, a], false));
    untouched("no length", "length", |d| line(d, a, a));
    untouched("two sides", "2 sides", |d| polygon(d, o, 2, Size::Inside(3.0), 0.0));
    untouched("no side", "0 sides", |d| polygon(d, o, 0, Size::Inside(3.0), 0.0));
    untouched("too many sides", "sides", |d| polygon(d, o, u32::MAX, Size::Inside(3.0), 0.0));
    untouched("radius 0", "radius", |d| circle(d, o, 0.0));
    untouched("radius below 0", "radius", |d| circle(d, o, -2.0));
    untouched("three places in a line", "line", |d| circle_through(d, [o, a, v(2.0, 2.0, 0.0)]));
    untouched("the same place twice", "distance", |d| arc(d, a, a, b));
    untouched("arc of no curve", "99", |d| arc_onwards(d, 99, a, b));
    untouched("ellipse out of the plane", "plane", |d| ellipse(d, o, v(5.0, 0.0, 1.0), 2.0));
    untouched("ellipse like a line", "million", |d| ellipse(d, o, v(1000.0, 0.0, 0.0), 2e-4));
    untouched("fullness 1", "fullness", |d| conic(d, a, b, c, 1.0));
    untouched("slot as wide as long", "longer", |d| slot_overall(d, o, v(2.0, 0.0, 0.0), 2.0));
    untouched("slot too wide", "inner", |d| slot_bent(d, o, a, 1.0, 100.0));
}

#[test]
fn touching() {
    let straight = Segment { curve: Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }, start: 0.0, end: 10.0 };
    let frame = Frame { origin: v(3.0, 8.0, 0.0), ..Frame::WORLD };
    let ring = Segment { curve: Curve::Circle { frame, radius: 2.0 }, start: 0.0, end: 6.0 };
    let (on, round) = (Demand::Touches(&straight), Demand::Touches(&ring));
    for bad in BAD {
        refused("radius", circles(&[on, round, Demand::Radius(bad)]), "");
        refused("passing", circles(&[on, Demand::Passes(v(bad, 1.0, 0.0)), Demand::Radius(2.0)]), "number");
        refused("centre", circles(&[on, Demand::Centre(v(bad, 3.0, 0.0))]), "number");
        refused("reach", centres(&on, &round, bad), "reach");
        refused("centres through", centres(&Demand::Passes(v(bad, 1.0, 0.0)), &round, 30.0), "number");
        let through = [LineDemand::Touches(&ring), LineDemand::Passes(v(bad, 1.0, 0.0))];
        refused("tangent through", lines(&through), "number");
    }
    refused("no demands", circles(&[]), "three");
    refused("radius 0", circles(&[on, round, Demand::Radius(0.0)]), "radius");
    refused("no lines asked", lines(&[]), "");
    let nothing = Segment { end: 0.0, ..straight.clone() };
    refused("a curve without length", circles(&[Demand::Touches(&nothing), round, Demand::Radius(1.0)]), "length");
}
