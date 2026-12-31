// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Views, hidden lines, sections, hatching and the parts of a view, with wrong bodies, views and numbers.

use crate::{sound, table};
use body::{Body, Shapes};
use drawing::{
    Along, BreakLine, Cut, Explosion, Hatching, Ink, Outline, Pattern, Pen, QuickBody, Section, Strip, View, broken,
    clipped, detail, exploded, hatch, hidden_lines, hidden_lines_and_grid, line, quick_lines, section_view,
};
use geom::{Frame, Segment};
use num::{Vec2, Vec3};

fn cube(shapes: &mut Shapes) -> Body {
    feature::cuboid(shapes, &Frame::WORLD, Vec3::new(20.0, 30.0, 10.0)).unwrap()
}

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn square(size: f64) -> Vec<Segment> {
    let c = [v(0.0, 0.0), v(size, 0.0), v(size, size), v(0.0, size)];
    (0..4).filter_map(|i| line(c[i], c[(i + 1) % 4])).collect()
}

fn drawn() -> Ink {
    let mut ink = Ink::default();
    for s in square(40.0) {
        ink.draw(s, Pen::Visible);
    }
    ink.write(v(5.0, 5.0), 3.5, drawing::Anchor::Left, "a");
    ink
}

#[test]
fn views() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let nothing = Shapes::default();
    let nan = Vec3::X * f64::NAN;
    let bent = View { place: Frame { origin: nan, ..Frame::WORLD }, eye: None };
    let eye = |far| View { eye: Some(far), ..View::top() };
    let lines = |view: View| {
        let (shapes, body) = (&shapes, &body);
        Box::new(move || hidden_lines(shapes, &[body], &view).map(|_| ()))
    };
    table(vec![
        ("along nothing", Box::new(|| View::along(Vec3::ZERO, Vec3::Z).map(|_| ())), "direction"),
        ("along its up", Box::new(|| View::along(Vec3::Z, Vec3::Z).map(|_| ())), "direction"),
        ("along NaN", Box::new(move || View::along(nan, Vec3::Z).map(|_| ())), "direction"),
        ("an eye at the point", Box::new(|| View::from_eye(Vec3::X, Vec3::X, Vec3::Z).map(|_| ())), "direction"),
        ("a frame of NaN", lines(bent), ""),
        ("an eye of 0", lines(eye(0.0)), "eye"),
        ("an eye of NaN", lines(eye(f64::NAN)), "eye"),
        ("a body behind the eye", lines(eye(1.0)), "eye"),
        ("a body of other shapes", Box::new(|| hidden_lines(&nothing, &[&body], &View::top()).map(|_| ())), "surface"),
        (
            "a grid on a body of other shapes",
            Box::new(|| {
                let topology = body::topology(&shapes, &body)?;
                hidden_lines_and_grid(&nothing, &[&body], &[topology], &View::top(), [2, 2]).map(|_| ())
            }),
            "surface",
        ),
        ("a tolerance of 0", Box::new(|| quick_lines(&[], &View::top(), 0.0).map(|_| ())), "tolerance"),
        ("a tolerance of NaN", Box::new(|| quick_lines(&[], &View::top(), f64::NAN).map(|_| ())), "tolerance"),
        (
            "a mesh with a point of NaN",
            Box::new(move || QuickBody::from_triangles(&[nan; 3], &[[0, 1, 2]], 0.5).map(|_| ())),
            "number",
        ),
        (
            "a mesh without the point",
            Box::new(|| QuickBody::from_triangles(&[Vec3::ZERO], &[[0, 1, 2]], 0.5).map(|_| ())),
            "not there",
        ),
        ("an angle of 4", Box::new(|| QuickBody::from_triangles(&[], &[], 4.0).map(|_| ())), "angle"),
        (
            "a quick body of other shapes",
            Box::new(|| QuickBody::from_body(&nothing, &body, None).map(|_| ())),
            "surface",
        ),
    ]);
    // Nothing is a harmless input
    assert!(hidden_lines(&shapes, &[], &View::top()).unwrap().is_empty());
    assert!(quick_lines(&[], &View::top(), 0.01).unwrap().is_empty());
}

#[test]
fn hatching() {
    let how = Hatching::default;
    let run = |borders: Vec<Vec<Segment>>, h: Hatching| Box::new(move || hatch(&borders, &h, &[]).map(|_| ()));
    let with = |change: &dyn Fn(&mut Hatching)| {
        let mut h = how();
        change(&mut h);
        h
    };
    table(vec![
        ("an open border", run(vec![square(10.0)[..3].to_vec()], how()), "closed"),
        ("a border of nothing", run(vec![vec![]], how()), ""),
        ("a spacing of 0", run(vec![square(10.0)], with(&|h| h.spacing = Some(0.0))), "spacing"),
        ("a negative spacing", run(vec![square(10.0)], with(&|h| h.spacing = Some(-1.0))), "spacing"),
        ("a spacing of NaN", run(vec![square(10.0)], with(&|h| h.spacing = Some(f64::NAN))), "spacing"),
        ("an angle of NaN", run(vec![square(10.0)], with(&|h| h.angle = f64::NAN)), "numbers"),
        ("a thinness below 0", run(vec![square(10.0)], with(&|h| h.thin = -1.0)), "numbers"),
        ("an offset of NaN", run(vec![square(10.0)], with(&|h| h.offset = f64::NAN)), "numbers"),
        (
            "a free box of NaN",
            Box::new(|| hatch(&[square(10.0)], &how(), &[[v(f64::NAN, 0.0), v(1.0, 1.0)]]).map(|_| ())),
            "free",
        ),
        ("too many lines", run(vec![square(1e6)], with(&|h| h.spacing = Some(0.1))), "20000"),
        ("too many zigzags", run(vec![square(1e6)], with(&|h| h.kind = Pattern::Insulation)), "20000"),
    ]);
    for pattern in [Pattern::General, Pattern::Steel, Pattern::Brass, Pattern::Plastic, Pattern::Insulation] {
        sound(&hatch(&[square(10.0)], &with(&|h| h.kind = pattern), &[[v(1.0, 1.0), v(3.0, 3.0)]]).unwrap());
    }
    assert!(hatch(&[], &how(), &[]).is_err());
    assert!(drawing::neighbours(&[], &how()).is_empty());
}

#[test]
fn details_cuts_and_placing() {
    let ink = drawn();
    let circle = |radius: f64| Outline::Circle { centre: v(0.0, 0.0), radius };
    let detailed = |outline: Outline, scale: f64, letter: &'static str, at: Vec2| {
        let ink = &ink;
        Box::new(move || detail(ink, &outline, scale, letter, at).map(|_| ()))
    };
    let strip = |from: f64, to: f64| Strip { along: Along::X, from, to };
    let cut = |strips: Vec<Strip>, gap: f64| {
        let ink = &ink;
        Box::new(move || broken(ink, &strips, gap, BreakLine::Freehand).map(|_| ()))
    };
    let placed = |scale: f64, angle: f64, to: Vec2| {
        let ink = &ink;
        Box::new(move || ink.placed(scale, angle, to).map(|_| ()))
    };
    let origin = v(0.0, 0.0);
    table(vec![
        ("a circle of 0", detailed(circle(0.0), 2.0, "A", origin), "circle"),
        ("a circle of NaN", detailed(circle(f64::NAN), 2.0, "A", origin), "circle"),
        ("an endless circle", detailed(circle(f64::INFINITY), 2.0, "A", origin), "circle"),
        ("a box without room", detailed(Outline::Box { low: origin, high: origin }, 2.0, "A", origin), "rectangle"),
        ("a scale of 0", detailed(circle(5.0), 0.0, "A", origin), "scale"),
        ("no letter", detailed(circle(5.0), 2.0, "", origin), "letter"),
        ("a place of NaN", detailed(circle(5.0), 2.0, "A", v(f64::NAN, 0.0)), "place"),
        (
            "an empty detail",
            detailed(Outline::Circle { centre: v(900.0, 0.0), radius: 1.0 }, 2.0, "A", origin),
            "nothing",
        ),
        ("no outline", Box::new(|| clipped(&ink, &[], true).map(|_| ())), "outline"),
        ("an open outline", Box::new(|| clipped(&ink, &square(5.0)[..2], true).map(|_| ())), ""),
        ("no strips", cut(vec![], 2.0), "strips"),
        ("a negative gap", cut(vec![strip(10.0, 20.0)], -1.0), "gap"),
        ("a gap of NaN", cut(vec![strip(10.0, 20.0)], f64::NAN), "gap"),
        ("a strip backwards", cut(vec![strip(20.0, 10.0)], 2.0), "smaller"),
        ("a strip of NaN", cut(vec![strip(f64::NAN, 10.0)], 2.0), "smaller"),
        ("a strip outside", cut(vec![strip(-10.0, 10.0)], 2.0), "inside"),
        ("strips that overlap", cut(vec![strip(5.0, 15.0), strip(10.0, 20.0)], 2.0), "overlap"),
        ("a scale of NaN for ink", placed(f64::NAN, 0.0, origin), "scale"),
        ("an angle of NaN", placed(1.0, f64::NAN, origin), "scale"),
    ]);
    sound(&detail(&ink, &circle(30.0), 2.0, "A", origin).unwrap().view);
}

#[test]
fn sections_and_explosions() {
    let mut shapes = Shapes::default();
    let body = cube(&mut shapes);
    let section = |cut: Cut, view: View| {
        let shapes = shapes.clone();
        let body = &body;
        move || {
            let mut shapes = shapes.clone();
            section_view(&mut shapes, &[body], &view, &Section::new(cut.clone())).map(|_| ())
        }
    };
    table(vec![
        ("a depth of NaN", Box::new(section(Cut::Whole { depth: f64::NAN }, View::top())), "number"),
        ("an endless depth", Box::new(section(Cut::Whole { depth: f64::INFINITY }, View::top())), "number"),
        (
            "a section in perspective",
            Box::new(section(Cut::Whole { depth: 5.0 }, View { eye: Some(100.0), ..View::top() })),
            "",
        ),
        (
            "no bodies to move",
            Box::new(|| exploded(&mut shapes.clone(), &[], &Explosion::Outwards { gap: 1.0 }).map(|_| ())),
            "no body",
        ),
        (
            "a negative gap",
            Box::new(|| exploded(&mut shapes.clone(), &[&body], &Explosion::Outwards { gap: -1.0 }).map(|_| ())),
            "gap",
        ),
        (
            "too few ways",
            Box::new(|| exploded(&mut shapes.clone(), &[&body], &Explosion::Given(vec![])).map(|_| ())),
            "way",
        ),
        (
            "a way of NaN",
            Box::new(|| {
                let ways = Explosion::Given(vec![Vec3::X * f64::NAN]);
                exploded(&mut shapes.clone(), &[&body], &ways).map(|_| ())
            }),
            "way",
        ),
        (
            "along no axis",
            Box::new(|| {
                let how = Explosion::Along { axis: Vec3::ZERO, gap: 1.0 };
                exploded(&mut shapes.clone(), &[&body], &how).map(|_| ())
            }),
            "",
        ),
    ]);
}
