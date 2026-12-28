// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points, derivatives, normals and nearest points against OpenCascade. `occ.py` wrote the tables and describes them.

use geom::{Curve, Frame, Surface};
use num::Vec3;
use std::path::PathBuf;

const WIDTH: usize = 46;
const LIMIT: f64 = 1e-9;

struct Case {
    frame: Frame,
    size: [f64; 2],
    u: f64,
    v: f64,
    p: Vec3,
    /// OpenCascade: point, derivatives by u, v, uu, uv and vv, normal or tangent, nearest point.
    told: [Vec3; 8],
    /// Computed with 60 digits.
    nearest: Vec3,
}

fn cases(folder: &str, kind: &str) -> Vec<Case> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder).join(format!("{kind}.bin"));
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}. occ.py writes it", path.display()));
    let numbers: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    assert!(!numbers.is_empty() && numbers.len() % WIDTH == 0, "{} is damaged", path.display());
    let case = |row: &[f64]| {
        let vector = |i: usize| Vec3::new(row[i], row[i + 1], row[i + 2]);
        Case {
            frame: Frame { origin: vector(0), x: vector(3), y: vector(6), z: vector(9) },
            size: [row[12], row[13]],
            u: row[14],
            v: row[15],
            p: vector(16),
            told: std::array::from_fn(|i| vector(19 + 3 * i)),
            nearest: vector(43),
        }
    };
    numbers.chunks_exact(WIDTH).map(case).collect()
}

/// The largest difference of one kind of answer, and how often OpenCascade gave none.
#[derive(Default)]
struct Worst {
    difference: f64,
    unanswered: usize,
}

impl Worst {
    fn compare(&mut self, ours: Vec3, told: Vec3, scale: f64) {
        assert!(ours.length().is_finite());
        if told.x.is_nan() {
            self.unanswered += 1;
        } else {
            self.difference = self.difference.max((ours - told).length() / scale);
        }
    }
}

fn check(folder: &str, kind: &str) {
    let (mut points, mut steps, mut normals) = (Worst::default(), Worst::default(), Worst::default());
    let mut nearest = Worst::default();
    // Places where many points are equally near: any of them is right. And cases in which OpenCascade is not exact.
    let (mut equally_near, mut occ_off, mut occ_worst) = (0, 0, 0.0f64);
    let cases = cases(folder, kind);
    for (number, case) in cases.iter().enumerate() {
        let &Case { frame, size: [a, b], u, v, p, told, nearest: exact } = case;
        let (ours, step, normal, foot, distance) = if let Some(curve) = match kind {
            "line" => Some(Curve::Line { origin: frame.origin, direction: frame.z }),
            "circle" => Some(Curve::Circle { frame, radius: a }),
            "ellipse" => Some(Curve::Ellipse { frame, major: a, minor: b }),
            _ => None,
        } {
            let [point, first, second] = curve.derivatives(u);
            assert_eq!(point, curve.point(u));
            let foot = curve.point(curve.nearest(p));
            (point, [first, Vec3::ZERO, second, Vec3::ZERO, Vec3::ZERO], curve.tangent(u), foot, (p - foot).length())
        } else {
            let surface = match kind {
                "plane" => Surface::Plane { frame },
                "cylinder" => Surface::Cylinder { frame, radius: a },
                "cone" => Surface::Cone { frame, radius: a, half_angle: b },
                "sphere" => Surface::Sphere { frame, radius: a },
                "torus" => Surface::Torus { frame, major: a, minor: b },
                _ => unreachable!(),
            };
            let d = surface.derivatives(u, v);
            assert_eq!(d.point, surface.point(u, v));
            let foot = surface.nearest(p);
            let (at, out) = (surface.point(foot.u, foot.v), surface.normal(foot.u, foot.v).unwrap());
            assert!((at + out * foot.distance - p).length() < LIMIT, "{kind} {number}: {foot:?}");
            (d.point, [d.u, d.v, d.uu, d.uv, d.vv], surface.normal(u, v), at, foot.distance.abs())
        };
        points.compare(ours, told[0], 1.0);
        for (ours, told) in step.into_iter().zip(&told[1..6]) {
            steps.compare(ours, *told, 1.0 + a + b);
        }
        // OpenCascade's normal is the product of its derivatives, so behind a tip it points the other way.
        let normal = normal.unwrap();
        normals.compare(if normal.dot(told[6]) < 0.0 { -normal } else { normal }, told[6], 1.0);
        let least = (exact - p).length();
        assert!((distance - least).abs() < LIMIT, "{kind} {number}: distance {distance}, exact {least}");
        if (foot - exact).length() > LIMIT
            && (distance - least).abs() <= 1e-15 * (least + p.length() + frame.origin.length())
        {
            equally_near += 1;
            continue;
        }
        nearest.compare(foot, exact, 1.0);
        let off = (told[7] - exact).length();
        if !(off <= LIMIT) {
            occ_off += 1;
            occ_worst = occ_worst.max(off);
        }
    }
    println!(
        "{kind:8} {} cases: point {:.0e}, derivatives {:.0e}, normal {:.0e} ({} without), nearest {:.0e}; \
         {equally_near} with many nearest points; OpenCascade beyond 1e-9 in {occ_off}, worst {occ_worst:.0e}",
        cases.len(),
        points.difference,
        steps.difference,
        normals.difference,
        normals.unanswered,
        nearest.difference,
    );
    for (what, worst) in
        [("points", &points), ("derivatives", &steps), ("normals", &normals), ("nearest points", &nearest)]
    {
        assert!(worst.difference <= LIMIT, "{kind}: {what} differ by {:e}", worst.difference);
    }
    assert_eq!(points.unanswered + steps.unanswered + nearest.unanswered, 0);
}

const KINDS: [&str; 8] = ["line", "circle", "ellipse", "plane", "cylinder", "cone", "sphere", "torus"];

#[test]
fn sample_agrees_with_opencascade() {
    KINDS.iter().for_each(|kind| check("tests/occ", kind));
}

#[test]
#[ignore = "reads out/occ: first run python -I occ.py 10000"]
fn all_agree_with_opencascade() {
    KINDS.iter().for_each(|kind| check("out/occ", kind));
}
