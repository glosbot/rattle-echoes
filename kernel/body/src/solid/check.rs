// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Every operation looks at its own result before it gives it away.
//!
//! It sees that the mesh is closed with two triangles at every edge, that its volume lies between two wide bounds (a join
//! has at least the volume of the larger body and at most that of both together), and that one point behind the largest
//! triangle of each body is on the right side of the result. It does **not** see whether the result crosses itself.

use super::bounds::Bounds;
use super::decide::distance_to_triangle;
use crate::Mesh;
use num::{Vec2, Vec3, side_of_line, side_of_plane};
use std::cmp::Ordering;
use std::fmt;

/// An operation that went wrong. With its bodies, so that it can become a test case.
#[derive(Clone, Debug)]
pub struct Fault {
    /// "cut", "join", "intersect" or "split".
    pub operation: &'static str,
    /// What was found, for a person who looks for the mistake.
    pub reason: String,
    /// The bodies as the operation got them.
    pub bodies: Vec<Mesh>,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {}", self.operation, self.reason)
    }
}

impl std::error::Error for Fault {}

impl Fault {
    /// One line: the operation, the reason and the size of the bodies.
    pub fn summary(&self) -> String {
        let bodies: Vec<String> = self
            .bodies
            .iter()
            .map(|mesh| {
                let size = if mesh.points.is_empty() {
                    Vec3::ZERO
                } else {
                    let bounds = Bounds::of(&mesh.points);
                    bounds.high - bounds.low
                };
                format!("{} triangles in {:.3} x {:.3} x {:.3} mm", mesh.triangles.len(), size.x, size.y, size.z)
            })
            .collect();
        format!("{self}. The bodies: {}", bodies.join("; "))
    }

    /// The bodies as text, in the form of the files in `cases/`, but without an expected result.
    pub fn case(&self) -> String {
        let mut text = format!("case {}\nwhy {}\n", self.operation, self.reason);
        for (i, mesh) in self.bodies.iter().enumerate() {
            let kind = if self.operation == "split" && i > 0 { "sheet" } else { "solid" };
            let name = (b'a' + (i % 26) as u8) as char;
            text += &format!("{kind} {name} {} {}\n", mesh.points.len(), mesh.triangles.len());
            for p in &mesh.points {
                text += &format!("v {} {} {}\n", p.x, p.y, p.z);
            }
            for t in &mesh.triangles {
                text += &format!("t {} {} {}\n", t[0], t[1], t[2]);
            }
        }
        text + "end\n"
    }
}

/// Volume and area.
#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub volume: f64,
    pub area: f64,
}

impl Size {
    pub fn of(mesh: &Mesh) -> Size {
        // From the middle of the body, so that the volume does not lose digits far away from the origin.
        let bounds = Bounds::of(&mesh.points);
        let middle = if mesh.points.is_empty() { Vec3::ZERO } else { (bounds.low + bounds.high) / 2.0 };
        let mut size = Size { volume: 0.0, area: 0.0 };
        for t in &mesh.triangles {
            let [a, b, c] = t.map(|i| mesh.points[i as usize] - middle);
            size.volume += a.dot(b.cross(c)) / 6.0;
            let across = (b - a).cross(c - a);
            size.area += across.dot(across).sqrt() / 2.0;
        }
        size
    }
}

/// Is the result closed, does its volume lie between the two of `volume`, and is one point of each body where it belongs? `sizes` are those of the bodies. `inside` says if a point
/// belongs to the result that lies in the first body or not, and in the second one or not.
pub fn check(
    result: &Mesh,
    bodies: [&Mesh; 2],
    sizes: [Size; 2],
    volume: [f64; 2],
    inside: fn(bool, bool) -> bool,
    tolerance: f64,
) -> Result<(), String> {
    result.check()?;
    let [a, b] = sizes;
    let own = Size::of(result);
    // Faces may have moved by a few tolerances, and every sum has lost some digits.
    let slack = 8.0 * tolerance * (a.area + b.area) + 1e-12 * (a.volume.abs() + b.volume.abs());
    if own.volume < volume[0] - slack || own.volume > volume[1] + slack {
        return Err(format!("the volume {} is not between {} and {}", own.volume, volume[0], volume[1]));
    }
    // A point just behind the largest triangle of each body: it must be where the operation wants it.
    let points: Vec<(Vec3, f64)> = bodies.iter().filter_map(|body| behind(body)).collect();
    let [first, second, own] = [bodies[0], bodies[1], result].map(|mesh| depths(mesh, &points));
    for (i, (p, _)) in points.iter().enumerate() {
        if let (Some(first), Some(second), Some(own)) = (first[i], second[i], own[i])
            && (own > 0) != inside(first > 0, second > 0)
        {
            return Err(format!("the point {} {} {} is on the wrong side", p.x, p.y, p.z));
        }
    }
    Ok(())
}

/// A point below the middle of the largest triangle, and how far away the surface has to be for a clear answer.
fn behind(mesh: &Mesh) -> Option<(Vec3, f64)> {
    let corners = |t: &[u32; 3]| t.map(|i| mesh.points[i as usize]);
    let across = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a);
    let mut largest = (0.0, None);
    for t in &mesh.triangles {
        let across = across(corners(t));
        let size = across.dot(across);
        if size > largest.0 {
            largest = (size, Some(t));
        }
    }
    let [a, b, c] = corners(largest.1?);
    let across = across([a, b, c]);
    let reach = across.length().sqrt() / 50.0;
    // Not exactly in the middle, where the other body often has an edge.
    let middle = a * 0.41 + b * 0.27 + c * 0.32;
    Some((middle - across.unit()? * reach, reach / 4.0))
}

/// How often each point lies inside a closed mesh; `None` if the surface is closer to it than the distance given with it.
fn depths(mesh: &Mesh, points: &[(Vec3, f64)]) -> Vec<Option<i32>> {
    let mut depths = vec![Some(0); points.len()];
    // For each point, everything above it and around it.
    let places: Vec<Bounds> = points
        .iter()
        .map(|&(p, reach)| {
            let mut place = Bounds { low: p, high: p }.grown(reach);
            place.high.z = f64::INFINITY;
            place
        })
        .collect();
    for t in &mesh.triangles {
        let t = t.map(|i| mesh.points[i as usize]);
        let bounds = Bounds::of(&t);
        for (i, &(p, reach)) in points.iter().enumerate() {
            if let Some(depth) = &mut depths[i]
                && bounds.meets(&places[i])
            {
                *depth += leaves(&t, p);
                if bounds.low.z <= p.z + reach && distance_to_triangle(p, &t) < reach {
                    depths[i] = None;
                }
            }
        }
    }
    depths
}

/// Does a line from `p` straight up leave a body through this triangle? 1 if it does, -1 if it enters, 0 if it misses.
/// Of the triangles around a point or along an edge above `p`, exactly the right ones count.
fn leaves(t: &[Vec3; 3], p: Vec3) -> i32 {
    // Seen from above: how often the border runs around `p`, counted where it passes `p` on the side of larger y. A
    // corner with the same x as `p` counts as one with a smaller x, for all triangles alike.
    let flat = |p: Vec3| Vec2::new(p.x, p.y);
    let mut around = 0;
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        if (a.x > p.x) != (b.x > p.x) {
            match (a.x > p.x, side_of_line(flat(a), flat(b), flat(p))) {
                (true, Ordering::Greater) => around += 1,
                (false, Ordering::Less) => around -= 1,
                _ => {}
            }
        }
    }
    match (around, side_of_plane(t[0], t[1], t[2], p)) {
        (1, Ordering::Less) => 1,
        (-1, Ordering::Greater) => -1,
        _ => 0,
    }
}
