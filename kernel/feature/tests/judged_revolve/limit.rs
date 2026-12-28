// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turns that end at a plane, a face, a point or a body.

use crate::{UP, has, judged::Case, judged::compare, ours, outline::outline};
use body::measure::Patch;
use body::{Body, Shapes, Topology, topology};
use feature::{Axis, End, RevolveTo, TurnUntil, cone, cuboid, revolve_thin_to, revolve_to, sphere, torus};
use geom::{Frame, Surface};
use num::{Matrix, Result, Vec3};

/// A limit as `ops/revolve_to.py` describes it.
enum Limit {
    Angle(f64),
    Point(Vec3),
    Plane(Frame),
    Body(Body, Topology),
}

impl Limit {
    fn new(shapes: &mut Shapes, row: &[f64]) -> Result<Limit> {
        let (kind, rest) = (row[0] as usize, &row[1..]);
        let at = |i: usize| Vec3::new(rest[i], rest[i + 1], rest[i + 2]);
        let end = |far: f64, radius: f64| End { centre: at(0) + at(3).unit().expect("a direction") * far, radius };
        let body = match kind {
            1 => return Ok(Limit::Plane(Frame::around(at(0), at(3)).expect("a plane"))),
            7 => return Ok(Limit::Point(at(0))),
            8 => return Ok(Limit::Angle(rest[0].to_radians())),
            2 => cone(shapes, end(0.0, rest[6]), end(rest[7], rest[6]))?,
            3 => sphere(shapes, at(0), rest[3])?,
            4 => cone(shapes, end(0.0, rest[6]), end(rest[8], rest[7]))?,
            5 => torus(shapes, &Axis { origin: at(0), direction: at(3) }, rest[6], rest[7])?,
            6 => cuboid(shapes, &Frame { origin: at(0) + at(3) / 2.0, ..Frame::WORLD }, at(3))?,
            other => panic!("there is no limit of kind {other}"),
        };
        let parts = topology(shapes, &body)?;
        Ok(Limit::Body(body, parts))
    }

    /// The round face of the body, or the whole of it.
    fn until(&self, shapes: &Shapes, face: bool) -> TurnUntil<'_> {
        match self {
            Limit::Angle(angle) => TurnUntil::Angle(*angle),
            Limit::Point(p) => TurnUntil::Point(*p),
            Limit::Plane(frame) => TurnUntil::Plane(frame),
            Limit::Body(body, _) if !face => TurnUntil::Body(body),
            Limit::Body(body, topology) => {
                let round = |s: u32| !matches!(shapes.surfaces[s as usize], Surface::Plane { .. });
                let face = topology.faces.iter().position(|f| round(f.surface)).expect("a round face") as u32;
                TurnUntil::Face { body, topology, face }
            }
        }
    }
}

fn turned(shapes: &mut Shapes, case: &Case, face: bool) -> Result<Body> {
    let start = Limit::new(shapes, &case.list("start"))?;
    let end = Limit::new(shapes, &case.list("end"))?;
    let borders = [outline(&case.rows(if has(case, "sides") { "path" } else { "outline" }))];
    let step = RevolveTo {
        place: Frame::WORLD,
        borders: &borders,
        axis: UP,
        start: start.until(shapes, face),
        end: end.until(shapes, face),
        ahead: case.number("between") != 0.0,
        solid: !has(case, "sheet"),
    };
    if has(case, "sides") {
        return revolve_thin_to(shapes, &step, case.two("sides"));
    }
    revolve_to(shapes, &step)
}

#[test]
fn limit() {
    compare("revolve_to", |case| {
        let mut shapes = Shapes::default();
        let body = turned(&mut shapes, case, case.number("face") != 0.0)?;
        let mut ours = ours::body(&shapes, &body)?;
        // `body::measure` takes its box from the corners of the triangles: beside a slanted cut they lie up to 0.002 mm
        // outside of the body. The box from the exact faces and edges counts here.
        let parts = topology(&shapes, &body)?;
        let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for face in 0..parts.faces.len() {
            let bounds = Patch::new(&shapes, &body.mesh, &parts, face)?.bounds(&Matrix::IDENTITY)?;
            let (min, max) = (bounds.min, bounds.max);
            low = [low[0].min(min.x), low[1].min(min.y), low[2].min(min.z)];
            high = [high[0].max(max.x), high[1].max(max.y), high[2].max(max.z)];
        }
        ours.values.retain(|(name, _)| name != "box");
        ours.values.push(("box".into(), [low, high].concat()));
        Ok::<_, num::Error>(ours)
    });
}
