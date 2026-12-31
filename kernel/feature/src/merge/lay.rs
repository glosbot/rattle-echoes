// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lays a net between fixed borders near the old faces: as smooth as the tolerance allows.
//!
//! Every spot of the net is drawn to the nearest place of the old faces, again and again, while its bending holds it back.
//! Among the nets that stay within the tolerance the one with the fewest cells is taken, and with those the stiffest.

use super::border::{Border, beside, is_round, place, sides};
use super::net::{Net, Plate, Spot};
use super::old::Faces;
use super::side::{Chain, Laid, Mark, common};
use crate::checks::missing;
use crate::ground::Ground;
use body::measure::Tree;
use body::{Mesh, Topology};
use geom::{SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::sync::Arc;

/// So near, in millimetres, the borders of the surface lie to the edges.
const EDGE: f64 = 5e-7;
/// How many cells a net has along its longer side, from try to try.
const CELLS: [usize; 4] = [8, 16, 32, 64];
/// No net gets more cells than this along one side, whatever its border needs.
const MOST: usize = 256;
/// The rounds in which the spots look for their places.
const ROUNDS: usize = 6;
/// They end when no spot moves by more than this part of the length of the net.
const SETTLED: f64 = 1e-6;
/// The softest net weighs its bending with ten to the power of minus this.
const SOFTEST: i32 = 12;
/// Slower than this part of its mean speed beside it no parameter may become inside of the net. A crease of the old faces
/// becomes a rounding with about this part of a cell as its radius, over its angle.
const SLOW: f64 = 0.15;
/// Of two borders the shorter one is at least this part of the longer one when the faces are laid out as a ring.
const RING: f64 = 0.35;
/// So near, in millimetres, the borders of holes lie to the surface.
const RIM: f64 = 5e-4;
/// How much a place on the border of a hole counts beside one of the faces, and how often they are looked for anew.
const HEAVY: f64 = 1e6;
const TURNS: usize = 5;
/// With so many places along each side of a cell, and so many along the old faces, the two are compared: while the
/// stiffness is looked for, and at the end.
const COARSE: (usize, f64) = (3, 50.0);
const FINE: (usize, f64) = (6, 150.0);

/// The borders of a net, before anybody knows how many cells it gets.
struct Frame {
    /// Along u at the start of v, in the direction of u.
    low: Chain,
    rest: Rest,
    holes: Vec<Chain>,
}

/// What lies opposite the first border, and beside it.
enum Rest {
    /// The border at the end of v, and those along v at the start and the end of u, all in the direction of the net.
    Sides(Chain, [Chain; 2]),
    /// The other border of a ring.
    Ring(Chain),
    /// Nothing but a point on the faces, with two directions on them there: from it to the start of the loop, about, and
    /// to the first quarter.
    Pole(Vec3, [Vec3; 2]),
}

/// A surface in place of the faces, and how far it lies from them.
pub(super) struct Found {
    pub surface: SplineSurface,
    pub distance: f64,
    /// Where it shrinks to a point inside of the faces.
    pub pole: Option<Vec3>,
}

/// The surface, or an error with the distance that it takes.
pub(super) fn lay(topology: &Topology, border: &Border, old: &Faces, tolerance: f64) -> Result<Found> {
    let frame = Frame::new(topology, border, old)?;
    let mut best = f64::INFINITY;
    let mut folded = None;
    for cells in CELLS {
        let start = frame.net(cells)?;
        let size = start.u[start.u.len() - 1].max(start.v[start.v.len() - 1]);
        let trial = |power: i32, from: &Net| -> Result<(Net, Seen)> {
            let mut net = from.clone();
            near(&mut net, size.powi(4) * 10f64.powi(-power), old, &frame.holes)?;
            let seen = look(&net, old, &frame.holes, COARSE)?;
            Ok((net, seen))
        };
        // What is stiffer lies farther away, and what is softer gets creases. So halving finds both ends of what will do:
        // first the softest net that is sound
        let mut found = trial(SOFTEST, &start)?;
        folded = found.1.folded.or(folded);
        let mut soft = SOFTEST;
        if !found.1.is_sound() {
            let mut stiff = 0;
            found = trial(stiff, &start)?;
            while found.1.is_sound() && soft - stiff > 1 {
                let middle = (soft + stiff) / 2;
                let other = trial(middle, &start)?;
                if other.1.is_sound() { (found, stiff) = (other, middle) } else { soft = middle }
            }
            soft = stiff;
        }
        if !found.1.is_sound() {
            continue;
        }
        // The finer look can find a little more. What it says here is what an error tells
        let first = (found.0.clone(), look(&found.0, old, &frame.holes, FINE)?);
        if first.1.is_sound() {
            best = best.min(first.1.distance);
        }
        if !first.1.is_sound() || first.1.distance > tolerance {
            continue;
        }
        let softest = soft;
        let mut stiff = -1;
        while soft - stiff > 1 {
            let middle = (soft + stiff) / 2;
            let other = trial(middle, &found.0)?;
            if other.1.is_sound() && other.1.distance <= tolerance {
                (found, soft) = (other, middle);
            } else {
                stiff = middle;
            }
        }
        while soft < softest {
            let seen = look(&found.0, old, &frame.holes, FINE)?;
            if seen.is_sound() && seen.distance <= tolerance {
                return Ok(Found { surface: found.0.surface(), distance: seen.distance, pole: frame.pole() });
            }
            soft += 1;
            found = trial(soft, &found.0)?;
        }
        return Ok(Found { surface: first.0.surface(), distance: first.1.distance, pole: frame.pole() });
    }
    match folded {
        Some(p) if best.is_infinite() => Err(missing(&format!(
            "one surface over faces that cannot be laid out on a rectangle or a ring; it would fold near {}",
            place(p)
        ))),
        None if best.is_infinite() => {
            Err(Error::refused("no smooth surface was found in place of these faces: it would keep a crease"))
        }
        _ => Err(Error::refused(format!(
            "one surface within {tolerance} mm of these faces was not found; it takes {}",
            rounded(best)
        ))),
    }
}

/// A distance with three digits, not smaller than it is.
fn rounded(distance: f64) -> String {
    let unit = 10f64.powi(distance.log10().floor() as i32 - 2);
    let up = (distance / unit).ceil() * unit;
    if up >= 0.001 { format!("{up:.5} mm") } else { format!("{up:.2e} mm") }
}

impl Frame {
    fn new(topology: &Topology, border: &Border, old: &Faces) -> Result<Frame> {
        let count = border.loops.len();
        let mesh = &old.mesh;
        // Corners, sides and triangles together count the handles and the holes (L. Euler)
        let open: usize = {
            let mut sides = std::collections::BTreeMap::new();
            for t in &mesh.triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            sides.len()
        };
        let kind = mesh.points.len() as i64 - open as i64 + mesh.triangles.len() as i64;
        if count == 0 {
            return Err(missing("one surface in place of a skin without a border"));
        }
        if kind != 2 - count as i64 {
            return Err(missing("one surface in place of faces that hang together around a handle"));
        }
        let mut loops = (0..count).map(|k| border.chain(topology, k)).collect::<Result<Vec<Chain>>>()?;
        loops.sort_by(|a, b| b.length().total_cmp(&a.length()));
        let is_ring = count == 2 && loops[1].length() > RING * loops[0].length();
        let holes = loops.split_off(if is_ring { 2 } else { 1 });
        match &loops[..] {
            [chain] => {
                let front = |p: Vec3| old.near(p).normal;
                if is_round(chain, &front) {
                    let (centre, ways) = pole(chain, old)?;
                    return Ok(Frame { low: chain.clone(), rest: Rest::Pole(centre, ways), holes });
                }
                let [low, right, top, left] = sides(chain, &front)?;
                Ok(Frame { low, rest: Rest::Sides(top.reversed(), [left.reversed(), right]), holes })
            }
            [one, two] => Ok(Frame { low: one.clone(), rest: Rest::Ring(beside(one, two)?), holes }),
            _ => Err(Error::broken("a ring with more than two borders")),
        }
    }

    fn pole(&self) -> Option<Vec3> {
        if let Rest::Pole(centre, _) = self.rest { Some(centre) } else { None }
    }

    /// The net between the borders, with nothing inside but the borders to follow.
    fn net(&self, cells: usize) -> Result<Net> {
        let across = |to: &dyn Fn(f64) -> Vec3| -> f64 {
            let far = |k: u32| {
                let x = f64::from(k) / 32.0;
                (to(x) - self.low.point(x)).length()
            };
            (0..32).map(far).sum::<f64>() / 32.0
        };
        let (wide, high) = match &self.rest {
            Rest::Sides(top, [left, right]) => {
                ((self.low.length() + top.length()) * 0.5, (left.length() + right.length()) * 0.5)
            }
            Rest::Ring(top) => ((self.low.length() + top.length()) * 0.5, across(&|x| top.point(x))),
            Rest::Pole(centre, _) => (self.low.length(), across(&|_| *centre)),
        };
        // The shorter way gets half as many at least: a rounding often runs along the longer one
        let cell = |long: f64| (wide.max(high) / cells as f64).min(2.0 * long / cells as f64);
        let even = || -> Vec<f64> {
            let count = ((high / cell(high)).ceil() as usize).max(4);
            (0..=count).map(|k| high * k as f64 / count as f64).collect()
        };
        Ok(match &self.rest {
            Rest::Sides(top, [left, right]) => {
                let (u, along_u) = marks([&self.low, top], wide, cell(wide))?;
                let (v, along_v) = marks([left, right], high, cell(high))?;
                Net::between(u, v, along_u.each_ref().map(Vec::as_slice), along_v.each_ref().map(Vec::as_slice))
            }
            Rest::Ring(top) => {
                let (u, along_u) = marks([&self.low, top], wide, cell(wide))?;
                Net::ring(u, even(), along_u.each_ref().map(Vec::as_slice))
            }
            Rest::Pole(centre, ways) => {
                let (u, [low, _]) = marks([&self.low; 2], wide, cell(wide))?;
                Net::cap(u, even(), &low, *centre, *ways)
            }
        })
    }
}

/// The middle of faces with one round border, and the directions there to the start of the border and to its first quarter:
/// those of the ellipse that is nearest to the border on the tangent plane.
fn pole(chain: &Chain, old: &Faces) -> Result<(Vec3, [Vec3; 2])> {
    const PLACES: u32 = 64;
    let (mut area, mut middle, mut front) = (0.0, Vec3::ZERO, Vec3::ZERO);
    for (t, corners) in old.mesh.triangles.iter().enumerate() {
        let own = old.front(t);
        let sum = corners.iter().fold(Vec3::ZERO, |sum, corner| sum + old.mesh.points[*corner as usize]);
        middle = middle + sum * (own.length() / 3.0);
        area += own.length();
        front = front + own;
    }
    // Seen from far outside, the nearest place is the top of a dome
    let up = front.unit().ok_or_else(|| missing("one surface in place of faces that look to all sides"))?;
    let near = old.near(middle / area + up * chain.length());
    let normal = near.normal.unit().ok_or_else(|| missing("one surface over a tip"))?;
    let mut ways = [Vec3::ZERO; 2];
    for k in 0..PLACES {
        let share = f64::from(k) / f64::from(PLACES);
        let off = chain.point(share) - near.place;
        let flat = (off - normal * off.dot(normal)) * (2.0 / f64::from(PLACES));
        let (sin, cos) = (share * std::f64::consts::TAU).sin_cos();
        ways = [ways[0] + flat * cos, ways[1] + flat * sin];
    }
    if ways[0].cross(ways[1]).dot(normal) <= 1e-3 * ways[0].length() * ways[1].length() {
        return Err(missing("one surface in place of faces whose border does not go around their middle"));
    }
    Ok((near.place, ways))
}

/// The nodes along two opposite sides, and what the sides are there. A cell is no wider than `cell`, and so many are
/// taken that cubics follow the sides.
fn marks(pair: [&Chain; 2], long: f64, cell: f64) -> Result<(Vec<f64>, [Vec<Mark>; 2])> {
    let (places, own) = common(&pair[0].stops(), &pair[1].stops());
    let places: Vec<f64> = places.iter().map(|place| place * long).collect();
    let laid: Vec<Laid> =
        pair.iter().zip(&own).map(|(chain, own)| chain.laid(own.iter().map(|k| places[*k]).collect())).collect();
    let least = |ends: &[f64]| ((ends[1] - ends[0]) / cell - 1e-9).ceil().max(2.0) as usize;
    let mut counts: Vec<usize> = places.windows(2).map(least).collect();
    loop {
        let mut nodes = Vec::new();
        for (ends, &count) in places.windows(2).zip(&counts) {
            nodes.extend((0..count).map(|k| ends[0] + (ends[1] - ends[0]) * k as f64 / count as f64));
        }
        nodes.extend(places.last());
        if nodes.len() > MOST {
            return Err(Error::limit("a border of the faces is too winding for one surface"));
        }
        let found = [&laid[0], &laid[1]].map(|side| side.marks(&nodes));
        let (mut first, mut good) = (0, true);
        for count in &mut counts {
            let part = [first, first + *count];
            first += *count;
            if laid.iter().zip(&found).any(|(side, marks)| side.misses(&nodes, marks, part) > EDGE) {
                *count *= 2;
                good = false;
            }
        }
        if good {
            return Ok((nodes, found));
        }
    }
}

/// Draws the net to the old faces.
fn near(net: &mut Net, stiff: f64, old: &Faces, holes: &[Chain]) -> Result<()> {
    // Three places along each side of a cell, with the weights of Gauss
    let half = 0.6f64.sqrt() * 0.5;
    let rule = [(0.5 - half, 5.0 / 18.0), (0.5, 8.0 / 18.0), (0.5 + half, 5.0 / 18.0)];
    let [cells_u, cells_v] = net.cells();
    let mut spots = Vec::with_capacity(9 * cells_u * cells_v);
    for i in 0..cells_u {
        for j in 0..cells_v {
            let [wide, high] = net.size([i, j]);
            for (x, one) in rule {
                for (y, two) in rule {
                    spots.push(Spot { cell: [i, j], part: [x, y], weight: one * two * wide * high });
                }
            }
        }
    }
    let count = spots.len();
    let mut wide = net.u[1] - net.u[0];
    wide = wide.min(net.v[1] - net.v[0]);
    let rims: Vec<Vec3> = holes.iter().flat_map(|hole| hole.places(wide / 4.0)).collect();
    for turn in 0..if holes.is_empty() { 1 } else { TURNS } {
        spots.truncate(count);
        // Where the borders of the holes lie on the net is not known before; the first turn leaves them out
        let pins = if turn == 0 { &[][..] } else { &rims[..] };
        spots.extend(feet(net, pins));
        let plate = Plate::new(net, stiff, spots.clone())?;
        let places = |net: &Net| -> Vec<Vec3> { spots[..count].iter().map(|spot| net.look(spot)[0]).collect() };
        let mut before = places(net);
        for _ in 0..ROUNDS {
            let mut wanted: Vec<Vec3> = before.iter().map(|p| drawn(*p, old, holes).unwrap_or(*p)).collect();
            wanted.extend(pins);
            plate.lay(net, &wanted);
            let after = places(net);
            let moved = before.iter().zip(&after).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max);
            before = after;
            if moved <= SETTLED * net.u[net.u.len() - 1] {
                break;
            }
        }
    }
    Ok(())
}

/// Where a place of the net is drawn to. Over a hole nothing draws it.
fn drawn(p: Vec3, old: &Faces, holes: &[Chain]) -> Option<Vec3> {
    let near = old.near(p);
    let off = p - near.place;
    let beside = (off - near.normal * off.dot(near.normal)).length();
    let is_over = beside > 1e-6 && holes.iter().any(|hole| hole.distance(near.place) <= 2.0 * geom::DISTANCE);
    (!is_over).then_some(near.place)
}

/// The spots of a net that are nearest to places.
fn feet(net: &Net, places: &[Vec3]) -> Vec<Spot> {
    if places.is_empty() {
        return Vec::new();
    }
    let surface = Surface::Spline(Arc::new(net.surface()));
    let ground = Ground::new(&surface);
    let [cells_u, cells_v] = net.cells();
    let weight = HEAVY * net.u[cells_u] * net.v[cells_v] / (cells_u * cells_v) as f64 / 9.0;
    let part = |nodes: &[f64], at: f64| {
        let cell = nodes.partition_point(|node| *node <= at).clamp(1, nodes.len() - 1) - 1;
        (cell, ((at - nodes[cell]) / (nodes[cell + 1] - nodes[cell])).clamp(0.0, 1.0))
    };
    let foot = |p: &Vec3| {
        let foot = ground.nearest(*p, None);
        let ((i, x), (j, y)) = (part(&net.u, foot.u), part(&net.v, foot.v));
        Spot { cell: [i, j], part: [x, y], weight }
    };
    places.iter().map(foot).collect()
}

/// What a net looks like beside the old faces.
#[derive(Clone, Copy, Debug)]
struct Seen {
    /// The largest distance, in both directions.
    distance: f64,
    /// Where it looks to the other side than the old faces.
    folded: Option<Vec3>,
    /// The parameters stand nearly still somewhere inside: a crease that only looks smooth.
    creased: bool,
    /// How far the borders of holes lie beside it.
    rim: f64,
}

impl Seen {
    fn is_sound(&self) -> bool {
        !self.creased && self.folded.is_none() && self.rim <= RIM
    }
}

fn look(net: &Net, old: &Faces, holes: &[Chain], (steps, across): (usize, f64)) -> Result<Seen> {
    let [cells_u, cells_v] = net.cells();
    let (rows, columns) = (cells_u * steps + 1, cells_v * steps + 1);
    let split = |k: usize, cells: usize| {
        let cell = (k / steps).min(cells - 1);
        (cell, (k - cell * steps) as f64 / steps as f64)
    };
    let mut mesh = Mesh::default();
    let mut parameters = Vec::with_capacity(rows * columns);
    let mut seen = Seen { distance: 0.0, folded: None, creased: net.slowest() < SLOW, rim: 0.0 };
    for i in 0..rows {
        for j in 0..columns {
            let ((a, x), (b, y)) = (split(i, cells_u), split(j, cells_v));
            let spot = Spot { cell: [a, b], part: [x, y], weight: 0.0 };
            let [p, u, v] = net.look(&spot);
            mesh.points.push(p);
            parameters.push(net.place(&spot));
            if drawn(p, old, holes).is_none() {
                continue;
            }
            let near = old.near(p);
            seen.distance = seen.distance.max((near.place - p).length());
            // On the border it may stand still, and at a crease of the old faces each side has its own normal
            let is_inside = i > 0 && j > 0 && i + 1 < rows && j + 1 < columns;
            if is_inside && u.cross(v).dot(near.normal) <= -0.5 * u.cross(v).length() && seen.folded.is_none() {
                seen.folded = Some(p);
            }
        }
    }
    let number = |i: usize, j: usize| (i * columns + j) as u32;
    for i in 1..rows {
        for j in 1..columns {
            let [a, b, c, d] = [number(i - 1, j - 1), number(i, j - 1), number(i, j), number(i - 1, j)];
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
            mesh.surfaces.extend([0, 0]);
        }
    }
    // The other way: from the old faces to the net. Facets lie beside the net by about as much as the middles of their
    // quarters do, so only places that lie far enough from them can be the farthest ones
    let mut flat = 0.0f64;
    for i in 1..rows {
        for j in 1..columns {
            let ((a, x), (b, y)) = (split(i - 1, cells_u), split(j - 1, cells_v));
            let half = 0.5 / steps as f64;
            let (cell, part) = if x < 1.0 && y < 1.0 { ([a, b], [x + half, y + half]) } else { continue };
            let middle = net.look(&Spot { cell, part, weight: 0.0 })[0];
            let ends = mesh.points[number(i - 1, j - 1) as usize] + mesh.points[number(i, j) as usize];
            flat = flat.max((middle - ends * 0.5).length());
        }
    }
    let tree = Tree::new(&mesh)?;
    let surface = Surface::Spline(Arc::new(net.surface()));
    let ground = Ground::new(&surface);
    for p in holes.iter().flat_map(|hole| hole.places(hole.length() / 200.0)) {
        seen.rim = seen.rim.max(ground.nearest(p, None).distance.abs());
    }
    let step = (old.area().sqrt() / across).max(1e-3);
    let mut far: Vec<_> = old.places(step).into_iter().map(|p| (p, tree.nearest(p))).collect();
    far.sort_by(|a, b| b.1.distance.total_cmp(&a.1.distance));
    for (p, near) in far {
        if near.distance + 2.0 * flat < seen.distance {
            break;
        }
        let corner = mesh.triangles[near.triangle as usize][0] as usize;
        let mut distance = ground.nearest(p, Some(parameters[corner])).distance.abs();
        if distance > seen.distance {
            // The walk can end beside the nearest place
            distance = distance.min(ground.nearest(p, None).distance.abs());
        }
        seen.distance = seen.distance.max(distance);
    }
    Ok(seen)
}
