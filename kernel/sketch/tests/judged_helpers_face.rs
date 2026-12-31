// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Rules and sizes from a flat sketch to a face against OpenCascade and formulas (`cases/judges/ops/helpers_face.py`):
//! the sketch is solved, its points are put into space and measured from the face.

#[path = "../../cases/judged.rs"]
mod judged;

use geom::{Frame, Surface};
use judged::{Case, Ours};
use num::{Error, Result, Vec3};
use sketch::face_trace;
use sketch::solver::{Constraint, CurveId, Entity, PointId, Sketch};

fn three(c: &Case, name: &str) -> Vec3 {
    let [x, y, z] = c.three(name);
    Vec3::new(x, y, z)
}

fn frame(c: &Case, names: [&str; 3]) -> Result<Frame> {
    let [origin, z, x] = names.map(|name| three(c, name));
    Frame::new(origin, z, x).ok_or_else(|| Error::argument("a plane without a normal"))
}

fn face(c: &Case) -> Result<Surface> {
    let frame = frame(c, ["at", "way", "side"])?;
    let radius = c.number("radius");
    Ok(match c.word("face") {
        "plane" => Surface::Plane { frame },
        "cylinder" => Surface::Cylinder { frame, radius },
        "sphere" => Surface::Sphere { frame, radius },
        _ => Surface::Cone { frame, radius, half_angle: c.number("slope").to_radians() },
    })
}

fn start(sketch: &mut Sketch, c: &Case, name: &str) -> PointId {
    let [x, y] = c.two(name);
    sketch.point(x, y)
}

/// Holds a point on a fixed line of the sketch, given as `[x, y, dx, dy]`.
fn on_rail(sketch: &mut Sketch, c: &Case, name: &str, point: PointId) {
    let [x, y, dx, dy]: [f64; 4] = c.list(name).try_into().expect("a rail is four numbers");
    let (from, to) = (sketch.fixed_point(x, y), sketch.fixed_point(x + dx, y + dy));
    let rail = sketch.line(from, to);
    sketch.constrain(Constraint::Coincident(point, Entity::Curve(rail)));
}

#[test]
fn helpers_face() {
    judged::compare("helpers_face", |c| {
        let place = frame(c, ["origin", "normal", "right"])?;
        let mut sketch = Sketch::default();
        let trace = face_trace(&mut sketch, &place, &face(c)?, 200.0)?;
        let (rule, wish) = (c.word("rule"), c.number("wish"));
        let mut points = Vec::new();
        if c.word("what") == "point" {
            let point = start(&mut sketch, c, "start");
            on_rail(&mut sketch, c, "rail", point);
            match rule {
                "on" => _ = trace.point_on(&mut sketch, point)?,
                "distance" => {
                    // A face parallel to the sketch gives no size: the rule holds always, or is refused
                    if trace.distance(&mut sketch, Entity::Point(point), wish)?.is_none() {
                        let [x, y] = c.two("start");
                        points.push(sketch.point(x + 30.0, y - 17.0));
                    }
                }
                _ => _ = trace.beside(&mut sketch, Entity::Point(point), wish)?,
            }
            points.insert(0, point);
        } else {
            let from = if rule == "on" || rule == "distance" {
                let from = start(&mut sketch, c, "start");
                on_rail(&mut sketch, c, "rail", from);
                from
            } else {
                let [x, y] = c.two("start");
                sketch.fixed_point(x, y)
            };
            let to = start(&mut sketch, c, "start2");
            on_rail(&mut sketch, c, if rule == "on" || rule == "distance" { "rail2" } else { "rail" }, to);
            let line: CurveId = sketch.line(from, to);
            match rule {
                "on" => _ = trace.line_on(&mut sketch, line)?,
                "parallel" => _ = trace.line_parallel(&mut sketch, line)?,
                "square" => _ = trace.line_square(&mut sketch, line)?,
                _ => {
                    trace.line_parallel(&mut sketch, line)?;
                    trace.distance(&mut sketch, Entity::Curve(line), wish)?;
                }
            }
            points = vec![from, to];
        }
        let state = sketch.solve()?;
        if state.is_over_constrained() {
            return Err(Error::broken("the sketch has a rule too many"));
        }
        // A face parallel to the sketch: only the distances say something
        let flat = trace.curves.is_empty();
        let mut values = Vec::new();
        for (number, &point) in points.iter().enumerate() {
            let at = sketch.points[point].at;
            let p = place.point(Vec3::new(at.x, at.y, 0.0));
            let distance = trace.measure(&sketch, point)?.abs();
            let names = [["x1", "y1", "z1", "d1"], ["x2", "y2", "z2", "d2"]][number];
            if flat {
                values.push((names[3], distance));
            } else {
                values.extend(names.into_iter().zip([p.x, p.y, p.z, distance]));
            }
        }
        Ok::<_, Error>(Ours::numbers(&values))
    });
}
