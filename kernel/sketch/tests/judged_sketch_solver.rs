// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What the solver finds, compared with OpenCascade and OpenSCAD: `cases/judged/sketch-solver*.txt`.

// It finds its cases from CARGO_MANIFEST_DIR. The build with Rattle gives that only to tests that name it.
#[path = "../../cases/judged.rs"]
mod judged;

use std::f64::consts::PI;

use judged::{Case, Ours};
use num::{Error, Vec2};
use sketch::solver::{Along, Constraint, CurveId, Entity, PointId, Shape, Size, Sketch};

/// An error of the sketch, or `Fault::Name` when the case itself asks for something that is not there.
type Answer = num::Result<Ours>;

fn points(sketch: &mut Sketch, rows: &[Vec<f64>]) -> Vec<PointId> {
    rows.iter().map(|row| sketch.point(row[0], row[1])).collect()
}

fn ellipse(sketch: &mut Sketch, centre: [f64; 2], degrees: f64, radii: [f64; 2]) -> CurveId {
    let centre = sketch.point(centre[0], centre[1]);
    let direction = degrees.to_radians();
    sketch.curve(Shape::Ellipse { centre, direction, first: radii[0], second: radii[1], ends: None })
}

/// A line through two points, held.
fn rail(sketch: &mut Sketch, case: &Case, name: &str) -> CurveId {
    let ends = points(sketch, &case.rows(name));
    let line = sketch.line(ends[0], ends[1]);
    sketch.curves[line].fixed = true;
    line
}

#[test]
fn a_point_comes_onto_a_curve() {
    judged::compare("sketch-solver-on", |case| -> Answer {
        let mut sketch = Sketch::default();
        let curve = match case.word("kind") {
            "ellipse" => ellipse(&mut sketch, case.two("centre"), case.number("angle"), case.two("radii")),
            "fitted" | "doubled" => {
                let closed = case.word("kind") == "fitted" && case.number("closed") == 1.0;
                let points = points(&mut sketch, &case.rows("points"));
                sketch.curve(Shape::Fitted { points, closed, start: None, end: None })
            }
            kind => {
                let points = points(&mut sketch, &case.rows("poles"));
                sketch.curve(Shape::Control {
                    points,
                    degree: case.number("degree") as usize,
                    closed: kind == "closed",
                })
            }
        };
        sketch.curves[curve].fixed = true;
        let [x, y] = case.two("at");
        let point = sketch.point(x, y);
        sketch.constrain(Constraint::Coincident(point, Entity::Curve(curve)));
        sketch.solve()?;
        let at = sketch.points[point].at;
        Ok(Ours::numbers(&[("x", at.x), ("y", at.y), ("way", (at - Vec2::new(x, y)).length())]))
    });
}

#[test]
fn curves_touch_between_the_ends() {
    judged::compare("sketch-solver-tangent", |case| -> Answer {
        let mut sketch = Sketch::default();
        let curve = if case.word("what") == "ellipse" {
            ellipse(&mut sketch, case.two("middle"), case.number("angle"), case.two("radii"))
        } else {
            let points = points(&mut sketch, &case.rows("poles"));
            sketch.curve(Shape::Control { points, degree: 3, closed: case.number("closed") == 1.0 })
        };
        sketch.curves[curve].fixed = true;
        let [x, y] = case.two("at");
        let end = sketch.point(x, y);
        if case.word("how") == "tangent_line" {
            let [a, b] = case.two("pivot");
            let pivot = sketch.fixed_point(a, b);
            let line = sketch.line(pivot, end);
            sketch.constrain(Constraint::Tangent(line, curve));
            sketch.solve()?;
            let at = sketch.points[end].at;
            return Ok(Ours::numbers(&[("x", at.x), ("y", at.y), ("way", (at - Vec2::new(x, y)).length())]));
        }
        let radius = case.number("r");
        let circle = sketch.circle(end, radius);
        sketch.constrain(Constraint::Tangent(circle, curve));
        match case.word("how") {
            "pinned" => sketch.points[end].fixed = true,
            "rolls" => {
                let rail = rail(&mut sketch, case, "rail");
                sketch.constrain(Constraint::Coincident(end, Entity::Curve(rail)));
                sketch.dimension(Size::Radius(circle), radius);
            }
            "between" => {
                let rail = rail(&mut sketch, case, "rail");
                sketch.constrain(Constraint::Tangent(circle, rail));
                sketch.dimension(Size::Radius(circle), radius);
            }
            "three" => {
                for name in ["rail", "wall"] {
                    let rail = rail(&mut sketch, case, name);
                    sketch.constrain(Constraint::Tangent(circle, rail));
                }
            }
            _ => {}
        }
        sketch.solve()?;
        let Shape::Circle { radius, .. } = sketch.curves[circle].shape else { return Err(Error::name("no circle")) };
        let at = sketch.points[end].at;
        Ok(Ours::numbers(&[("x", at.x), ("y", at.y), ("r", radius)]))
    });
}

/// The curves of a case as `sketch-solver-size.py` writes them, held.
fn held(sketch: &mut Sketch, case: &Case) -> Vec<CurveId> {
    let mut curves = Vec::new();
    for name in ["one", "two"].map(|name| case.word(name)).into_iter().filter(|name| *name != "none") {
        let v = case.list(name);
        let around = |sketch: &mut Sketch, angle: f64| {
            // On the ellipse, and on the circle, whose two radii are the same.
            let (turn, a, b) = if name == "arc" { (0.0, v[2], v[2]) } else { (v[2].to_radians(), v[3], v[4]) };
            let ((sin, cos), (up, along)) = (angle.to_radians().sin_cos(), turn.sin_cos());
            sketch.point(v[0] + a * cos * along - b * sin * up, v[1] + a * cos * up + b * sin * along)
        };
        let curve = match name {
            "circle" => {
                let centre = sketch.point(v[0], v[1]);
                sketch.circle(centre, v[2])
            }
            "line" => {
                let (a, b) = (sketch.point(v[0], v[1]), sketch.point(v[2], v[3]));
                sketch.line(a, b)
            }
            "arc" => {
                let centre = sketch.point(v[0], v[1]);
                let (start, end) = (around(sketch, v[3]), around(sketch, v[4]));
                sketch.arc(centre, start, end)
            }
            "open" | "ring" => {
                let points = points(sketch, &case.rows(name));
                sketch.curve(Shape::Control { points, degree: 3, closed: name == "ring" })
            }
            _ => {
                let centre = sketch.point(v[0], v[1]);
                let ends = (name == "piece").then(|| (around(sketch, v[5]), around(sketch, v[6])));
                let direction = v[2].to_radians();
                sketch.curve(Shape::Ellipse { centre, direction, first: v[3], second: v[4], ends })
            }
        };
        sketch.curves[curve].fixed = true;
        curves.push(curve);
    }
    curves
}

fn xy(sketch: &Sketch, point: PointId) -> Answer {
    let at = sketch.points[point].at;
    Ok(Ours::numbers(&[("x", at.x), ("y", at.y)]))
}

fn added(sketch: &mut Sketch, case: &Case, name: &str) -> PointId {
    let [x, y] = case.two(name);
    sketch.point(x, y)
}

#[test]
fn dimensions_read_and_drive() {
    judged::compare("sketch-solver-size", |case| -> Answer {
        let mut sketch = Sketch::default();
        let curves = held(&mut sketch, case);
        let read = |sketch: &Sketch, size: Size| -> Answer {
            let value = sketch.measure(&size).map_err(Error::refused)?;
            let value = if size.is_angle(sketch) { value.to_degrees() } else { value };
            Ok(Ours::numbers(&[("size", value)]))
        };
        let how = case.word("how");
        match how {
            "length" => read(&sketch, Size::Length(curves[0])),
            "near" | "far" => {
                let from = match curves.get(1) {
                    Some(_) => Entity::Curve(curves[0]),
                    None => Entity::Point(added(&mut sketch, case, "at")),
                };
                let to = *curves.last().ok_or(Error::name("no curve"))?;
                read(&sketch, Size::Reach { from, from_far: false, to, far: how == "far" })
            }
            "along" => {
                let (from, to) = (added(&mut sketch, case, "a"), added(&mut sketch, case, "b"));
                let along = Along::Direction(case.number("along").to_radians());
                read(&sketch, Size::Distance { from, to, along })
            }
            "angle" => {
                let [corner, from, to] = ["at", "a", "b"].map(|name| added(&mut sketch, case, name));
                read(&sketch, Size::AngleAt { corner, from, to })
            }
            "slides_near" | "slides_far" => {
                let point = added(&mut sketch, case, "at");
                let start = case.list("at");
                let start = sketch.fixed_point(start[0], start[1]);
                let end = case.list("rail");
                let end = sketch.fixed_point(end[0], end[1]);
                let rail = sketch.line(start, end);
                sketch.constrain(Constraint::Coincident(point, Entity::Curve(rail)));
                let from = Entity::Point(point);
                let size = Size::Reach { from, from_far: false, to: curves[0], far: how == "slides_far" };
                sketch.dimension(size, case.number("value"));
                sketch.solve()?;
                xy(&sketch, point)
            }
            "stretches" => {
                let oval = curves[0];
                sketch.curves[oval].fixed = false;
                sketch.points[0].fixed = true;
                sketch.constrain(Constraint::Horizontal(oval));
                sketch.dimension(Size::SecondRadius(oval), case.list("ellipse")[4]);
                sketch.dimension(Size::Length(oval), case.number("value"));
                sketch.solve()?;
                read(&sketch, Size::FirstRadius(oval))
            }
            "pulls" => {
                let pole = case.number("pole") as usize;
                sketch.curves[curves[0]].fixed = false;
                for (id, point) in sketch.points.iter_mut().enumerate() {
                    point.fixed = id != pole;
                }
                let start = sketch.points[pole].at;
                let still = sketch.fixed_point(start.x, start.y);
                sketch.constrain(Constraint::HorizontalPoints(still, pole));
                sketch.dimension(Size::Length(curves[0]), case.number("value"));
                sketch.solve()?;
                Ok(Ours::numbers(&[("size", sketch.points[pole].at.x)]))
            }
            "swings" => {
                let arc = curves[0];
                sketch.curves[arc].fixed = false;
                let Shape::Arc { centre, start, end } = sketch.curves[arc].shape else {
                    return Err(Error::name("no arc"));
                };
                (sketch.points[centre].fixed, sketch.points[start].fixed) = (true, true);
                sketch.dimension(Size::Length(arc), case.number("value"));
                sketch.solve()?;
                xy(&sketch, end)
            }
            _ => {
                let (circle, to) = (curves[0], curves[1]);
                sketch.curves[circle].fixed = false;
                sketch.points[0].fixed = true;
                let size = Size::Reach { from: Entity::Curve(circle), from_far: false, to, far: false };
                sketch.dimension(size, case.number("value"));
                sketch.solve()?;
                read(&sketch, Size::Radius(circle))
            }
        }
    });
}

#[test]
fn rules_on_curves() {
    judged::compare("sketch-solver-rule", |case| -> Answer {
        let mut sketch = Sketch::default();
        let curves = held(&mut sketch, case);
        let how = case.word("how");
        match how {
            "middle" => {
                let point = added(&mut sketch, case, "at");
                sketch.constrain(Constraint::MidPoint(point, curves[0]));
                sketch.solve()?;
                xy(&sketch, point)
            }
            "smooth" => {
                let from = match &sketch.curves[curves[0]].shape {
                    Shape::Control { points, .. } => points[points.len() - 1],
                    Shape::Ellipse { ends: Some((_, end)), .. } => *end,
                    _ => return Err(Error::name("no end")),
                };
                let centre = added(&mut sketch, case, "at");
                let at = [centre, from].map(|point| sketch.points[point].at);
                // The other end of the arc, wherever.
                let end = sketch.point(2.0 * at[0].x - at[1].x + 1.0, 2.0 * at[0].y - at[1].y);
                let arc = sketch.arc(centre, from, end);
                sketch.constrain(Constraint::Smooth(curves[0], arc));
                sketch.solve()?;
                let at = [centre, from].map(|point| sketch.points[point].at);
                Ok(Ours::numbers(&[("x", at[0].x), ("y", at[0].y), ("r", (at[1] - at[0]).length())]))
            }
            "mirrored" => {
                let axis = rail_of(&mut sketch, &case.list("axis"));
                // The copy is drawn somewhere near and finds its place.
                let shape = match sketch.curves[curves[0]].shape.clone() {
                    Shape::Control { points, degree, closed } => {
                        let points = points.iter().map(|&point| near_mirrored(&mut sketch, point, axis)).collect();
                        Shape::Control { points, degree, closed }
                    }
                    Shape::Ellipse { centre, direction, first, second, .. } => {
                        let centre = near_mirrored(&mut sketch, centre, axis);
                        let direction = 0.4 - direction;
                        Shape::Ellipse { centre, direction, first: first + 1.0, second: second - 0.5, ends: None }
                    }
                    _ => return Err(Error::name("no such curve")),
                };
                let copy = sketch.curve(shape);
                sketch.constrain(Constraint::Symmetric(Entity::Curve(curves[0]), Entity::Curve(copy), axis));
                sketch.solve()?;
                place_on(&sketch, copy, case.number("part"))
            }
            "as_long" => {
                let centre = added(&mut sketch, case, "at");
                let circle = sketch.circle(centre, case.number("r"));
                sketch.constrain(Constraint::SameLength(curves[0], circle));
                sketch.solve()?;
                Ok(Ours::numbers(&[("r", sketch.measure(&Size::Radius(circle)).map_err(Error::refused)?)]))
            }
            "beside" => {
                let points = ["rail", "wall"].map(|name| {
                    let v = case.list(name);
                    let rail = rail_of(&mut sketch, &v);
                    let point = sketch.point(v[0], v[1]);
                    sketch.constrain(Constraint::Coincident(point, Entity::Curve(rail)));
                    point
                });
                let aside = sketch.constrain(Constraint::Aside { curve: curves[0], points: points.to_vec() });
                sketch.dimension(Size::OffsetOf(aside), case.number("value"));
                sketch.solve()?;
                let [a, b] = points.map(|point| sketch.points[point].at);
                Ok(Ours::numbers(&[("x0", a.x), ("y0", a.y), ("x1", b.x), ("y1", b.y)]))
            }
            "collinear" => {
                let (a, b) = (added(&mut sketch, case, "at"), added(&mut sketch, case, "end"));
                let (line, other) = (sketch.line(a, b), rail_of(&mut sketch, &case.list("other")));
                sketch.constrain(Constraint::Collinear(line, other));
                sketch.solve()?;
                let [a, b] = [a, b].map(|point| sketch.points[point].at);
                Ok(Ours::numbers(&[("x0", a.x), ("y0", a.y), ("x1", b.x), ("y1", b.y)]))
            }
            "turned" => {
                let [first, centre, copy] = ["first", "pivot", "at"].map(|name| added(&mut sketch, case, name));
                (sketch.points[first].fixed, sketch.points[centre].fixed) = (true, true);
                let angle = case.number("angle").to_radians();
                sketch.constrain(Constraint::Turned { centre, angle, copies: vec![(first, copy)] });
                sketch.solve()?;
                xy(&sketch, copy)
            }
            "across" => {
                let (point, axis) = (added(&mut sketch, case, "at"), rail_of(&mut sketch, &case.list("other")));
                sketch.dimension(Size::AcrossAxis { axis, to: Entity::Point(point) }, case.number("value"));
                sketch.solve()?;
                xy(&sketch, point)
            }
            "concentric" => {
                let centre = added(&mut sketch, case, "at");
                let circle = sketch.circle(centre, 12.0);
                sketch.constrain(Constraint::Concentric(curves[0], circle));
                sketch.dimension(Size::Gap(curves[0], circle), case.number("value"));
                sketch.solve()?;
                let (at, r) =
                    (sketch.points[centre].at, sketch.measure(&Size::Radius(circle)).map_err(Error::refused)?);
                Ok(Ours::numbers(&[("x", at.x), ("y", at.y), ("r", r)]))
            }
            _ => {
                let [x, y] = case.two("pivot");
                let pivot = sketch.fixed_point(x, y);
                let end = added(&mut sketch, case, "at");
                let line = sketch.line(pivot, end);
                let other =
                    (curves.is_empty() && how.starts_with("p")).then(|| rail_of(&mut sketch, &case.list("other")));
                let other = other.or(curves.first().copied());
                sketch.constrain(match (how, other) {
                    ("horizontal", _) => Constraint::Horizontal(line),
                    ("vertical", _) => Constraint::Vertical(line),
                    ("parallel", Some(other)) => Constraint::Parallel(line, other),
                    ("perpendicular" | "upright", Some(other)) => Constraint::Perpendicular(line, other),
                    _ => return Err(Error::name("no such rule")),
                });
                sketch.solve()?;
                xy(&sketch, end)
            }
        }
    });
}

/// A held line through two places.
fn rail_of(sketch: &mut Sketch, v: &[f64]) -> CurveId {
    let (a, b) = (sketch.fixed_point(v[0], v[1]), sketch.fixed_point(v[2], v[3]));
    sketch.line(a, b)
}

/// A point up to 2 mm beside the mirrored place of another one.
fn near_mirrored(sketch: &mut Sketch, point: PointId, axis: CurveId) -> PointId {
    let Shape::Line { start, end } = sketch.curves[axis].shape else { return point };
    let [at, start, end] = [point, start, end].map(|point| sketch.points[point].at);
    let along = end - start;
    let foot = start + along * ((at - start).dot(along) / along.dot(along));
    let by = Vec2::new(f64::from(point as u32 % 3) - 1.0, f64::from(point as u32 % 2) - 0.6);
    let copy = foot * 2.0 - at + by;
    sketch.point(copy.x, copy.y)
}

/// The place at a part of the parameters of a curve, computed by de Boor's rule or from the radii. A mirrored ellipse is
/// followed the other way round.
fn place_on(sketch: &Sketch, curve: CurveId, part: f64) -> Answer {
    let at = |point: PointId| sketch.points[point].at;
    let place = match &sketch.curves[curve].shape {
        Shape::Ellipse { centre, direction, first, second, .. } => {
            let (sin, cos) = (-part * (2.0 * PI)).sin_cos();
            let (up, along) = direction.sin_cos();
            at(*centre) + Vec2::new(along, up) * (first * cos) + Vec2::new(-up, along) * (second * sin)
        }
        Shape::Control { points, degree, closed } => {
            let (n, degree) = (points.len(), *degree);
            // As the judge's knots: 0, 1, 2 ... once each around a closed one, and with clamped ends for an open one.
            let spans = if *closed { n } else { n - degree };
            let knot = |i: isize| if *closed { i as f64 } else { (i as f64).clamp(0.0, spans as f64) };
            let t = part * spans as f64;
            let span = (t.floor() as usize).min(spans - 1) as isize;
            // The pole i belongs to the knots i - degree to i + 1.
            let pole = |i: isize| at(points[(i.rem_euclid(n as isize)) as usize]);
            let mut row: Vec<Vec2> = (0..=degree as isize).map(|i| pole(span + i)).collect();
            for level in 1..=degree as isize {
                for i in (level..=degree as isize).rev() {
                    let low = knot(span + i - degree as isize);
                    let high = knot(span + i + 1 - level);
                    let share = (t - low) / (high - low);
                    row[i as usize] = row[i as usize - 1] * (1.0 - share) + row[i as usize] * share;
                }
            }
            row[degree]
        }
        _ => return Err(Error::name("no such curve")),
    };
    Ok(Ours::numbers(&[("x", place.x), ("y", place.y)]))
}

/// Area, first moments and the moment about the origin of plates, pieces and holes, all by closed formulas.
struct Plate {
    area: f64,
    first: Vec2,
    turn: f64,
}

impl Plate {
    fn new() -> Plate {
        Plate { area: 0.0, first: Vec2::new(0.0, 0.0), turn: 0.0 }
    }

    /// Adds a piece by its area, its centre and its moment about that centre; a hole has a negative sign.
    fn piece(&mut self, sign: f64, area: f64, centre: Vec2, own: f64) {
        self.area += sign * area;
        self.first = self.first + centre * (sign * area);
        self.turn += sign * (own + area * centre.dot(centre));
    }

    fn disc(&mut self, sign: f64, centre: Vec2, r: f64) {
        self.piece(sign, PI * r * r, centre, PI * r.powi(4) / 2.0);
    }

    /// Half of a disc, whose middle lies in the direction `out`.
    fn half_disc(&mut self, centre: Vec2, r: f64, out: Vec2) {
        let (area, by) = (PI * r * r / 2.0, 4.0 * r / (3.0 * PI));
        self.piece(1.0, area, centre + out * (by / out.length()), PI * r.powi(4) / 4.0 - area * by * by);
    }

    /// A polygon as triangles from the origin.
    fn polygon(&mut self, corners: &[Vec2]) {
        let mut sum = Plate::new();
        for (i, &a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            let twice = a.cross(b);
            sum.area += twice / 2.0;
            sum.first = sum.first + (a + b) * (twice / 6.0);
            sum.turn += twice * (a.dot(a) + a.dot(b) + b.dot(b)) / 12.0;
        }
        let sign = if sum.area < 0.0 { -1.0 } else { 1.0 };
        self.area += sign * sum.area;
        self.first = self.first + sum.first * sign;
        self.turn += sign * sum.turn;
    }

    fn told(self) -> Answer {
        let centre = self.first * (1.0 / self.area);
        let turn = self.turn - self.area * centre.dot(centre);
        Ok(Ours::numbers(&[("area", self.area), ("x", centre.x), ("y", centre.y), ("turn", turn)]))
    }
}

/// Holes where they are drawn: somewhere beside the place that they shall get. `None` for those left out.
fn holes(sketch: &mut Sketch, case: &Case, places: &[Vec2]) -> Vec<Option<Entity>> {
    let (r, out) = (case.number("r"), case.list("out"));
    let hole = |(i, place): (usize, &Vec2)| {
        if out.contains(&(i as f64)) {
            return None;
        }
        // The first one is held, the others are off by up to half a radius and have other radii.
        let off = if i == 0 { 0.0 } else { r / 4.0 };
        let centre = sketch.point(place.x + off * (i % 3) as f64, place.y - off * (i % 2) as f64);
        let circle = sketch.circle(centre, if i == 0 { r } else { 1.2 * r });
        sketch.curves[circle].fixed = i == 0;
        Some(Entity::Curve(circle))
    };
    places.iter().enumerate().map(hole).collect()
}

/// The plate of a case without the solved holes.
fn drilled(sketch: &Sketch, case: &Case) -> Answer {
    let ([x, y], mut plate) = (case.two("size"), Plate::new());
    plate.polygon(&[(0.0, 0.0), (x, 0.0), (x, y), (0.0, y)].map(|(x, y)| Vec2::new(x, y)));
    for curve in &sketch.curves {
        if let Shape::Circle { centre, radius } = curve.shape {
            plate.disc(-1.0, sketch.points[centre].at, radius);
        }
    }
    plate.told()
}

/// A closed outline of lines.
fn outline(sketch: &mut Sketch, corners: &[Vec2]) -> (Vec<PointId>, Vec<CurveId>) {
    let points: Vec<PointId> = corners.iter().map(|at| sketch.point(at.x, at.y)).collect();
    let lines = (0..points.len()).map(|i| sketch.line(points[i], points[(i + 1) % points.len()])).collect();
    (points, lines)
}

fn at_degrees(angle: f64) -> Vec2 {
    let (sin, cos) = angle.to_radians().sin_cos();
    Vec2::new(cos, sin)
}

#[test]
fn copies_find_their_places() {
    judged::compare("sketch-solver-copies", |case| -> Answer {
        let mut sketch = Sketch::default();
        match case.word("how") {
            "grid" => {
                let ([x, y], [step, up], [nx, ny]) = (case.two("first"), case.two("step"), case.two("count"));
                let (nx, first, angle) = (nx as usize, Vec2::new(x, y), case.number("angle"));
                let (along, across) = (at_degrees(angle), at_degrees(angle + 90.0));
                let place = |i: usize| first + along * (step * (i % nx) as f64) + across * (up * (i / nx) as f64);
                let places: Vec<Vec2> = (0..nx * ny as usize).map(place).collect();
                let holes = holes(&mut sketch, case, &places);
                let rows: Vec<Vec<Option<Entity>>> = holes.chunks(nx).map(<[_]>::to_vec).collect();
                let columns = (0..nx).map(|i| holes.iter().skip(i).step_by(nx).copied().collect()).collect();
                for (way, step, sets) in [(along, step, rows), (across, up, columns)] {
                    if step > 0.0 {
                        let end = first + way;
                        let line = rail_of(&mut sketch, &[x, y, end.x, end.y]);
                        let row = sketch.constrain(Constraint::Row { along: Some(line), sets });
                        sketch.dimension(Size::StepOf(row), step);
                    }
                }
                sketch.solve()?;
                drilled(&sketch, case)
            }
            "ring" => {
                let [x, y] = case.two("centre");
                let turned = |i: usize| case.number("first") + i as f64 * case.number("step");
                let place = |i: usize| Vec2::new(x, y) + at_degrees(turned(i)) * case.number("ring");
                let places: Vec<Vec2> = (0..case.number("count") as usize).map(place).collect();
                let holes = holes(&mut sketch, case, &places);
                let centre = sketch.fixed_point(x, y);
                let ring = sketch.constrain(Constraint::Ring { centre, sets: vec![holes] });
                sketch.dimension(Size::StepOf(ring), case.number("step").to_radians());
                sketch.solve()?;
                drilled(&sketch, case)
            }
            "polygon" => {
                let ([x, y], count) = (case.two("centre"), case.number("count"));
                let centre = sketch.fixed_point(x, y);
                let corners: Vec<PointId> = (0..count as usize)
                    .map(|i| {
                        let angle = case.number("first") + 360.0 * i as f64 / count;
                        // All but the first one are off by up to 0.6 mm.
                        let off = 0.3 * (i % 3) as f64;
                        let at = Vec2::new(x + off, y - off) + at_degrees(angle) * case.number("r");
                        sketch.point(at.x, at.y)
                    })
                    .collect();
                sketch.points[corners[0]].fixed = true;
                sketch.constrain(Constraint::Polygon { centre, corners: corners.clone() });
                sketch.solve()?;
                let mut plate = Plate::new();
                plate.polygon(&corners.iter().map(|&corner| sketch.points[corner].at).collect::<Vec<_>>());
                plate.told()
            }
            "beside_triangle" => {
                let [x, y] = case.two("size");
                let corners = [(0.0, 0.0), (x, 0.0), (0.0, y)].map(|(x, y)| Vec2::new(x, y));
                let (_, base) = outline(&mut sketch, &corners);
                base.iter().for_each(|&line| sketch.curves[line].fixed = true);
                let around = [(-1.0, -2.0), (x + 9.0, -1.0), (-2.0, y + 4.0)].map(|(x, y)| Vec2::new(x, y));
                let (points, copy) = outline(&mut sketch, &around);
                let offset = sketch.constrain(Constraint::Offset(base.into_iter().zip(copy).collect()));
                sketch.dimension(Size::OffsetOf(offset), case.number("d"));
                sketch.solve()?;
                let mut plate = Plate::new();
                plate.polygon(&points.iter().map(|&point| sketch.points[point].at).collect::<Vec<_>>());
                plate.told()
            }
            "beside_slot" => {
                let (long, d) = (case.number("length"), case.number("d"));
                let mut slot = |r: f64, off: f64| {
                    let centres = [(0.0, 0.0), (long, 0.0)].map(|(x, y)| sketch.point(x + off, y - off));
                    let ends = [(0.0, -r), (long, -r), (long, r), (0.0, r)].map(|(x, y)| sketch.point(x, y + off));
                    let below = sketch.line(ends[0], ends[1]);
                    let right = sketch.arc(centres[1], ends[1], ends[2]);
                    let above = sketch.line(ends[2], ends[3]);
                    let left = sketch.arc(centres[0], ends[3], ends[0]);
                    (centres, ends, [below, right, above, left])
                };
                let (_, _, base) = slot(case.number("r"), 0.0);
                let (centres, ends, copy) = slot(case.number("r") + d - 1.0, 0.2);
                base.iter().for_each(|&line| sketch.curves[line].fixed = true);
                let offset = sketch.constrain(Constraint::Offset(base.into_iter().zip(copy).collect()));
                sketch.dimension(Size::OffsetOf(offset), d);
                for i in 0..4 {
                    sketch.constrain(Constraint::Tangent(copy[i], copy[(i + 1) % 4]));
                }
                sketch.solve()?;
                let at = |point: PointId| sketch.points[point].at;
                let mut plate = Plate::new();
                plate.polygon(&ends.map(at));
                for (centre, end, out) in [(centres[0], ends[0], -1.0), (centres[1], ends[1], 1.0)] {
                    plate.half_disc(at(centre), (at(end) - at(centre)).length(), Vec2::new(out, 0.0));
                }
                plate.told()
            }
            _ => {
                let half: Vec<Vec2> = case.rows("outline").iter().map(|row| Vec2::new(row[0], row[1])).collect();
                let ([x, y], r, way) = (case.two("hole"), case.number("r"), at_degrees(case.number("angle")));
                let axis = rail_of(&mut sketch, &[0.0, 0.0, way.x, way.y]);
                let mut draw = |mirror: bool| {
                    let place = |at: Vec2| {
                        let foot = way * at.dot(way);
                        if mirror { foot * 2.0 - at + Vec2::new(0.4, -0.7) } else { at }
                    };
                    let corners: Vec<Vec2> = half.iter().map(|&at| place(at)).collect();
                    let (points, lines) = outline(&mut sketch, &corners);
                    let middle = place(Vec2::new(x, y));
                    let middle = sketch.point(middle.x, middle.y);
                    let circle = sketch.circle(middle, if mirror { 0.8 * r } else { r });
                    (points, [lines, vec![circle]].concat())
                };
                let ((one, drawn), (two, copy)) = (draw(false), draw(true));
                for &curve in &drawn {
                    sketch.curves[curve].fixed = true;
                }
                for (&one, &two) in drawn.iter().zip(&copy) {
                    sketch.constrain(Constraint::Symmetric(Entity::Curve(one), Entity::Curve(two), axis));
                }
                sketch.solve()?;
                let mut plate = Plate::new();
                for points in [one, two] {
                    plate.polygon(&points.iter().map(|&point| sketch.points[point].at).collect::<Vec<_>>());
                }
                for curve in &sketch.curves {
                    if let Shape::Circle { centre, radius } = curve.shape {
                        plate.disc(-1.0, sketch.points[centre].at, radius);
                    }
                }
                plate.told()
            }
        }
    });
}
