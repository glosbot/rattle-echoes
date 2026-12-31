// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and the tools for them.

use crate::kit::*;
use geom::crossing::{Area, curve_and_curve, curve_and_surface, surfaces};
use geom::curve_tools::{Extend, Shape, near};
use geom::{Conic, Curve, Frame, Helix, Hyperbola, Parabola, Segment, Spline};
use num::{Matrix, Vec3};

fn good() -> Vec<(&'static str, Segment)> {
    vec![
        ("line", line(v(0.0, 0.0, 0.0), v(10.0, 0.0, 0.0))),
        ("arc", circle(5.0, 0.0, 2.0)),
        ("wave", of_spline(wave())),
    ]
}

/// Each function with wrong numbers and with curves that are none.
pub fn rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    macro_rules! row {
        ($name:expr, $call:expr) => {
            rows.push(($name.to_string(), Box::new(move || $call)))
        };
    }
    for (name, bad) in bad_segments() {
        macro_rules! each {
            ($what:literal, $call:expr) => {{
                let s = bad.clone();
                let f: fn(Segment) -> Option<String> = $call;
                row!(format!("{} {}", $what, name), f(s.clone()))
            }};
        }
        each!("cut", |s| error(s.cut(0.2, 0.4)));
        each!("split", |s| error(s.split(&[0.5])));
        each!("starting_at", |s| error(s.starting_at(0.5)));
        each!("extension", |s| error(s.extension(true, 1.0, Extend::Straight)));
        each!("extended", |s| error(s.extended(true, 1.0, Extend::Natural)));
        each!("extension_to", |s| error(s.extension_to(true, v(20.0, 1.0, 0.0), 1)));
        each!("at_length", |s| error(s.at_length(0.5)));
        each!("evenly", |s| error(s.evenly(5)));
        each!("every", |s| error(s.every(0.5)));
        each!("polyline", |s| error(s.polyline(0.1, 0.1)));
        each!("offset", |s| error(s.offset(Vec3::Z, 0.1, 0.001)));
        each!("special_places", |s| error(s.special_places()));
        each!("without_weights", |s| error(s.without_weights(0.001)));
        each!("moved", |s| {
            s.moved(&Matrix::IDENTITY);
            None
        });
        each!("near_curve", |s| error(near(Shape::Curve(&s), Shape::Curve(&of_spline(wave())))));
        each!("near_surface", |s| error(near(
            Shape::Surface(&spline_surface(), [0.0, 1.0, 0.0, 1.0]),
            Shape::Curve(&s)
        )));
        each!("crossing", |s| error(curve_and_curve(&s, &of_spline(wave()))));
        each!("crossing_surface", |s| error(curve_and_surface(&s, &Area::whole(spline_surface()))));
        each!("joined", |s| error(Spline::joined(&[s], 0.01)));
    }
    for (name, segment) in good() {
        for bad in NUMBERS {
            macro_rules! each {
                ($what:literal, $call:expr) => {{
                    let s = segment.clone();
                    let f: fn(Segment, f64) -> Option<String> = $call;
                    row!(format!("{} {} {:e}", $what, name, bad), f(s.clone(), bad))
                }};
            }
            each!("cut", |s, x| error(s.cut(x, 0.4)));
            each!("split", |s, x| error(s.split(&[x])));
            each!("starting_at", |s, x| error(s.starting_at(x)));
            each!("extension", |s, x| error(s.extension(true, x, Extend::Straight)));
            each!("extension_natural", |s, x| error(s.extension(true, x, Extend::Natural)));
            each!("extension_to", |s, x| error(s.extension_to(true, v(x, 1.0, 0.0), 1)));
            each!("extension_order", |s, x| error(s.extension_to(true, v(20.0, 1.0, 0.0), x as usize)));
            each!("at_length", |s, x| error(s.at_length(x)));
            each!("evenly", |s, x| error(s.evenly(x as usize)));
            each!("every", |s, x| error(s.every(x)));
            each!("polyline", |s, x| error(s.polyline(x, 0.1)));
            each!("polyline_angle", |s, x| error(s.polyline(0.1, x)));
            each!("offset", |s, x| error(s.offset(Vec3::Z, x, 0.001)));
            each!("offset_limit", |s, x| error(s.offset(Vec3::Z, 0.1, x)));
            each!("offset_normal", |s, x| error(s.offset(v(x, 0.0, 0.0), 0.1, 0.001)));
            each!("without_weights", |s, x| error(s.without_weights(x)));
            each!("curve_bend", |s, x| error(s.curve.bend(x)));
            each!("nearest", |s, x| {
                let _ =
                    (s.nearest(v(x, 0.0, 0.0)), s.curve.nearest(v(0.0, x, 0.0)), s.curve.point(x), s.curve.tangent(x));
                None
            });
            each!("all_derivatives", |s, x| {
                let _ = s.curve.all_derivatives(x, 3);
                None
            });
        }
        let s = segment.clone();
        row!(format!("extended_until {name}"), {
            let plane = Area::whole(geom::Surface::Plane { frame: Frame::WORLD });
            error(s.extended_until(true, f64::NAN, Extend::Straight, &plane))
        });
    }
    let w = wave();
    for bad in NUMBERS {
        macro_rules! sp {
            ($what:literal, $call:expr) => {{
                let s = w.clone();
                let f: fn(Spline, f64) -> Option<String> = $call;
                row!(format!("{} {:e}", $what, bad), f(s.clone(), bad))
            }};
        }
        sp!("with_domain", |s, x| error(s.with_domain(x, 1.0)));
        sp!("with_domain_last", |s, x| error(s.with_domain(0.0, x)));
        sp!("pulled", |s, x| error(s.pulled(x, Vec3::ZERO, 0, 4)));
        sp!("pulled_to", |s, x| error(s.pulled(0.5, v(x, 0.0, 0.0), 0, 4)));
        sp!("pulled_first", |s, x| error(s.pulled(0.5, Vec3::ZERO, x as usize, 4)));
        sp!("without_knots", |s, x| error(s.without_knots(x)));
        sp!("without_knot", |s, x| error(s.without_knot(x, 1, 0.1)));
        sp!("without_knot_times", |s, x| error(s.without_knot(0.5, x as usize, 0.1)));
        sp!("lowered", |s, x| error(s.lowered(x as usize, 0.1)));
        sp!("lowered_tolerance", |s, x| error(s.lowered(2, x)));
        sp!("simpler", |s, x| error(s.simpler(x)));
        sp!("most_apart", |s, x| {
            let mut other = s.clone();
            other.points[1] = v(x, 0.0, 0.0);
            error(s.most_apart(&other))
        });
        sp!("smooth_pieces", |s, x| error(s.smooth_pieces(x)));
        sp!("near_points", |_, x| error(Spline::near_points(
            &[v(0.0, 0.0, 0.0), v(x, 1.0, 0.0), v(2.0, 0.0, 0.0)],
            false,
            [None, None],
            0.1
        )));
        sp!("near_points_tolerance", |s, x| error(Spline::near_points(&s.points, false, [None, None], x)));
        sp!("near_points_end", |s, x| error(Spline::near_points(&s.points, false, [Some(v(x, 0.0, 0.0)), None], 0.1)));
        sp!("through", |s, x| error(Spline::through(&s.points, Some(v(x, 0.0, 0.0)), None)));
        sp!("through_point", |_, x| error(Spline::through(&[v(0.0, 0.0, 0.0), v(x, 1.0, 0.0)], None, None)));
        sp!("through_closed", |_, x| error(Spline::through_closed(&[
            v(0.0, 0.0, 0.0),
            v(x, 1.0, 0.0),
            v(2.0, 0.0, 0.0)
        ])));
        sp!("through_with", |s, x| error(Spline::through_with(&s.points, false, &[Some(v(x, 0.0, 0.0))])));
        sp!("through_at", |s, x| error(Spline::through_at(&s.points, &[0.0, x, 2.0, 3.0, 4.0], &[])));
        sp!("fitted", |_, x| error(Spline::fitted(
            &[v(0.0, 0.0, 0.0), v(x, 1.0, 0.0), v(2.0, 0.0, 0.0)],
            false,
            [None, None]
        )));
        sp!("follows", |s, x| error(Spline::follows(&s.points, false, [Some(v(x, 0.0, 0.0)), None])));
        sp!("along_last", |_, x| error(Spline::along(x, &[0.0, 1.0], 0.001, &|t| Ok(v(t, t * t, 0.0)))));
        sp!("along_stops", |_, x| error(Spline::along(1.0, &[0.0, x, 1.0], 0.001, &|t| Ok(v(t, t * t, 0.0)))));
        sp!("along_limit", |_, x| error(Spline::along(1.0, &[0.0, 1.0], x, &|t| Ok(v(t, t * t, 0.0)))));
        sp!("along_place", |_, x| error(Spline::along(1.0, &[0.0, 1.0], 0.001, &move |t| Ok(v(x, t, 0.0)))));
        sp!("circle_through", |_, x| error(Curve::circle_through([
            v(x, 0.0, 0.0),
            v(0.0, 1.0, 0.0),
            v(1.0, 0.0, 0.0)
        ])));
        sp!("ellipse_through", |_, x| error(Curve::ellipse_through(Vec3::ZERO, v(x, 0.0, 0.0), v(0.0, 1.0, 0.0))));
        sp!("arc_through", |_, x| error(Segment::arc_through([v(x, 0.0, 0.0), v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0)])));
        sp!("arc_from", |_, x| error(Segment::arc_from(Vec3::ZERO, v(x, 0.0, 0.0), v(1.0, 1.0, 0.0))));
        sp!("arc_from_end", |_, x| error(Segment::arc_from(Vec3::ZERO, Vec3::X, v(x, 1.0, 0.0))));
        // Conics
        sp!("parabola", |_, x| error(Parabola::new(Frame::WORLD, x)));
        sp!("parabola_from_focus", |_, x| error(Parabola::from_focus(Vec3::ZERO, Vec3::Y, v(x, 0.0, 0.0))));
        sp!("parabola_piece", |_, x| error(Parabola::new(Frame::WORLD, 1.0).and_then(|p| p.piece(x, 1.0))));
        sp!("parabola_values", |_, x| {
            let p = Parabola::new(Frame::WORLD, 1.0).expect("a parabola");
            let _ =
                (p.point(x), p.derivatives(x), p.nearest(v(x, 0.0, 0.0)), p.length(x, 1.0), p.focus(), p.directrix());
            None
        });
        sp!("hyperbola", |_, x| error(Hyperbola::new(Frame::WORLD, x, 1.0)));
        sp!("hyperbola_minor", |_, x| error(Hyperbola::new(Frame::WORLD, 1.0, x)));
        sp!("hyperbola_from_centre", |_, x| error(Hyperbola::from_centre(
            Vec3::ZERO,
            v(x, 0.0, 0.0),
            v(3.0, 1.0, 0.0)
        )));
        sp!("hyperbola_piece", |_, x| error(Hyperbola::new(Frame::WORLD, 1.0, 1.0).and_then(|p| p.piece(x, 1.0))));
        sp!("hyperbola_values", |_, x| {
            let h = Hyperbola::new(Frame::WORLD, 2.0, 1.0).expect("a hyperbola");
            let _ = (h.point(x), h.derivatives(x), h.nearest(v(x, 0.0, 0.0)), h.length(x, 1.0), h.foci(), h.focal());
            let _ = (h.eccentricity(), h.directrices(), h.asymptotes(), h.other_branch(), h.conjugate());
            None
        });
        sp!("conic_rho", |_, x| error(Conic::new(Vec3::ZERO, v(1.0, 1.0, 0.0), v(2.0, 0.0, 0.0), x)));
        sp!("conic_apex", |_, x| error(Conic::new(Vec3::ZERO, v(x, 1.0, 0.0), v(2.0, 0.0, 0.0), 0.5)));
        sp!("conic_through", |_, x| error(Conic::through(
            Vec3::ZERO,
            v(1.0, 1.0, 0.0),
            v(2.0, 0.0, 0.0),
            v(x, 0.5, 0.0)
        )));
        sp!("conic_whole", |_, x| error(Conic::new(Vec3::ZERO, v(1.0, 1.0, 0.0), v(2.0, 0.0, 0.0), x).and_then(|c| {
            let _ = (c.shoulder(), c.segment());
            c.whole()
        })));
        // Helices
        sp!("helix_radius", |_, x| error(Helix::cylinder(Frame::WORLD, x, 1.0, 2.0).and_then(|h| h.segment(0.001))));
        sp!("helix_pitch", |_, x| error(Helix::cylinder(Frame::WORLD, 1.0, x, 2.0).and_then(|h| h.segment(0.001))));
        sp!("helix_turns", |_, x| error(Helix::cylinder(Frame::WORLD, 1.0, 1.0, x).and_then(|h| h.segment(0.001))));
        sp!("helix_limit", |_, x| error(Helix::cylinder(Frame::WORLD, 1.0, 1.0, 2.0).and_then(|h| h.segment(x))));
        sp!("helix_height", |_, x| error(Helix::of_height(Frame::WORLD, 1.0, x, 2.0)));
        sp!("helix_cone", |_, x| error(Helix::cone(Frame::WORLD, 5.0, x, [1.0, 1.0], 2.0)));
        sp!("spiral", |_, x| error(Helix::spiral(Frame::WORLD, 5.0, [x, x], 2.0).and_then(|h| h.segment(0.001))));
        sp!("helix_values", |_, x| {
            let h = Helix::cylinder(Frame::WORLD, 1.0, 1.0, 2.0).expect("a helix");
            let _ = (h.point(x), h.radius_at(x), h.height_at(x), h.length(x, 1.0), h.other_hand(), h.end(), h.height());
            None
        });
        sp!("surfaces_tolerance", |_, x| {
            let ball = Area::whole(geom::Surface::Sphere { frame: Frame::WORLD, radius: 5.0 });
            let plane = Area::whole(geom::Surface::Plane { frame: Frame::WORLD });
            error(surfaces(&ball, &plane, x))
        });
    }
    rows.push(("joined_none".into(), Box::new(|| error(Spline::joined(&[], 0.1)))));
    rows.push(("from_beziers_none".into(), Box::new(|| error(Spline::from_beziers(&[])))));
    rows.push(("through_none".into(), Box::new(|| error(Spline::through(&[], None, None)))));
    rows.push(("through_twice".into(), Box::new(|| error(Spline::through(&[Vec3::X, Vec3::X], None, None)))));
    rows.push(("through_closed_twice".into(), Box::new(|| error(Spline::through_closed(&[Vec3::X; 3])))));
    rows.push(("fitted_none".into(), Box::new(|| error(Spline::fitted(&[], false, [None, None])))));
    rows.push(("fitted_twice".into(), Box::new(|| error(Spline::fitted(&[Vec3::X; 4], false, [None, None])))));
    rows.push(("near_points_none".into(), Box::new(|| error(Spline::near_points(&[], false, [None, None], 0.1)))));
    rows.push((
        "near_points_twice".into(),
        Box::new(|| error(Spline::near_points(&[Vec3::X; 5], true, [None, None], 0.1))),
    ));
    rows.push(("follows_none".into(), Box::new(|| error(Spline::follows(&[], false, [None, None])))));
    rows.push(("along_none".into(), Box::new(|| error(Spline::along(1.0, &[], 0.001, &|t| Ok(v(t, 0.0, 0.0)))))));
    rows.push(("arc_through_same".into(), Box::new(|| error(Segment::arc_through([Vec3::X, Vec3::X, Vec3::Y])))));
    rows
}
