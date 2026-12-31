// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A thread that a body only carries as data: its wall stays smooth, and drawings, parts lists and files read the rest here.

use super::cutting::{Finish, Thread, wall};
use super::shown::{Shown, shown};
use super::size::Side;
use crate::outline::SAME;
use body::{Body, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::TAU;

/// More rings than this no picture needs.
const MOST_RINGS: f64 = 10_000.0;

/// Everything about a thread that its body does not show.
///
/// The caller keeps it beside the body, for example as `(Body, Vec<Marked>)`. It knows its wall by the place, not by a number,
/// so it needs no care when the body is cut, joined or rounded elsewhere: `faces` says which faces carry the thread now, or
/// that its wall is gone. Only when the body moves it has to go along, with `moved` and the same matrix.
#[derive(Clone, Debug, PartialEq)]
pub struct Marked {
    /// The thread itself: size with pitch and standard, side, place, both ends along its axis, how they finish, left or right.
    pub thread: Thread,
    /// The class of its limits, such as `6g`, or empty.
    pub class: String,
    /// What a drawing shows of it: its text, the diameter of the wall, where the grooves have their whole depth.
    pub shown: Shown,
    /// The radius of the smooth wall at both ends of the thread, in millimetres: two values on a cone.
    pub wall: [f64; 2],
}

/// A cheap picture of a thread, made of lines and circles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// A circle around the wall for each ridge.
    Rings,
    /// As on a drawing after ISO 6410: a circle as deep as the grooves at both ends of their whole depth, and two straight
    /// lines between them, on both sides of the axis along the x axis of the thread.
    Thin,
}

/// Writes a thread down and leaves the body as it is. `class` is one of `Size::classes`, or empty. Refused as `shown` is:
/// without a round wall there, or with one that is too thin or too wide for the thread.
pub fn mark(shapes: &Shapes, body: &Body, thread: &Thread, class: &str) -> Result<Marked> {
    let shown = shown(shapes, body, thread, class)?;
    let round = wall(shapes, body, thread)?.ok_or_else(|| Error::broken("the wall of a thread is gone"))?;
    Ok(Marked { thread: thread.clone(), class: class.into(), shown, wall: thread.ends.map(|height| round.at(height)) })
}

impl Marked {
    /// The faces of a body that carry the thread, as numbers in its topology. A slot or a flat can have divided the wall into
    /// several. Refused when the body has no part of the wall any more.
    pub fn faces(&self, shapes: &Shapes, body: &Body, topology: &Topology) -> Result<Vec<u32>> {
        let mut found = Vec::new();
        for (number, face) in (0u32..).zip(&topology.faces) {
            let surface = shapes.surfaces.get(face.surface as usize);
            let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
            if self.is_on(surface) && face.triangles.iter().any(|triangle| self.reaches(body, *triangle)) {
                found.push(number);
            }
        }
        if found.is_empty() {
            return Err(Error::refused(format!("{}: the body no longer has the wall of this thread", self.shown.text)));
        }
        Ok(found)
    }

    /// The same thread after its body has moved. A mirror makes a left-hand thread of a right-hand one. Refused for a matrix
    /// that changes sizes: a thread has the one of its standard.
    pub fn moved(&self, matrix: &Matrix) -> Result<Marked> {
        let scale = matrix.even_scale().filter(|scale| scale.abs() == 1.0);
        let scale = scale.ok_or_else(|| Error::refused(format!("{}: a thread cannot be scaled", self.shown.text)))?;
        let (mut thread, mut shown) = (self.thread.clone(), self.shown.clone());
        let axis = thread.axis;
        let axis = Frame::new(matrix.point(axis.origin), matrix.vector(axis.z), matrix.vector(axis.x));
        thread.axis = axis.ok_or_else(|| Error::argument("a thread cannot move to a place that is not finite"))?;
        if scale < 0.0 {
            thread.left = !thread.left;
            shown.text = match shown.text.strip_suffix("-LH") {
                Some(right) => right.to_string(),
                None => format!("{}-LH", shown.text),
            };
        }
        let [Some(low), Some(high)] = shown.ground.each_ref().map(|circle| circle.moved(matrix)) else {
            return Err(Error::broken("a circle does not follow its thread"));
        };
        shown.ground = [low, high];
        Ok(Marked { thread, shown, class: self.class.clone(), wall: self.wall })
    }

    /// Lines and circles that show where the thread is.
    pub fn picture(&self, picture: Picture) -> Result<Vec<Segment>> {
        let axis = &self.thread.axis;
        match picture {
            Picture::Rings => {
                let ([from, to], pitch) = (self.thread.ends, self.thread.size.pitch);
                let (first, last) = ((from / pitch - 1e-9).ceil(), (to / pitch + 1e-9).floor());
                if last - first > MOST_RINGS {
                    return Err(Error::refused(format!("a picture of a thread with {} rings", last - first + 1.0)));
                }
                let radius = |height: f64| self.wall[0] + (self.wall[1] - self.wall[0]) * (height - from) / (to - from);
                let ring = |height: f64| {
                    let frame = Frame { origin: axis.point(Vec3::Z * height), ..*axis };
                    Segment { curve: Curve::Circle { frame, radius: radius(height) }, start: 0.0, end: TAU }
                };
                Ok((0..=(last - first).max(0.0) as u32).map(|k| ring((first + f64::from(k)) * pitch)).collect())
            }
            Picture::Thin => {
                let [low, high] = &self.shown.ground;
                let mut lines = vec![low.clone(), high.clone()];
                for angle in [0.0, TAU / 2.0] {
                    let (from, to) = (low.curve.point(angle), high.curve.point(angle));
                    if let Some(direction) = (to - from).unit() {
                        let curve = Curve::Line { origin: from, direction };
                        lines.push(Segment { curve, start: 0.0, end: (to - from).length() });
                    }
                }
                Ok(lines)
            }
        }
    }

    /// All of it as names and values, for a parts list or as notes in a file. Lengths are in millimetres.
    pub fn words(&self) -> Vec<(&'static str, String)> {
        let (thread, size) = (&self.thread, &self.thread.size);
        let finish = thread.finish.map(|finish| match finish {
            Finish::Through => "through".to_string(),
            Finish::Wall => "wall".to_string(),
            Finish::RunOut(length) => format!("run-out {length}"),
        });
        let [begins, ends] = finish;
        vec![
            ("thread", self.shown.text.clone()),
            ("size", size.name.clone()),
            ("standard", size.standard.to_string()),
            ("side", if thread.side == Side::Outside { "outside" } else { "inside" }.to_string()),
            ("hand", if thread.left { "left" } else { "right" }.to_string()),
            ("class", self.class.clone()),
            ("diameter", size.diameter.to_string()),
            ("pitch", size.pitch.to_string()),
            ("starts", size.starts.to_string()),
            ("lead", size.lead().to_string()),
            ("length", (thread.ends[1] - thread.ends[0]).to_string()),
            ("whole depth", (self.shown.whole[1] - self.shown.whole[0]).to_string()),
            ("begins", begins),
            ("ends", ends),
        ]
    }

    /// Whether a surface is the wall: three places around it at both ends of the thread lie on it.
    fn is_on(&self, surface: &Surface) -> bool {
        let ends = self.thread.ends.into_iter().zip(self.wall);
        matches!(surface, Surface::Cylinder { .. } | Surface::Cone { .. })
            && ends.into_iter().all(|(height, radius)| {
                (0..3).all(|k| {
                    let (sin, cos) = (f64::from(k) * TAU / 3.0).sin_cos();
                    let p = self.thread.axis.point(Vec3::new(radius * cos, radius * sin, height));
                    surface.nearest(p).distance.abs() <= SAME
                })
            })
    }

    /// Whether a triangle on the wall lies at a height of the thread and looks away from the axis for a pin, towards it for a
    /// hole.
    fn reaches(&self, body: &Body, triangle: u32) -> bool {
        let corners = body.mesh.triangles[triangle as usize];
        let [a, b, c] = corners.map(|corner| self.thread.axis.local(body.mesh.points[corner as usize]));
        let (low, high) = (a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z));
        let out = (b - a).cross(c - a).dot(Vec3::new(a.x, a.y, 0.0)) > 0.0;
        let within = low.max(self.thread.ends[0]) + SAME < high.min(self.thread.ends[1]);
        within && out == (self.thread.side == Side::Outside)
    }
}
