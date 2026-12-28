// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A cut leaves corners on the facets of a round surface, up to some thousandths of a millimetre beside it. This puts
//! them where the surfaces really meet.

use body::{Body, Shapes};
use geom::DISTANCE;
use num::Vec3;

/// Points that lie nearer to all their surfaces than this stay where they are.
const FINE: f64 = 1e-7;

/// Moves every point of a body onto the surfaces of the triangles around it. One that would have to go further than a
/// facet may lie beside its surface stays.
pub(crate) fn settle(shapes: &Shapes, body: &mut Body) {
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); body.mesh.points.len()];
    for (triangle, number) in body.mesh.triangles.iter().zip(&body.mesh.surfaces) {
        for i in triangle {
            let own = &mut around[*i as usize];
            if !own.contains(number) {
                own.push(*number);
            }
        }
    }
    for (point, numbers) in body.mesh.points.iter_mut().zip(&around) {
        // The normal and how far the point lies along it
        let look = |p: Vec3| -> Option<Vec<(Vec3, f64)>> {
            let looks = numbers.iter().map(|number| {
                let surface = &shapes.surfaces[*number as usize];
                let foot = surface.nearest(p);
                let normal = surface.normal(foot.u, foot.v)?;
                Some((normal, foot.distance))
            });
            looks.collect()
        };
        let far = |looks: &[(Vec3, f64)]| looks.iter().map(|(_, off)| off.abs()).fold(0.0, f64::max);
        let Some(mut looks) = look(*point) else { continue };
        let before = far(&looks);
        if before < FINE {
            continue;
        }
        let mut p = *point;
        for _ in 0..20 {
            p = p - step(&looks);
            match look(p) {
                Some(next) => looks = next,
                None => break,
            }
            if far(&looks) < 1e-12 {
                break;
            }
        }
        if far(&looks) < FINE.min(before) && (p - *point).length() < DISTANCE {
            *point = p;
        }
    }
}

/// The shortest way off that meets as many of these planes as can be met at once: three, two or one.
fn step(looks: &[(Vec3, f64)]) -> Vec3 {
    let mut best = (0.0, Vec3::ZERO);
    let count = looks.len();
    for i in 0..count {
        for j in i + 1..count {
            for k in j + 1..count {
                let [(a, x), (b, y), (c, z)] = [looks[i], looks[j], looks[k]];
                let room = a.dot(b.cross(c));
                if room.abs() > best.0 {
                    best = (room.abs(), (b.cross(c) * x + c.cross(a) * y + a.cross(b) * z) / room);
                }
            }
        }
    }
    if best.0 > 1e-3 {
        return best.1;
    }
    best = (0.0, Vec3::ZERO);
    for i in 0..count {
        for j in i + 1..count {
            let [(a, x), (b, y)] = [looks[i], looks[j]];
            let along = a.cross(b);
            let room = along.dot(along);
            if room > best.0 {
                best = (room, (b.cross(along) * x + along.cross(a) * y) / room);
            }
        }
    }
    if best.0 > 1e-6 {
        return best.1;
    }
    looks.iter().fold(Vec3::ZERO, |sum, (normal, off)| sum + *normal * (off / count as f64))
}
