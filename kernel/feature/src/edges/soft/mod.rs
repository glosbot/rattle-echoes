// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Soft corners of three roundings between flat faces: a patch that is tangent to the three roundings and to the three
//! faces, and that begins on each edge at a distance from the corner (`Setback`). The three radii may differ.
//!
//! On each face it is bordered by a curve of degree 5 that leaves the line of contact of one rounding and goes over into
//! that of the next one, without a bend at both ends. Its inner points lie on the way to the crossing X of these two
//! lines, at two and at four fifths of it. `form` has the formula of the patch.
//!
//! Chosen; not compared with Fusion, and no judge has such a corner.

mod form;
mod line;
mod net;

use super::corner::End;
use super::cut::Cut;
use super::path::Path;
use super::resting::around;
use super::skin::Skin;
use super::tool::filled;
use super::{SAME, missing};
use crate::Setback;
use body::{Mesh, Shapes, Topology};
use form::Form;
use geom::{Frame, Segment, Surface};
use line::Line;
use num::{Error, Result, Vec2, Vec3};
use std::sync::Arc;

/// How far the inner points of the lines on the faces go towards the crossing, as a share.
const PULL: f64 = 0.4;

/// So far, in mm, the patch may leave its room. The noise of the formula is smaller.
const BESIDE: f64 = 1e-6;

/// A soft corner. The edge `k` lies between the faces `k - 1` and `k`, counted around the corner.
#[derive(Debug)]
pub(crate) struct Soft {
    pub outer: bool,
    /// The edges by their places in the list, each with the end in the corner.
    pub ends: Vec<End>,
    /// Where the patch begins on each edge, as a parameter of the edge.
    pub stops: Vec<f64>,
    faces: Vec<u32>,
    /// Out of the material.
    normals: Vec<Vec3>,
    corner: Vec3,
    /// On the edges, where the patch begins.
    feet: Vec<Vec3>,
    form: Form,
    spline: Arc<geom::SplineSurface>,
    pub surface: u32,
}

/// The parameters at which two lines in one plane cross. `None` if they run almost along each other.
fn cross((a, one): (Vec3, Vec3), (b, two): (Vec3, Vec3)) -> Option<[f64; 2]> {
    let up = one.cross(two);
    let square = up.dot(up);
    let way = b - a;
    (square > 1e-6).then(|| [way.cross(two).dot(up) / square, way.cross(one).dot(up) / square])
}

impl Soft {
    pub fn new(
        shapes: &mut Shapes,
        topology: &Topology,
        cuts: &[Cut],
        ends: &[End],
        setbacks: &[Setback],
    ) -> Result<Soft> {
        let (ends, faces) = around(cuts, ends)?;
        let outer = cuts[ends[0].0].site.outer;
        let lines = ends.iter().all(|(number, _)| matches!(cuts[*number].site.path, Path::Line(_)));
        let mut normals = Vec::new();
        for face in &faces {
            let face = &topology.faces[*face as usize];
            if let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] {
                normals.push(if face.reversed { -frame.z } else { frame.z });
            }
        }
        if ends.len() != 3 || normals.len() != 3 || !lines {
            return Err(missing("a soft corner of roundings beside a round face or of more than three faces"));
        }
        if ends.iter().any(|(number, _)| cuts[*number].site.outer != outer) {
            return Err(missing("a soft corner of three roundings at outer and inner edges"));
        }
        let site = |k: usize| &cuts[ends[k].0].site;
        let corner = site(0).path.point(site(0).ends[ends[0].1], site(0).at);
        let ways: Vec<Vec3> = (0..3).map(|k| site(k).away(ends[k].1)).collect();
        // The lines of contact begin beside the corner and run away from it
        let start = |k: usize, face: u32| {
            let side = usize::from(site(k).faces[1] == face);
            site(k).path.point(site(k).ends[ends[k].1], cuts[ends[k].0].contact[side])
        };
        let mut crossings = Vec::new();
        for k in 0..3 {
            let next = (k + 1) % 3;
            let found = cross((start(k, faces[k]), ways[k]), (start(next, faces[k]), ways[next]));
            crossings.push(found.ok_or_else(|| missing("a soft corner of roundings between edges almost in a line"))?);
        }
        let mut lengths = Vec::new();
        for k in 0..3 {
            let least = crossings[k][0].max(crossings[(k + 2) % 3][1]);
            let ball = cuts[ends[k].0].ball.ok_or_else(|| Error::broken("a rounding without a ball"))?;
            let length = own_setback(cuts, ends[k], setbacks).unwrap_or(least.max(0.0) + ball.radius);
            let whole = site(k).ends[1] - site(k).ends[0];
            if !length.is_finite() || length < least + 0.05 * ball.radius || length <= SAME {
                return Err(Error::refused(format!(
                    "a soft corner that begins {length} mm from the corner on edge {}; the roundings beside it need more \
                     than {:.4} mm",
                    site(k).edge,
                    least.max(0.0) + 0.05 * ball.radius
                )));
            }
            if length >= whole - SAME {
                return Err(Error::refused(format!(
                    "a soft corner that begins {length:.4} mm from the corner on edge {}, which is only {whole:.4} mm long",
                    site(k).edge
                )));
            }
            lengths.push(length);
        }
        let centre = |k: usize| {
            let middle = cuts[ends[k].0].ball.map_or(Vec2::ZERO, |ball| ball.centre);
            site(k).path.point(site(k).ends[ends[k].1], middle) + ways[k] * lengths[k]
        };
        let mut arcs = Vec::new();
        for k in 0..3 {
            if let Some(profile) = cuts[ends[k].0].smooth {
                let place = |q| site(k).path.point(site(k).ends[ends[k].1], q) + ways[k] * lengths[k];
                let mut points: Vec<Vec3> = profile.0.iter().map(|q| place(*q)).collect();
                if site(k).faces[1] != faces[k] {
                    points.reverse();
                }
                arcs.push(Line::Bezier(points));
                continue;
            }
            let centre = centre(k);
            let [from, to] = [(k + 2) % 3, k].map(|face| start(k, faces[face]) + ways[k] * lengths[k] - centre);
            let up = from.cross(to).unit().ok_or_else(|| Error::broken("a rounding without a width"))?;
            let width = from.cross(to).length().atan2(from.dot(to));
            arcs.push(Line::Arc { centre, from, side: up.cross(from), width });
        }
        let lines = [0, 1, 2].map(|k| {
            let next = (k + 1) % 3;
            let crossing = start(k, faces[k]) + ways[k] * crossings[k][0];
            let (from, to) = (arcs[k].point(1.0), arcs[next].point(0.0));
            let on = |p: Vec3, share: f64| p + (crossing - p) * share;
            Line::Bezier(vec![from, on(from, PULL), on(from, 2.0 * PULL), on(to, 2.0 * PULL), on(to, PULL), to])
        });
        let [one, two, three] = [0, 1, 2].map(|k| arcs[k].clone());
        let form = Form::new([one, two, three], lines, [0, 1, 2].map(|k| -ways[k]));
        let form = form.ok_or_else(|| missing("a soft corner of three roundings with so uneven sizes or angles"))?;
        let feet: Vec<Vec3> = (0..3).map(|k| corner + ways[k] * lengths[k]).collect();
        // The patch stays between the faces and the three planes where it begins, and it has no fold.
        let middle = normals[0] + normals[1] + normals[2];
        let within = |p: &Vec3| {
            (0..3).all(|k| {
                let deep = (*p - corner).dot(normals[k]) * if outer { 1.0 } else { -1.0 };
                deep < BESIDE && (*p - feet[k]).dot(ways[k]) < BESIDE
            })
        };
        if !net::looks(&form, middle, within) {
            return Err(missing(
                "a soft corner of roundings whose radii, angles or distances are so uneven that it bulges",
            ));
        }
        let normal = |side: usize, s: f64| {
            let k = side / 2;
            let across = || form.line(side).derivative(s, 1).cross(ways[k]).unit().unwrap_or(normals[k]);
            if side % 2 == 1 { normals[k] } else { across() }
        };
        let spline = Arc::new(net::spline(&form, normal)?);
        let surface = shapes.number(Surface::Spline(spline.clone()));
        let stops = (0..3).map(|k| {
            let own = site(k).ends[ends[k].1];
            if ends[k].1 == 0 { own + lengths[k] } else { own - lengths[k] }
        });
        Ok(Soft { outer, stops: stops.collect(), ends, faces, normals, corner, feet, form, spline, surface })
    }

    /// How many steps its sides need, at least `count`.
    pub fn needs(&self, count: usize) -> usize {
        net::needs(&self.form, count)
    }

    /// The curves in which it touches the roundings and the faces, each with the surface there.
    pub fn borders(&self, topology: &Topology, cuts: &[Cut]) -> Vec<(u32, Segment)> {
        let beside = |side: usize| match side % 2 {
            0 => cuts[self.ends[side / 2].0].surface,
            _ => topology.faces[self.faces[side / 2] as usize].surface,
        };
        (0..6).filter_map(|side| Some((beside(side), self.form.line(side).segment()?))).collect()
    }

    /// What lies between the patch and the corner, as a closed mesh whose sides have `count` steps. `air` is the surface
    /// of the sides to the tools along the edges.
    pub fn tool(&self, skin: &Skin, count: usize, air: u32) -> Result<Mesh> {
        let mut mesh = Mesh::default();
        let sides = net::patch(&self.form, &self.spline, self.surface, count, &mut mesh);
        let first = mesh.points.len() as u32;
        mesh.points.extend(&self.feet);
        mesh.points.push(self.corner);
        for k in 0..3 {
            let next = (k + 1) % 3;
            let foot = |k: usize| first + k as u32;
            // Each against the direction in which the patch has its side
            let mut cap = vec![foot(k)];
            cap.extend(sides[2 * k].iter().rev());
            let way = self.feet[k] - self.corner;
            close(&mut mesh, &cap, way, air)?;
            let mut flat = vec![first + 3, foot(next)];
            flat.extend(sides[2 * k + 1].iter().rev());
            flat.push(foot(k));
            let face = self.faces[k];
            let corners: Vec<Vec3> = flat.iter().map(|point| mesh.points[*point as usize]).collect();
            let ends = [sides[2 * k + 1][0], sides[2 * k + 1][count]].map(|point| mesh.points[point as usize]);
            let frame = Frame::around(self.corner, self.normals[k]).unwrap_or(Frame::WORLD);
            let outline: Vec<Vec2> = corners.iter().map(|p| flattened(&frame, *p)).collect();
            if ends.iter().any(|p| !skin.holds(face, *p)) {
                return Err(Error::refused("a soft corner of roundings that is larger than a face beside it"));
            }
            if skin.in_a_corner(face, self.outer, |p, near| inside(&outline, flattened(&frame, p), near)) {
                return Err(missing("a soft corner of roundings that runs into something"));
            }
            close(&mut mesh, &flat, self.normals[k], skin.surface(face))?;
        }
        Ok(mesh)
    }
}

/// Refuses distances that belong to no corner of the step, and two corners that need more of an edge than it has.
pub(super) fn checked(cuts: &[Cut], softs: &[Soft], setbacks: &[Setback]) -> Result<()> {
    let ends = || softs.iter().flat_map(|soft| soft.ends.iter().zip(&soft.stops));
    for setback in setbacks {
        let own = |(number, end): &End| {
            let site = &cuts[*number].site;
            site.edge == setback.edge && site.corners.is_some_and(|corners| corners[*end] == setback.corner)
        };
        if !ends().any(|(end, _)| own(end)) {
            let Setback { edge, corner, .. } = setback;
            return Err(Error::argument(format!("no soft corner lies at corner {corner} of edge {edge}")));
        }
    }
    for ((number, _), start) in ends().filter(|((_, end), _)| *end == 0) {
        let stop = ends().find(|((other, end), _)| other == number && *end == 1);
        if stop.is_some_and(|(_, stop)| stop - start < SAME) {
            let edge = cuts[*number].site.edge;
            return Err(Error::refused(format!(
                "the soft corners at both ends of edge {edge} need more than its length"
            )));
        }
    }
    Ok(())
}

/// The distance that the caller chose for this end of an edge.
fn own_setback(cuts: &[Cut], (number, end): End, setbacks: &[Setback]) -> Option<f64> {
    let site = &cuts[number].site;
    let corner = site.corners?[end];
    let own = |setback: &&Setback| setback.edge == site.edge && setback.corner == corner;
    setbacks.iter().rfind(own).map(|setback| setback.distance)
}

fn flattened(frame: &Frame, p: Vec3) -> Vec2 {
    let p = frame.local(p);
    Vec2::new(p.x, p.y)
}

/// Fills a flat outline with triangles that keep its direction.
fn close(mesh: &mut Mesh, outline: &[u32], normal: Vec3, surface: u32) -> Result<()> {
    let from = mesh.points[outline[0] as usize];
    let frame = normal.unit().and_then(|normal| Frame::around(from, normal));
    let frame = frame.ok_or_else(|| Error::broken("a side of a soft corner has no direction"))?;
    let ring: Vec<Vec2> = outline.iter().map(|point| flattened(&frame, mesh.points[*point as usize])).collect();
    for triangle in filled(&ring)? {
        mesh.triangles.push(triangle.map(|k| outline[k]));
        mesh.surfaces.push(surface);
    }
    Ok(())
}

/// Does a place lie in an outline, farther than `near` from its sides?
fn inside(outline: &[Vec2], p: Vec2, near: f64) -> bool {
    let mut odd = false;
    for (k, a) in outline.iter().enumerate() {
        let b = outline[(k + 1) % outline.len()];
        let way = b - *a;
        let share = ((p - *a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
        if (*a + way * share - p).length() <= near {
            return false;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + way.x * (p.y - a.y) / way.y {
            odd = !odd;
        }
    }
    odd
}
