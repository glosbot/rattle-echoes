// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts along rails and centre lines. The volumes are calculated by hand from the rules in `skin/guide.rs`,
//! `rails.rs` and `centre.rs`.

use crate::shapes::*;
use body::{Body, Shapes, measure};
use feature::{Loft, Section, loft};
use geom::{Curve, Frame, Segment};
use num::{Fault, Result, Vec3};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

type Place = (Frame, Vec<Border>);

fn guided(shapes: &mut Shapes, places: &[Place], rails: &[Vec<Segment>], centre: Option<&[Segment]>) -> Result<Body> {
    let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
    let solid = places.iter().flat_map(|(_, borders)| borders).all(|border| border.len() != 1 || !is_line(border));
    loft(shapes, &Loft { sections: &sections, rails, centre_line: centre, closed: false, solid })
}

fn is_line(border: &Border) -> bool {
    matches!(border[0].1.curve, Curve::Line { .. })
}

/// The loft, sound and with every rail on its skin.
fn good(shapes: &mut Shapes, places: &[Place], rails: &[Vec<Segment>], centre: Option<&[Segment]>) -> Body {
    let body = guided(shapes, places, rails, centre).expect("a loft with good guides");
    sound(shapes, &body);
    for rail in rails.iter().flatten() {
        for i in 0..=20 {
            let point = rail.curve.point(rail.start + (rail.end - rail.start) * f64::from(i) / 20.0);
            let off = |surface: &geom::Surface| surface.nearest(point).distance.abs();
            let off = shapes.surfaces.iter().map(off).fold(f64::INFINITY, f64::min);
            assert!(off < 3e-5, "a rail is {off} mm off the skin");
        }
    }
    body
}

/// The loft has this volume, measured on its surfaces. They follow the guides within 0.00001 mm.
fn holds(places: &[Place], rails: &[Vec<Segment>], centre: Option<&[Segment]>, exact: f64) {
    let mut shapes = Shapes::default();
    let body = good(&mut shapes, places, rails, centre);
    near(measure(&shapes, &body).expect("closed").volume, exact, 1e-5 * exact);
}

/// Half the height of the lofts here, and the radius of their bulged rails.
const HALF: f64 = 4.0;
const BEND: f64 = 8.0;

/// An arc from a point on the floor to the height 8, which bulges in the direction of the point.
fn bulged(from: Vec3) -> Vec<Segment> {
    let out = from.unit().expect("a point beside the axis");
    let middle = from + Vec3::Z * HALF - out * (BEND * BEND - HALF * HALF).sqrt();
    let frame = Frame::new(middle, out.cross(Vec3::Z), out).expect("a frame");
    let angle = (HALF / BEND).asin();
    let arc = Segment { curve: Curve::Circle { frame, radius: BEND }, start: -angle, end: angle };
    let rail = if (arc.start_point() - from).length() < 1e-9 { arc } else { arc.reversed() };
    assert!((rail.start_point() - from).length() < 1e-9);
    vec![rail]
}

fn up(from: Vec3) -> Vec<Segment> {
    vec![line(from, from + Vec3::Z * (2.0 * HALF))]
}

/// The bulge of an arc at a height over its middle has these integrals over the height: of itself and of its square.
fn bulge() -> [f64; 2] {
    let low = (BEND * BEND - HALF * HALF).sqrt();
    // The area under the arc, from the triangle and the sector
    let area = HALF * low + BEND * BEND * (HALF / BEND).asin();
    let square = 2.0 * (BEND * BEND * HALF - HALF * HALF * HALF / 3.0);
    let long = 2.0 * HALF;
    [area - low * long, square - 2.0 * low * area + low * low * long]
}

#[test]
fn rails_that_the_loft_follows_anyway_change_nothing() {
    let round = [(at(0.0), vec![circle(Vec3::ZERO, 5.0)]), (at(8.0), vec![circle(Vec3::ZERO, 5.0)])];
    let mut shapes = Shapes::default();
    good(&mut shapes, &round, &[up(v(5.0, 0.0)), up(v(0.0, 5.0))], None);
    assert_eq!(kinds(&shapes), [2, 1, 0, 0, 0, 0]);
    let mut shapes = Shapes::default();
    let square = [(at(0.0), vec![square(5.0)]), (at(8.0), vec![square(5.0)])];
    good(&mut shapes, &square, &[up(v(5.0, 5.0)), up(v(1.0, -5.0))], None);
    assert_eq!(kinds(&shapes)[5], 0);
    let mut shapes = Shapes::default();
    good(&mut shapes, &square, &[], Some(&up(Vec3::ZERO)));
    assert_eq!(kinds(&shapes), [6, 0, 0, 0, 0, 0]);
}

#[test]
fn round_sections_stay_round_between_even_rails() {
    let [once, twice] = bulge();
    let round = [(at(0.0), vec![circle(Vec3::ZERO, 5.0)]), (at(8.0), vec![circle(Vec3::ZERO, 5.0)])];
    let rail = |angle: f64| bulged(v(5.0 * angle.cos(), 5.0 * angle.sin()));
    // The radius is 5 and the bulge
    let barrel = PI * (25.0 * 8.0 + 10.0 * once + twice);
    for (count, turn) in [(3, 0.0), (4, 0.3), (6, 0.0)] {
        let rails: Vec<Vec<Segment>> =
            (0..count).map(|i| rail(turn + f64::from(i) / f64::from(count) * 2.0 * PI)).collect();
        holds(&round, &rails, None, barrel);
    }
    // Two rails stretch only from one to the other, so the outline becomes an ellipse
    let egg = PI * 5.0 * (5.0 * 8.0 + once);
    holds(&round, &[rail(0.4), rail(0.4 + PI)], None, egg);
    // One rail takes all with it
    holds(&round, &[rail(2.0)], None, PI * 200.0);
}

#[test]
fn flat_sides_stay_straight_between_rails_on_corners() {
    let [once, twice] = bulge();
    let sections = [(at(0.0), vec![square(5.0)]), (at(8.0), vec![square(5.0)])];
    let corners = [v(5.0, 5.0), v(-5.0, 5.0), v(-5.0, -5.0), v(5.0, -5.0)];
    // The half diagonal is 5√2 and the bulge, and the area twice its square
    let half = 50.0_f64.sqrt();
    let exact = 2.0 * (50.0 * 8.0 + 2.0 * half * once + twice);
    holds(&sections, &corners.map(bulged), None, exact);
    // One corner alone, two sides stay planes. The volume is the integral of z dx dy over the two bent sides and the
    // top, where the bulged corner rises evenly by the length of its arc and the others evenly by height
    let mut shapes = Shapes::default();
    let rails = [bulged(corners[0]), up(corners[1]), up(corners[2]), up(corners[3])];
    let body = good(&mut shapes, &sections, &rails, None);
    // The bent sides have 160 mm² and follow the rails within 0.00001 mm
    near(measure(&shapes, &body).expect("closed").volume, 840.740_876, 160.0 * 1e-5);
    assert_eq!(kinds(&shapes), [4, 0, 0, 0, 0, 2]);
}

#[test]
fn a_rail_can_lie_anywhere_on_a_side_and_runs_either_way() {
    let sections = [(at(0.0), vec![square(5.0)]), (at(4.0), vec![square(4.0)]), (at(8.0), vec![square(5.0)])];
    let points = |y: f64, x: f64| [v(5.0 * x, y), Vec3::new(4.0 * x, y, 4.0), Vec3::new(5.0 * x, y, 8.0)];
    let (one, two) = (points(1.0, 1.0), points(-2.0, -1.0));
    let rails = [vec![spline(&one, None)], vec![spline(&two, None).reversed()]];
    let mut shapes = Shapes::default();
    let body = good(&mut shapes, &sections, &rails, None);
    let plain = through(&mut Shapes::default(), &sections, false, true).expect("the loft without rails");
    near(volume(&body), volume(&plain), 0.01 * volume(&plain));
    // The sections themselves stay as they are
    for corner in [v(5.0, 5.0), Vec3::new(4.0, -4.0, 4.0), Vec3::new(-5.0, 5.0, 8.0)] {
        assert!(body.mesh.points.iter().any(|p| (*p - corner).length() < 1e-9), "{corner:?} is gone");
    }
}

#[test]
fn rails_say_where_a_round_section_goes_on_from_corners() {
    let sections = [(at(0.0), vec![square(5.0)]), (at(8.0), vec![circle(Vec3::ZERO, 3.0)])];
    let turned = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        Vec3::new(3.0 * cos, 3.0 * sin, 8.0)
    };
    // The circle is turned by a tenth of a turn less than it would be without rails
    let rail = |corner: Vec3, angle: f64| vec![line(corner, turned(angle))];
    let rails = [rail(v(5.0, 5.0), 0.15), rail(v(-5.0, -5.0), 0.15 + PI)];
    let body = good(&mut Shapes::default(), &sections, &rails, None);
    for angle in [0.15, 0.15 + FRAC_PI_2, 0.15 + PI] {
        assert!(body.mesh.points.iter().any(|p| (*p - turned(angle)).length() < 1e-6), "no line ends at {angle}");
    }
}

#[test]
fn rails_reach_a_point_and_open_outlines() {
    // Quarters of circles from the edge to the tip make half a ball
    let sections = [(at(0.0), vec![circle(Vec3::ZERO, 8.0)]), (at(8.0), vec![])];
    let rails = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y].map(|out| {
        let frame = Frame::new(Vec3::ZERO, out.cross(Vec3::Z), out).expect("a frame");
        vec![Segment { curve: Curve::Circle { frame, radius: 8.0 }, start: 0.0, end: FRAC_PI_2 }]
    });
    holds(&sections, &rails, None, PI * 512.0 * 2.0 / 3.0);
    // A strip of a surface with a rail on each edge
    let open = |z: f64| (at(z), vec![border(vec![line(v(-3.0, 0.0), v(3.0, 0.0))])]);
    let mut shapes = Shapes::default();
    let rails = [bulged(v(3.0, 0.0)), bulged(v(-3.0, 0.0))];
    let body = good(&mut shapes, &[open(0.0), open(8.0)], &rails, None);
    let area = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        (b - a).cross(c - a).length() / 2.0
    };
    let exact = 6.0 * 8.0 + 2.0 * bulge()[0];
    near(body.mesh.triangles.iter().map(area).sum(), exact, 0.0005 * exact);
}

/// The arc around the y axis through x = 10, from the floor on.
fn arc(angle: f64) -> [Segment; 1] {
    let frame = Frame::new(Vec3::X * 10.0, Vec3::Y, -Vec3::X).expect("a frame");
    [Segment { curve: Curve::Circle { frame, radius: 10.0 }, start: 0.0, end: angle }]
}

/// The place across an arc behind an angle.
fn across(angle: f64) -> Frame {
    let [arc] = arc(angle);
    let way = Vec3::new(angle.sin(), 0.0, angle.cos());
    Frame::new(arc.end_point(), way, Vec3::Y).expect("a frame")
}

#[test]
fn along_a_centre_line_the_outline_stands_across() {
    // The middles of the circles lie on the line, so the content is that of the straight body
    let along = arc(2.0);
    let round = |angle: f64, radius: f64| (across(angle), vec![circle(Vec3::ZERO, radius)]);
    holds(&[round(0.0, 2.0), round(2.0, 2.0)], &[], Some(&along), 4.0 * PI * 20.0);
    let horn = [round(0.0, 3.0), round(2.0, 1.0)];
    let exact = PI * 20.0 * (9.0 + 3.0 + 1.0) / 3.0;
    holds(&horn, &[], Some(&along), exact);
    // The line runs the other way, begins earlier and ends later
    let [Segment { curve, .. }] = arc(2.0);
    let long = [Segment { curve, start: 2.3, end: -0.2 }];
    holds(&horn, &[], Some(&long), exact);
    // To a point, and through three sections
    let thorn = [round(0.0, 3.0), (across(2.0), vec![])];
    holds(&thorn, &[], Some(&along), PI * 20.0 * 9.0 / 3.0);
    let three = [round(0.0, 2.0), round(0.7, 2.0), round(2.0, 2.0)];
    holds(&three, &[], Some(&along), 4.0 * PI * 20.0);
}

#[test]
fn guides_that_lead_elsewhere_are_refused() {
    let sections = [(at(0.0), vec![square(5.0)]), (at(8.0), vec![square(5.0)])];
    let (one, two) = (up(v(5.0, 5.0)), up(v(-5.0, 5.0)));
    let short = vec![line(v(5.0, 5.0), Vec3::new(5.0, 5.0, 7.0))];
    let beside = vec![line(v(5.0, 5.0), Vec3::new(5.1, 5.0, 8.0))];
    let gap =
        vec![line(v(5.0, 5.0), Vec3::new(5.0, 5.0, 3.0)), line(Vec3::new(5.0, 5.0, 4.0), Vec3::new(5.0, 5.0, 8.0))];
    let side = vec![line(v(1.0, 5.0), Vec3::new(5.0, 1.0, 8.0))];
    let check = |places: &[Place], rails: &[Vec<Segment>], centre: Option<&[Segment]>, fault: Fault, words: &str| {
        let error = guided(&mut Shapes::default(), places, rails, centre).unwrap_err();
        assert!(error.fault == fault && error.to_string().contains(words), "{error:?} instead of {words}");
    };
    let refused = Fault::Refused;
    check(&sections, &[short.clone()], None, refused, "rail 1 does not reach section 2");
    check(&sections, &[one.clone(), beside], None, refused, "rail 2 misses section 2 by 0.1");
    check(&sections, &[one.clone(), two.clone(), one.clone()], None, refused, "two rails meet");
    check(&sections, &[gap], None, refused, "rail 1 is open");
    check(&sections, &[vec![]], None, refused, "rail 1 has no curves");
    check(&sections, &[one.clone()], Some(&two), refused, "either rails or a centre line");
    check(&sections, &[], Some(&short), refused, "the centre line does not reach section 2");
    check(&sections, &[side], None, Fault::Missing, "from one curve of the outline to another");
}

/// These were missing once.
#[test]
fn a_corner_in_a_rail_and_a_rail_beside_a_hole() {
    let sections = [(at(0.0), vec![square(5.0)]), (at(8.0), vec![square(5.0)])];
    let there = Vec3::new(6.0, 6.0, 4.0);
    let bent = vec![line(v(5.0, 5.0), there), line(there, Vec3::new(5.0, 5.0, 8.0))];
    // One rail only pushes the outline, so every cut across keeps its area
    holds(&sections, &[bent.clone()], None, 800.0);
    let ring = |z: f64| (at(z), vec![square(5.0), reversed(&circle(Vec3::ZERO, 1.0))]);
    holds(&[ring(0.0), ring(8.0)], &[bent], None, (100.0 - PI) * 8.0);
    holds(&[ring(0.0), ring(8.0)], &[up(v(5.0, 5.0))], None, (100.0 - PI) * 8.0);
}
