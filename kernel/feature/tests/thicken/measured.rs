// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a thick sheet has to be, worked out from the sheet alone.

use body::{Body, Shapes, astray, measure, topology};
use feature::{offset, thicken};
use geom::{Derivatives, SplineSurface};
use num::{Result, Vec3};
use std::time::{Duration, Instant};

/// Places and weights of the rule of Gauss with eight points, from -1 to 1.
const GAUSS: [(f64, f64); 8] = [
    (-0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
    (-0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (-0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (-0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
];

/// The sum under a function between two places.
pub fn sum(from: f64, to: f64, value: &mut dyn FnMut(f64) -> f64) -> f64 {
    let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
    GAUSS.iter().map(|(place, weight)| weight * value(middle + half * place)).sum::<f64>() * half
}

/// The steps between the knots of a spline, each in `parts`.
fn steps(knots: &[f64], (first, last): (f64, f64), parts: usize) -> Vec<(f64, f64)> {
    let mut stops: Vec<f64> = knots.iter().copied().filter(|knot| *knot >= first && *knot <= last).collect();
    stops.dedup();
    let part = |step: &[f64], k: usize| step[0] + (step[1] - step[0]) * k as f64 / parts as f64;
    stops
        .windows(2)
        .flat_map(|step| (0..parts).map(|k| (part(step, k), part(step, k + 1))).collect::<Vec<_>>())
        .collect()
}

/// The size of the piece of surface at a place, and its mean and its Gaussian curvature. The mean one is above 0 where
/// the surface bends towards its normal.
pub fn curvatures(d: &Derivatives) -> [f64; 3] {
    let across = d.u.cross(d.v);
    let size = across.length();
    let normal = across / size;
    let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
    let (l, m, n) = (d.uu.dot(normal), d.uv.dot(normal), d.vv.dot(normal));
    let square = e * g - f * f;
    [size, (e * n - 2.0 * f * m + g * l) / (2.0 * square), (l * n - m * m) / square]
}

/// The volume between two copies of a whole spline surface, `low` and `high` beside it, after Steiner: the layer at the
/// distance s has the area of the surface times 1 - 2 H s + K s².
pub fn steiner(net: &SplineSurface, [low, high]: [f64; 2]) -> f64 {
    let mut whole = [0.0; 3];
    for (u, to_u) in steps(&net.knots_u, net.domain_u(), 3) {
        for (v, to_v) in steps(&net.knots_v, net.domain_v(), 3) {
            for (k, whole) in whole.iter_mut().enumerate() {
                *whole += sum(u, to_u, &mut |u| {
                    sum(v, to_v, &mut |v| {
                        let [size, mean, product] = curvatures(&net.derivatives(u, v));
                        size * [1.0, mean, product][k]
                    })
                });
            }
        }
    }
    let up_to = |s: f64| whole[0] * s - whole[1] * s * s + whole[2] * s * s * s / 3.0;
    up_to(high) - up_to(low)
}

/// How far the wall reaches below the sheet and above it.
pub fn sides(thickness: f64, symmetric: bool) -> [f64; 2] {
    if symmetric { [-thickness.abs(), thickness.abs()] } else { [thickness.min(0.0), thickness.max(0.0)] }
}

/// A thick sheet that has passed every check: closed, sound, with a volume.
#[derive(Debug)]
pub struct Thick {
    pub body: Body,
    pub volume: f64,
    pub took: Duration,
}

/// Makes a sheet thick, and looks at the solid with all that the kernel has.
pub fn thick(shapes: &Shapes, sheet: &Body, thickness: f64, symmetric: bool) -> Result<Thick> {
    let mut shapes = shapes.clone();
    let start = Instant::now();
    let made = thicken(&mut shapes, sheet, thickness, symmetric);
    let took = start.elapsed();
    if let Err(error) = &made {
        println!("  refused after {took:.2?}: {}", error.text);
    }
    let body = made?;
    assert!(body.solid);
    assert_eq!(body.mesh.check(), Ok(()));
    assert!(astray(&shapes, &body)?.is_empty(), "a curve takes another way than the triangles");
    let volume = measure(&shapes, &body)?.volume;
    println!("  {} triangles after {took:.2?}, {volume} mm³", body.mesh.triangles.len());
    Ok(Thick { body, volume, took })
}

/// How far the corners of the triangles of a solid lie outside of the layer between `low` and `high` beside a surface,
/// and how many of them lie on neither of its skins.
pub fn beside(thick: &Thick, net: &SplineSurface, [low, high]: [f64; 2]) -> (f64, usize) {
    let finder = net.finder();
    let mut far = 0f64;
    let mut inside = 0;
    for p in &thick.body.mesh.points {
        let away = finder.nearest(*p).distance;
        far = far.max(low - away).max(away - high);
        inside += usize::from(away - low > 1e-5 && high - away > 1e-5);
    }
    (far, inside)
}

/// Compares two numbers, relative to the second one.
pub fn near(got: f64, wanted: f64, limit: f64) {
    let off = (got / wanted - 1.0).abs();
    println!("  wanted {wanted}, off by {off:.1e}");
    assert!(off < limit, "{got} instead of {wanted}");
}

/// The volume between two copies of a surface body, from their areas: the area of the copy at the distance s is a
/// polynomial in s of the second degree when the border goes along the normals, so three areas give it (Simpson).
pub fn from_areas(shapes: &Shapes, sheet: &Body, [low, high]: [f64; 2]) -> f64 {
    let mut shapes = shapes.clone();
    let parts = topology(&shapes, sheet).expect("faces");
    let all: Vec<u32> = (0..parts.faces.len() as u32).collect();
    let mut area = |s: f64| {
        let copy = offset(&mut shapes, sheet, &parts, &all, s).expect("a copy");
        measure(&shapes, &copy).expect("an area").area
    };
    (high - low) / 6.0 * (area(low) + 4.0 * area((low + high) / 2.0) + area(high))
}

/// A sheet of flat faces with straight borders.
pub struct Folded {
    pub corners: Vec<Vec3>,
    /// The numbers of the corners of each face, counter-clockwise as seen from its front.
    pub faces: Vec<Vec<usize>>,
}

impl Folded {
    pub fn new(shapes: &Shapes, sheet: &Body) -> Self {
        let parts = topology(shapes, sheet).expect("faces");
        let start = |(edge, back): &(u32, bool)| {
            let ends = parts.edges[*edge as usize].corners.expect("a straight edge");
            ends[usize::from(*back)] as usize
        };
        let faces = parts.faces.iter().map(|face| face.loops[0].edges.iter().map(start).collect()).collect();
        Self { corners: parts.corners.clone(), faces }
    }

    fn normal(&self, face: usize) -> Vec3 {
        let own: Vec<Vec3> = self.faces[face].iter().map(|corner| self.corners[*corner]).collect();
        let next = own.iter().cycle().skip(1);
        let sum = own.iter().zip(next).fold(Vec3::ZERO, |sum, (a, b)| sum + (*a - own[0]).cross(*b - own[0]));
        sum.unit().expect("a normal")
    }

    /// Does an edge of a face belong to no other one?
    fn is_free(&self, from: usize, to: usize) -> bool {
        !self.faces.iter().any(|face| (0..face.len()).any(|i| face[i] == to && face[(i + 1) % face.len()] == from))
    }

    /// Where the corners go when each face goes along its normal by a distance. In the inside, and where three faces
    /// meet at the border, to the common place of the moved planes. Where a fold ends at the border, to the middle
    /// between the places in which the two borders, each moved with its face, meet the moved fold.
    pub fn moved(&self, distance: f64) -> Vec<Vec3> {
        let go = |corner: usize| {
            let place = self.corners[corner];
            let around: Vec<usize> = (0..self.faces.len()).filter(|face| self.faces[*face].contains(&corner)).collect();
            let normals: Vec<Vec3> = around.iter().map(|face| self.normal(*face)).collect();
            match normals[..] {
                [one] => place + one * distance,
                [one, two] => {
                    let fold = one.cross(two);
                    let base = place + (one + two) * (distance / (1.0 + one.dot(two)));
                    let mut sum = Vec3::ZERO;
                    for (face, normal) in around.iter().zip(&normals) {
                        let own = &self.faces[*face];
                        let i = own.iter().position(|other| *other == corner).expect("a corner of the face");
                        let (next, last) = (own[(i + 1) % own.len()], own[(i + own.len() - 1) % own.len()]);
                        let other = if self.is_free(corner, next) { next } else { last };
                        // The border lies in the plane through it and the normal of its face
                        let across = (self.corners[other] - place).cross(*normal);
                        sum = sum + base + fold * ((place - base).dot(across) / fold.dot(across));
                    }
                    sum / 2.0
                }
                [a, b, c, ..] => {
                    // Cramer
                    let [p, q, r] = [a, b, c].map(|normal| normal.dot(place) + distance);
                    let away = (b.cross(c) * p + c.cross(a) * q + a.cross(b) * r) / a.dot(b.cross(c));
                    for normal in &normals {
                        assert!((normal.dot(away - place) - distance).abs() < 1e-6, "planes without a common place");
                    }
                    away
                }
                [] => unreachable!("a corner of no face"),
            }
        };
        (0..self.corners.len()).map(go).collect()
    }

    /// The volume between two copies, with rims of straight lines, after the theorem of Gauss. The flow of a place
    /// vector through a surface u v a + ... is the mean of those through both pairs of triangles.
    pub fn between(&self, [low, high]: [f64; 2]) -> f64 {
        let [low, high] = [low, high].map(|distance| self.moved(distance));
        let cone = |a: Vec3, b: Vec3, c: Vec3| a.dot(b.cross(c)) / 6.0;
        let mut sum = 0.0;
        for face in &self.faces {
            for i in 1..face.len() - 1 {
                let [a, b, c] = [face[0], face[i], face[i + 1]];
                sum += cone(high[a], high[b], high[c]) - cone(low[a], low[b], low[c]);
            }
            for (i, from) in face.iter().enumerate() {
                let to = face[(i + 1) % face.len()];
                if self.is_free(*from, to) {
                    let [a, b, c, d] = [low[*from], low[to], high[to], high[*from]];
                    sum += (cone(a, b, c) + cone(a, c, d) + cone(a, b, d) + cone(b, c, d)) / 2.0;
                }
            }
        }
        sum
    }
}
