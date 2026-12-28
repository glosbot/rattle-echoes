// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All points where two curves, or a curve and a surface meet, against `cases/judged/curves_meet.txt`.

mod curves_near_shapes;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_near_shapes::{Built, built};
use geom::crossing::{Area, Borders, curve_and_curve, curve_and_surface};
use geom::{Curve, Frame, Segment};
use judged::Ours;
use num::{Error, Vec3};

#[test]
fn curves_meet() {
    judged::compare("curves_meet", |case| {
        let (a, b) = (built(case, "a")?, built(case, "b")?);
        let Built::Curve(one) = &a else { panic!("the first is a curve") };
        let (mut found, along): (Vec<(f64, Vec3)>, _) = match &b {
            Built::Curve(two) => {
                let common = curve_and_curve(one, two).map_err(Error::refused)?;
                for place in &common.places {
                    let gap = (two.curve.point(place.other_t) - place.point).length();
                    assert!(gap < 1e-6, "{}: {gap:e} beside the second curve", case.name);
                }
                (common.places.iter().map(|place| (place.t, place.point)).collect(), common.along)
            }
            Built::Surface(surface, window) => {
                let area = Area { surface: surface.clone(), borders: Borders::Window(*window) };
                let common = curve_and_surface(one, &area).map_err(Error::refused)?;
                for place in &common.places {
                    let gap = (surface.point(place.u, place.v) - place.point).length();
                    assert!(gap < 1e-6, "{}: {gap:e} beside the surface", case.name);
                }
                (common.places.iter().map(|place| (place.t, place.point)).collect(), common.along)
            }
        };
        for &(t, point) in &found {
            let gap = (one.curve.point(t) - point).length();
            assert!(gap < 1e-6, "{}: {gap:e} beside the first curve", case.name);
        }
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut values = vec![
            ("n".to_string(), vec![found.len() as f64]),
            ("along".into(), vec![along.iter().map(|(from, to)| to - from).sum()]),
        ];
        for (i, (_, p)) in found.iter().enumerate() {
            values.extend([("x", p.x), ("y", p.y), ("z", p.z)].map(|(name, x)| (format!("{name}{i}"), vec![x])));
        }
        Ok::<_, Error>(Ours { values, ..Ours::default() })
    });
}

fn arc(first: f64, last: f64) -> Segment {
    let circle = Curve::Circle { frame: Frame::WORLD, radius: 5.0 };
    Segment { curve: circle, start: first.to_radians(), end: last.to_radians() }
}

/// Arcs of one circle from 0 to 120 and from 60 to 200 degrees have a sixth of the circle in common. OpenCascade says that
/// they have one place in common and no piece, and OpenSCAD's search knows only single places: no judge is left.
#[test]
fn arcs_on_each_other() {
    let common = curve_and_curve(&arc(0.0, 120.0), &arc(60.0, 200.0)).unwrap();
    assert_eq!(common.along.len(), 1, "{common:?}");
    let (from, to) = common.along[0];
    assert!((from - 60f64.to_radians()).abs() < 1e-6 && (to - 120f64.to_radians()).abs() < 1e-6, "{common:?}");
}

/// A piece without a length is one point, and meets what goes through this point. OpenCascade refuses to build one.
#[test]
fn a_point_as_a_curve() {
    for (angle, count) in [(30.0, 1), (130.0, 0)] {
        let common = curve_and_curve(&arc(angle, angle), &arc(0.0, 120.0));
        println!("{angle}: {common:?}");
        let common = common.unwrap();
        assert_eq!(common.places.len() + common.along.len(), count);
    }
}
