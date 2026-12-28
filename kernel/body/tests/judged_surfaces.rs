// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The surfaces of `geom::patches` against OpenCascade, OpenSCAD and formulas. They stand here and not in `geom`, because
//! only a body can be measured as the judges do it.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[path = "judged_surfaces/tools.rs"]
mod tools;

use geom::patches::{
    Blend, Border, Going, Inside, Limits, Neighbour, Pairing, Side, Smooth, as_spline, bend, bezier, bezier_pieces,
    coons, extended, filled, four_sided, joined, moved_along, near_points, offset, ruled, ruled_to_point, through_net,
};
use geom::{Frame, Segment, Surface};
use num::{Result, Vec3};
use std::sync::Arc;
use tools::{curve, point, sheet, wave};

#[test]
fn surfaces_ruled() {
    judged::compare("surfaces_ruled", |case| {
        let rows = case.rows("curves");
        let one = curve(&rows[0]);
        if case.name == "to_a_point" {
            return sheet(ruled_to_point(&one, point(&rows[1][1..]))?);
        }
        let pairing = if case.name == "even_lengths" { Pairing::Length(1e-6) } else { Pairing::Parameter };
        sheet(ruled(&one, &curve(&rows[1]), pairing)?)
    });
}

#[test]
fn surfaces_coons() {
    judged::compare("surfaces_coons", |case| {
        let curves: Vec<Segment> = case.rows("curves").iter().map(|row| curve(row)).collect();
        sheet(match case.word("blend") {
            "moved" => moved_along(&curves[0].reversed(), &curves[1])?,
            "smooth" => coons(&curves, Blend::Smooth)?,
            "mean" => coons(&curves, Blend::Mean)?,
            _ => coons(&curves, Blend::Even)?,
        })
    });
}

#[test]
fn surfaces_net() {
    judged::compare("surfaces_net", |case| {
        let curves = |name: &str| case.rows(name).iter().map(|row| curve(row)).collect::<Vec<Segment>>();
        sheet(through_net(&curves("along_u"), &curves("along_v"), 1e-6)?.surface)
    });
}

#[test]
fn surfaces_points() {
    judged::compare("surfaces_points", |case| {
        let points: Vec<_> = case.rows("points").iter().map(|row| point(row)).collect();
        let frame = Frame { origin: point(&case.list("at")), ..Frame::WORLD };
        let base = match case.word("base") {
            "cylinder" => Surface::Cylinder { frame, radius: case.number("given") },
            "sphere" => Surface::Sphere { frame, radius: case.number("given") },
            _ => Surface::Plane { frame },
        };
        let laid = near_points(&points, Some(&base), case.number("within"))?;
        assert!(laid.gap <= case.number("within"));
        // The surface goes on a little behind the outermost points; these lie on the border of the known surface
        let surface = Surface::Spline(Arc::new(laid.surface));
        let (mut u, mut v) = ((f64::INFINITY, f64::NEG_INFINITY), (f64::INFINITY, f64::NEG_INFINITY));
        for &p in &points {
            let foot = surface.nearest(p);
            assert!(foot.distance.abs() <= case.number("within"));
            (u, v) = ((u.0.min(foot.u), u.1.max(foot.u)), (v.0.min(foot.v), v.1.max(foot.v)));
        }
        tools::piece(surface, u, v)
    });
}

/// A row of numbers that may be empty, as the cases write what is not there.
fn rows(case: &judged::Case, name: &str) -> Vec<Vec<f64>> {
    case.rows(name).into_iter().filter(|row| !row.is_empty()).collect()
}

#[test]
fn surfaces_fill() {
    judged::compare("surfaces_fill", |case| {
        let curves: Vec<Segment> = case.rows("curves").iter().map(|row| curve(row)).collect();
        let net: Vec<Vec3> = rows(case, "beside").iter().map(|row| point(row)).collect();
        let own = |smooth: Smooth| -> Result<Neighbour> {
            Ok(Neighbour { surface: Surface::Spline(Arc::new(bezier(&net, 6, &[])?)), smooth, towards: None })
        };
        let beside = match case.word("smooth") {
            "tangent" => Some(own(Smooth::Tangent)?),
            "curved" => Some(own(Smooth::Curved)?),
            "plane" => {
                let surface = Surface::Plane { frame: Frame::WORLD };
                Some(Neighbour { surface, smooth: Smooth::Tangent, towards: None })
            }
            "tube" => {
                let surface = Surface::Cylinder { frame: Frame::WORLD, radius: 10.0 };
                Some(Neighbour { surface, smooth: Smooth::Tangent, towards: Some(Vec3::Z) })
            }
            _ => None,
        };
        let sides: Vec<Side> =
            curves.iter().map(|curve| Side { curve: curve.clone(), beside: beside.clone() }).collect();
        if case.word("four") == "yes" {
            let sides: [Side; 4] = sides.try_into().expect("four sides");
            return sheet(four_sided(&sides, &LIMITS)?.surface);
        }
        let inside = Inside {
            points: rows(case, "inside").iter().map(|row| point(row)).collect(),
            curves: rows(case, "lines").iter().map(|row| curve(row)).collect(),
        };
        let flat = Surface::Plane { frame: Frame::WORLD };
        let base = (case.word("base") == "flat").then_some(&flat);
        let patch = filled(&sides, &inside, base, &LIMITS)?;
        tools::cut(Surface::Spline(Arc::new(patch.surface)), &curves)
    });
}

/// Closer than usual, so that nothing but the plate itself is compared.
const LIMITS: Limits = Limits { gap: 1e-5, angle: 1e-4, bend: 1e-3 };

/// The surface of a kind that is no spline, with its sizes, standing at `origin`.
fn round(case: &judged::Case, kind: &str) -> Surface {
    let frame = Frame { origin: point(&case.list("origin")), ..Frame::WORLD };
    let sizes = case.list("sizes");
    match kind {
        "plane" => Surface::Plane { frame },
        "cylinder" => Surface::Cylinder { frame, radius: sizes[0] },
        "sphere" => Surface::Sphere { frame, radius: sizes[0] },
        "torus" => Surface::Torus { frame, major: sizes[0], minor: sizes[1] },
        "cone" => Surface::Cone { frame, radius: sizes[0], half_angle: sizes[1] },
        other => panic!("{}: the kind {other} is not known", case.name),
    }
}

#[test]
fn surfaces_tools() {
    judged::compare("surfaces_tools", |case| {
        let what = case.word("what");
        let range = case.list("range");
        let (u, v) = ((range[0], range[1]), (range[2], range[3]));
        if ["cylinder", "cone", "sphere", "torus"].contains(&what) {
            return sheet(as_spline(&round(case, what), u, v)?);
        }
        let wave = wave(case);
        sheet(match what {
            "piece" => wave.piece(u, v),
            "split" => {
                let (first, second) = wave.split_u(u.0);
                assert_eq!((first.domain_u(), second.domain_u()), ((0.0, u.0), u));
                second
            }
            "raised" => wave.raised(5, 4),
            "knots" => wave.with_knot_u(0.3, 2).with_knot_v(0.8, 1),
            "swapped" => wave.swapped(),
            "reversed" => wave.reversed_u(),
            "patches" => {
                let (pieces, count_v) = bezier_pieces(&wave)?;
                assert_eq!((pieces.len(), count_v), (2, 1));
                joined(&pieces, count_v)?
            }
            other => panic!("{}: {other} is not known", case.name),
        })
    });
}

#[test]
fn surfaces_extend() {
    judged::compare("surfaces_extend", |case| {
        let going = match case.word("going") {
            "straight" => Going::Straight,
            "bent" => Going::Bent,
            _ => Going::Same,
        };
        let by = case.number("by");
        if case.word("what") == "tube" {
            let tube = Surface::Cylinder { frame: Frame::WORLD, radius: case.number("r") };
            let tube = as_spline(&tube, (0.0, case.number("angle")), (0.0, case.number("high")))?;
            return sheet(extended(&tube, Border::HighU, by, going)?);
        }
        let border = match case.word("border") {
            "low_u" => Border::LowU,
            "high_u" => Border::HighU,
            "low_v" => Border::LowV,
            _ => Border::HighV,
        };
        let wave = wave(case);
        let long = extended(&wave, border, by, going)?;
        // The old part keeps its points and its parameters
        for i in 0..=8 {
            let (u, v) = (f64::from(i) / 8.0, f64::from(i * 5 % 9) / 8.0);
            assert!((long.point(u, v) - wave.point(u, v)).length() < 1e-9);
        }
        sheet(long)
    });
}

#[test]
fn surfaces_offset() {
    judged::compare("surfaces_offset", |case| {
        let (kind, by) = (case.word("kind"), case.number("by"));
        if kind == "spline" {
            let within = case.number("within");
            let made = offset(&Surface::Spline(Arc::new(wave(case))), by, within)?;
            assert!(made.gap <= within);
            // The judges' limit for the area is wider here, for an error of OpenCascade; the formula has no such error
            let area = case.number("exact_area");
            let own = made.surface.area((0.0, 1.0), (0.0, 1.0));
            assert!((own - area).abs() < 1e-5 * area, "{}: {own} and {area}", case.name);
            return tools::piece(made.surface, (0.0, 1.0), (0.0, 1.0));
        }
        let range = case.list("range");
        let made = offset(&round(case, kind), by, 1e-6)?;
        assert_eq!(made.gap, 0.0);
        tools::piece(made.surface, (range[0], range[1]), (range[2], range[3]))
    });
}

#[test]
fn surfaces_curvature() {
    judged::compare("surfaces_curvature", |case| {
        let kind = case.word("kind");
        let surface = if kind == "spline" { Surface::Spline(Arc::new(wave(case))) } else { round(case, kind) };
        let [u, v] = case.two("at");
        let bend = bend(&surface, u, v)?;
        let mut values = vec![
            ("least", bend.least),
            ("most", bend.most),
            ("mean", bend.mean()),
            ("gauss", bend.gauss()),
            ("nx", bend.normal.x),
            ("ny", bend.normal.y),
            ("nz", bend.normal.z),
        ];
        let tightest = bend.least.abs().max(bend.most.abs());
        if tightest > 0.0 {
            values.push(("radius", 1.0 / tightest));
        }
        num::Result::Ok(judged::Ours::numbers(&values))
    });
}
