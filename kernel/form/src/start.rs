// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Cages to begin with: block, sheet, cylinder, balls and ring.
//!
//! All closed ones have faces that look outwards. Round shapes are asked how the cage meets the true shape, see `Meets`.

use crate::cage::{Cage, edge};
use geom::Frame;
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// The most faces or points along one direction of a cage that is made here.
pub(crate) const MOST: usize = 1000;
/// The most faces of a block that is made here.
const MOST_FACES: usize = 1_000_000;
/// The most faces of a cage whose surface is asked to go through its places: more take longer than some seconds.
const MOST_THROUGH: usize = 6000;

/// How the cage of a round shape meets the true shape.
///
/// The numbers are the largest distance of the smooth surface from the true shape with `n` faces around a circle, as
/// measured in the tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meets {
    /// The points of the cage lie on the true shape, and the smooth surface lies inside it. A circle of `n` points is off
    /// by about 1 - (2 + cos(2π/n)) / 3 of its radius: 10 % at n = 8, 2.5 % at n = 16, 0.64 % at n = 32 (falls with the
    /// square of n). A ball is off by about twice as much (both directions of its surface shrink).
    Cage,
    /// The smooth surface goes through the places where those points would be (`Cage::through`), so the points of the
    /// cage lie outside. A cylinder is then off by 0.12 % of its radius at n = 8, 0.0064 % at 16 and 0.0004 % at 32 (falls
    /// with the fourth power); a ring by 0.65 %, 0.038 % and 0.0023 % of the radius of its tube (tube = around). Balls are
    /// less good, see `ball` and `quad_ball`.
    Surface,
}

/// The ends of a cylinder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// A tube without lids, with two rims.
    Open,
    /// With lids. With 3 or 4 faces around, a lid is one face; with another even number, quads around a middle point, each
    /// over two steps of the rim; with an odd number, triangles. With `sharp` the two rims are creased for ever, so that the
    /// surface has a real edge there and flat lids.
    Fan {
        /// Whether the rims of the lids are sharp edges.
        sharp: bool,
    },
}

/// Refuses numbers along one direction that are below `least` or above `MOST`.
pub(crate) fn count(n: u32, least: u32, what: &str) -> Result<usize> {
    if n < least || n as usize > MOST {
        return Err(Error::refused(format!("{what} is {n}, it has to be from {least} to {MOST}")));
    }
    Ok(n as usize)
}

/// Refuses a length in millimetres that is not above 0.000001 and finite: what is shorter cannot be told from nothing.
fn length(value: f64, what: &str) -> Result<()> {
    if !(value > 1e-6 && value.is_finite()) {
        return Err(Error::refused(format!("{what} is {value}, it has to be above 0.000001 and finite")));
    }
    Ok(())
}

/// Refuses a frame that is not finite or whose axes are not of length 1, at right angles and right-handed.
pub(crate) fn frame_is_right(frame: &Frame) -> Result<()> {
    let Frame { origin, x, y, z } = *frame;
    let unit = [x, y, z].iter().all(|a| (a.length() - 1.0).abs() < 1e-9);
    let square = (x.cross(y) - z).length() < 1e-9;
    if !(origin.is_finite() && unit && square) {
        return Err(Error::refused("the frame is not finite or not made of three unit axes at right angles"));
    }
    Ok(())
}

/// The faces of a lid on a closed rim of points, walked as seen from outside of the lid. Without a middle point the lid is
/// one face. With one, its faces go around it: over two steps of the rim when it has an even number of at least 6 points,
/// starting at the point `phase`, and triangles otherwise.
pub(crate) fn cap(rim: &[u32], middle: Option<u32>, phase: usize) -> Vec<Vec<u32>> {
    let Some(middle) = middle else { return vec![rim.to_vec()] };
    let n = rim.len();
    if n >= 6 && n.is_multiple_of(2) {
        let at = |i: usize| rim[(i + phase) % n];
        (0..n / 2).map(|i| vec![middle, at(2 * i), at(2 * i + 1), at(2 * i + 2)]).collect()
    } else {
        (0..n).map(|i| vec![middle, rim[i], rim[(i + 1) % n]]).collect()
    }
}

/// Turns all faces around when a closed cage looks inwards. Refused when it holds no volume.
pub(crate) fn outwards(cage: Cage) -> Result<Cage> {
    if !cage.is_closed() {
        return Ok(cage);
    }
    let base = cage.points[0];
    let size = cage.points.iter().map(|p| (*p - base).length()).fold(0.0, f64::max);
    let mut six = 0.0;
    for (number, face) in cage.faces.iter().enumerate() {
        let middle = cage.middle(number as u32) - base;
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            six += middle.dot((cage.points[a as usize] - base).cross(cage.points[b as usize] - base));
        }
    }
    if !(six.abs() > 1e-9 * size * size * size) {
        return Err(Error::refused("the closed shape holds no volume: it is flat or folded into itself"));
    }
    Ok(if six < 0.0 { cage.reversed() } else { cage })
}

/// Checks the finished cage and moves its points when its surface is to go through them.
fn finish(cage: Cage, meets: Meets) -> Result<Cage> {
    cage.check()?;
    match meets {
        Meets::Cage => Ok(cage),
        Meets::Surface => {
            if cage.faces.len() > MOST_THROUGH {
                return Err(Error::limit(format!("a surface through the points of more than {MOST_THROUGH} faces")));
            }
            let cage = cage.through()?;
            cage.check()?;
            Ok(cage)
        }
    }
}

/// A block from `low` to `high` (mm) with `divide` quads along x, y and z. The points on the sides are shared. Edges are
/// smooth: crease them for a block with edges. Refused when `low` is not below `high` or a division is not from 1 to 1000.
pub fn cuboid(low: Vec3, high: Vec3, divide: [u32; 3]) -> Result<Cage> {
    if !(low.is_finite() && high.is_finite()) {
        return Err(Error::refused("the corners of the block have to be finite"));
    }
    let size = high - low;
    length(size.x, "the size of the block along x")?;
    length(size.y, "the size of the block along y")?;
    length(size.z, "the size of the block along z")?;
    let n = [
        count(divide[0], 1, "the division along x")?,
        count(divide[1], 1, "the division along y")?,
        count(divide[2], 1, "the division along z")?,
    ];
    if 2 * (n[0] * n[1] + n[1] * n[2] + n[2] * n[0]) > MOST_FACES {
        return Err(Error::limit("a block or a ball with more than a million faces"));
    }
    let low = [low.x, low.y, low.z];
    let high = [high.x, high.y, high.z];
    let place = |at: [usize; 3]| {
        let c = |a: usize| {
            if at[a] == n[a] { high[a] } else { low[a] + (high[a] - low[a]) * at[a] as f64 / n[a] as f64 }
        };
        Vec3::new(c(0), c(1), c(2))
    };
    let mut known: BTreeMap<[usize; 3], u32> = BTreeMap::new();
    let mut cage = Cage::default();
    // Side by side: the axis across it, and the two others so that the first one cross the second one is that axis
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for high_side in [false, true] {
            for i in 0..n[u] {
                for j in 0..n[v] {
                    let mut corner = |a: usize, b: usize| {
                        let mut at = [0; 3];
                        at[axis] = if high_side { n[axis] } else { 0 };
                        at[u] = i + a;
                        at[v] = j + b;
                        *known.entry(at).or_insert_with(|| {
                            cage.points.push(place(at));
                            cage.points.len() as u32 - 1
                        })
                    };
                    let mut face = vec![corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                    if !high_side {
                        face.reverse();
                    }
                    cage.faces.push(face);
                }
            }
        }
    }
    finish(cage, Meets::Cage)
}

/// A flat open sheet in the plane of x and y of the frame, its middle at the origin, `size` mm along x and y, with
/// `divide` quads along each. Its four corners are sharp for ever, so that the surface keeps them; its faces look along z.
/// Point `i + j * (divide[0] + 1)` is at step `i` along x and `j` along y.
pub fn sheet(frame: &Frame, size: [f64; 2], divide: [u32; 2]) -> Result<Cage> {
    frame_is_right(frame)?;
    length(size[0], "the size of the sheet along x")?;
    length(size[1], "the size of the sheet along y")?;
    let n = count(divide[0], 1, "the division along x")?;
    let m = count(divide[1], 1, "the division along y")?;
    let mut cage = Cage::default();
    for j in 0..=m {
        for i in 0..=n {
            let x = size[0] * (i as f64 / n as f64 - 0.5);
            let y = size[1] * (j as f64 / m as f64 - 0.5);
            cage.points.push(frame.point(Vec3::new(x, y, 0.0)));
        }
    }
    let at = |i: usize, j: usize| (i + j * (n + 1)) as u32;
    for j in 0..m {
        for i in 0..n {
            cage.faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    for corner in [at(0, 0), at(n, 0), at(n, m), at(0, m)] {
        cage.corners.insert(corner, f64::INFINITY);
    }
    finish(cage, Meets::Cage)
}

/// Quads between rings of `around` points that follow each other in the cage, ring `k` beginning at `first + k * around`.
fn bands(cage: &mut Cage, first: usize, around: usize, rings: usize) {
    for k in 0..rings.saturating_sub(1) {
        for i in 0..around {
            let at = |k: usize, i: usize| (first + k * around + i % around) as u32;
            cage.faces.push(vec![at(k, i), at(k, i + 1), at(k + 1, i + 1), at(k + 1, i)]);
        }
    }
}

/// A point on a circle of radius 1 around the z axis of a frame, at step `i` of `n`, in the coordinates of the frame.
fn circle(i: usize, n: usize) -> Vec3 {
    let a = TAU * i as f64 / n as f64;
    Vec3::new(a.cos(), a.sin(), 0.0)
}

/// A cylinder that stands on the plane of x and y of the frame, around its z axis, `radius` and `height` in mm, with
/// `around` faces around (3 to 1000) and `along` faces from bottom to top (1 to 1000).
///
/// Point `k * around + i` is at step `i` around in ring `k` from the bottom (`k` from 0 to `along`); then come the middle of
/// the bottom lid and that of the top lid when a lid has one. See `Ends` for the lids.
pub fn cylinder(
    frame: &Frame,
    radius: f64,
    height: f64,
    around: u32,
    along: u32,
    ends: Ends,
    meets: Meets,
) -> Result<Cage> {
    frame_is_right(frame)?;
    length(radius, "the radius of the cylinder")?;
    length(height, "the height of the cylinder")?;
    let n = count(around, 3, "the number of faces around")?;
    let m = count(along, 1, "the number of faces along")?;
    let mut cage = Cage::default();
    for k in 0..=m {
        let z = height * k as f64 / m as f64;
        for i in 0..n {
            cage.points.push(frame.point(circle(i, n) * radius + Vec3::Z * z));
        }
    }
    bands(&mut cage, 0, n, m + 1);
    if let Ends::Fan { sharp } = ends {
        for (top, z) in [(false, 0.0), (true, height)] {
            let ring = if top { m * n } else { 0 };
            let rim: Vec<u32> = (0..n).map(|i| (ring + if top { i } else { (n - i) % n }) as u32).collect();
            let middle = (n > 4).then(|| {
                cage.points.push(frame.point(Vec3::Z * z));
                cage.points.len() as u32 - 1
            });
            cage.faces.extend(cap(&rim, middle, 0));
            if sharp {
                for i in 0..n {
                    cage.creases.insert(edge(rim[i], rim[(i + 1) % n]), f64::INFINITY);
                }
            }
        }
    }
    finish(cage, meets)
}

/// A ball around the origin of the frame with two poles on its z axis, `radius` in mm, `around` faces around (3 to 1000)
/// and `along` faces from pole to pole (2 to 1000).
///
/// At a pole the faces are triangles, or quads over two steps of the ring next to it when `around` is even and at least 6:
/// half as many faces meet there, without which the exact body takes many seconds from 16 around on and fails from 24
/// (an odd `around` of more than 20 meets this limit). Point 0 is the lower pole, the last point the upper one, and ring
/// `k` (1 to `along` - 1) begins at `1 + (k - 1) * around`.
///
/// With `Meets::Surface` the poles are the worst places: with `along = around / 2` the surface is off by 1.1 % of the
/// radius at 8 around, 0.93 % at 16 and 0.25 % at 32. `quad_ball` does better.
pub fn ball(frame: &Frame, radius: f64, around: u32, along: u32, meets: Meets) -> Result<Cage> {
    frame_is_right(frame)?;
    length(radius, "the radius of the ball")?;
    let n = count(around, 3, "the number of faces around")?;
    let m = count(along, 2, "the number of faces from pole to pole")?;
    let mut cage = Cage { points: vec![frame.point(Vec3::Z * -radius)], ..Cage::default() };
    for k in 1..m {
        let lift = PI * k as f64 / m as f64 - FRAC_PI_2;
        for i in 0..n {
            cage.points.push(frame.point(circle(i, n) * (radius * lift.cos()) + Vec3::Z * (radius * lift.sin())));
        }
    }
    cage.points.push(frame.point(Vec3::Z * radius));
    let top = cage.points.len() as u32 - 1;
    bands(&mut cage, 1, n, m - 1);
    let lower: Vec<u32> = (0..n).map(|i| (1 + (n - i) % n) as u32).collect();
    let upper: Vec<u32> = (0..n).map(|i| (1 + (m - 2) * n + i) as u32).collect();
    cage.faces.extend(cap(&lower, Some(0), 0));
    // With one ring both poles hang on it: they take turns, or every other point of it would join two faces only
    cage.faces.extend(cap(&upper, Some(top), usize::from(m == 2)));
    finish(cage, meets)
}

/// A ball without poles: the block with `divide` quads per side (1 to 1000) pushed out onto a sphere of `radius` mm around
/// `centre`. The quads are spaced by equal angles, not by equal lengths on the block.
///
/// With `4 * divide` faces around: `Meets::Cage` is off by 18 % of the radius at `divide` 2, 4.9 % at 4 and 1.3 % at 8;
/// `Meets::Surface` by 0.26 %, 0.24 % and 0.085 % (the eight corners of the block set the limit).
pub fn quad_ball(centre: Vec3, radius: f64, divide: u32, meets: Meets) -> Result<Cage> {
    if !centre.is_finite() {
        return Err(Error::refused("the centre of the ball has to be finite"));
    }
    length(radius, "the radius of the ball")?;
    count(divide, 1, "the division of the sides")?;
    let mut cage = cuboid(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0), [divide; 3])?;
    let angle = |c: f64| if c.abs() == 1.0 { c } else { (c * FRAC_PI_4).tan() };
    for p in &mut cage.points {
        let q = Vec3::new(angle(p.x), angle(p.y), angle(p.z));
        *p = centre + q * (radius / q.length());
    }
    finish(cage, meets)
}

/// A ring (torus) around the z axis of the frame: the middle of the tube is a circle of radius `major` mm, the tube has the
/// radius `minor` mm, below `major`. `around` quads go around the axis and `tube` around the tube (3 to 1000 each).
/// Point `i * tube + j` is at step `i` around the axis and `j` around the tube, from the outer equator upwards.
pub fn ring(frame: &Frame, major: f64, minor: f64, around: u32, tube: u32, meets: Meets) -> Result<Cage> {
    frame_is_right(frame)?;
    length(major, "the radius of the ring")?;
    length(minor, "the radius of the tube")?;
    if minor >= major {
        return Err(Error::refused(format!(
            "the radius of the tube, {minor}, has to be below that of the ring, {major}"
        )));
    }
    let n = count(around, 3, "the number of faces around")?;
    let m = count(tube, 3, "the number of faces around the tube")?;
    let mut cage = Cage::default();
    for i in 0..n {
        let out = circle(i, n);
        for j in 0..m {
            let c = circle(j, m);
            cage.points.push(frame.point(out * (major + minor * c.x) + Vec3::Z * (minor * c.y)));
        }
    }
    for i in 0..n {
        for j in 0..m {
            let at = |i: usize, j: usize| ((i % n) * m + j % m) as u32;
            cage.faces.push(vec![at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    finish(cage, meets)
}
