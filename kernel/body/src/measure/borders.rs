// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The loops, edges and corners of a body.

use super::SAME;
use super::axes::Symmetric;
use super::check::NONE;
use super::facet::{Amount, FAR};
use super::ground::Ground;
use super::guess::touching;
use super::net::Net;
use super::settle::{FLAT, amid, settle};
use super::stored::meeting_near;
use super::trace::{BARELY, trace};
use crate::{Edge, Loop};
use geom::{Curve, Segment, Surface, angle_near};
use num::{Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// A place this close to a surface, in millimetres, lies on it: stored borders are right to that.
const EXACT: f64 = 1e-6;

pub(crate) struct Borders {
    /// Of each face, the outer ones first.
    pub loops: Vec<Vec<Loop>>,
    pub edges: Vec<Edge>,
    /// The least and the greatest length that the mesh allows for each edge.
    pub lengths: Vec<[f64; 2]>,
    /// The points of the mesh along each edge, from its start to its end. A closed one ends with the first again.
    pub lines: Vec<Vec<u32>>,
    pub corners: Vec<Vec3>,
    /// For each face the area between the sides of its triangles and its exact edges.
    pub strips: Vec<Amount>,
    /// The volume of the body beside its edges that no facet has under it, see `Work::strip`.
    pub wedges: Amount,
    /// The second moments of `wedges`, as `Sheet::spread`.
    pub spread: Symmetric,
}

/// So far beside its place, in mm, a point of the mesh is at most where two surfaces touch: a facet 0.002 mm beside a
/// tube of a metre comes as near to a plane there.
const BESIDE: f64 = 0.1;

/// `reversed` tells for each face whether its outside lies against the normal of its surface. `base` is the point
/// from which amounts are counted.
pub(crate) fn borders(net: &Net, reversed: &[bool], base: Vec3) -> Result<Borders> {
    let mut meeting = vec![0u32; net.mesh.points.len()];
    let mut faces_at = Vec::new();
    let mut free_at = Vec::new();
    let mut next_to = Vec::new();
    for side in (0..net.across.len() as u32).filter(|&side| net.is_border(side)) {
        let (from, to) = (net.from(side), net.to(side));
        faces_at.push((from, net.face(side)));
        next_to.extend([(from, to), (to, from)]);
        if net.across[side as usize] == NONE {
            free_at.extend([from, to].map(|point| (point, net.face(side))));
        }
        // Of the two sides on an edge only one counts. `NONE` is larger than any side.
        if side < net.across[side as usize] {
            meeting[from as usize] += 1;
            meeting[to as usize] += 1;
        }
    }
    for at in [&mut faces_at, &mut free_at, &mut next_to] {
        at.sort_unstable();
        at.dedup();
    }
    let mut known: BTreeMap<[u32; 2], Vec<&Segment>> = BTreeMap::new();
    for border in &net.shapes.borders {
        known.entry(border.surfaces).or_default().push(&border.curve);
    }
    let mut work = Work {
        net,
        reversed,
        base,
        meeting,
        faces_at,
        free_at,
        next_to,
        known,
        edge_of: vec![(NONE, false); net.across.len()],
        corner_of: vec![NONE; net.mesh.points.len()],
        edges: Vec::new(),
        lengths: Vec::new(),
        lines: Vec::new(),
        corners: Vec::new(),
        strips: vec![Amount::default(); net.first.len()],
        wedges: Amount::default(),
        spread: Symmetric::default(),
    };
    let mut loops = Vec::with_capacity(net.first.len());
    for (face, own) in net.loops().into_iter().enumerate() {
        let outer = outer(net.ground(face as u32), reversed[face], net, &own);
        let mut own: Vec<(bool, Vec<u32>)> = outer.into_iter().zip(own).collect();
        own.sort_by_key(|(outer, _)| !outer);
        let own = own.into_iter().map(|(outer, sides)| Ok(Loop { outer, edges: work.walk(sides)? }));
        loops.push(own.collect::<Result<_>>()?);
    }
    let Work { edges, lengths, lines, corners, strips, wedges, spread, .. } = work;
    Ok(Borders { loops, edges, lengths, lines, corners, strips, wedges, spread })
}

struct Work<'a> {
    net: &'a Net<'a>,
    reversed: &'a [bool],
    base: Vec3,
    /// How many edges of the mesh that are borders end at a point. Where it is two, one edge of the body goes on.
    meeting: Vec<u32>,
    /// Points on borders, each with every face that it belongs to, sorted.
    faces_at: Vec<(u32, u32)>,
    /// Points on free borders, each with every face whose border is free there, sorted.
    free_at: Vec<(u32, u32)>,
    /// Points on borders, each with every point that a side of a border joins it to, sorted.
    next_to: Vec<(u32, u32)>,
    known: BTreeMap<[u32; 2], Vec<&'a Segment>>,
    /// The edge on which a side lies, and whether the side runs against it.
    edge_of: Vec<(u32, bool)>,
    corner_of: Vec<u32>,
    edges: Vec<Edge>,
    lengths: Vec<[f64; 2]>,
    lines: Vec<Vec<u32>>,
    corners: Vec<Vec3>,
    strips: Vec<Amount>,
    wedges: Amount,
    spread: Symmetric,
}

impl Work<'_> {
    /// The edges along a loop. Those that no face before it had are found here.
    fn walk(&mut self, mut sides: Vec<u32>) -> Result<Vec<(u32, bool)>> {
        let ends = |work: &Work, side: u32| work.meeting[work.net.from(side) as usize] != 2;
        if let Some(first) = sides.iter().position(|&side| ends(self, side)) {
            sides.rotate_left(first);
        }
        let mut at = 0;
        while at < sides.len() {
            let mut end = at + 1;
            if self.edge_of[sides[at] as usize].0 == NONE {
                while end < sides.len() && !ends(self, sides[end]) {
                    end += 1;
                }
                let ring = !ends(self, sides[at]);
                self.find(&sides[at..end], ring)?;
            }
            at = end;
        }
        // A loop without corners may have got some at kinks. It must begin where an edge does.
        let edge = |i: usize| self.edge_of[sides[i] as usize];
        let count = sides.len();
        let first = (0..count).find(|&i| edge(i) != edge((i + count - 1) % count)).unwrap_or(0);
        let mut edges: Vec<(u32, bool)> = Vec::new();
        for i in (first..count).chain(0..first) {
            if edges.last() != Some(&edge(i)) {
                edges.push(edge(i));
            }
        }
        Ok(edges)
    }

    /// The edges on a row of sides between the same two faces.
    fn find(&mut self, sides: &[u32], ring: bool) -> Result<()> {
        let net = self.net;
        let mut points: Vec<Vec3> = sides.iter().map(|&side| net.point(net.from(side))).collect();
        let last = sides[sides.len() - 1];
        points.push(net.point(net.to(last)));
        let left = net.face(sides[0]);
        let faces: Vec<u32> = [Some(left), net.beyond(sides[0])].into_iter().flatten().collect();
        let surfaces: Vec<&Ground> = faces.iter().map(|&face| net.ground(face)).collect();
        let borders = match faces[..] {
            [a, b] => {
                let (a, b) = (net.number(a), net.number(b));
                self.known.get(&[a.min(b), a.max(b)]).cloned().unwrap_or_default()
            }
            // The free border of a surface body, stored under its one surface twice
            [a] => self.known.get(&[net.number(a); 2]).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        let ends = (!ring).then(|| [net.from(sides[0]), net.to(last)].map(|point| self.corner(point)));
        let ends = ends.map(|ends| ends.map(|corner| self.corners[corner as usize]));
        for traced in trace(&points, ends, &surfaces, &borders)? {
            self.lengths.push(allowed(&traced.places));
            let number = self.edges.len() as u32;
            let steps = (traced.places.len() - 1) / 2;
            let own = |step: usize| sides[(traced.from + step) % sides.len()];
            for step in 0..steps {
                let side = own(step);
                self.edge_of[side as usize] = (number, false);
                let [start, middle, end] = [0, 1, 2].map(|i| traced.places[2 * step + i]);
                self.strip(side, [start, middle, end]);
                let other = net.across[side as usize];
                if other != NONE {
                    self.edge_of[other as usize] = (number, true);
                    self.strip(other, [end, middle, start]);
                }
            }
            self.lines.push((0..steps).map(|step| net.from(own(step))).chain([net.to(own(steps - 1))]).collect());
            let corners =
                (!traced.ring).then(|| [net.from(own(0)), net.to(own(steps - 1))].map(|point| self.corner(point)));
            self.edges.push(Edge { curve: traced.segment, faces: faces.clone(), corners, length: traced.length });
        }
        Ok(())
    }

    /// The number of the corner at a point of the mesh. It lies on the surfaces of all faces that meet there.
    fn corner(&mut self, point: u32) -> u32 {
        if self.corner_of[point as usize] == NONE {
            let from = self.faces_at.partition_point(|entry| entry.0 < point);
            let here = self.faces_at[from..].iter().take_while(|entry| entry.0 == point);
            let surfaces: Vec<&Ground> = here.map(|entry| self.net.ground(entry.1)).collect();
            let place = self.net.point(point);
            self.corner_of[point as usize] = self.corners.len() as u32;
            let found = settle(&surfaces, place, 0.0);
            // One that is as good as an edge has to be stays, so that it is the end of the lines and arcs that were drawn
            let is_near = surfaces.iter().all(|ground| ground.nearest(place).distance.abs() <= BARELY);
            let between = || if is_near { None } else { amid(&surfaces, place) };
            let settled = on_touching(&surfaces, place).or(found.map(|settled| settled.point)).or_else(between);
            let settled = settled.unwrap_or(place);
            // Surfaces that touch each other are close together far around the place where their borders meet
            let touches = surfaces.len() > 2 && found.is_none_or(|found| found.sine <= FLAT);
            let exact = if touches { self.where_they_touch(point, &surfaces, settled) } else { None };
            self.corners.push(exact.or_else(|| self.on_stored(point, settled)).unwrap_or(settled));
        }
        self.corner_of[point as usize]
    }

    /// Where a border that is stored for two of the faces at a point meets another one or a further face: two roundings
    /// that end on a flat face touch it and each other in the corner between them, and one that is cut off touches it in
    /// the plane of the cut, so the surfaces alone hardly tell where it is.
    fn where_they_touch(&self, point: u32, surfaces: &[&Ground], place: Vec3) -> Option<Vec3> {
        let from = self.faces_at.partition_point(|entry| entry.0 < point);
        let here = self.faces_at[from..].iter().take_while(|entry| entry.0 == point);
        let numbers: Vec<u32> = here.map(|entry| self.net.number(entry.1)).collect();
        let fits = |p: &Vec3| surfaces.iter().all(|ground| ground.nearest(*p).distance.abs() <= EXACT);
        let mut curves: Vec<(&Curve, [u32; 2])> = Vec::new();
        for (i, a) in numbers.iter().enumerate() {
            for b in numbers[i + 1..].iter().filter(|b| *b != a) {
                let all = self.known.get(&[*a.min(b), *a.max(b)]).into_iter().flatten().map(|border| &border.curve);
                let near = all.filter(|curve| (curve.point(curve.nearest(place)) - place).length() <= FAR);
                curves.extend(near.map(|curve| (curve, [*a, *b])));
            }
        }
        let together: Vec<&Curve> = curves.iter().map(|(curve, _)| *curve).collect();
        let at_further = |(curve, own): &(&Curve, [u32; 2])| {
            let further = numbers.iter().zip(surfaces).filter(|(number, _)| !own.contains(number));
            let further: Vec<&Ground> = further.map(|(_, ground)| *ground).collect();
            meeting_near(&[*curve], &further, place, &[]).filter(fits)
        };
        meeting_near(&together, &[], place, &[]).filter(fits).or_else(|| curves.iter().find_map(at_further))
    }

    /// Where a stored border between parts of one surface, or at its free end, meets another one or a further surface.
    /// The surfaces of the faces do not tell that place: they are the same on both sides of such a border.
    ///
    /// Other bodies store their borders in the same shapes, some of them a hair beside. A curve under one surface twice
    /// counts only where the face has a free border, and a curve through the point comes before one beside it. Where the
    /// border has a step shorter than the way at which a curve counts as near, that of the next corner is no place either.
    fn on_stored(&self, point: u32, place: Vec3) -> Option<Vec3> {
        let from = self.faces_at.partition_point(|entry| entry.0 < point);
        let here = self.faces_at[from..].iter().take_while(|entry| entry.0 == point);
        let is_free = |face: u32| self.free_at.binary_search(&(point, face)).is_ok();
        let faces: Vec<(u32, &Ground, bool)> =
            here.map(|e| (self.net.number(e.1), self.net.ground(e.1), is_free(e.1))).collect();
        let mut curves: Vec<(&Surface, &Curve)> = Vec::new();
        for (i, (a, ground, free)) in faces.iter().enumerate() {
            let beside = faces[if *free { i } else { i + 1 }..].iter();
            for (b, ..) in beside.filter(|other| other.1.surface == ground.surface) {
                let all = self.known.get(&[*a.min(b), *a.max(b)]).into_iter().flatten().map(|border| &border.curve);
                let near = all.filter(|curve| (curve.point(curve.nearest(place)) - place).length() <= FAR);
                curves.extend(near.map(|curve| (ground.surface, curve)));
            }
        }
        let is_further = |other: &Surface| curves.iter().any(|(own, _)| *own != other);
        let others: Vec<&Ground> =
            faces.iter().map(|face| face.1).filter(|ground| is_further(ground.surface)).collect();
        let curves: Vec<&Curve> = curves.into_iter().map(|(_, curve)| curve).collect();
        let from = self.next_to.partition_point(|entry| entry.0 < point);
        let next = self.next_to[from..].iter().take_while(|entry| entry.0 == point);
        let next: Vec<Vec3> = next.map(|entry| self.net.point(entry.1)).collect();
        meeting_near(&curves, &others, place, &next)
    }

    /// Adds to a face what lies between a side of a triangle and the exact edge: its places at the start of the
    /// side, between, and at its end.
    ///
    /// Beyond the side the face lies above or below the plane of its triangle. Of the wedge between the side, the exact
    /// edge and the two faces, half of width times height belongs to each face. It counts where two faces meet at a
    /// small angle on a small circle, as in a thin lens.
    fn strip(&mut self, side: u32, places: [Vec3; 3]) {
        let net = self.net;
        let face = net.face(side);
        let (from, to) = (net.point(net.from(side)), net.point(net.to(side)));
        let middle = (from + to) * 0.5;
        let ground = net.ground(face);
        let Some(up) = ground.normal(&ground.nearest(middle)) else { return };
        // A piece of a circle is larger than that of a parabola with the same ends and the same middle.
        let bulge = places[1] - (places[0] + places[2]) * 0.5;
        let (high, long) = (bulge - up * bulge.dot(up), places[2] - places[0]);
        let more = bulge * (0.8 * high.dot(high) / long.dot(long).max(f64::MIN_POSITIVE));
        // Seen from outside, the face lies on the left of the side, so what bulges to the right belongs to it, too.
        // First the area between the two straight ways, which can differ in length, then that beside the curve.
        let straight = (places[0] - to).cross(places[2] - from) / 2.0;
        let size = up.dot(straight + (bulge + more).cross(long) * (2.0 / 3.0));
        self.strips[face as usize].put(if self.reversed[face as usize] { -size } else { size }, places[1] - self.base);
        // Width and height change along the side as parabolas do: the values at its ends and the bulge between them.
        let way = to - from;
        let both = |off: Vec3| (up.dot(off.cross(way)), up.dot(off));
        let ((w0, h0), (w2, h2)) = (both(places[0] - from), both(places[2] - to));
        let (w1, h1) = both(places[1] - middle);
        let (w, h) = (w1 - (w0 + w2) / 2.0, h1 - (h0 + h2) / 2.0);
        let mean = (w0 * h0 + w2 * h2) / 3.0
            + (w0 * h2 + w2 * h0) / 6.0
            + ((w0 + w2) * h + (h0 + h2) * w) / 3.0
            + 8.0 / 15.0 * w * h;
        self.wedges.put(mean / 2.0, places[1] - self.base);
        self.spread.add(places[1] - self.base, mean / 2.0);
    }
}

/// The corner on the circle on which two of the surfaces touch. A third one crosses that circle there; beside it a point
/// is as good as on all three for 0.0005 mm and more.
fn on_touching(surfaces: &[&Ground], place: Vec3) -> Option<Vec3> {
    let pairs = (0..surfaces.len()).flat_map(|i| (i + 1..surfaces.len()).map(move |k| (i, k)));
    pairs.into_iter().find_map(|(i, k)| {
        let circle = touching(&[surfaces[i], surfaces[k]])?;
        let others = surfaces.iter().enumerate().filter(|(n, _)| *n != i && *n != k).map(|(_, ground)| *ground);
        meeting_near(&[&circle], &others.collect::<Vec<_>>(), place, &[])
            .filter(|found| (*found - place).length() <= BESIDE)
    })
}

/// The least and the greatest length of a curve through the places of mesh points on an edge. No way between two places is
/// shorter than the straight one, and facets that lie beside their surface by no more than they may leave little room for
/// a longer one.
fn allowed(places: &[Vec3]) -> [f64; 2] {
    let (mut line, mut more) = (0.0, 0.0);
    for i in (2..places.len()).step_by(2) {
        let step = (places[i] - places[i - 2]).length();
        line += step;
        more += 4.0 * FAR * FAR / step.max(2.0 * FAR);
    }
    [line - SAME * (1.0 + line), line + more]
}

/// Which loops of a face are outer ones. The others are holes in it.
///
/// Loops that go around a cylinder, cone or torus have no inside: they end the face, so all of them are outer. If
/// there are none, the one that encloses the largest area is, seen on the unrolled surface. On a sphere it is the
/// longest.
fn outer(ground: &Ground, reversed: bool, net: &Net, loops: &[Vec<u32>]) -> Vec<bool> {
    if loops.len() < 2 {
        return vec![true; loops.len()];
    }
    let (round_u, round_v) = match ground.surface {
        Surface::Cylinder { .. } | Surface::Cone { .. } => (true, false),
        Surface::Torus { .. } => (true, true),
        _ => (false, false),
    };
    let mut around = vec![false; loops.len()];
    let mut sizes = vec![0.0; loops.len()];
    for (i, sides) in loops.iter().enumerate() {
        if matches!(ground.surface, Surface::Sphere { .. }) {
            sizes[i] = sides.iter().map(|&side| (net.point(net.to(side)) - net.point(net.from(side))).length()).sum();
            continue;
        }
        let place = |side: u32| ground.nearest(net.point(net.from(side)));
        let start = place(sides[0]);
        let (mut u, mut v, mut twice) = (0.0, 0.0, 0.0);
        for &side in sides[1..].iter().chain([&sides[0]]) {
            let foot = place(side);
            let near = |value: f64, round: bool, last: f64| if round { angle_near(value, last) } else { value };
            let next_u = near(foot.u - start.u, round_u, u);
            let next_v = near(foot.v - start.v, round_v, v);
            twice += u * next_v - next_u * v;
            (u, v) = (next_u, next_v);
        }
        around[i] = round_u && u.abs() > PI || round_v && v.abs() > PI;
        sizes[i] = if reversed { -twice } else { twice };
    }
    if around.contains(&true) {
        return around;
    }
    let largest = (1..loops.len()).fold(0, |best, i| if sizes[i] > sizes[best] { i } else { best });
    (0..loops.len()).map(|i| i == largest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::{Curve, Frame};
    use std::f64::consts::TAU;

    #[test]
    fn an_edge_is_as_long_as_its_line_in_the_mesh() {
        // A mesh as coarse as it may be: steps of 0.12 on a radius of 5 mm lie 0.009 mm beside it
        let circle = Curve::Circle { frame: Frame::WORLD, radius: 5.0 };
        let places: Vec<Vec3> = (0..=20).map(|i| circle.point(0.06 * f64::from(i))).collect();
        let [least, most] = allowed(&places);
        let agrees =
            |start: f64, end: f64| (least..=most).contains(&Segment { curve: circle.clone(), start, end }.length());
        assert!(agrees(0.0, 1.2));
        // The other part of the circle, and a curve that ends too early or too late
        for (start, end) in [(0.0, 1.2 - TAU), (0.0, 1.19), (0.0, 1.22)] {
            assert!(!agrees(start, end), "{start} to {end}");
        }
    }
}
