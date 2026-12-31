// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a ball rests that touches several faces at once.

use super::super::missing;
use body::{Shapes, Topology};
use geom::Surface;
use num::{Error, Result, Vec3};

/// The surfaces of some faces, seen from the air.
pub(super) struct Skins<'a> {
    surfaces: Vec<(&'a Surface, bool)>,
}

impl<'a> Skins<'a> {
    pub fn new(shapes: &'a Shapes, topology: &Topology, faces: &[u32]) -> Skins<'a> {
        let known = |face: &u32| {
            let face = &topology.faces[*face as usize];
            (&shapes.surfaces[face.surface as usize], face.reversed)
        };
        Skins { surfaces: faces.iter().map(known).collect() }
    }

    pub fn count(&self) -> usize {
        self.surfaces.len()
    }

    pub fn is_flat(&self, k: usize) -> bool {
        matches!(self.surfaces[k].0, Surface::Plane { .. })
    }

    /// How far a place lies out of the material, seen from one face alone.
    pub fn off(&self, k: usize, p: Vec3) -> f64 {
        let (surface, reversed) = self.surfaces[k];
        let off = surface.nearest(p).distance;
        if reversed { -off } else { off }
    }

    /// The nearest place on one of the surfaces.
    pub fn foot(&self, k: usize, p: Vec3) -> Vec3 {
        let surface = self.surfaces[k].0;
        let foot = surface.nearest(p);
        surface.point(foot.u, foot.v)
    }

    /// How far out a place lies, and the way out there.
    fn look(&self, k: usize, p: Vec3) -> Result<(f64, Vec3)> {
        let (surface, reversed) = self.surfaces[k];
        let foot = surface.nearest(p);
        let normal = surface.normal(foot.u, foot.v).ok_or_else(|| Error::broken("a face has no direction"))?;
        Ok(if reversed { (-foot.distance, -normal) } else { (foot.distance, normal) })
    }

    /// Does one of them bend around a ball on this side? Then its facets lie between it and the ball.
    pub fn any_around_ball(&self, outer: bool) -> bool {
        self.surfaces.iter().any(|(surface, reversed)| !matches!(surface, Surface::Plane { .. }) && *reversed != outer)
    }
}

/// The centre of the ball that stands this far out of every face (below 0 inside of the material), and the directions
/// from there to where it touches them.
pub(super) fn centre(skins: &Skins, corner: Vec3, off: f64) -> Result<(Vec3, Vec<Vec3>)> {
    // The ball grows out of the corner in steps, so that it stays there.
    const STEPS: u32 = 16;
    const TRIES: u32 = 20;
    const NEAR: f64 = 1e-10;
    let count = skins.count();
    let looks = |p: Vec3| (0..count).map(|k| skins.look(k, p)).collect::<Result<Vec<(f64, Vec3)>>>();
    let refused = || {
        let radius = off.abs();
        if count > 3 {
            missing(&format!(
                "a corner of {count} roundings, all faces of which no ball with a radius of {radius} mm touches"
            ))
        } else {
            Error::refused(format!("no ball with a radius of {radius} mm rests in a corner of three edges"))
        }
    };
    let mut centre = corner;
    for step in 1..=STEPS {
        let wanted = off * f64::from(step) / f64::from(STEPS);
        let mut near = false;
        for _ in 0..TRIES {
            let seen = looks(centre)?;
            near = seen.iter().all(|(own, _)| (own - wanted).abs() < NEAR);
            if near {
                break;
            }
            // The least squares; with three faces that is where three planes cross.
            let (mut rows, mut right) = ([Vec3::ZERO; 3], Vec3::ZERO);
            for (own, normal) in seen {
                rows[0] = rows[0] + normal * normal.x;
                rows[1] = rows[1] + normal * normal.y;
                rows[2] = rows[2] + normal * normal.z;
                right = right + normal * (wanted - own);
            }
            let [a, b, c] = rows;
            let whole = a.dot(b.cross(c));
            if whole.abs() < 1e-9 {
                return Err(missing("a corner of roundings that is almost flat or almost an edge"));
            }
            // The rows are also the columns.
            let part = |x: Vec3, y: Vec3, z: Vec3| x.dot(y.cross(z)) / whole;
            centre = centre + Vec3::new(part(right, b, c), part(a, right, c), part(a, b, right));
        }
        if !near {
            return Err(refused());
        }
    }
    let ways = looks(centre)?.into_iter().map(|(_, normal)| if off < 0.0 { normal } else { -normal }).collect();
    Ok((centre, ways))
}
