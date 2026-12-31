// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Which way a surface faces at a place, from the exact surface and not from the triangles on it. A net of small flat
//! faces has no surface but its triangles: there the direction goes evenly from corner to corner.

use crate::net::Net;
use crate::scene::{Item, Scene};
use geom::{Finder, Surface};
use num::Vec3;
use std::collections::HashMap;

/// Normals of the bodies of a scene. What was hard to find is kept.
pub(crate) struct Normals<'a> {
    scene: &'a Scene<'a>,
    /// For the spline surfaces, by their numbers.
    finders: HashMap<u32, Finder<'a>>,
    /// The normals of spline surfaces at points of bodies: the body, the point, the surface.
    known: HashMap<(u32, u32, u32), Option<Vec3>>,
    /// The directions at the corners of the triangles of a body that is a net, see `Net::corners`.
    nets: HashMap<u32, Option<Vec<Option<[Vec3; 3]>>>>,
}

/// A triangle of a body where it stands in the scene.
pub(crate) struct Triangle {
    pub item: u32,
    pub number: u32,
    pub corners: [Vec3; 3],
    /// At a right angle to it, out of the body, as long as twice its area.
    pub across: Vec3,
}

impl<'a> Normals<'a> {
    pub fn new(scene: &'a Scene<'a>) -> Normals<'a> {
        Normals { scene, finders: HashMap::new(), known: HashMap::new(), nets: HashMap::new() }
    }

    pub fn triangle(&self, item: u32, number: u32) -> Triangle {
        let Item { body, place, .. } = &self.scene.items[item as usize];
        let corners = body.mesh.triangles[number as usize].map(|point| place.point(body.mesh.points[point as usize]));
        let across = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        Triangle { item, number, corners, across: if place.determinant() < 0.0 { -across } else { across } }
    }

    /// The direction out of the body at a place on a triangle, with length 1.
    ///
    /// On a spline surface it is found at the corners and goes evenly from one to the next, because looking for the
    /// nearest place on such a surface takes long.
    pub fn at(&mut self, triangle: &Triangle, place: Vec3) -> Vec3 {
        let flat = triangle.across.unit().unwrap_or(Vec3::Z);
        let scene = self.scene;
        let item = &scene.items[triangle.item as usize];
        let mesh = &item.body.mesh;
        let number = mesh.surfaces[triangle.number as usize];
        let surface = &scene.shapes.surfaces[number as usize];
        let exact = match surface {
            Surface::Plane { .. } => {
                let corners = || Net::new(scene.shapes, mesh).map(|net| net.corners());
                let net = self.nets.entry(triangle.item).or_insert_with(corners);
                let Some(own) = net.as_ref().and_then(|corners| corners[triangle.number as usize]) else {
                    return flat;
                };
                even(triangle, place, own.map(|own| outwards(item.place.vector(own), flat)))
            }
            Surface::Spline(_) => {
                let points = mesh.triangles[triangle.number as usize];
                let corners = points.map(|point| {
                    let own = self.corner(triangle.item, point, number).map(|normal| item.place.vector(normal));
                    own.map_or(flat, |own| outwards(own, flat))
                });
                even(triangle, place, corners)
            }
            _ => {
                // Back to where the surface is described; the place turns and enlarges evenly
                let away = place - item.place.origin;
                let axes = [item.place.x, item.place.y, item.place.z];
                let [x, y, z] = axes.map(|axis| away.dot(axis) / axis.dot(axis));
                let foot = surface.nearest(Vec3::new(x, y, z));
                match surface.normal(foot.u, foot.v) {
                    Some(normal) => outwards(item.place.vector(normal), flat),
                    None => return flat,
                }
            }
        };
        exact.unit().unwrap_or(flat)
    }

    fn corner(&mut self, item: u32, point: u32, number: u32) -> Option<Vec3> {
        let scene = self.scene;
        let finders = &mut self.finders;
        *self.known.entry((item, point, number)).or_insert_with(|| {
            let Surface::Spline(surface) = &scene.shapes.surfaces[number as usize] else { return None };
            let place = scene.items[item as usize].body.mesh.points[point as usize];
            let foot = finders.entry(number).or_insert_with(|| surface.finder()).nearest(place);
            surface.normal(foot.u, foot.v)
        })
    }
}

/// The normal of a surface or the opposite of it, whichever leads to the outside of the triangle.
fn outwards(normal: Vec3, flat: Vec3) -> Vec3 {
    if normal.dot(flat) < 0.0 { -normal } else { normal }
}

/// What goes evenly from one corner of a triangle to the next, at a place on it.
fn even(triangle: &Triangle, place: Vec3, corners: [Vec3; 3]) -> Vec3 {
    let [a, b, c] = shares(triangle, place);
    corners[0] * a + corners[1] * b + corners[2] * c
}

/// How much each corner counts at a place on the triangle; together 1.
fn shares(triangle: &Triangle, place: Vec3) -> [f64; 3] {
    let [a, b, c] = triangle.corners;
    let whole = triangle.across.dot(triangle.across);
    if whole == 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let plain = (b - a).cross(c - a);
    let [second, third] = [(c, a), (a, b)].map(|(from, to)| (to - from).cross(place - from).dot(plain) / whole);
    let [second, third] = [second.clamp(0.0, 1.0), third.clamp(0.0, 1.0)];
    [1.0 - second - third, second, third]
}
