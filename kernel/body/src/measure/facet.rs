// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The exact surface behind the facets.
//!
//! Facets cut corners: a round bar of 2 mm radius loses 0.1 % of its volume. But every facet knows its surface, and
//! the distance to it in a few places gives back all but a millionth of what is missing.

use super::axes::Symmetric;
use super::check::corners;
use super::ground::{Ground, Shared};
use super::net::Net;
use super::size::area_of;
use crate::faces::tips;
use crate::many;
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

/// A step along a spline surface is not taken any more when it is this short, as the square of its share of the longest
/// side of a triangle, and when the normal turns by no more than the root of this on the way: what it changes is known
/// from the bend of the surface. The length alone says nothing on a long thin triangle, as on a straight wire.
const CLOSE: f64 = 1e-6;

/// These are right up to the fourth power (Dunavant 1985). The gap between a facet and its surface grows with the square
/// of the distance, and its share in the centre with the cube.
const SIX: [([f64; 3], f64); 6] = {
    let (a, b) = (0.445_948_490_915_965, 0.091_576_213_509_771);
    let (c, d) = (1.0 - 2.0 * a, 1.0 - 2.0 * b);
    let (one, two) = (0.223_381_589_678_011, 0.109_951_743_655_322);
    [([a, a, c], one), ([a, c, a], one), ([c, a, a], one), ([b, b, d], two), ([b, d, b], two), ([d, b, b], two)]
};

/// Six places are enough while the normals under them differ by less than an angle with this cosine, 26 degrees.
const TURNED: f64 = 0.9;

/// A facet is halved at most so often to be measured.
const HALVINGS: u32 = 6;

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
    /// The second moments of `above`: the volume times the products of its place with itself.
    pub spread: Symmetric,
    /// Positive when the triangles face the same way as the normal of the surface.
    pub facing: f64,
}

/// So many places or triangles one thread looks at before it asks for more. The sums of these portions are added in their
/// order, so that they do not depend on the number of threads.
const PORTION: usize = 4096;

/// What some triangles of a face say about it, and which of them lies farthest from its surface when that is too far.
type Part = (u32, Sheet, Option<(usize, f64)>);

/// One for each face. `base` is the point from which amounts are counted.
pub(crate) fn sheets(net: &Net, base: Vec3) -> Result<Vec<Sheet>> {
    let mut sheets = vec![Sheet::default(); net.first.len()];
    for (triangle, &face) in net.face_of.iter().enumerate() {
        sheets[face as usize].triangles.push(triangle as u32);
    }
    let grounds: Vec<Shared> = net.grounds.iter().map(Ground::shared).collect();
    let faces: Vec<bool> = net.grounds.iter().map(|ground| is_spline_surface(ground.surface)).collect();
    let is_spline = |face: u32| faces[face as usize];
    // A lemon and an apple bend beside their tips as a cone does
    let ends_of = |ground: &Ground| -> Vec<Vec3> {
        let ends = is_spline_surface(ground.surface).then(|| tips(ground.surface));
        ends.into_iter().flatten().map(|tip| tip.point).collect()
    };
    let ends: Vec<Vec<Vec3>> = net.grounds.iter().map(ends_of).collect();
    // All triangles, face by face
    let all: Vec<(u32, u32)> = (0..).zip(&sheets).flat_map(|(f, s)| s.triangles.iter().map(move |&t| (f, t))).collect();
    // On a spline surface the parameters of the mesh points lead to every place between them. Each point notes the
    // face for which it was asked for last, and where its answer stands.
    let splines = faces.contains(&true);
    let mut asked = vec![(u32::MAX, 0); if splines { net.mesh.points.len() } else { 0 }];
    let mut questions: Vec<(u32, u32)> = Vec::new();
    let mut answer_of: Vec<[u32; 3]> = Vec::with_capacity(if splines { all.len() } else { 0 });
    if splines {
        for &(face, triangle) in &all {
            answer_of.push(if is_spline(face) {
                net.mesh.triangles[triangle as usize].map(|point| {
                    let known = &mut asked[point as usize];
                    if known.0 != face {
                        *known = (face, questions.len() as u32);
                        questions.push((face, point));
                    }
                    known.1
                })
            } else {
                [0; 3]
            });
        }
    }
    // Threads can share the mesh, but not the grounds with their last answers
    let mesh = net.mesh;
    let answers: Vec<[f64; 2]> = many::pieces(questions.len(), PORTION, |range| {
        let mut own = Vec::with_capacity(range.len());
        for part in questions[range].chunk_by(|a, b| a.0 == b.0) {
            let ground = grounds[part[0].0 as usize].ground();
            own.extend(part.iter().map(|&(_, point)| {
                let foot = ground.nearest(mesh.points[point as usize]);
                [foot.u, foot.v]
            }));
        }
        own
    })
    .concat();
    let parts = many::pieces(all.len(), PORTION, |range| {
        let mut parts: Vec<Part> = Vec::new();
        let mut at = range.start;
        for part in all[range].chunk_by(|a, b| a.0 == b.0) {
            let face = part[0].0;
            let ground = grounds[face as usize].ground();
            let (mut sheet, mut astray) = (Sheet::default(), None);
            for &(_, triangle) in part {
                let triangle = triangle as usize;
                let places = answer_of.get(at).filter(|_| is_spline_surface(ground.surface));
                let places = places.map(|own| own.map(|i| answers[i as usize]));
                let off = sheet.put(&ground, corners(mesh, triangle), places, &ends[face as usize], base);
                if off > FAR && astray.is_none_or(|(_, most)| off > most) {
                    astray = Some((triangle, off));
                }
                at += 1;
            }
            parts.push((face, sheet, astray));
        }
        parts
    });
    for (face, part, astray) in parts.into_iter().flatten() {
        if let Some((triangle, off)) = astray
            && off > FAR + gap(net, face)
        {
            return Err(Error::broken(format!(
                "triangle {triangle} is {off} mm away from the surface that it should lie on"
            )));
        }
        sheets[face as usize].join(&part);
    }
    Ok(sheets)
}

fn is_spline_surface(surface: &Surface) -> bool {
    matches!(surface, Surface::Spline(_))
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
    /// Adds what other triangles of the same face say about it. All sums are named here, so that none can be left out.
    fn join(&mut self, other: &Sheet) {
        let Sheet { triangles: _, area, above, spread, facing } = other;
        self.area.add(area);
        self.above.add(above);
        self.spread.join(spread);
        self.facing += facing;
    }

    /// For a face that looks the other way than most of its triangles do: what they cover counts against its area.
    pub fn turn(&mut self) {
        let left = -self.facing.abs();
        let share = if self.area.size > 0.0 { left / self.area.size } else { 0.0 };
        self.area = Amount { size: left, moment: self.area.moment * share };
        self.facing = -self.facing;
    }

    /// Adds a triangle and tells how far it is from its surface. `places` are the parameters of its corners on a
    /// spline surface, and `tips` the points in which that one shrinks to nothing.
    fn put(
        &mut self,
        ground: &Ground,
        corners: [Vec3; 3],
        places: Option<[[f64; 2]; 3]>,
        tips: &[Vec3],
        base: Vec3,
    ) -> f64 {
        let [a, b, c] = corners;
        let Some(normal) = (b - a).cross(c - a).unit() else { return 0.0 };
        let mut parts = Vec::new();
        if let Surface::Cone { frame, .. } = ground.surface {
            let width = |p: Vec3| {
                let local = frame.local(p);
                local.x.hypot(local.y)
            };
            even_parts(corners, &width, 6, &mut parts);
        } else if !tips.is_empty() {
            // Beside a tip the surface is as wide as it is far from there
            let width = |p: Vec3| tips.iter().map(|tip| (p - *tip).length()).fold(f64::INFINITY, f64::min);
            even_parts(corners, &width, 6, &mut parts);
        }
        if parts.len() < 2 {
            return self.part(ground, corners, normal, places, base, HALVINGS);
        }
        parts.into_iter().map(|part| self.part(ground, part, normal, None, base, 0)).fold(0.0, f64::max)
    }

    /// A triangle, or the parts of one on a free surface that turns far under it: on a twisted bar a facet can reach over
    /// the whole width and still lie within 0.002 mm.
    fn part(
        &mut self,
        ground: &Ground,
        corners: [Vec3; 3],
        normal: Vec3,
        places: Option<[[f64; 2]; 3]>,
        base: Vec3,
        halvings: u32,
    ) -> f64 {
        let [a, b, c] = corners;
        let area = area_of(corners);
        let square = |way: Vec3| way.dot(way);
        let long = square(b - a).max(square(c - b)).max(square(a - c)).sqrt();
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
        let looks = SIX.map(&mut look);
        if halvings > 0
            && let Some(places) = places
            && looks.iter().any(|one| looks.iter().any(|other| one.3.dot(other.3) < TURNED))
        {
            let sides = [0, 1, 2].map(|i| (corners[(i + 1) % 3] - corners[i]).length());
            let i = (0..3).fold(0, |best, i| if sides[i] > sides[best] { i } else { best });
            let turn = [i, (i + 1) % 3, (i + 2) % 3];
            let ([a, b, c], [p, q, r]) = (turn.map(|i| corners[i]), turn.map(|i| places[i]));
            let (middle, between) = ((a + b) * 0.5, [0, 1].map(|k| 0.5 * (p[k] + q[k])));
            let one = self.part(ground, [a, middle, c], normal, Some([p, between, r]), base, halvings - 1);
            let other = self.part(ground, [middle, b, c], normal, Some([between, q, r]), base, halvings - 1);
            return one.max(other);
        }
        for (place, part, lean, up, under) in looks {
            self.facing += part * lean;
            let shadow = part * lean.abs();
            let surface = place - up * under.distance - base;
            self.area.put(shadow * under.stretch, surface);
            // On the way from the surface to the facet the shadow grows evenly to its size there.
            let outside = lean.signum();
            let size = outside * shadow * (under.stretch + 1.0) / 2.0 * under.distance;
            let middle = surface + up * (under.distance / 2.0);
            self.above.put(size, middle);
            self.spread.add(middle, size);
        }
        off
    }
}

/// Cuts a facet of a cone, or of another surface with a tip, into parts that are hardly wider at one end than at the other.
/// Towards the tip the surface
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
        // On a ball and on a cylinder both follow from the way out, without the parameters of the place
        let way = match ground.surface {
            Surface::Sphere { frame, radius } => Some((place - frame.origin, *radius, true)),
            Surface::Cylinder { frame, radius } => {
                let out = place - frame.origin;
                Some((out - frame.z * out.dot(frame.z), *radius, false))
            }
            _ => None,
        };
        if let Some((out, radius, is_ball)) = way {
            let far = out.dot(out).sqrt();
            // On the axis itself there is no way out
            if far > radius / 2.0 {
                let share = radius / far;
                let stretch = if is_ball { share * share } else { share };
                return Under { up: Some(out * (1.0 / far)), distance: far - radius, stretch };
            }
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
            let d = ground.derivatives(u, v);
            let across = d.u.cross(d.v);
            let up = across.unit()?;
            let off = place - d.point;
            let distance = off.dot(up);
            let (uu, uv, vv, square) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v), across.dot(across));
            let second = [up.dot(d.uu), up.dot(d.uv), up.dot(d.vv)];
            let bend = second[0] * vv - 2.0 * second[1] * uv + second[2] * uu;
            // The step along the surface that leads under the place.
            let beside = off - up * distance;
            let (along_u, along_v) = (beside.dot(d.u), beside.dot(d.v));
            let step = [(along_u * vv - along_v * uv) / square, (along_v * uu - along_u * uv) / square];
            // On this short way the normal turns against the bend of the surface. Without it the answer would jump where
            // one step more is taken, and two compilers would not take it in the same places
            let fall = [second[0] * step[0] + second[1] * step[1], second[1] * step[0] + second[2] * step[1]];
            let (back_u, back_v) = ((fall[0] * vv - fall[1] * uv) / square, (fall[1] * uu - fall[0] * uv) / square);
            let turn = d.u * back_u + d.v * back_v;
            let there = (up - turn).unit()?;
            // And the surface leaves its tangent plane by this much
            let rise = (fall[0] * step[0] + fall[1] * step[1]) / 2.0;
            // The foot of a place beyond the border is far from under it: there the surface does not go on
            let is_close = beside.dot(beside) <= CLOSE * long * long && turn.dot(turn) <= CLOSE;
            let (there, distance) = if is_close { (there, distance - rise) } else { (up, distance) };
            Some((
                Under { up: Some(there), distance, stretch: 1.0 / (1.0 - distance * bend / square) },
                beside.dot(beside),
                is_close,
                step,
            ))
        };
        if let Some([mut u, mut v]) = guess {
            for _ in 0..4 {
                let Some((under, beside, is_close, step)) = look(u, v) else { break };
                // Beside a seam the middle of the parameters is somewhere else, sometimes straight across the body.
                if under.distance.abs() > FAR || beside > 0.04 * long * long {
                    break;
                }
                if is_close {
                    return Some(under);
                }
                (u, v) = (u + step[0], v + step[1]);
            }
        }
        let foot = ground.nearest(place);
        look(foot.u, foot.v).map(|(under, ..)| under)
    }
}
