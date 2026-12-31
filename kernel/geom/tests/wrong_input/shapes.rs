// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surfaces.

use crate::kit::*;
use geom::patches::*;
use geom::{Ends, Frame, SplineSurface, Surface, Way};
use num::{Matrix, Vec3};

/// The same for surfaces.
pub fn rows() -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    macro_rules! row {
        ($name:expr, $call:expr) => {
            rows.push(($name.to_string(), Box::new(move || $call)))
        };
    }
    for (name, bad) in bad_surfaces() {
        macro_rules! each {
            ($what:literal, $call:expr) => {{
                let s = bad.clone();
                let f: fn(Surface) -> Option<String> = $call;
                row!(format!("s_{} {}", $what, name), f(s.clone()))
            }};
        }
        each!("bend", |s| error(bend(&s, 0.5, 0.5)));
        each!("bend_method", |s| error(s.bend(0.5, 0.5)));
        each!("parallel", |s| error(s.parallel(0.5, [(0.0, 1.0), (0.0, 1.0)], 0.001)));
        each!("offset", |s| error(offset(&s, 0.5, 0.001)));
        each!("as_spline", |s| error(as_spline(&s, (0.0, 1.0), (0.0, 1.0))));
        each!("drawn", |s| error(s.drawn(&line(v(0.0, 0.0, 0.0), v(1.0, 1.0, 0.0)), 0.001)));
        each!("near_points", |s| error(near_points(
            &[v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(1.0, 1.0, 0.5)],
            Some(&s),
            0.1
        )));
        each!("same", |s| {
            let _ = s.same(&s);
            None
        });
    }
    for (name, surface) in [
        ("plane", Surface::Plane { frame: Frame::WORLD }),
        ("ball", Surface::Sphere { frame: Frame::WORLD, radius: 3.0 }),
        ("spline", spline_surface()),
    ] {
        for bad in NUMBERS {
            macro_rules! each {
                ($what:literal, $call:expr) => {{
                    let s = surface.clone();
                    let f: fn(Surface, f64) -> Option<String> = $call;
                    row!(format!("{} {} {:e}", $what, name, bad), f(s.clone(), bad))
                }};
            }
            each!("bend", |s, x| error(bend(&s, x, 0.5)));
            each!("bend_method", |s, x| error(s.bend(x, 0.5)));
            each!("parallel", |s, x| error(s.parallel(x, [(0.0, 1.0), (0.0, 1.0)], 0.001)));
            each!("parallel_range", |s, x| error(s.parallel(0.1, [(x, 1.0), (0.0, 1.0)], 0.001)));
            each!("parallel_limit", |s, x| error(s.parallel(0.1, [(0.0, 1.0), (0.0, 1.0)], x)));
            each!("offset", |s, x| error(offset(&s, x, 0.001)));
            each!("offset_within", |s, x| error(offset(&s, 0.1, x)));
            each!("as_spline", |s, x| error(as_spline(&s, (x, 1.0), (0.0, 1.0))));
            each!("drawn_limit", |s, x| error(s.drawn(&line(v(0.0, 0.0, 0.0), v(1.0, 1.0, 0.0)), x)));
            each!("drawn_path", |s, x| error(s.drawn(&line(v(0.0, 0.0, 0.0), v(x, 1.0, 0.0)), 0.001)));
            each!("values", |s, x| {
                let _ = (s.point(x, 0.5), s.derivatives(x, 0.5), s.normal(x, 0.5), s.point_and_normal(0.5, x));
                let _ = (s.nearest(v(x, 0.0, 0.0)), s.bounds((x, 1.0), (0.0, 1.0)), s.area((x, 1.0), (0.0, 1.0)));
                let _ = (s.line_at_u(x, (0.0, 1.0)), s.line_at_v(x, (0.0, 1.0)));
                None
            });
        }
    }
    let base = sheet();
    for bad in NUMBERS {
        macro_rules! sp {
            ($what:literal, $call:expr) => {{
                let s = base.clone();
                let f: fn(SplineSurface, f64) -> Option<String> = $call;
                row!(format!("{} {:e}", $what, bad), f(s.clone(), bad))
            }};
        }
        sp!("surface_nearest", |s, x| {
            let _ = (s.nearest(v(x, 0.0, 0.0)), s.nearest_from(v(x, 0.0, 0.0), 0.5, 0.5));
            None
        });
        sp!("surface_nearest_from", |s, x| {
            let _ = s.nearest_from(Vec3::ZERO, x, x);
            None
        });
        sp!("finder", |s, x| {
            let f = s.finder();
            let _ = (f.nearest(v(x, 0.0, 0.0)), f.all_near(v(x, 0.0, 0.0), 1.0), f.all_near(Vec3::ZERO, x));
            None
        });
        sp!("curve_nearest", |_, x| {
            let w = wave();
            let _ = (w.nearest(v(x, 0.0, 0.0)), w.all_near(v(x, 0.0, 0.0), 1.0), w.all_near(Vec3::ZERO, x));
            let _ = (w.nearest_from(v(x, 0.0, 0.0), 0.5), w.nearest_from(Vec3::ZERO, x));
            None
        });
        sp!("curve_values", |_, x| {
            let w = wave();
            let _ = (w.point(x), w.derivatives(x), w.length(x, 1.0), w.length(0.0, x));
            None
        });
        sp!("with_knot", |_, x| {
            let w = wave().with_knot(x, 1);
            w.check().err().map(str::to_string)
        });
        sp!("with_knot_times", |_, x| {
            let w = wave().with_knot(0.25, x as usize);
            w.check().err().map(str::to_string)
        });
        sp!("raised", |_, x| {
            let w = wave().raised(x as usize);
            w.check().err().map(str::to_string)
        });
        sp!("surface_with_knot", |s, x| {
            let w = s.with_knot_u(x, 1).with_knot_v(x, 1);
            w.check().err().map(str::to_string)
        });
        sp!("surface_with_knot_times", |s, x| {
            let w = s.with_knot_u(0.25, x as usize);
            w.check().err().map(str::to_string)
        });
        sp!("surface_raised", |s, x| {
            let w = s.raised(x as usize, 3);
            w.check().err().map(str::to_string)
        });
        sp!("surface_values", |s, x| {
            let _ = (s.point(x, x), s.derivatives(x, 0.5), s.normal(0.5, x), s.line_at_u(x), s.line_at_v(x));
            None
        });
        sp!("longer_u", |s, x| error(s.longer((x, 0.0), (0.0, 0.0))));
        sp!("longer_v", |s, x| error(s.longer((0.0, 0.0), (0.0, x))));
        sp!("near_function_range", |_, x| error(SplineSurface::near_function(
            (x, 1.0),
            (0.0, 1.0),
            [2, 2],
            |u, v_| v(u, v_, 0.0)
        )));
        sp!("near_function_spans", |_, x| error(SplineSurface::near_function(
            (0.0, 1.0),
            (0.0, 1.0),
            [x as usize, 2],
            |u, v_| v(u, v_, 0.0)
        )));
        sp!("near_function_place", |_, x| error(SplineSurface::near_function(
            (0.0, 1.0),
            (0.0, 1.0),
            [2, 2],
            move |u, v_| v(u, v_, x)
        )));
        sp!("through_grid_point", |s, x| {
            let mut points = s.points.clone();
            points[3] = v(x, 0.0, 0.0);
            let way = Way::even(4, 0.0, 1.0, Ends::Open);
            error(SplineSurface::through_grid(&points, &way, &way))
        });
        sp!("through_grid_way", |s, x| {
            let way = Way::even(4, x, 1.0, Ends::Open);
            error(SplineSurface::through_grid(&s.points, &way, &way))
        });
        sp!("through_grid_count", |s, x| {
            let way = Way::even(x as usize, 0.0, 1.0, Ends::Open);
            error(SplineSurface::through_grid(&s.points, &way, &way))
        });
        sp!("surface_through_start", |_, x| {
            let curves = [wave(), wave().moved(&Matrix { origin: v(0.0, 0.0, 5.0), ..Matrix::IDENTITY })];
            error(SplineSurface::through(&curves, false, Some(v(x, 0.0, 1.0)), None))
        });
        sp!("surface_through_point", |_, x| {
            let mut other = wave();
            other.points[2] = v(x, 0.0, 5.0);
            error(SplineSurface::through(&[wave(), other.clone()], true, None, None))
                .and(error(SplineSurface::through_closed(&[wave(), other.clone(), wave()])))
        });
        sp!("extruded", |_, x| SplineSurface::extruded(&wave(), v(0.0, 0.0, x)).check().err().map(str::to_string));
        sp!("revolved", |_, x| SplineSurface::revolved(&wave(), &Frame::WORLD, 0.0, x)
            .check()
            .err()
            .map(str::to_string));
        sp!("revolved_from", |_, x| SplineSurface::revolved(&wave(), &Frame::WORLD, x, 1.0)
            .check()
            .err()
            .map(str::to_string));
        sp!("moved", |s, x| {
            let _ = s.moved(&Matrix { x: v(x, 0.0, 0.0), ..Matrix::IDENTITY });
            None
        });
        sp!("without_knots", |s, x| error(s.without_knots(x)));
        sp!("lowered", |s, x| error(s.lowered(x as usize, 2, 0.1)));
        sp!("lowered_tolerance", |s, x| error(s.lowered(2, 2, x)));
        sp!("simpler", |s, x| error(s.simpler(x)));
        sp!("extended", |s, x| error(extended(&s, Border::HighU, x, Going::Straight)));
        sp!("bezier_weight", |s, x| error(bezier(&s.points, 4, &[x])));
        sp!("bezier_count", |s, x| error(bezier(&s.points, x as usize, &[])));
        sp!("bezier_point", |s, x| {
            let mut points = s.points.clone();
            points[3] = v(x, 0.0, 0.0);
            error(bezier(&points, 4, &[]))
        });
        sp!("joined_count", |s, x| error(joined(std::slice::from_ref(&s), x as usize)));
        sp!("near_points_within", |s, x| error(near_points(&s.points, None, x)));
        sp!("near_points_point", |s, x| {
            let mut points = s.points.clone();
            points[3] = v(x, 0.0, 0.0);
            error(near_points(&points, None, 0.1))
        });
        sp!("ruled_to_point", |_, x| error(ruled_to_point(&of_spline(wave()), v(x, 0.0, 10.0))));
        sp!("ruled", |_, x| error(ruled(&circle(1.0, 0.0, x), &circle(2.0, 0.0, 1.0), Pairing::Parameter)));
        sp!("moved_along", |_, x| error(moved_along(&circle(1.0, 0.0, x), &line(v(1.0, 0.0, 0.0), v(1.0, 0.0, 3.0)))));
        sp!("coons", |_, x| {
            let corner = [v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(1.0, 1.0, x), v(0.0, 1.0, 0.0)];
            let sides: Vec<_> = (0..4).map(|i| line(corner[i], corner[(i + 1) % 4])).collect();
            error(coons(&sides, Blend::Even))
        });
        sp!("through_net", |_, x| {
            let u = [line(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)), line(v(0.0, 1.0, x), v(1.0, 1.0, x))];
            let w = [line(v(0.0, 0.0, 0.0), v(0.0, 1.0, x)), line(v(1.0, 0.0, 0.0), v(1.0, 1.0, x))];
            error(through_net(&u, &w, 0.001))
        });
        sp!("through_net_within", |_, x| {
            let u = [line(v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0)), line(v(0.0, 1.0, 0.0), v(1.0, 1.0, 0.0))];
            let w = [line(v(0.0, 0.0, 0.0), v(0.0, 1.0, 0.0)), line(v(1.0, 0.0, 0.0), v(1.0, 1.0, 0.0))];
            error(through_net(&u, &w, x))
        });
        sp!("filled_gap", |_, x| {
            let sides = [Side::free(circle(5.0, 0.0, std::f64::consts::TAU))];
            let limits = Limits { gap: x, ..Limits::USUAL };
            error(filled(&sides, &Inside::default(), None, &limits))
        });
        sp!("filled_point", |_, x| {
            let sides = [Side::free(circle(5.0, 0.0, std::f64::consts::TAU))];
            let inside = Inside { points: vec![v(x, 0.0, 1.0)], curves: Vec::new() };
            error(filled(&sides, &inside, None, &Limits::USUAL))
        });
    }
    let good = |name: &'static str, call: fn() -> Option<String>| (name.to_string(), Box::new(call) as Call);
    rows.push(good("coons_none", || error(coons(&[], Blend::Even))));
    rows.push(good("filled_none", || error(filled(&[], &Inside::default(), None, &Limits::USUAL))));
    rows.push(good("joined_none", || error(joined(&[], 1))));
    rows.push(good("bezier_none", || error(bezier(&[], 2, &[]))));
    rows.push(good("near_points_none", || error(near_points(&[], None, 0.1))));
    rows.push(good("near_points_same", || error(near_points(&[Vec3::X; 6], None, 0.1))));
    rows.push(good("through_none", || error(SplineSurface::through(&[], true, None, None))));
    rows.push(good("through_closed_none", || error(SplineSurface::through_closed(&[]))));
    rows.push(good("through_net_none", || error(through_net(&[], &[], 0.001))));
    rows.push(good("from_beziers_none", || error(SplineSurface::from_beziers(&[]))));
    rows.push(good("from_beziers_empty", || error(SplineSurface::from_beziers(&[Vec::new()]))));
    rows
}
