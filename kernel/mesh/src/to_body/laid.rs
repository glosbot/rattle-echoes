// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Free surfaces over the charts of a skin: the borders between charts become smooth curves, each with the tangent planes
//! of the skin along it, and in every border a patch is laid that keeps them and goes through the points inside.

use super::borders::{Chain, Walk};
use super::build::{Build, Seam};
use super::charts::{Charts, SMOOTH};
use super::field::{Field, Want};
use super::groups::{Group, Skin};
use super::net::Net;
use super::parts::Parts;
use super::planes::Flat;
use body::exact::{self, Edge};
use geom::{Segment, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// The angle between two patches is no larger than twice this, in radians.
const KINK: f64 = 0.05;
/// The cuts of a new try lie so much beside those of the first, as a part of the size of a chart.
const SHIFTS: [f64; 4] = [0.0, 0.03, -0.04, 0.06];
/// The cosine of 14 degrees: a chart with a sharper corner is made in another way when there is one.
const NEEDLE: f64 = 0.97;
/// A chart on which no patch fits is cut again, so many times in all.
const AGAIN: usize = 24;
/// How far a patch may lie beside its border at most, in millimetres.
const GAP: f64 = geom::DISTANCE;
/// How much all points inside of a patch and all slopes at its border count beside the places of the border, and how
/// little the bending.
const INNER: f64 = 0.01;
const SLOPES: f64 = 1e-2;
/// The same for the places between the points, where the skin is only estimated.
const BETWEEN: f64 = 1e-3;
const STIFF: f64 = 1e-9;
/// The most cells along a patch.
const FINEST: usize = 64;
/// So far, as a part of its size, a patch reaches beyond its border.
const BEYOND: f64 = 0.03;

/// A surface over a chart, and the largest angle to the tangent planes at its border.
#[derive(Clone)]
struct Patch {
    surface: SplineSurface,
    angle: f64,
}

/// A body whose free skins have surfaces.
pub struct Laid {
    pub exact: exact::Body,
    /// One for each face.
    pub groups: Vec<Group>,
    /// How far the flat sides lie inside of the surfaces.
    pub deep: f64,
    /// The largest angle between a patch and the tangent planes at its border.
    pub angle: f64,
    /// The cosine of the smallest angle in a corner of a free face.
    pub sharp: f64,
}

/// The cosine of the smallest angle between two borders of a face that follow each other.
fn sharpest(loops: &[Vec<Walk>], edges: &[Edge]) -> f64 {
    let way = |walk: &Walk, at_end: bool| {
        let curve = &edges[walk.chain as usize].curve;
        let t = if at_end { curve.end } else { curve.start };
        let way = curve.curve.derivatives(t)[1].unit().unwrap_or(Vec3::ZERO);
        if curve.end < curve.start { -way } else { way }
    };
    let mut sharp: f64 = -1.0;
    for walks in loops {
        for (walk, next) in walks.iter().zip(walks.iter().cycle().skip(1)) {
            // Both seen from the corner: back along the one, on along the other
            let back = if walk.forward { -way(walk, true) } else { way(walk, false) };
            let on = if next.forward { way(next, false) } else { -way(next, true) };
            sharp = sharp.max(back.dot(on));
        }
    }
    sharp
}

/// Lays surfaces over all free groups. None of their points lies farther than `within` from its patch.
pub fn laid(parts: &Parts, groups: &[Group], of: &[u32], within: f64) -> Result<Laid> {
    // Where a cut comes close beside an old corner a chart gets a point like a needle. Other cuts help then
    let mut best: Option<Laid> = None;
    let mut first: Option<Error> = None;
    for shift in SHIFTS {
        match laid_with(parts, groups, of, within, shift) {
            Ok(laid) if laid.sharp < NEEDLE => return Ok(laid),
            Ok(laid) if best.as_ref().is_none_or(|best| laid.sharp < best.sharp) => best = Some(laid),
            Ok(_) => {}
            Err(error) => first = first.or(Some(error)),
        }
    }
    best.ok_or_else(|| first.unwrap_or_else(|| Error::limit("no free surface fits the skin")))
}

fn laid_with(parts: &Parts, groups: &[Group], of: &[u32], within: f64, shift: f64) -> Result<Laid> {
    let mut charts = Charts::new(parts, groups, of, shift);
    let refused = || Error::refused("a free skin of the mesh cannot be cut into pieces over which a surface fits");
    if !charts.divide() {
        return Err(refused());
    }
    // Patches whose borders no cut has changed, by the points of their borders
    let mut known: HashMap<Vec<Vec<u32>>, Patch> = HashMap::new();
    let mut skins_along: HashMap<Vec<u32>, Vec<Vec3>> = HashMap::new();
    for _ in 0..AGAIN {
        let (own, skins) = regrouped(parts, groups, &charts)?;
        let numbers: Vec<u32> = (0..skins.len() as u32).collect();
        let build = Build::new(&own, &skins, &numbers);
        let build = Build { seams: seams(&build, &charts), ..build };
        let edges = build.edges()?;
        let mut normals: Vec<Vec<Vec3>> = Vec::with_capacity(edges.0.len());
        for ((chain, seam), edge) in build.borders.chains.iter().zip(&build.seams).zip(&edges.0) {
            let Some(seam) = seam else {
                normals.push(Vec::new());
                continue;
            };
            let own = skins_along.entry(chain.points.clone());
            normals.push(own.or_insert_with(|| normals_along(&charts, chain, seam, &edge.curve)).clone());
        }
        let mut patches: BTreeMap<usize, Patch> = BTreeMap::new();
        let mut failed: Vec<(u32, Error)> = Vec::new();
        for number in 0..skins.len() {
            if skins[number].skin != Skin::Free {
                continue;
            }
            let walks = build.borders.loops[number].iter().flatten();
            let key: Vec<Vec<u32>> =
                walks.map(|walk| build.borders.chains[walk.chain as usize].points.clone()).collect();
            let found = match known.get(&key) {
                Some(patch) => Ok(patch.clone()),
                None => patch(&build, &charts, number, (&edges.0, &normals), within),
            };
            match found {
                Ok(patch) => {
                    known.insert(key, patch.clone());
                    patches.insert(number, patch);
                }
                Err(error) => failed.push((number as u32, error)),
            }
        }
        if failed.is_empty() {
            let angle = patches.values().map(|patch| patch.angle).fold(0.0, f64::max);
            let surfaces: BTreeMap<usize, Surface> =
                patches.into_iter().map(|(i, patch)| (i, Surface::Spline(Arc::new(patch.surface)))).collect();
            let exact = build.faces(edges, &surfaces)?;
            let deep = build.deep.iter().copied().fold(depth(&charts), f64::max);
            let free = (0..skins.len()).filter(|&i| skins[i].skin == Skin::Free);
            let sharp = free.map(|i| sharpest(&build.borders.loops[i], &exact.edges)).fold(-1.0, f64::max);
            return Ok(Laid { exact, deep, angle, sharp, groups: skins });
        }
        for (chart, error) in failed {
            if !charts.halve(chart) {
                return Err(error);
            }
        }
        if !charts.divide() {
            return Err(refused());
        }
    }
    Err(Error::limit("no free surface fits all pieces of the skin"))
}

/// The cut mesh with one patch for each group.
fn regrouped(parts: &Parts, groups: &[Group], charts: &Charts) -> Result<(Parts, Vec<Group>)> {
    let surfaces = vec![0; charts.triangles.len()];
    let mesh = body::Mesh { points: charts.points.clone(), triangles: charts.triangles.clone(), surfaces };
    let net = Net::new(&mesh, parts.near)?;
    let flat = |group: u32| match groups[group as usize].skin {
        Skin::Flat(flat) => flat,
        _ => Flat { normal: Vec3::Z, height: 0.0 },
    };
    let flats: Vec<Flat> = charts.from.iter().map(|(from, _)| flat(*from)).collect();
    let own = Parts::with(net, &flats, charts.of.clone(), parts.near, parts.bend);
    let skins = charts.from.iter().zip(0..);
    let skins = skins.map(|((from, _), i)| Group { skin: groups[*from as usize].skin, patches: vec![i] }).collect();
    Ok((own, skins))
}

/// How far the middles of the sides of free skins lie inside of them: an arc between two normals.
fn depth(charts: &Charts) -> f64 {
    let mut deep: f64 = 0.0;
    for (corners, of) in charts.triangles.iter().zip(&charts.of) {
        let (from, is_free) = charts.from[*of as usize];
        if is_free {
            for k in 0..3 {
                deep = deep.max(side_depth(charts, from, corners[k], corners[(k + 1) % 3]));
            }
        }
    }
    deep
}

fn side_depth(charts: &Charts, from: u32, a: u32, b: u32) -> f64 {
    let normal = |p: u32| charts.normals.get(&(from, p)).copied().unwrap_or(Vec3::ZERO);
    let long = (charts.points[a as usize] - charts.points[b as usize]).length();
    long * normal(a).cross(normal(b)).length().min(1.0).asin() / 4.0
}

/// The borders between two charts of one skin, with the normals at their ends.
fn seams(build: &Build, charts: &Charts) -> Vec<Option<Seam>> {
    let one = |chain: &Chain| {
        let [Some(a), Some(b)] = chain.groups else { return None };
        let (from, is_free) = charts.from[a as usize];
        if !is_free || charts.from[b as usize].0 != from || a == b {
            return None;
        }
        let ends = [chain.points[0], chain.points[chain.points.len() - 1]];
        let fixed = chain.points.iter().map(|&p| charts.is_old(p)).collect();
        Some(Seam { normals: ends.map(|end| corner_normal(build, charts, from, end)), fixed })
    };
    build.borders.chains.iter().map(one).collect()
}

/// The normal of a skin at a point; where it goes over into a known surface smoothly, the one of that.
fn corner_normal(build: &Build, charts: &Charts, from: u32, point: u32) -> Vec3 {
    let own = charts.normals.get(&(from, point)).copied().unwrap_or(Vec3::Z);
    let p = charts.points[point as usize];
    let beside = build.borders.chains.iter().filter(|chain| chain.points.contains(&point));
    let known =
        beside.flat_map(|chain| chain.groups.iter().flatten()).filter_map(|&g| build.groups[g as usize].skin.beside(p));
    known
        .map(|(_, normal)| normal)
        .find(|normal| normal.cross(own).length() < SMOOTH && normal.dot(own) > 0.0)
        .unwrap_or(own)
}

/// A side of a chart: its curve, and the normals that the patch should have along it, if it has to go over smoothly.
struct Side<'a> {
    curve: &'a Segment,
    normal: Option<Box<dyn Fn(f64) -> Vec3 + 'a>>,
}

impl Side<'_> {
    /// A place of the curve, and the normal there without its part along the curve.
    fn at(&self, share: f64) -> (Vec3, Option<Vec3>) {
        let t = self.curve.start + (self.curve.end - self.curve.start) * share;
        let [p, speed, _] = self.curve.curve.derivatives(t);
        let along = speed.unit().unwrap_or(Vec3::ZERO);
        (p, self.normal.as_ref().map(|normal| normal(share)).and_then(|n| (n - along * n.dot(along)).unit()))
    }
}

/// The normals of the skin along a border between two charts, at even steps.
fn normals_along(charts: &Charts, chain: &Chain, seam: &Seam, curve: &Segment) -> Vec<Vec3> {
    let Some((from, _)) = chain.groups[0].map(|group| charts.from[group as usize]) else { return Vec::new() };
    let count = (4 * (chain.points.len() - 1)).max(8);
    let closed = chain.points[0] == chain.points[chain.points.len() - 1];
    let one = |k: usize| match k {
        0 if !closed => seam.normals[0],
        k if k == count && !closed => seam.normals[1],
        _ => {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * k as f64 / count as f64);
            let near = |i: &&u32| (charts.points[**i as usize] - p).length();
            let point = chain.points.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
            charts.jets[&from].at(p, &charts.homes[*point.unwrap_or(&0) as usize], &[]).1
        }
    };
    (0..=count).map(one).collect()
}

fn sides<'a>(
    build: &'a Build,
    charts: &'a Charts,
    number: usize,
    edges: &'a [Edge],
    normals: &'a [Vec<Vec3>],
) -> Result<Vec<Side<'a>>> {
    let (from, _) = charts.from[number];
    let [border] = &build.borders.loops[number][..] else {
        return Err(Error::broken("a chart with more than one border"));
    };
    let one = |walk: &Walk| {
        let chain = &build.borders.chains[walk.chain as usize];
        let curve = &edges[walk.chain as usize].curve;
        let place = move |share: f64| curve.curve.point(curve.start + (curve.end - curve.start) * share);
        let other = chain.groups.iter().flatten().find(|g| **g as usize != number);
        let normal: Option<Box<dyn Fn(f64) -> Vec3>> = match other {
            Some(&other) if charts.from[other as usize] == (from, true) => {
                let known = &normals[walk.chain as usize];
                Some(Box::new(move |share| {
                    let x = share.clamp(0.0, 1.0) * (known.len() - 1) as f64;
                    let i = (x as usize).min(known.len() - 2);
                    known[i] * (i as f64 + 1.0 - x) + known[i + 1] * (x - i as f64)
                }))
            }
            Some(&other) => {
                let skin = &build.groups[other as usize].skin;
                let is_smooth = chain.points.iter().all(|p| is_smooth(charts, from, *p, skin));
                is_smooth.then(|| -> Box<dyn Fn(f64) -> Vec3> {
                    Box::new(move |share| skin.beside(place(share)).map_or(Vec3::ZERO, |(_, normal)| normal))
                })
            }
            None => None,
        };
        Side { curve, normal }
    };
    Ok(border.iter().map(one).collect())
}

fn is_smooth(charts: &Charts, from: u32, point: u32, skin: &Skin) -> bool {
    let own = charts.normals.get(&(from, point)).copied().unwrap_or(Vec3::ZERO);
    skin.beside(charts.points[point as usize]).is_some_and(|(_, n)| n.cross(own).length() < SMOOTH && n.dot(own) > 0.0)
}

/// The place of the skin over the middle of a triangle or of a side, and how far that lies inside of the skin.
fn middle_of(charts: &Charts, from: u32, corners: &[u32]) -> (Vec3, f64) {
    let next = corners.iter().cycle().skip(1);
    let deep = corners.iter().zip(next).map(|(a, b)| side_depth(charts, from, *a, *b)).fold(0.0, f64::max);
    let middle = corners.iter().fold(Vec3::ZERO, |sum, &p| sum + charts.points[p as usize]) / corners.len() as f64;
    let mut homes: Vec<u32> = corners.iter().flat_map(|&p| charts.homes[p as usize]).collect();
    homes.sort_unstable();
    homes.dedup();
    (charts.jets[&from].at(middle, &homes, &[]).0, deep)
}

/// The patch of one chart: its height over the plane of the chart.
fn patch(build: &Build, charts: &Charts, number: usize, along: (&[Edge], &[Vec<Vec3>]), within: f64) -> Result<Patch> {
    let (from, _) = charts.from[number];
    let sides = sides(build, charts, number, along.0, along.1)?;
    let frame = charts.base(number as u32).ok_or_else(|| Error::refused("a skin too steep for one surface"))?;
    let own: Vec<[u32; 3]> =
        charts.triangles.iter().zip(&charts.of).filter(|(_, of)| **of as usize == number).map(|(t, _)| *t).collect();
    let border = build.borders.loops[number].iter().flatten().flat_map(|walk| {
        let chain = &build.borders.chains[walk.chain as usize];
        chain.points.iter().copied()
    });
    let border: HashSet<u32> = border.collect();
    let mut corners: Vec<u32> = own.iter().flatten().copied().collect();
    corners.sort_unstable();
    corners.dedup();

    // All lengths as parts of the size of the patch
    let local =
        |p: Vec3| [(p - frame.origin).dot(frame.x), (p - frame.origin).dot(frame.y), (p - frame.origin).dot(frame.z)];
    let line = sides.iter().flat_map(|side| (0..64).map(|k| local(side.at(f64::from(k) / 64.0).0)));
    let all: Vec<[f64; 3]> = line.chain(corners.iter().map(|&p| local(charts.points[p as usize]))).collect();
    let reach = |axis: usize| {
        let (low, high) = all.iter().fold((f64::MAX, f64::MIN), |(low, high), p| (low.min(p[axis]), high.max(p[axis])));
        [low, high]
    };
    let raw = [reach(0), reach(1)];
    let size = (raw[0][1] - raw[0][0]).max(raw[1][1] - raw[1][0]);
    let range = raw.map(|[low, high]| [low / size - BEYOND, high / size + BEYOND]);
    let place = |p: Vec3| {
        let [u, v, h] = local(p);
        ([u / size, v / size], h / size)
    };

    let inner: Vec<([f64; 2], f64)> =
        corners.iter().filter(|p| !border.contains(p)).map(|&p| place(charts.points[p as usize])).collect();
    // The skin over the middles of the triangles and of their sides, and how far a patch may lie beside it
    let mut spots: Vec<Vec<u32>> = own.iter().map(|corners| corners.to_vec()).collect();
    for [a, b, c] in &own {
        spots.extend([[a, b], [b, c], [c, a]].iter().filter(|[a, b]| a < b).map(|side| side.map(|p| *p).to_vec()));
    }
    let middle = |corners: &Vec<u32>| {
        let (p, deep) = middle_of(charts, from, corners);
        (place(p), within + deep / 4.0)
    };
    let middles: Vec<(([f64; 2], f64), f64)> = spots.iter().map(middle).collect();
    let mut held_down = vec![BETWEEN / middles.len() as f64; middles.len()];
    let mut heavy = vec![INNER / inner.len().max(1) as f64; inner.len()];
    // First about as many cells as there are points
    let mut cells = ((corners.len() as f64).sqrt() as usize * 3 / 2).clamp(8, FINEST);
    loop {
        let wide = (range[0][1] - range[0][0]).max(range[1][1] - range[1][0]) / cells as f64;
        let counts = range.map(|[low, high]| (((high - low) / wide).ceil() as usize).max(4));
        let per_side = (3 * cells).clamp(24, 200);
        let mut held = Vec::new();
        for side in &sides {
            for k in 0..=per_side {
                let (p, normal) = side.at(k as f64 / per_side as f64);
                let (at, value) = place(p);
                let weight = 1.0 / (per_side * sides.len()) as f64;
                held.push(Want { at, parts: [1.0, 0.0, 0.0], value, weight });
                if let Some(normal) = normal {
                    let up = normal.dot(frame.z);
                    // Weighed as an angle: where the patch is steep, a slope says less
                    let weight = SLOPES * weight * up.powi(4);
                    for (axis, parts) in [(frame.x, [0.0, 1.0, 0.0]), (frame.y, [0.0, 0.0, 1.0])] {
                        held.push(Want { at, parts, value: -normal.dot(axis) / up.max(0.1), weight });
                    }
                }
            }
        }
        let mut why = "no surface is held by its points".to_string();
        for _ in 0..5 {
            let mut wants = held.clone();
            wants.extend(inner.iter().zip(&heavy).map(|((at, value), weight)| Want {
                at: *at,
                parts: [1.0, 0.0, 0.0],
                value: *value,
                weight: *weight,
            }));
            wants.extend(middles.iter().zip(&held_down).map(|(((at, value), _), weight)| Want {
                at: *at,
                parts: [1.0, 0.0, 0.0],
                value: *value,
                weight: *weight,
            }));
            let Some(field) = Field::new(range, counts, &wants, STIFF) else { break };
            // The way straight to the surface, not up to it
            let off = |(at, value): ([f64; 2], f64)| {
                let [height, one, two] = field.at(at);
                (value - height).abs() * size / (1.0 + one * one + two * two).sqrt()
            };
            let (mut gap, mut angle): (f64, f64) = (0.0, 0.0);
            for side in &sides {
                for k in 0..per_side {
                    let (p, normal) = side.at((k as f64 + 0.37) / per_side as f64);
                    let (at, value) = place(p);
                    gap = gap.max(off((at, value)));
                    if let Some(normal) = normal {
                        let [_, one, two] = field.at(at);
                        let own = frame.z - frame.x * one - frame.y * two;
                        angle = angle.max(own.cross(normal).length().atan2(own.dot(normal)));
                    }
                }
            }
            let far = corners
                .iter()
                .filter(|p| charts.is_old(**p))
                .map(|&p| off(place(charts.points[p as usize])))
                .fold(0.0, f64::max);
            let swings = middles.iter().any(|(middle, most)| off(*middle) > *most);
            if gap > (within / 5.0).min(GAP) {
                why = format!("a free surface stays {gap:.2e} mm beside its border");
                break;
            }
            if angle > KINK {
                why = format!("a free surface has {:.2} degrees to its neighbour", angle.to_degrees());
                break;
            }
            if far <= within && !swings {
                return Ok(Patch { surface: field.surface(&frame, size), angle });
            }
            why = match far <= within {
                true => "a free surface swings between the corners of the mesh".to_string(),
                false => format!("a free surface stays {far:.2e} mm beside a corner of the mesh"),
            };
            for ((middle, most), weight) in middles.iter().zip(&mut held_down) {
                if off(*middle) > 0.7 * most {
                    *weight *= 6.0;
                }
            }
            for (point, weight) in inner.iter().zip(&mut heavy) {
                if off(*point) > 0.7 * within {
                    *weight *= 6.0;
                }
            }
        }
        if cells >= FINEST {
            return Err(Error::refused(why));
        }
        cells = (2 * cells).min(FINEST);
    }
}
