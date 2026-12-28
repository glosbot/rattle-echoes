// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Balls that go into a flat wall by less than their facets are wrong.
//!
//! The facets of a ball are inside of it, so between their corners such a ball seems not to reach the wall. It gets a
//! corner in the deepest place and a small ring of corners in the plane.

use super::walls::{Wall, margin};
use crate::Mesh;
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::TAU;

/// How many corners such a ring has.
const RING: u32 = 24;

/// Gives the balls their new corners. A body in `made` stands for the one in `bodies`.
pub fn sink(bodies: &[&Mesh], made: &mut [Option<Mesh>], walls: &[Wall], pairs: &[[usize; 2]], tolerance: f64) {
    for &[a, b] in pairs {
        let (ball, wall) = (&walls[a], &walls[b]);
        let (Surface::Sphere { frame, radius }, Surface::Plane { frame: plane }) = (ball.surface, wall.surface) else {
            continue;
        };
        let height = (plane.origin - frame.origin).dot(plane.z);
        let way = plane.z * height.signum();
        let height = height.abs();
        let is_near = (height - radius).abs() <= margin(ball, wall, tolerance);
        if !is_near || radius - height <= 4.0 * tolerance {
            continue;
        }
        let wide = (radius * radius - height * height).max(0.0).sqrt();
        if !wall.bounds.grown(wide + 4.0 * tolerance).holds(frame.origin + way * height) {
            continue;
        }
        let mut points = vec![frame.origin + way * *radius];
        let Some(ring) = Frame::around(frame.origin + way * height, way) else { continue };
        points.extend((0..RING).map(|i| {
            let (sine, cosine) = (TAU * i as f64 / RING as f64).sin_cos();
            ring.point(Vec3::new(wide * cosine, wide * sine, 0.0))
        }));
        let mesh = made[ball.body].get_or_insert_with(|| bodies[ball.body].clone());
        let mut facets = Facets::new(mesh, ball.number, frame.origin, points[0], wide, tolerance);
        for p in points {
            facets.add(p);
        }
    }
}

/// The facets of a ball near a place. New corners get the facets that a hull of all corners has there.
struct Facets<'a> {
    mesh: &'a mut Mesh,
    centre: Vec3,
    near: Vec<usize>,
    tolerance: f64,
}

impl Facets<'_> {
    /// Those that have a corner within `wide` of a place, or are there with their middle, and the ones around them.
    fn new(mesh: &mut Mesh, number: u32, centre: Vec3, place: Vec3, wide: f64, tolerance: f64) -> Facets<'_> {
        let own = |i: usize| mesh.surfaces[i] == number;
        let corners = |i: usize| mesh.triangles[i].map(|corner| mesh.points[corner as usize]);
        let long = |[a, b, c]: [Vec3; 3]| (b - a).length().max((c - b).length()).max((a - c).length());
        let longest = (0..mesh.triangles.len()).filter(|&i| own(i)).map(|i| long(corners(i))).fold(0.0, f64::max);
        let is_near = |&i: &usize| own(i) && corners(i).iter().any(|&p| (p - place).length() <= wide + 2.0 * longest);
        let near = (0..mesh.triangles.len()).filter(is_near).collect();
        Facets { mesh, centre, near, tolerance }
    }

    fn corner(&self, corner: u32) -> Vec3 {
        self.mesh.points[corner as usize]
    }

    /// How far a point is on the inner side of the plane through an edge and the middle of the ball. Positive inside a
    /// facet for all its edges, whichever way it looks.
    fn beside(&self, from: Vec3, to: Vec3, p: Vec3) -> f64 {
        let normal = (from - self.centre).cross(to - self.centre);
        normal.dot(p - self.centre) / normal.length().max(f64::MIN_POSITIVE)
    }

    fn add(&mut self, p: Vec3) {
        // The facet in which it lies, seen from the middle.
        let mut found: Option<(f64, usize, [f64; 3])> = None;
        for &i in &self.near {
            let [a, b, c] = self.mesh.triangles[i].map(|corner| self.corner(corner));
            let out = (b - a).cross(c - a).dot(a - self.centre).signum();
            let inside = [(a, b), (b, c), (c, a)].map(|(from, to)| out * self.beside(from, to, p));
            let least = inside[0].min(inside[1]).min(inside[2]);
            if (a - self.centre).dot(p - self.centre) > 0.0 && found.is_none_or(|(most, ..)| least > most) {
                found = Some((least, i, inside));
            }
        }
        let Some((least, i, inside)) = found else { return };
        let [a, b, c] = self.mesh.triangles[i];
        let is_there = [a, b, c].iter().any(|&corner| (self.corner(corner) - p).length() <= 2.0 * self.tolerance);
        // On the border of the face an edge would be cut that another face has, too.
        let on_border = [(a, b), (b, c), (c, a)]
            .iter()
            .zip(inside)
            .any(|(&(from, to), inside)| inside <= 4.0 * self.tolerance && self.facet(to, from).is_none());
        if least < -self.tolerance || is_there || on_border {
            return;
        }
        let new = self.mesh.points.len() as u32;
        self.mesh.points.push(p);
        self.mesh.triangles[i] = [a, b, new];
        for corners in [[b, c, new], [c, a, new]] {
            self.near.push(self.mesh.triangles.len());
            self.mesh.triangles.push(corners);
            self.mesh.surfaces.push(self.mesh.surfaces[i]);
        }
        let mut open = vec![(a, b), (b, c), (c, a)];
        while let Some((a, b)) = open.pop() {
            let (Some((i, _)), Some((j, c))) = (self.facet(a, b), self.facet(b, a)) else { continue };
            let [from, to, tip] = [a, b, c].map(|corner| self.corner(corner));
            let Some(normal) = (from - to).cross(tip - to).unit() else { continue };
            let out = normal.dot(to - self.centre).signum();
            if out * normal.dot(p - to) > 1e-3 * self.tolerance {
                self.mesh.triangles[i] = [a, c, new];
                self.mesh.triangles[j] = [c, b, new];
                open.extend([(a, c), (c, b)]);
            }
        }
    }

    /// The facet that has an edge in this direction, and its third corner.
    fn facet(&self, from: u32, to: u32) -> Option<(usize, u32)> {
        self.near.iter().find_map(|&i| {
            let t = self.mesh.triangles[i];
            (0..3).find(|&k| t[k] == from && t[(k + 1) % 3] == to).map(|k| (i, t[(k + 2) % 3]))
        })
    }
}
