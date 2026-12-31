// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What is refused, and with which words.

use crate::kit::*;
use geom::crossing::{Area, curve_and_curve, curve_and_surface, surfaces};
use geom::curve_tools::{Extend, Shape, near};
use geom::patches::{Blend, Inside, Limits, as_spline, bend, coons, filled, joined, near_points, offset, through_net};
use geom::{Conic, Curve, Ends, Frame, Helix, Hyperbola, Parabola, Segment, Spline, SplineSurface, Surface, Way};
use num::Vec3;

/// The name, the text of the error if there was one, and the word that it has to contain (empty: accepted).
type Row = (&'static str, Option<String>, &'static str);

fn frame_error(frame: Frame) -> Option<String> {
    frame.check().err().map(str::to_string)
}

pub fn rows() -> Vec<Row> {
    let arc = || circle(5.0, 0.0, 2.0);
    let w = || of_spline(wave());
    let broken = |name: &str| bad_segments().into_iter().find(|b| b.0 == name).expect("a bad curve").1;
    let surface = |name: &str| bad_surfaces().into_iter().find(|b| b.0 == name).expect("a bad surface").1;
    let ball = || Area::whole(Surface::Sphere { frame: Frame::WORLD, radius: 5.0 });
    let plane = || Area::whole(Surface::Plane { frame: Frame::WORLD });
    let three = [Vec3::ZERO, v(NAN, 1.0, 0.0), v(2.0, 0.0, 0.0)];
    let way = Way::even(4, 0.0, 1.0, Ends::Open);
    vec![
        // Frames
        ("frame check nan", frame_error(Frame { origin: v(NAN, 0.0, 0.0), ..Frame::WORLD }), "frame"),
        ("frame check flat", frame_error(Frame { x: Vec3::ZERO, ..Frame::WORLD }), "axis"),
        // Crossings
        ("surfaces tolerance", error(surfaces(&ball(), &plane(), INF)), "tolerance"),
        ("surfaces tiny tolerance", error(surfaces(&ball(), &plane(), 1e-12)), "tolerance"),
        ("surfaces two endless", error(surfaces(&plane(), &Area::whole(surface("zero_radius")), 1e-6)), "radius"),
        ("curve and curve", error(curve_and_curve(&broken("nan_point"), &w())), "not a number"),
        ("curve and curve turns", error(curve_and_curve(&circle(1.0, 0.0, 1e300), &w())), "turns"),
        ("curve and surface", error(curve_and_surface(&w(), &Area::whole(surface("no_knots")))), "knots"),
        ("near curve", error(near(Shape::Curve(&broken("degree_1000")), Shape::Point(Vec3::ZERO))), "degree"),
        (
            "near surface",
            error(near(Shape::Surface(&surface("no_points"), [0.0, 1.0, 0.0, 1.0]), Shape::Curve(&w()))),
            "points",
        ),
        // Pieces of curves
        ("cut outside", error(arc().cut(0.5, 7.0)), "leaves the curve"),
        ("cut same", error(arc().cut(0.5, 0.5)), "two different ends"),
        ("cut broken", error(broken("few_points").cut(0.2, 0.4)), "points"),
        ("split nan", error(arc().split(&[NAN])), "outside"),
        ("split nothing", error(arc().split(&[])), ""),
        ("starting_at open", error(arc().starting_at(1.0)), "closed"),
        ("at_length longer", error(arc().at_length(1e300)), "only"),
        ("at_length nan", error(arc().at_length(NAN)), "only"),
        ("at_length broken", error(broken("no_knots").at_length(0.1)), "knots"),
        ("evenly one", error(arc().evenly(1)), "two or more"),
        ("evenly too many", error(arc().evenly(usize::MAX)), "million"),
        ("evenly weight", error(broken("negative_weight").evenly(3)), "weight"),
        ("every zero", error(arc().every(0.0)), "step"),
        ("every tiny", error(arc().every(1e-300)), "step"),
        ("polyline zero", error(arc().polyline(0.0, 0.1)), "above 0"),
        ("polyline tiny", error(arc().polyline(1e-300, 0.1)), "too fine"),
        ("polyline tiny angle", error(arc().polyline(0.1, 1e-300)), "too fine"),
        ("polyline whole", error(arc().polyline(1e300, 3.0)), ""),
        ("extension zero", error(arc().extension(true, 0.0, Extend::Straight)), "above 0"),
        ("extension far", error(arc().extension(true, 1e300, Extend::Natural)), "turns"),
        ("extension broken", error(broken("flat_frame").extension(true, 1.0, Extend::Straight)), "frame"),
        ("extension_to nan", error(arc().extension_to(true, v(NAN, 0.0, 0.0), 1)), "not a number"),
        ("offset broken", error(broken("zero_radius").offset(Vec3::Z, 0.1, 0.001)), "radius"),
        ("offset normal", error(w().offset(Vec3::ZERO, 0.1, 0.001)), "normal"),
        ("offset distance", error(w().offset(Vec3::Z, NAN, 0.001)), "distance"),
        ("special places", error(broken("nan_origin").special_places()), "line"),
        ("without_weights", error(arc().without_weights(0.0)), "limit"),
        ("joined none", error(Spline::joined(&[], 0.1)), "no curve"),
        ("joined broken", error(Spline::joined(&[broken("inf_end")], 0.1)), "end of a curve"),
        ("curve bend", error(Curve::Line { origin: Vec3::ZERO, direction: Vec3::X }.bend(NAN)), "place"),
        // Splines
        ("with_domain", error(wave().with_domain(1.0, 1.0)), "rise"),
        ("pulled to nan", error(wave().pulled(0.5, v(NAN, 0.0, 0.0), 0, 4)), "not a number"),
        ("pulled points", error(wave().pulled(0.5, Vec3::ZERO, 3, 99)), "not there"),
        ("without_knots", error(wave().without_knots(0.0)), "tolerance"),
        ("lowered", error(wave().lowered(0, 0.1)), "degree"),
        ("smooth_pieces", error(wave().smooth_pieces(NAN)), "angle"),
        ("near_points none", error(Spline::near_points(&[], false, [None, None], 0.1)), "few points"),
        ("near_points nan", error(Spline::near_points(&three, false, [None, None], 0.1)), "not a number"),
        ("through twice", error(Spline::through(&[Vec3::X, Vec3::X], None, None)), "same"),
        ("through nan", error(Spline::through(&three, None, None)), "not a number"),
        ("through nan way", error(Spline::through(&wave().points, Some(v(INF, 0.0, 0.0)), None)), "not a number"),
        ("through_closed nan", error(Spline::through_closed(&three)), "not a number"),
        ("fitted nan", error(Spline::fitted(&three, false, [None, None])), "not a number"),
        ("through_with nan", error(Spline::through_with(&three, false, &[])), "not a number"),
        ("through_at nan", error(Spline::through_at(&wave().points, &[0.0, NAN, 2.0, 3.0, 4.0], &[])), "not a number"),
        ("along nan stop", error(Spline::along(1.0, &[NAN], 0.001, &|t| Ok(v(t, 0.0, 0.0)))), "stop"),
        ("along length", error(Spline::along(0.0, &[], 0.001, &|t| Ok(v(t, 0.0, 0.0)))), "above 0"),
        // Circles, ellipses, conics, helices
        ("circle through line", error(Curve::circle_through([Vec3::ZERO, Vec3::X, Vec3::X * 2.0])), "one line"),
        ("circle through nan", error(Curve::circle_through(three)), "not a number"),
        ("ellipse through nan", error(Curve::ellipse_through(Vec3::ZERO, three[1], Vec3::Y)), "not a number"),
        ("arc through same", error(Segment::arc_through([Vec3::X, Vec3::X, Vec3::Y])), "one another"),
        ("arc_from nan end", error(Segment::arc_from(Vec3::ZERO, Vec3::X, v(NAN, 1.0, 0.0))), "infinite"),
        ("arc_from no way", error(Segment::arc_from(Vec3::ZERO, Vec3::ZERO, Vec3::X)), "direction"),
        ("parabola", error(Parabola::new(Frame::WORLD, 0.0)), "focal"),
        ("hyperbola", error(Hyperbola::new(Frame::WORLD, -1.0, 1.0)), "major"),
        ("conic rho", error(Conic::new(Vec3::ZERO, v(1.0, 1.0, 0.0), v(2.0, 0.0, 0.0), 1.0)), "fullness"),
        ("helix turns", error(Helix::cylinder(Frame::WORLD, 1.0, 1.0, 0.0)), "turns"),
        ("helix limit", error(Helix::cylinder(Frame::WORLD, 1.0, 1.0, 2.0).and_then(|h| h.segment(0.0))), "limit"),
        ("helix cone", error(Helix::cone(Frame::WORLD, 5.0, 2.0, [1.0, 1.0], 2.0)), "right angle"),
        // Surfaces
        ("bend broken", error(bend(&surface("degree_1000"), 0.5, 0.5)), "degree"),
        ("bend nan", error(bend(&spline_surface(), NAN, 0.5)), "curvature"),
        ("bend method", error(surface("flat_frame").bend(0.5, 0.5)), "frame"),
        ("parallel broken", error(surface("no_knots").parallel(0.5, [(0.0, 1.0), (0.0, 1.0)], 0.001)), "knots"),
        ("offset surface", error(offset(&surface("nan_point"), 0.5, 0.001)), "not a number"),
        ("as_spline", error(as_spline(&surface("zero_radius"), (0.0, 1.0), (0.0, 1.0))), "radius"),
        ("drawn", error(surface("no_points").drawn(&line(Vec3::ZERO, Vec3::X), 0.001)), "points"),
        ("near_points surface", error(near_points(&sheet().points, Some(&surface("nan_radius")), 0.1)), "size"),
        ("near_points same", error(near_points(&[Vec3::X; 6], None, 0.1)), "point"),
        (
            "through_grid count",
            error(SplineSurface::through_grid(&sheet().points, &Way::even(5, 0.0, 1.0, Ends::Open), &way)),
            "number of points",
        ),
        (
            "through_grid huge",
            error(SplineSurface::through_grid(&sheet().points, &Way::even(usize::MAX, 0.0, 1.0, Ends::Open), &way)),
            "number of points",
        ),
        (
            "near_function spans",
            error(SplineSurface::near_function((0.0, 1.0), (0.0, 1.0), [usize::MAX, 2], |u, w| v(u, w, 0.0))),
            "million",
        ),
        (
            "near_function range",
            error(SplineSurface::near_function((1.0, 0.0), (0.0, 1.0), [2, 2], |u, w| v(u, w, 0.0))),
            "rising",
        ),
        (
            "surface through nan",
            error(SplineSurface::through(&[wave(), wave()], false, Some(v(NAN, 0.0, 0.0)), None)),
            "derivative",
        ),
        ("surface through none", error(SplineSurface::through(&[], true, None, None)), "two curves"),
        ("through_net none", error(through_net(&[], &[], 0.001)), "curve"),
        ("coons none", error(coons(&[], Blend::Even)), "two curves"),
        ("filled none", error(filled(&[], &Inside::default(), None, &Limits::USUAL)), "border"),
        ("joined surfaces none", error(joined(&[], 1)), "piece"),
    ]
}
