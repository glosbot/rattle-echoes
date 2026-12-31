// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners in which a ball comes to rest against more than three flat faces at once can do: round faces, three or more
//! of them, and corners that are wide on one side and narrow on the other.
//!
//! Moved inwards by the radius, the body has a corner where the ball rests. From there the directions to the places
//! that it touches span a cone. What lies in this cone between the ball and the faces is taken away at an outer corner
//! and filled in at an inner one. Beside the cone lie the tools along the edges, which end square to them at the
//! centre of the ball. In a wide corner that is beyond the end of the edge. None of this is chosen: it follows from the
//! ball. (Known as the normal cone of a corner; Schneider, Convex Bodies, chapter 2.)

mod centre;
mod hull;
mod net;
mod ruled;

pub(super) use ruled::{End as Contact, ruled};

use super::corner::End;
use super::cut::Cut;
use super::path::Path;
use super::skin::Skin;
use super::{SAME, missing};
use body::{Mesh, Shapes, Topology};
use centre::{Skins, centre};
use geom::{Frame, Surface, angle_near};
use num::{Error, Result, Vec3};

/// A ball at rest in a corner. Edge `k` lies between the faces `k - 1` and `k`, counted around the corner so that they
/// turn left when seen from outside of the ball.
#[derive(Debug)]
pub(crate) struct Dome {
    pub outer: bool,
    /// The edges by their places in the list, each with the end in the corner.
    pub ends: Vec<End>,
    /// How far the tool along each edge goes, as a parameter of the edge.
    pub stops: Vec<f64>,
    pub centre: Vec3,
    pub radius: f64,
    pub faces: Vec<u32>,
    /// From the centre to the places where the ball touches the faces, with length 1.
    ways: Vec<Vec3>,
    pub surface: u32,
}

impl Dome {
    pub fn new(shapes: &mut Shapes, topology: &Topology, cuts: &[Cut], ends: &[End]) -> Result<Dome> {
        let count = ends.len();
        let words = if count == 3 { "three".to_string() } else { count.to_string() };
        let (mut ends, mut faces) = around(cuts, ends)?;
        let first = &cuts[ends[0].0];
        let outer = first.site.outer;
        let ball = first.ball.ok_or_else(|| Error::broken("a corner of roundings has one without a radius"))?;
        for (number, _) in &ends {
            let other = &cuts[*number];
            if other.site.outer != outer {
                return Err(missing(&format!("a corner of {words} roundings at outer and inner edges")));
            }
            if other.ball.is_none_or(|other| (other.radius - ball.radius).abs() > SAME) {
                return Err(missing(&format!(
                    "a corner of {words} roundings with different radii, beside a round face or more than three faces"
                )));
            }
        }
        let radius = ball.radius;
        let corner = first.site.path.point(first.site.ends[ends[0].1], first.site.at);
        let skins = Skins::new(shapes, topology, &faces);
        let (centre, mut ways) = centre(&skins, corner, if outer { -radius } else { radius })?;
        let turn = |k: usize, other: usize| ways[(k + count - 1) % count].cross(ways[k]).dot(ways[other]);
        let turns = || (0..count).flat_map(|k| (0..count).map(move |other| (k, other)));
        let turns = turns().filter(|(k, other)| *other != *k && (*other + 1) % count != *k);
        let turns: Vec<f64> = turns.map(|(k, other)| turn(k, other)).collect();
        if !(turns.iter().all(|turn| *turn > 1e-6) || turns.iter().all(|turn| *turn < -1e-6)) {
            return Err(missing(&format!(
                "a corner of {words} roundings whose faces do not stand around the ball in a ring"
            )));
        }
        if turns[0] < 0.0 {
            faces.reverse();
            ways.reverse();
            ends[1..].reverse();
        }
        let mut stops = Vec::new();
        for (number, end) in &ends {
            let cut = &cuts[*number];
            let (at, q) = cut.site.path.place(centre);
            let own = cut.site.ends[*end];
            let at = if matches!(cut.site.path, Path::Circle(_)) { angle_near(at, own) } else { at };
            if cut.ball.is_none_or(|ball| (ball.centre - q).length() > SAME) {
                return Err(missing(&format!("a corner of {words} roundings in which their balls do not meet")));
            }
            let left = (cut.site.ends[1 - end] - at) * if *end == 0 { 1.0 } else { -1.0 };
            if left <= 0.0 {
                return Err(cut.too_large());
            }
            stops.push(at);
        }
        let frame = Frame::new(centre, ways[count - 1], ways[0]);
        let frame = frame.ok_or_else(|| Error::broken("a ball touches two faces at the same place"))?;
        let surface = shapes.number(Surface::Sphere { frame, radius });
        Ok(Dome { outer, ends, stops, centre, radius, faces, ways, surface })
    }

    /// Where the ball touches a face.
    pub fn touch(&self, k: usize) -> Vec3 {
        self.centre + self.ways[k] * self.radius
    }

    /// All of these places, each with its face.
    pub fn touches(&self) -> impl Iterator<Item = Contact> + '_ {
        let all = self.faces.iter().enumerate();
        all.map(|(k, face)| Contact { face: *face, across: None, place: self.touch(k) })
    }

    /// The two places that the arc across the end of an edge joins.
    pub fn ends_of_arc(&self, k: usize) -> [Vec3; 2] {
        [self.touch((k + self.ways.len() - 1) % self.ways.len()), self.touch(k)]
    }

    /// The points of these arcs, with those that the tool along the edge has there.
    fn arcs(&self, cuts: &[Cut], between: &[Vec<num::Vec2>]) -> Result<Vec<Vec<Vec3>>> {
        let mut arcs = Vec::new();
        for (k, (number, _)) in self.ends.iter().enumerate() {
            let site = &cuts[*number].site;
            let own = cuts[*number].line().map(|q| site.path.point(self.stops[k], q));
            let ends = self.ends_of_arc(k);
            let turned = (own[0] - ends[0]).length() > (own[1] - ends[0]).length();
            let mut points: Vec<Vec3> = vec![ends[0]];
            points.extend(between[k].iter().map(|q| site.path.point(self.stops[k], *q)));
            if turned {
                points[1..].reverse();
            }
            points.push(ends[1]);
            let own = if turned { [own[1], own[0]] } else { own };
            if (0..2).any(|side| (own[side] - ends[side]).length() > SAME) {
                return Err(missing(
                    "a corner of roundings beside a corner of the outline that is smaller than their ball",
                ));
            }
            arcs.push(points);
        }
        Ok(arcs)
    }

    /// How many steps its arcs need, at least `count`, for facets that are near enough to the ball.
    pub fn needs(&self, shapes: &Shapes, topology: &Topology, count: usize) -> usize {
        net::needs(self, Skins::new(shapes, topology, &self.faces).any_around_ball(self.outer), count)
    }

    /// What lies between the ball and the faces, as a closed mesh. `between` are the points across each of its edges,
    /// `air` is the surface of the sides to the tools along them.
    pub fn tool(
        &self,
        shapes: &Shapes,
        skin: &Skin,
        cuts: &[Cut],
        between: &[Vec<num::Vec2>],
        air: u32,
    ) -> Result<Mesh> {
        let topology = skin.topology();
        for (k, face) in self.faces.iter().enumerate() {
            if !skin.holds(*face, self.touch(k)) {
                return Err(missing("a corner of roundings whose ball touches a face beyond its end"));
            }
        }
        let skins = Skins::new(shapes, topology, &self.faces);
        let hull = hull::Hull::new(&skins, self.centre, self.radius, &self.ways)?;
        for (k, face) in self.faces.iter().enumerate() {
            let inside = |p: Vec3, near: f64| {
                let others = (0..self.faces.len()).filter(|other| *other != k);
                let mut beyond = others.map(|other| if self.outer { -1.0 } else { 1.0 } * skins.off(other, p));
                hull.holds(p - self.centre, near) && beyond.all(|off| off > near)
            };
            if skin.in_a_corner(*face, self.outer, inside) {
                return Err(missing("a corner of roundings that runs into something"));
            }
        }
        let arcs = self.arcs(cuts, between)?;
        let mut mesh = Mesh::default();
        let clear = |p: Vec3| (0..self.faces.len()).all(|k| skin.clear_of(self.faces[k], self.centre, p));
        let ring = net::patch(self, &arcs, clear, &mut mesh);
        let surfaces: Vec<u32> =
            (0..self.faces.len()).map(|k| if skins.is_flat(k) { skin.surface(self.faces[k]) } else { air }).collect();
        hull.close(self.centre, &ring, &surfaces, air, &mut mesh);
        Ok(mesh)
    }
}

/// The faces around a corner and its edges in the same order: edge `k` lies between the faces `k - 1` and `k`.
pub(super) fn around(cuts: &[Cut], ends: &[End]) -> Result<(Vec<End>, Vec<u32>)> {
    let open = || Error::broken("a corner of roundings is open");
    let mut left = ends.to_vec();
    let first = left.remove(0);
    let (mut order, mut faces) = (vec![first], vec![cuts[first.0].site.faces[1]]);
    while !left.is_empty() {
        let last = faces[faces.len() - 1];
        let next = left.iter().position(|(number, _)| cuts[*number].site.faces.contains(&last)).ok_or_else(open)?;
        let next = left.remove(next);
        let pair = cuts[next.0].site.faces;
        faces.push(if pair[0] == last { pair[1] } else { pair[0] });
        order.push(next);
    }
    if faces[faces.len() - 1] != cuts[first.0].site.faces[0] {
        return Err(open());
    }
    Ok((order, faces))
}
