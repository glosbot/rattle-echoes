// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact surface behind the facets.
//!
//! Facets cut corners: a round bar of 2 mm radius loses 0.1 % of its volume. But every facet knows its surface, and
//! the distance to it in a few places gives back all but a millionth of what is missing.

use super::check::corners;
use super::ground::Ground;
use super::net::Net;
use super::size::area_of;
use geom::Surface;
use num::{Error, Result, Vec3};

/// Facets lie up to 0.002 mm beside their surface. Farther away than this, it is not their surface.
pub(super) const FAR: f64 = 0.01;

/// Two surfaces that touch may lie this far apart there. The steps of this kernel leave no gap, but a file that was read
/// can have one of 0.04 mm between a surface and its fillet.
const GAP: f64 = 0.05;

/// In so many steps the border between two surfaces is searched for its widest gap.
const GAP_STEPS: u32 = 32;

/// Places in a triangle, as shares of its corners, and how much each counts. The middles of the sides are right for
/// everything that grows with the square of the distance. That is more than enough for a plane.
const THREE: [([f64; 3], f64); 3] =
    [([0.5, 0.5, 0.0], 1.0 / 3.0), ([0.0, 0.5, 0.5], 1.0 / 3.0), ([0.5, 0.0, 0.5], 1.0 / 3.0)];

/// These are right up to the fourth power (Dunavant 1985). The gap between a facet and its surface grows with the square
/// of the distance, and its share in the centre with the cube.
const SIX: [([f64; 3], f64); 6] = {
    let (a, b) = (0.445_948_490_915_965, 0.091_576_213_509_771);
    let (c, d) = (1.0 - 2.0 * a, 1.0 - 2.0 * b);
    let (one, two) = (0.223_381_589_678_011, 0.109_951_743_655_322);
    [([a, a, c], one), ([a, c, a], one), ([c, a, a], one), ([b, b, d], two), ([b, d, b], two), ([d, b, b], two)]
};

/// An amount, and where it is. Both add up over the parts of a whole.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Amount {
    pub size: f64,
    /// The size times the place, seen from a point near the body, so that no digits are lost far from the origin.
    pub moment: Vec3,
}

impl Default for Amount {
    fn default() -> Amount {
        Amount { size: 0.0, moment: Vec3::ZERO }
    }
}

impl Amount {
    pub fn put(&mut self, size: f64, at: Vec3) {
        self.size += size;
        self.moment = self.moment + at * size;
    }

    pub fn add(&mut self, other: &Amount) {
        self.size += other.size;
        self.moment = self.moment + other.moment;
    }
}

/// What the triangles of a face say about it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sheet {
    pub triangles: Vec<u32>,
    /// The exact area behind the triangles.
    pub area: Amount,
    /// The volume between the triangles and the surface, positive where the triangles lie outside of it. Each triangle
    /// says itself where its outside is: both sides of a shell thinner than 1e-6 mm can count to one face.
    pub above: Amount,
    /// Positive when the triangles face the same way as the normal of the surface.
    pub facing: f64,
}

/// One for each face. `base` is the point from which amounts are counted.
pub(crate) fn sheets(net: &Net, base: Vec3) -> Result<Vec<Sheet>> {
    let mut sheets = vec![Sheet::default(); net.first.len()];
    for (triangle, &face) in net.face_of.iter().enumerate() {
        sheets[face as usize].triangles.push(triangle as u32);
    }
    // On a spline surface the parameters of the mesh points lead to every place between them. Each point notes the
    // face for which it knows them.
    let splines = net.grounds.iter().any(|ground| matches!(ground.surface, Surface::Spline(_)));
    let mut known = vec![(u32::MAX, [0.0; 2]); if splines { net.mesh.points.len() } else { 0 }];
    for (face, sheet) in sheets.iter_mut().enumerate() {
        let ground = net.ground(face as u32);
        for i in 0..sheet.triangles.len() {
            let triangle = sheet.triangles[i] as usize;
            let corners = corners(net.mesh, triangle);
            let mut places = None;
            if matches!(ground.surface, Surface::Spline(_)) {
                places = Some([0, 1, 2].map(|k| {
                    let known = &mut known[net.mesh.triangles[triangle][k] as usize];
                    if known.0 != face as u32 {
                        let foot = ground.nearest(corners[k]);
                        *known = (face as u32, [foot.u, foot.v]);
                    }
                    known.1
                }));
            }
            let off = sheet.put(ground, corners, places, base);
            if off > FAR && off > FAR + gap(net, face as u32) {
                return Err(Error::broken(format!(
                    "triangle {triangle} is {off} mm away from the surface that it should lie on"
                )));
            }
        }
    }
    Ok(sheets)
}

/// The widest gap between a face and those that it touches in this body. Facets beside such an edge lie between the
/// two surfaces. Zero when a gap is wider than it may be.
fn gap(net: &Net, face: u32) -> f64 {
    let surface = |face: usize| net.mesh.surfaces[net.first[face] as usize];
    let own = surface(face as usize);
    let mut widest = 0.0f64;
    for border in net.shapes.borders.iter().filter(|border| border.surfaces.contains(&own)) {
        let other = border.surfaces[usize::from(border.surfaces[0] == own)];
        let Some(other) = (0..net.first.len()).find(|&face| surface(face) == other) else { continue };
        let curve = &border.curve;
        for i in 0..=GAP_STEPS {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(GAP_STEPS));
            let foot = |ground: &Ground| {
                let foot = ground.nearest(p);
                ground.surface.point(foot.u, foot.v)
            };
            widest = widest.max((foot(net.ground(face)) - foot(net.ground(other as u32))).length());
        }
    }
    if widest > GAP { 0.0 } else { widest }
}

impl Sheet {
    /// For a face that looks the other way than most of its triangles do: what they cover counts against its area.
    pub fn turn(&mut self) {
        let left = -self.facing.abs();
        let share = if self.area.size > 0.0 { left / self.area.size } else { 0.0 };
        self.area = Amount { size: left, moment: self.area.moment * share };
        self.facing = -self.facing;
    }

    /// Adds a triangle and tells how far it is from its surface. `places` are the parameters of its corners on a
    /// spline surface.
    fn put(&mut self, ground: &Ground, corners: [Vec3; 3], places: Option<[[f64; 2]; 3]>, base: Vec3) -> f64 {
        let [a, b, c] = corners;
        let Some(normal) = (b - a).cross(c - a).unit() else { return 0.0 };
        let Surface::Cone { frame, .. } = ground.surface else {
            return self.part(ground, corners, normal, places, base);
        };
        let width = |p: Vec3| {
            let local = frame.local(p);
            local.x.hypot(local.y)
        };
        let mut parts = Vec::new();
        even_parts(corners, &width, 6, &mut parts);
        parts.into_iter().map(|part| self.part(ground, part, normal, None, base)).fold(0.0, f64::max)
    }

    fn part(
        &mut self,
        ground: &Ground,
        corners: [Vec3; 3],
        normal: Vec3,
        places: Option<[[f64; 2]; 3]>,
        base: Vec3,
    ) -> f64 {
        let [a, b, c] = corners;
        let area = area_of(corners);
        let long = (b - a).length().max((c - b).length()).max((a - c).length());
        let mut off: f64 = 0.0;
        let mut look = |(shares, weight): ([f64; 3], f64)| {
            let place = a * shares[0] + b * shares[1] + c * shares[2];
            let guess = places.map(|p| [0, 1].map(|i| (0..3).map(|k| p[k][i] * shares[k]).sum()));
            let under = Under::new(ground, place, guess, long);
            off = off.max(under.distance.abs());
            let up = under.up.unwrap_or(normal);
            (place, area * weight, normal.dot(up), up, under)
        };
        if matches!(ground.surface, Surface::Plane { .. }) {
            for (place, part, lean, ..) in THREE.map(&mut look) {
                self.facing += part * lean;
                self.area.put(part, place - base);
            }
            return off;
        }
        for (place, part, lean, up, under) in SIX.map(&mut look) {
            self.facing += part * lean;
            let shadow = part * lean.abs();
            let surface = place - up * under.distance - base;
            self.area.put(shadow * under.stretch, surface);
            // On the way from the surface to the facet the shadow grows evenly to its size there.
            let outside = lean.signum();
            self.above.put(
                outside * shadow * (under.stretch + 1.0) / 2.0 * under.distance,
                surface + up * (under.distance / 2.0),
            );
        }
        off
    }
}

/// Cuts a facet of a cone into parts that are hardly wider at one end than at the other. Towards the tip the surface
/// bends more and more, so a facet that is much narrower there cannot be measured in three places. What is left at the
/// tip itself after a few cuts is too small to matter.
fn even_parts(facet: [Vec3; 3], width: &impl Fn(Vec3) -> f64, cuts: usize, parts: &mut Vec<[Vec3; 3]>) {
    let widths = facet.map(width);
    let (narrow, wide) = (widths[0].min(widths[1]).min(widths[2]), widths[0].max(widths[1]).max(widths[2]));
    if cuts == 0 || wide <= 1.3 * narrow {
        parts.push(facet);
        return;
    }
    let [a, b, c] = facet;
    let [ab, bc, ca] = [(a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5];
    for part in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
        even_parts(part, width, cuts - 1, parts);
    }
}

/// The surface under a place on a facet.
struct Under {
    /// Its normal.
    up: Option<Vec3>,
    /// From the surface to the place, positive along the normal.
    distance: f64,
    /// How much larger a small piece of the surface is than its shadow at this distance.
    stretch: f64,
}

impl Under {
    fn new(ground: &Ground, place: Vec3, guess: Option<[f64; 2]>, long: f64) -> Under {
        if let Surface::Spline(_) = ground.surface
            && let Some(under) = Under::spline(ground, place, guess, long)
        {
            return under;
        }
        let foot = ground.nearest(place);
        let distance = foot.distance;
        let round = |radius: f64| radius / (radius + distance);
        let stretch = match ground.surface {
            Surface::Plane { .. } | Surface::Spline(_) => 1.0,
            Surface::Cylinder { radius, .. } => round(*radius),
            Surface::Cone { radius, half_angle, .. } => {
                let out = (radius + foot.v * half_angle.tan()).abs() / half_angle.cos();
                if out > 2.0 * distance.abs() { round(out) } else { 1.0 }
            }
            Surface::Sphere { radius, .. } => round(*radius) * round(*radius),
            Surface::Torus { major, minor, .. } => {
                let out = major + minor * foot.v.cos();
                let above = out + distance * foot.v.cos();
                round(*minor) * if above == 0.0 { 1.0 } else { (out / above).abs() }
            }
        };
        Under { up: ground.normal(&foot), distance, stretch }
    }

    /// The same on a spline surface, `guess` being parameters near that place. `None` where it has no normal.
    fn spline(ground: &Ground, place: Vec3, guess: Option<[f64; 2]>, long: f64) -> Option<Under> {
        let look = |u: f64, v: f64| {
            let d = ground.surface.derivatives(u, v);
            let across = d.u.cross(d.v);
            let up = across.unit()?;
            let off = place - d.point;
            let distance = off.dot(up);
            let (uu, uv, vv, square) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v), across.dot(across));
            let bend = up.dot(d.uu) * vv - 2.0 * up.dot(d.uv) * uv + up.dot(d.vv) * uu;
            // The step along the surface that leads under the place.
            let beside = off - up * distance;
            let (along_u, along_v) = (beside.dot(d.u), beside.dot(d.v));
            let step = [(along_u * vv - along_v * uv) / square, (along_v * uu - along_u * uv) / square];
            Some((
                Under { up: Some(up), distance, stretch: 1.0 / (1.0 - distance * bend / square) },
                beside.length(),
                step,
            ))
        };
        if let Some([mut u, mut v]) = guess {
            for _ in 0..4 {
                let Some((under, beside, step)) = look(u, v) else { break };
                // Beside a seam the middle of the parameters is somewhere else, sometimes straight across the body.
                if under.distance.abs() > FAR || beside > 0.2 * long {
                    break;
                }
                if beside <= 1e-4 * long {
                    return Some(under);
                }
                (u, v) = (u + step[0], v + step[1]);
            }
        }
        let foot = ground.nearest(place);
        look(foot.u, foot.v).map(|(under, ..)| under)
    }
}
