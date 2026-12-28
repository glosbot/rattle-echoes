// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Dimensions with formulas, what can still move, and messages with names. Expected values are worked out by hand.

use std::f64::consts::PI;

use num::{Fault, Vec2};
use sketch::solver::formula::{Formulas, text};
use sketch::solver::{Along, Constraint, Entity, Link, Movement, Shape, Size, Sketch, Values};

/// A rectangle of 40 x 30 with a corner in the origin; dimension 0 is the width, 1 the height, 2 the measured diagonal.
fn rectangle() -> (Sketch, Vec<(String, usize)>) {
    let mut sketch = Sketch::default();
    let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)].map(|(x, y)| sketch.point(x, y));
    sketch.points[corners[0]].fixed = true;
    for i in 0..4 {
        let line = sketch.line(corners[i], corners[(i + 1) % 4]);
        sketch.constrain(if i % 2 == 0 { Constraint::Horizontal(line) } else { Constraint::Vertical(line) });
    }
    let size = |a: usize, b: usize| Size::Distance { from: corners[a], to: corners[b], along: Along::Aligned };
    sketch.dimension(size(0, 1), 40.0);
    sketch.dimension(size(1, 2), 30.0);
    let diagonal = sketch.dimension(size(0, 2), 0.0);
    sketch.dimensions[diagonal].driving = false;
    let names = ["width", "height", "diagonal"].iter().enumerate().map(|(i, name)| (name.to_string(), i));
    (sketch, names.collect())
}

fn formulas(list: &[(&str, &str)]) -> Formulas {
    let mut formulas = Formulas::default();
    for (name, text) in list {
        formulas.set(name, text).unwrap();
    }
    formulas
}

fn value(values: &Values, name: &str) -> f64 {
    values.iter().find(|(known, _)| known == name).unwrap_or_else(|| panic!("{name}")).1.value
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} is not {b}");
}

#[test]
fn a_formula_drives_a_dimension() {
    let (mut sketch, names) = rectangle();
    let rules = formulas(&[("base", "1 in"), ("width", "2 * base + height"), ("half", "diagonal / 2")]);
    let (state, values) = sketch.solve_by(&names, &rules).unwrap();
    // 2 * 25.4 + 30 = 80.8
    near(sketch.points[2].at.x, 80.8);
    near(sketch.dimensions[0].value, 80.8);
    near(value(&values, "half"), 80.8f64.hypot(30.0) / 2.0);
    near(value(&values, "height"), 30.0);
    assert!(state.is_fully_defined());
    let label = text("{width:.1} x {height} mm, {diagonal:.2:in} in across", &values).unwrap();
    // hypot(80.8, 30) = 86.19 mm = 3.39 in
    assert_eq!(label, "80.8 x 30 mm, 3.39 in across");
}

#[test]
fn a_formula_reads_what_depends_on_it() {
    // width = diagonal / 2 with the height 30: w^2 + 900 = 4 w^2, so w = sqrt(300).
    let (mut sketch, names) = rectangle();
    let (_, values) = sketch.solve_by(&names, &formulas(&[("width", "diagonal / 2")])).unwrap();
    near(sketch.points[1].at.x, 300f64.sqrt());
    near(value(&values, "diagonal"), 1200f64.sqrt());
    // Reading and computing in turn would jump further each time: w = 4 d - 150, d^2 = w^2 + 900, so
    // 15 d^2 - 1200 d + 23400 = 0. With the smaller root the width would be negative, so d = 40 + sqrt(36000) / 30.
    let (mut sketch, names) = rectangle();
    let (_, values) = sketch.solve_by(&names, &formulas(&[("width", "4 * diagonal - 150")])).unwrap();
    let d = value(&values, "diagonal");
    near(d, 40.0 + 36000f64.sqrt() / 30.0);
    near(sketch.points[1].at.x, 4.0 * d - 150.0);
}

#[test]
fn formulas_that_cannot_work() {
    let refused = |list: &[(&str, &str)], part: &str| {
        let (mut sketch, names) = rectangle();
        let before = sketch.clone();
        let error = sketch.solve_by(&names, &formulas(list)).unwrap_err();
        assert_eq!(error.fault, Fault::Refused, "{error}");
        assert!(error.text.contains(part), "{error}");
        assert_eq!(sketch, before);
    };
    refused(&[("diagonal", "20 mm")], "only measures");
    refused(&[("width", "height - 40")], "never negative");
    refused(&[("width", "30 deg")], "a length is needed");
    refused(&[("width", "depth")], "unknown name depth");
    refused(&[("width", "2 * height"), ("height", "width / 2")], "needs");
    // The diagonal is longer than the width for every width.
    refused(&[("width", "diagonal + 5")], "");
    let (mut sketch, mut names) = rectangle();
    names.push(("depth".to_string(), 7));
    assert_eq!(sketch.solve_by(&names, &Formulas::default()).unwrap_err().fault, Fault::Broken);
}

#[test]
fn an_angle_by_a_formula() {
    let mut sketch = Sketch::default();
    let (a, b) = (sketch.fixed_point(0.0, 0.0), sketch.point(20.0, 3.0));
    let line = sketch.line(a, b);
    let slope = sketch.dimension(Size::Slope(line), 0.1);
    let names = vec![("slope".to_string(), slope)];
    // A bare number is in degrees.
    sketch.solve_by(&names, &formulas(&[("slope", "90 / 2")])).unwrap();
    near(sketch.points[b].at.x, sketch.points[b].at.y);
    sketch.solve_by(&names, &formulas(&[("slope", "atan2(3; 4)")])).unwrap();
    near(sketch.points[b].at.y / sketch.points[b].at.x, 0.75);
}

#[test]
fn which_way_points_can_move() {
    let mut sketch = Sketch::default();
    let (origin, end, alone) = (sketch.fixed_point(0.0, 0.0), sketch.point(30.0, 40.0), sketch.point(5.0, 5.0));
    let line = sketch.line(origin, end);
    assert_eq!(sketch.movements().unwrap(), [Movement::Anywhere(end), Movement::Anywhere(alone)]);
    // At a fixed distance from the origin it goes across the line: 90 degrees more than atan(4/3).
    sketch.dimension(Size::Length(line), 50.0);
    let [Movement::Along(point, angle), Movement::Anywhere(_)] = sketch.movements().unwrap()[..] else { panic!() };
    assert_eq!(point, end);
    near(angle, (40f64).atan2(30.0) + PI / 2.0);
    // On the line it goes along it.
    sketch.dimensions.clear();
    let slider = sketch.point(15.0, 20.0);
    sketch.constrain(Constraint::Coincident(slider, Entity::Curve(line)));
    sketch.points[end].fixed = true;
    let found = sketch.movements().unwrap();
    let Movement::Along(point, angle) = found[1] else { panic!("{found:?}") };
    assert_eq!(point, slider);
    near(angle, (40f64).atan2(30.0));
    // A horizontal rule leaves the x axis, never an angle just below pi.
    let (a, b) = (sketch.fixed_point(0.0, 7.0), sketch.point(9.0, 7.0));
    sketch.constrain(Constraint::HorizontalPoints(a, b));
    let circle = sketch.circle(a, 3.0);
    let found = sketch.movements().unwrap();
    assert!(found.contains(&Movement::Along(b, 0.0)), "{found:?}");
    assert!(found.contains(&Movement::Size(circle)), "{found:?}");
    // The number of directions agrees: `alone` 2, the slider 1, b 1, the radius 1.
    assert_eq!(sketch.state().unwrap().free, 5);
}

#[test]
fn a_point_on_an_ellipse_moves_along_it() {
    let mut sketch = Sketch::default();
    let centre = sketch.fixed_point(0.0, 0.0);
    let oval = sketch.curve(Shape::Ellipse { centre, direction: 0.0, first: 20.0, second: 10.0, ends: None });
    sketch.curves[oval].fixed = true;
    // At 45 degrees of its parameter the tangent is (-20, 10).
    let half = 0.5f64.sqrt();
    let point = sketch.point(20.0 * half, 10.0 * half);
    sketch.constrain(Constraint::Coincident(point, Entity::Curve(oval)));
    let [Movement::Along(_, angle)] = sketch.movements().unwrap()[..] else { panic!() };
    assert!((angle - (10f64).atan2(-20.0)).abs() < 1e-6, "{angle}");
}

#[test]
fn messages_have_names() {
    let (mut sketch, _) = rectangle();
    let again = sketch.constrain(Constraint::Parallel(0, 2));
    let state = sketch.solve().unwrap();
    assert_eq!(
        sketch.report(&state),
        format!("fully defined\nsays nothing new: constraint {again} (curves 0 and 2 are parallel)")
    );
    sketch.dimensions[2] = sketch::solver::Dimension { value: 60.0, driving: true, ..sketch.dimensions[2] };
    let trouble = sketch.solve().unwrap_err();
    let words = sketch.explain(&trouble);
    for part in
        ["dimension 0 (the distance from point 0 to point 1)", "dimension 2 (the distance from point 0 to point 2)"]
    {
        assert!(words.contains(part), "{words}");
    }
    assert_eq!(sketch.name(Link::Constraint(99)), "constraint 99, which does not exist");
    let mut free = Sketch::default();
    free.points.push(sketch::solver::Point { at: Vec2::new(1.0, 2.0), ..sketch.points[1] });
    let state = free.solve().unwrap();
    assert_eq!(free.report(&state), "2 directions are free\ncan move: point 0");
}
