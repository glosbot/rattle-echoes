// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Edges that branch, and edges beside faces that turn or bend away along them, against OpenCascade, OpenSCAD and the
//! formula of Steiner: the cases of `kernel/cases/judged/roundings-wide_branch.txt`, made by the file of the same name
//! in `kernel/cases/judges/ops`. It stands beside `judged_roundings_wide.rs`, which would have grown too long.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::measure::Patch;
use body::{Body, Shapes, topology};
use feature::{Axis, Extrude, Loft, Radius, Revolve, Rounding, Section, extrude, fillet, loft, moved, revolve, turn};
use geom::{Curve, Frame, Segment};
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn numbered(pieces: Vec<Segment>) -> Border {
    (0u32..).zip(pieces).collect()
}

fn polygon(corners: &[(f64, f64)]) -> Border {
    let at = |i: usize| v(corners[i % corners.len()].0, corners[i % corners.len()].1, 0.0);
    numbered((0..corners.len()).map(|i| line(at(i), at(i + 1))).collect())
}

fn raised(shapes: &mut Shapes, border: Border, start: f64, end: f64) -> Result<Body> {
    extrude(shapes, &Extrude { place: Frame::WORLD, borders: &[border], start, end, taper: [0.0; 2], solid: true })
}

fn cuboid(shapes: &mut Shapes, [x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> Result<Body> {
    let border = polygon(&[(a, b), (a + x, b), (a + x, b + y), (a, b + y)]);
    raised(shapes, border, c, c + z)
}

/// Half an ellipse closed along its long axis, or a part of it closed by two lines through its centre. Where both axes
/// are alike it is a circle.
fn section(major: f64, minor: f64, end: f64) -> Border {
    let curve = if major == minor {
        Curve::Circle { frame: Frame::WORLD, radius: major }
    } else {
        Curve::Ellipse { frame: Frame::WORLD, major, minor }
    };
    let arc = Segment { curve, start: 0.0, end };
    let last = v(major * end.cos(), minor * end.sin(), 0.0);
    let first = v(major, 0.0, 0.0);
    numbered(if near(end, PI) {
        vec![arc, line(v(-major, 0.0, 0.0), first)]
    } else {
        vec![arc, line(last, Vec3::ZERO), line(Vec3::ZERO, first)]
    })
}

/// A body turned around the z axis from a border in the plane of x and z.
fn turned(shapes: &mut Shapes, border: Border, end: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    revolve(shapes, &Revolve { place, borders: &[border], axis, start: 0.0, end, solid: true })
}

fn frustum(shapes: &mut Shapes, beside: f64) -> Result<Body> {
    let border = polygon(&[(0.0, 0.0), (12.0, 0.0), (6.0, 15.0), (0.0, 15.0)]);
    if beside == 0.0 {
        return turned(shapes, border, PI);
    }
    let whole = turned(shapes, border, TAU)?;
    let away = cuboid(shapes, [40.0, 20.0, 17.0], [-20.0, beside - 20.0, -1.0])?;
    body::cut(shapes, &whole, &[&away])
}

/// A ball of radius 10 above z = 0, turned by `end` around the z axis.
fn dome(shapes: &mut Shapes, end: f64) -> Result<Body> {
    let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 10.0 }, start: 0.0, end: PI / 2.0 };
    let upright = line(v(0.0, 10.0, 0.0), Vec3::ZERO);
    let floor = line(Vec3::ZERO, v(10.0, 0.0, 0.0));
    turned(shapes, numbered(vec![upright, floor, arc]), end)
}

/// Rounds the edges of which the start, the middle and the end pass the test, seen in the frame `back`.
fn rounded(
    shapes: &mut Shapes,
    body: &Body,
    back: &Matrix,
    chosen: impl Fn([Vec3; 3]) -> bool,
    radius: f64,
) -> Result<Ours> {
    let parts = topology(shapes, body)?;
    let spots = |number: &u32| {
        let Segment { ref curve, start, end } = parts.edges[*number as usize].curve;
        [start, (start + end) / 2.0, end].map(|t| back.point(curve.point(t)))
    };
    let edges: Vec<u32> = (0..parts.edges.len() as u32).filter(|number| chosen(spots(number))).collect();
    assert!(!edges.is_empty(), "no edge was chosen");
    let rounding = Rounding { edges, radius: Radius::Constant(radius), smooth: false };
    let body = fillet(shapes, body, &parts, &[rounding], true)?;
    let mut ours = ours::body(shapes, &body)?;
    exact_box(shapes, &body, &mut ours)?;
    Ok(ours)
}

/// The box of the exact faces in the place of that of the facets. These may lie 0.002 mm below the top of a ball, but the
/// judges look at 0.001 mm.
fn exact_box(shapes: &Shapes, body: &Body, ours: &mut Ours) -> Result<()> {
    let parts = topology(shapes, body)?;
    let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
    for face in 0..parts.faces.len() {
        let own = Patch::new(shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
        for (k, (from, to)) in
            [(own.min.x, own.max.x), (own.min.y, own.max.y), (own.min.z, own.max.z)].into_iter().enumerate()
        {
            (low[k], high[k]) = (low[k].min(from), high[k].max(to));
        }
    }
    for (_, numbers) in ours.values.iter_mut().filter(|(name, _)| name == "box") {
        *numbers = [low, high].concat();
    }
    Ok(())
}

fn prism(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let end = case.number("end").to_radians();
    let border = section(case.number("major"), case.number("minor"), end);
    let mut body = raised(&mut shapes, border, 0.0, 12.0)?;
    let mut back = Matrix::IDENTITY;
    if case.name.starts_with("branch_cylinder") {
        let [x, y, z] = case.three("axis");
        let axis = Axis { origin: Vec3::ZERO, direction: v(x, y, z) * (1.0 / v(x, y, z).length()) };
        let angle = case.number("angle").to_radians();
        body = moved(&mut shapes, &body, &turn(&axis, angle)?)?;
        back = turn(&axis, -angle)?;
    }
    let all = case.number("all_edges") == 1.0;
    rounded(&mut shapes, &body, &back, |[_, middle, _]| all || middle.z > 1e-3, case.number("r"))
}

fn pocket(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let block = cuboid(&mut shapes, [50.0, 40.0, 17.0], [-25.0, -20.0, -5.0])?;
    let hollow = raised(&mut shapes, section(15.0, 10.0, PI), 0.0, 13.0)?;
    let body = body::cut(&shapes, &block, &[&hollow])?;
    let chosen = |[_, m, _]: [Vec3; 3]| m.z >= -1e-3 && m.z < 11.9 && m.x.abs() < 15.1 && (-0.1..10.1).contains(&m.y);
    rounded(&mut shapes, &body, &Matrix::IDENTITY, chosen, case.number("r"))
}

fn cone(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let body = frustum(&mut shapes, case.number("beside"))?;
    let which = case.word("which").to_string();
    let chosen = |[_, m, _]: [Vec3; 3]| {
        let slanted = m.y.abs() < 1e-5 && (m.z - 7.5).abs() < 1e-5;
        match which.as_str() {
            "all" => true,
            "slanted" => slanted,
            word => panic!("edges that this test does not know: {word}"),
        }
    };
    rounded(&mut shapes, &body, &Matrix::IDENTITY, chosen, case.number("r"))
}

fn ball(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let quarter = case.name.starts_with("turn_quarter");
    let body = dome(&mut shapes, if quarter { PI } else { TAU })?;
    let chosen = |spots: [Vec3; 3]| quarter || spots.iter().all(|p| near(p.z, 0.0) && near(p.x.hypot(p.y), 10.0));
    rounded(&mut shapes, &body, &Matrix::IDENTITY, chosen, case.number("r"))
}

fn sunk(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let deep = case.number("deep");
    let block = cuboid(&mut shapes, [40.0, 40.0, 20.0], [0.0; 3])?;
    let arc = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: 10.0 }, start: -PI / 2.0, end: PI / 2.0 };
    let upright = line(v(0.0, 10.0, 0.0), v(0.0, -10.0, 0.0));
    let ball = turned(&mut shapes, numbered(vec![upright, arc]), TAU)?;
    let ball = moved(&mut shapes, &ball, &Matrix { origin: v(20.0, 20.0, 20.0 - deep), ..Matrix::IDENTITY })?;
    let body = body::join(&shapes, &[&block, &ball])?;
    let ring = (100.0 - deep * deep).sqrt();
    let chosen = |spots: [Vec3; 3]| {
        spots.iter().all(|p| near(p.z, 20.0) && ((p.x - 20.0).hypot(p.y - 20.0) - ring).abs() < 1e-5)
    };
    rounded(&mut shapes, &body, &Matrix::IDENTITY, chosen, case.number("r"))
}

fn twisted(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let way = 10.0 * case.number("lean").to_radians().tan();
    let low = [polygon(&[(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)])];
    let high = [polygon(&[(0.0, way), (40.0, -way), (40.0, 20.0), (0.0, 20.0)])];
    let above = Frame { origin: v(0.0, 0.0, 10.0), ..Frame::WORLD };
    let sections = [Section { place: Frame::WORLD, borders: &low }, Section { place: above, borders: &high }];
    let step = Loft { sections: &sections, rails: &[], centre_line: None, closed: false, solid: true };
    let body = loft(&mut shapes, &step)?;
    let chosen = |[_, m, _]: [Vec3; 3]| near(m.x, 20.0) && near(m.y, 0.0) && near(m.z, 10.0);
    rounded(&mut shapes, &body, &Matrix::IDENTITY, chosen, case.number("r"))
}

fn refused(case: &Case) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let r = case.number("r");
    match case.name.as_str() {
        "turn_refused_half_ball" => {
            let body = dome(&mut shapes, TAU)?;
            rounded(&mut shapes, &body, &Matrix::IDENTITY, |spots| spots.iter().all(|p| near(p.z, 0.0)), r)
        }
        "turn_refused_cone" => {
            let body = frustum(&mut shapes, 0.0)?;
            rounded(&mut shapes, &body, &Matrix::IDENTITY, |_| true, r)
        }
        "branch_refused_ellipse" => {
            let body = raised(&mut shapes, section(15.0, 10.0, PI), 0.0, 12.0)?;
            rounded(&mut shapes, &body, &Matrix::IDENTITY, |_| true, r)
        }
        name => panic!("a case that this test does not know: {name}"),
    }
}

fn made(case: &Case) -> Result<Ours> {
    let name = case.name.as_str();
    match name {
        _ if name.contains("refused") => refused(case),
        _ if name.starts_with("branch_pocket") => pocket(case),
        _ if name.starts_with("branch_") => prism(case),
        _ if name.starts_with("turn_cone") || name.starts_with("turn_cut") => cone(case),
        _ if name.starts_with("turn_half") || name.starts_with("turn_quarter") => ball(case),
        _ if name.starts_with("turn_sunk") => sunk(case),
        _ if name.starts_with("turn_twisted") => twisted(case),
        _ => panic!("a case that this test does not know: {name}"),
    }
}

/// Every case runs, also after one that panics.
#[test]
fn roundings_wide_branch() {
    compare("roundings-wide_branch", |case| {
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made(case)));
        run.unwrap_or_else(|panic| {
            let text = panic.downcast_ref::<String>().cloned();
            let text = text.or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
            Err(num::Error::broken(format!("panic in {}: {}", case.name, text.unwrap_or_default())))
        })
    });
}
