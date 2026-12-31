// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What two surfaces, a curve and a surface, or two curves have in common.

use crate::curves_near_shapes::{Built, built};
use crate::judged::{self, Case, Ours};
use geom::crossing::{Area, Borders, Touch, curve_and_curve, curve_and_surface, surfaces};
use geom::{Segment, Surface};
use num::{Error, Vec3};

const TOLERANCE: f64 = 1e-7;

#[test]
fn validate_rest_crossing() {
    judged::compare("validate-rest-crossing", |case| {
        let (a, b) = (built(case, "a")?, built(case, "b")?);
        match (&a, &b) {
            (Built::Surface(one, w), Built::Surface(two, v)) => two_surfaces(case, (one, *w), (two, *v)),
            (Built::Curve(one), _) => curve(case, one, &b),
            _ => Err(Error::refused("a surface comes second")),
        }
    });
}

fn curve(case: &Case, one: &Segment, b: &Built) -> Result<Ours, Error> {
    let (mut found, along): (Vec<(f64, Vec3)>, _) = match b {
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
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut values = vec![
        ("n".to_string(), vec![found.len() as f64]),
        ("along".into(), vec![along.iter().map(|(from, to)| to - from).sum()]),
    ];
    for (i, (t, p)) in found.iter().enumerate() {
        let gap = (one.curve.point(*t) - *p).length();
        assert!(gap < 1e-6, "{}: {gap:e} beside the first curve", case.name);
        values.extend([("x", p.x), ("y", p.y), ("z", p.z)].map(|(name, x)| (format!("{name}{i}"), vec![x])));
    }
    Ok(Ours { values, ..Ours::default() })
}

fn two_surfaces(case: &Case, one: (&Surface, [f64; 4]), two: (&Surface, [f64; 4])) -> Result<Ours, Error> {
    let area =
        |(surface, window): (&Surface, [f64; 4])| Area { surface: surface.clone(), borders: Borders::Window(window) };
    let found = surfaces(&area(one), &area(two), TOLERANCE).map_err(Error::refused)?;
    assert!(found.unclear.is_empty(), "{}: unclear at {:?}", case.name, found.unclear);
    let mut segments: Vec<Segment> = found.lines.iter().map(|line| line.segment.clone()).collect();
    for touch in &found.touches {
        if let Touch::Curve { segment, .. } = touch {
            segments.push(segment.clone());
        }
    }
    let (mut length, mut moment) = (0.0, Vec3::ZERO);
    let (mut low, mut high) = (Vec3::new(f64::MAX, f64::MAX, f64::MAX), Vec3::new(f64::MIN, f64::MIN, f64::MIN));
    for segment in &segments {
        for (p, step) in walk(segment) {
            // Every place of a line lies on both surfaces
            for surface in [one.0, two.0] {
                let gap = surface.nearest(p).distance.abs();
                assert!(gap < 1e-6, "{}: {gap:e} beside a surface at {p:?}", case.name);
            }
            length += step;
            moment = moment + p * step;
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        }
        for p in [segment.start_point(), segment.end_point()] {
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        }
    }
    let mut values = vec![("length".to_string(), vec![length]), ("chains".into(), vec![chains(&segments) as f64])];
    if length > 0.0 {
        let centre = moment / length;
        values.push(("centre".into(), vec![centre.x, centre.y, centre.z]));
        values.push(("box".into(), vec![low.x, low.y, low.z, high.x, high.y, high.z]));
    }
    Ok(Ours { values, ..Ours::default() })
}

/// Places of a segment and the length that each stands for: Gauss with three places in each of many parts.
fn walk(segment: &Segment) -> Vec<(Vec3, f64)> {
    let mut ends = vec![segment.start.min(segment.end), segment.start.max(segment.end)];
    if let geom::Curve::Spline(spline) = &segment.curve {
        let (low, high) = (ends[0], ends[1]);
        ends.extend(spline.knots.iter().copied().filter(|&k| k > low && k < high));
        ends.sort_by(f64::total_cmp);
        ends.dedup();
    }
    let parts = if ends.len() > 2 { 16 } else { 2000 };
    let mut found = Vec::new();
    for pair in ends.windows(2) {
        let h = (pair[1] - pair[0]) / parts as f64;
        for i in 0..parts {
            let middle = pair[0] + h * (i as f64 + 0.5);
            for (u, w) in [(-(0.6f64.sqrt()), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)] {
                let [p, way, _] = segment.curve.derivatives(middle + u * h * 0.5);
                found.push((p, way.length() * w * h * 0.5));
            }
        }
    }
    found
}

/// How many separate pieces the segments form, joined where their ends are within 0.00001 mm.
fn chains(segments: &[Segment]) -> usize {
    let mut group: Vec<usize> = (0..segments.len()).collect();
    let root = |group: &[usize], mut i: usize| {
        while group[i] != i {
            i = group[i];
        }
        i
    };
    let ends: Vec<[Vec3; 2]> = segments.iter().map(|s| [s.start_point(), s.end_point()]).collect();
    for i in 0..segments.len() {
        for j in 0..i {
            if ends[i].iter().any(|p| ends[j].iter().any(|q| (*p - *q).length() < 1e-5)) {
                let (a, b) = (root(&group, i), root(&group, j));
                group[a] = b;
            }
        }
    }
    (0..segments.len()).filter(|&i| root(&group, i) == i).count()
}
