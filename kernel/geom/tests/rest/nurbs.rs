// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Circles, ellipses, extruded and revolved surfaces as NURBS, and crossings with them.

use crate::curves_near_shapes::{Built, built};
use crate::curves_told::told;
use crate::judged::{self, Case, Ours};
use geom::crossing::{Area, Borders, curve_and_curve, curve_and_surface, surfaces};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

#[test]
fn validate_rest_nurbs() {
    judged::compare("validate-rest-nurbs", |case| match case.name.as_str() {
        name if name.starts_with("nurbs_") => crossing(case),
        name if name.starts_with("extruded_") || name.starts_with("revolved_") => sheet(case),
        _ => arc(case),
    });
}

fn vec(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// The spline of a segment, as a segment of its own from the same end to the same end.
fn as_spline(segment: &Segment) -> Segment {
    let spline = segment.to_spline();
    spline.check().expect("a spline that passes");
    let (first, last) = spline.domain();
    Segment { curve: Curve::Spline(Arc::new(spline)), start: first, end: last }
}

fn arc(case: &Case) -> Result<Ours> {
    let Built::Curve(exact) = curve_of(case) else {
        return Err(Error::refused("a curve is needed"));
    };
    let spline = as_spline(&exact);
    // Every point of the spline lies on the circle or ellipse, and the ends are the ends
    let (c, major, minor) = (vec(case.three("c")), case.number("major"), case.number("minor"));
    let frame = Frame::new(c, vec(case.three("z")), vec(case.three("x"))).ok_or_else(|| Error::refused("no frame"))?;
    let scale = major + c.length();
    for i in 0..=1000 {
        let t = spline.start + (spline.end - spline.start) * i as f64 / 1000.0;
        let local = frame.local(spline.curve.point(t));
        let off = ((local.x / major).hypot(local.y / minor) - 1.0).abs() * minor;
        assert!(off < 1e-14 * scale + 1e-13, "{}: {off:e} beside the curve", case.name);
        assert!(local.z.abs() < 1e-14 * scale + 1e-13, "{}: {:e} beside the plane", case.name, local.z);
    }
    assert!((spline.start_point() - exact.start_point()).length() < 1e-13 * scale, "{}: the start", case.name);
    assert!((spline.end_point() - exact.end_point()).length() < 1e-13 * scale, "{}: the end", case.name);
    let mut found = told(&spline, 5)?;
    // A turn and more is measured as the whole way, not once
    if (exact.end - exact.start).abs() > TAU + 1e-9 {
        found.values.retain(|v| !v.0.starts_with('p'));
    }
    Ok(found)
}

/// The circle or ellipse of a case of an arc: its parameter `kind` names it, `shape` holds it.
fn curve_of(case: &Case) -> Built {
    let d = case.list("shape");
    let frame = Frame::new(vec([d[0], d[1], d[2]]), vec([d[3], d[4], d[5]]), vec([d[6], d[7], d[8]])).expect("a frame");
    let (curve, angles) = match case.word("kind") {
        "circle" => (Curve::Circle { frame, radius: d[9] }, &d[10..]),
        _ => (Curve::Ellipse { frame, major: d[9], minor: d[10] }, &d[11..]),
    };
    Built::Curve(Segment { curve, start: angles[0].to_radians(), end: angles[1].to_radians() })
}

/// The surface that a case describes, built from the spline of its curve.
fn surface_of(case: &Case) -> Result<SplineSurface> {
    let Built::Curve(exact) = built(case, "curve")? else { return Err(Error::refused("a curve is needed")) };
    let spline: Spline = exact.to_spline();
    let surface = match case.word("make") {
        "extruded" => SplineSurface::extruded(&spline, vec(case.three("way"))),
        _ => {
            let axis = Frame::around(vec(case.three("origin")), vec(case.three("z")));
            let axis = axis.ok_or_else(|| Error::refused("no axis"))?;
            let turn = case.two("turn");
            SplineSurface::revolved(&spline, &axis, turn[0].to_radians(), turn[1].to_radians())
        }
    };
    surface.check().map_err(Error::refused)?;
    Ok(surface)
}

fn sheet(case: &Case) -> Result<Ours> {
    let surface = surface_of(case)?;
    let breaks = |knots: &[f64]| {
        let mut found = knots.to_vec();
        found.dedup();
        found
    };
    let (us, vs) = (breaks(&surface.knots_u), breaks(&surface.knots_v));
    let surface = Surface::Spline(Arc::new(surface));
    let places = [
        (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
        (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.0, 0.568_888_888_888_888_9),
        (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let (mut area, mut moment) = (0.0, Vec3::ZERO);
    let (mut low, mut high) = (Vec3::new(f64::MAX, f64::MAX, f64::MAX), Vec3::new(f64::MIN, f64::MIN, f64::MIN));
    let take = |p: Vec3, low: &mut Vec3, high: &mut Vec3| {
        *low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        *high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    };
    let parts = 8;
    for u in us.windows(2) {
        for v in vs.windows(2) {
            let (hu, hv) = ((u[1] - u[0]) / (2 * parts) as f64, (v[1] - v[0]) / (2 * parts) as f64);
            for i in 0..parts {
                for j in 0..parts {
                    for (a, p) in places {
                        for (b, q) in places {
                            let d = surface.derivatives(
                                u[0] + hu * ((2 * i + 1) as f64 + a),
                                v[0] + hv * ((2 * j + 1) as f64 + b),
                            );
                            let step = p * q * hu * hv * d.u.cross(d.v).length();
                            area += step;
                            moment = moment + d.point * step;
                        }
                    }
                }
            }
            for i in 0..=360 {
                for j in 0..=360 {
                    let at = |w: &[f64], k: usize| w[0] + (w[1] - w[0]) * k as f64 / 360.0;
                    take(surface.point(at(u, i), at(v, j)), &mut low, &mut high);
                }
            }
        }
    }
    let centre = moment / area;
    let values = vec![
        ("area".to_string(), vec![area]),
        ("centre".into(), vec![centre.x, centre.y, centre.z]),
        ("box".into(), vec![low.x, low.y, low.z, high.x, high.y, high.z]),
    ];
    let beside = Box::new(move |p: [f64; 3], n: [f64; 3]| {
        let foot = surface.nearest(vec(p));
        // At a pole a spline has no normal
        // The judge writes five digits, so its normal is brought to length 1 first
        let n = vec(n).unit().unwrap_or(Vec3::Z);
        let angle = surface.normal(foot.u, foot.v).map_or(0.0, |m| m.cross(n).length().atan2(m.dot(n)));
        (foot.distance.abs(), angle)
    });
    Ok(Ours { values, beside: Some(beside), without: &["faces", "edges"], ..Ours::default() })
}

fn crossing(case: &Case) -> Result<Ours> {
    let (Built::Curve(one), Built::Curve(two)) = (built(case, "a")?, built(case, "b")?) else {
        return Err(Error::refused("two curves are needed"));
    };
    let (one, two) = (as_spline(&one), as_spline(&two));
    let common = curve_and_curve(&one, &two).map_err(Error::refused)?;
    let mut found: Vec<(f64, Vec3)> = common.places.iter().map(|p| (p.t, p.point)).collect();
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut values =
        vec![("n".to_string(), vec![found.len() as f64]), ("along".into(), vec![common.along.len() as f64])];
    for (i, (_, p)) in found.iter().enumerate() {
        values.extend([("x", p.x), ("y", p.y), ("z", p.z)].map(|(name, x)| (format!("{name}{i}"), vec![x])));
    }
    Ok(Ours { values, ..Ours::default() })
}

/// A cylinder, a ball and a ring as NURBS, pierced by straight lines: the places by hand.
#[test]
fn lines_through_splines_of_round_shapes() {
    let z = Frame::WORLD;
    let line = |a: [f64; 3], b: [f64; 3]| {
        let way = vec(b) - vec(a);
        let curve = Curve::Line { origin: vec(a), direction: way.unit().unwrap() };
        Segment { curve, start: 0.0, end: way.length() }
    };
    let circle = |frame: Frame, radius: f64, start: f64, end: f64| {
        Segment { curve: Curve::Circle { frame, radius }, start, end }.to_spline()
    };
    let side = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).unwrap();
    let cylinder = SplineSurface::extruded(&circle(z, 5.0, 0.0, TAU), Vec3::new(0.0, 0.0, 10.0));
    let ball = SplineSurface::revolved(&circle(side, 5.0, -FRAC_PI_2, FRAC_PI_2), &z, 0.0, TAU);
    let tube = Frame::new(Vec3::new(8.0, 0.0, 0.0), -Vec3::Y, Vec3::X).unwrap();
    let ring = SplineSurface::revolved(&circle(tube, 2.0, 0.0, TAU), &z, 0.0, TAU);
    let r = |x: f64| x.sqrt();
    let cases: [(&str, SplineSurface, Segment, Vec<[f64; 3]>); 4] = [
        ("cylinder", cylinder, line([-20.0, 3.0, 2.0], [20.0, 3.0, 2.0]), vec![[-4.0, 3.0, 2.0], [4.0, 3.0, 2.0]]),
        (
            "ball",
            ball.clone(),
            line([-20.0, 3.0, 0.5], [20.0, 3.0, 0.5]),
            vec![[-r(15.75), 3.0, 0.5], [r(15.75), 3.0, 0.5]],
        ),
        ("ball_off", ball, line([-20.0, 3.0, 4.5], [20.0, 3.0, 4.5]), vec![]),
        (
            "ring",
            ring,
            line([-20.0, 1.0, 0.5], [20.0, 1.0, 0.5]),
            [(-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (1.0, 1.0)]
                .map(|(s, t)| [s * r((8.0 + t * r(3.75)).powi(2) - 1.0), 1.0, 0.5])
                .to_vec(),
        ),
    ];
    for (name, surface, segment, expected) in cases {
        let area = Area { surface: Surface::Spline(Arc::new(surface)), borders: Borders::None };
        let common = curve_and_surface(&segment, &area).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(common.places.len(), expected.len(), "{name}: {:?}", common.places);
        for p in &expected {
            let near = common.places.iter().map(|h| (h.point - vec(*p)).length()).fold(f64::MAX, f64::min);
            assert!(near < 1e-9, "{name}: {near:e} from {p:?}");
        }
    }
}

/// A cylinder of radius 3 as NURBS cut by a plane at 30 degrees: an ellipse, whose length is known.
#[test]
fn a_plane_through_a_cylinder_of_splines() {
    let circle = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 3.0 }, start: 0.0, end: TAU };
    let cylinder = SplineSurface::extruded(&circle.to_spline(), Vec3::new(0.0, 0.0, 20.0));
    let cylinder = Area { surface: Surface::Spline(Arc::new(cylinder)), borders: Borders::None };
    let half = 30f64.to_radians();
    let tilted = Frame::new(Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, -half.sin(), half.cos()), Vec3::X).unwrap();
    let plane =
        Area { surface: Surface::Plane { frame: tilted }, borders: Borders::Window([-20.0, 20.0, -20.0, 20.0]) };
    let found = surfaces(&cylinder, &plane, 1e-7).unwrap();
    assert!(found.unclear.is_empty() && found.touches.is_empty(), "{found:?}");
    let mut length = 0.0;
    for line in &found.lines {
        let (from, to) = (line.segment.start, line.segment.end);
        let steps = 4000;
        for i in 0..steps {
            let t = from + (to - from) * (i as f64 + 0.5) / steps as f64;
            let [p, way, _] = line.segment.curve.derivatives(t);
            assert!(tilted.local(p).z.abs() < 2e-7 && (p.x.hypot(p.y) - 3.0).abs() < 2e-7, "{p:?}");
            length += way.length() * ((to - from) / steps as f64).abs();
        }
    }
    // Semi axes 3 and 3 / cos 30
    let (a, b) = (3.0 / half.cos(), 3.0);
    let n = 2000;
    let quarter: f64 = (0..n)
        .map(|i| {
            let t = (i as f64 + 0.5) / n as f64 * PI / 2.0;
            (a * t.sin()).hypot(b * t.cos()) * PI / 2.0 / n as f64
        })
        .sum();
    assert!((length - 4.0 * quarter).abs() < 1e-5 * length, "{length} {}", 4.0 * quarter);
}
