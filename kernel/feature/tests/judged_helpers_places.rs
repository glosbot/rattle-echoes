// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places (`cases/judges/ops/helpers_places.py`) and threads that are only data (`helpers_thread.py`) against
//! OpenCascade, OpenSCAD and formulas.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::{Body, Shapes, cut, join, topology};
use feature::helpers::{align, align_axes, from_point_to_point, three_points, two_points};
use feature::thread::{Finish, Marked, Picture, Side, Thread, find, mark};
use feature::{Axis, End, cone, cuboid, mirror, moved};
use geom::Frame;
use judged::{Case, Ours};
use num::{Error, Matrix, Result, Vec3};

fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

fn three(c: &Case, name: &str) -> Vec3 {
    vector(c.three(name))
}

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: low + size * 0.5, ..Frame::WORLD }, size)
}

/// A cylinder or cone on the z axis between two heights.
fn post(shapes: &mut Shapes, heights: [f64; 2], radii: [f64; 2]) -> Result<Body> {
    let [bottom, top] = [0, 1].map(|i| End { centre: Vec3::Z * heights[i], radius: radii[i] });
    cone(shapes, bottom, top)
}

/// Where the case wants the body to go.
fn place(c: &Case) -> Result<Matrix> {
    let (start, goal) = (three(c, "start"), three(c, "goal"));
    let frame = |origin: Vec3, way: &str, x: &str| {
        let found = Frame::new(origin, three(c, way), three(c, x));
        found.ok_or_else(|| Error::argument("a face without a normal"))
    };
    let flush = || c.number("flush") > 0.0;
    Ok(match c.word("move") {
        "point" => from_point_to_point(start, goal),
        "two" => two_points([start, three(c, "start2")], [goal, three(c, "goal2")])?,
        "three" => {
            three_points([start, three(c, "start2"), three(c, "start3")], [goal, three(c, "goal2"), three(c, "goal3")])?
        }
        "axes" => {
            let axis = |origin: Vec3, way: &str| {
                let direction = three(c, way).unit().ok_or_else(|| Error::argument("an axis without direction"))?;
                Ok::<_, Error>(Axis { origin, direction })
            };
            align_axes(&axis(start, "way")?, &axis(goal, "goal_way")?, flush())?
        }
        _ => {
            let (from, to) = (frame(start, "way", "start_x")?, frame(goal, "goal_way", "goal_x")?);
            align(&from, &to, flush(), c.number("angle").to_radians())
        }
    })
}

#[test]
fn helpers_places() {
    judged::compare("helpers_places", |c| {
        let mut shapes = Shapes::default();
        let body = if c.word("what") == "cone" {
            let [low, high, long] = c.three("cone");
            post(&mut shapes, [0.0, long], [low, high])?
        } else {
            let mut parts = Vec::new();
            for row in c.rows("parts") {
                let [low, size] = [0, 3].map(|i| Vec3::new(row[i], row[i + 1], row[i + 2]));
                parts.push(block(&mut shapes, low, size)?);
            }
            join(&shapes, &parts.iter().collect::<Vec<_>>())?
        };
        let matrix = place(c)?;
        let there = moved(&mut shapes, &body, &matrix)?;
        ours::body(&shapes, &there)
    });
}

/// The smooth body of a case.
fn smooth(shapes: &mut Shapes, c: &Case) -> Result<Body> {
    let (wall, long) = (c.number("wall"), c.number("long"));
    let what = c.word("what");
    if what == "bored" || what == "block" {
        let [x, y] = c.two("block");
        let block = block(shapes, Vec3::new(-x / 2.0, -y / 2.0, 0.0), Vec3::new(x, y, long))?;
        if what == "block" {
            return Ok(block);
        }
        let hole = post(shapes, [-1.0, long + 1.0], [wall / 2.0; 2])?;
        return cut(shapes, &block, &[&hole]);
    }
    if what == "taper" {
        return post(shapes, [0.0, long], [wall / 2.0, wall / 2.0 + long / 32.0]);
    }
    let pin = post(shapes, [0.0, long], [wall / 2.0; 2])?;
    match what {
        "headed" => {
            let [across, high] = c.two("head");
            let head = post(shapes, [long, long + high], [across / 2.0; 2])?;
            join(shapes, &[&pin, &head])
        }
        "grooved" => {
            let [at, wide, deep] = c.three("groove");
            let out = post(shapes, [at, at + wide], [wall; 2])?;
            let inside = post(shapes, [at - 1.0, at + wide + 1.0], [wall / 2.0 - deep; 2])?;
            let ring = cut(shapes, &out, &[&inside])?;
            cut(shapes, &pin, &[&ring])
        }
        _ => Ok(pin),
    }
}

/// The data of the thread of a case, written beside its body.
fn marked(shapes: &Shapes, body: &Body, c: &Case) -> Result<Marked> {
    let side = if c.word("side") == "outside" { Side::Outside } else { Side::Inside };
    let mut thread = Thread::new(Frame::WORLD, find(c.word("size"))?, side, c.number("long"))?;
    thread.ends = c.two("heights");
    thread.left = c.number("left") > 0.0;
    let run_out = c.number("runout");
    if run_out > 0.0 {
        thread.finish = [Finish::Through, Finish::RunOut(run_out)];
    }
    mark(shapes, body, &thread, Some(c.word("klass")).filter(|class| *class != "none").unwrap_or(""))
}

/// As the judges see it, unchanged; it fails.
#[test]
#[ignore = "open: the arcs of taper pipe threads have the radius of the parallel ones (examples/made/faults/thread.md)"]
fn helpers_open_thread() {
    threads("helpers_open_thread");
}

#[test]
fn helpers_thread() {
    threads("helpers_thread");
}

fn threads(name: &str) {
    judged::compare(name, |c| {
        let mut shapes = Shapes::default();
        let mut body = smooth(&mut shapes, c)?;
        // The cases that have to be refused have no body to compare
        if c.kind != "refused" && c.word("job") == "body" {
            marked(&shapes, &body, c)?;
            return ours::body(&shapes, &body);
        }
        let mut data = marked(&shapes, &body, c)?;
        let mirrored = c.number("mirror");
        if mirrored > 0.0 {
            let plane = Frame::around(Vec3::X * mirrored, Vec3::X).ok_or_else(|| Error::broken("no plane"))?;
            let matrix = mirror(&plane)?;
            body = moved(&mut shapes, &body, &matrix)?;
            data = data.moved(&matrix)?;
        }
        let parts = topology(&shapes, &body)?;
        let [low, high] = data
            .shown
            .ground
            .each_ref()
            .map(|circle| (circle.start_point() - circle.curve.point(std::f64::consts::PI)).length());
        let mut values = vec![
            ("wall_low", 2.0 * data.wall[0]),
            ("wall_high", 2.0 * data.wall[1]),
            ("ground_low", low),
            ("ground_high", high),
            ("depth", data.shown.whole[1] - data.shown.whole[0]),
            ("rings", data.picture(Picture::Rings)?.len() as f64),
            ("lead", data.thread.size.lead()),
            ("carriers", data.faces(&shapes, &body, &parts)?.len() as f64),
            ("left", f64::from(u8::from(data.thread.left))),
        ];
        if mirrored > 0.0 {
            values.push(("axis_x", data.thread.axis.origin.x));
        }
        Ok::<_, Error>(Ours::numbers(&values))
    });
}
