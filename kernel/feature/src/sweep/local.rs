// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Corners of long runs. Only the part of a run beside a corner is joined with what stands in the corner; the skin of the
//! rest is set aside before and put back afterwards. A tube of 60 mm around a stair has a million triangles, and a corner
//! touches one in a hundred of them.

use super::legs::Leg;
use crate::skin::build::close;
use crate::skin::motion::Kind;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};
use std::collections::{HashMap, HashSet};

/// A run is only divided when that sets aside so many triangles at least.
const WORTH: usize = 4000;
/// Points of the skin set aside and of what was joined are one within this distance, in millimetres.
const ONE: f64 = 1e-6;

/// Where a triangle of a run stands: in which section, and behind which row of it.
pub(super) type Row = (usize, f64);

/// A corner, and how far from it a run is not touched any more.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub corner: Vec3,
    pub far: f64,
}

/// A run in parts: what is joined, and what is set aside.
pub(super) struct Parts {
    /// The ends beside the corners before and behind it. The first one alone is the whole run when it is not divided.
    pub near: Vec<(Body, [bool; 2])>,
    pub far: Option<Skin>,
}

/// A part of a skin that ends in open rims.
pub(super) struct Skin {
    pub mesh: Mesh,
    /// The planes that close what was cut off, as surfaces.
    pub caps: Vec<u32>,
    /// Where the path begins or ends here. The flat end is missing: it goes around the holes too.
    free: [Option<End>; 2],
}

/// A flat end that is still to be made.
struct End {
    place: Frame,
    surface: u32,
    /// The points of its rim.
    rim: Vec<u32>,
}

fn before(a: Row, b: Row) -> bool {
    a.0 < b.0 || a.0 == b.0 && a.1 < b.1
}

/// Divides a run whose triangles stand in `rows` where it is far enough from the corners at its ends.
pub(super) fn divided(
    shapes: &mut Shapes,
    body: Body,
    rows: &[Row],
    legs: &[Leg],
    corners: [Option<Reach>; 2],
) -> Result<Parts> {
    let whole = |body: Body| Parts { near: vec![(body, corners.map(|corner| corner.is_some()))], far: None };
    let mut places: Vec<Row> = rows.iter().copied().filter(|row| row.1 > 0.0 && row.1 < 1.0).collect();
    places.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    places.dedup();
    let is_far = |row: &Row, reach: &Reach| {
        (legs[row.0].ride.at(row.1).origin - reach.corner).length() > reach.far && !is_straight(&legs[row.0])
    };
    let first = corners[0].map(|reach| places.iter().copied().find(|row| is_far(row, &reach)));
    let last = corners[1].map(|reach| places.iter().rev().copied().find(|row| is_far(row, &reach)));
    // Without a row that is far enough the whole run stays together
    let (Some(first), Some(last)) =
        (first.map_or(Some(None), |row| row.map(Some)), last.map_or(Some(None), |row| row.map(Some)))
    else {
        return Ok(whole(body));
    };
    let part_of = |row: Row| {
        if first.is_some_and(|first| before(row, first)) {
            0
        } else if last.is_some_and(|last| !before(row, last)) {
            2
        } else {
            1
        }
    };
    let aside = rows.iter().filter(|row| part_of(**row) == 1).count();
    if aside < WORTH || first.zip(last).is_some_and(|(first, last)| !before(first, last)) {
        return Ok(whole(body));
    }
    let mut meshes = [Mesh::default(), Mesh::default(), Mesh::default()];
    let mut numbers = [0, 1, 2].map(|_| vec![u32::MAX; body.mesh.points.len()]);
    let mut flat: [Vec<usize>; 2] = Default::default();
    for (t, ((triangle, &surface), &row)) in body.mesh.triangles.iter().zip(&body.mesh.surfaces).zip(rows).enumerate() {
        let part = part_of(row);
        if part == 1 && !(0.0..=1.0).contains(&row.1) {
            flat[usize::from(row.1 > 1.0)].push(t);
            continue;
        }
        let (mesh, numbers) = (&mut meshes[part], &mut numbers[part]);
        mesh.triangles.push(triangle.map(|point| {
            let number = &mut numbers[point as usize];
            if *number == u32::MAX {
                *number = mesh.points.len() as u32;
                mesh.points.push(body.mesh.points[point as usize]);
            }
            *number
        }));
        mesh.surfaces.push(surface);
    }
    let mut free = [None, None];
    for (free, flat) in free.iter_mut().zip(flat) {
        let Some(&t) = flat.first() else { continue };
        let surface = body.mesh.surfaces[t];
        let Surface::Plane { frame } = shapes.surfaces[surface as usize] else { return Ok(whole(body)) };
        let mut rim: Vec<u32> = flat.iter().flat_map(|&t| body.mesh.triangles[t]).collect();
        rim.sort_unstable();
        rim.dedup();
        let rim: Vec<u32> = rim.into_iter().map(|point| numbers[1][point as usize]).collect();
        // A point in the middle of the end, or on a rim that is not here
        if rim.contains(&u32::MAX) {
            return Ok(whole(body));
        }
        *free = Some(End { place: frame, surface, rim });
    }
    let [start, middle, end] = meshes;
    let (mut near, mut caps) = (Vec::new(), Vec::new());
    for (mesh, row, ends) in [(start, first, [true, false]), (end, last, [false, true])] {
        let Some((section, share)) = row else { continue };
        let plane = legs[section].ride.at(share);
        let place = Frame::new(plane.origin, plane.x.cross(plane.y), plane.x);
        let place = place.ok_or_else(|| Error::broken("a row without a plane"))?;
        let cap = shapes.number(Surface::Plane { frame: place });
        caps.push(cap);
        near.push((closed(mesh, &place, cap)?, ends));
    }
    Ok(Parts { near, far: Some(Skin { mesh: middle, caps, free }) })
}

/// Between two rows of a straight leg there is nothing to be saved.
fn is_straight(leg: &Leg) -> bool {
    matches!(leg.ride.kind, Kind::Push { .. })
}

/// The points along the open rims of a mesh, each rim in the direction of its triangles.
fn rims(mesh: &Mesh) -> Result<Vec<Vec<u32>>> {
    // Behind each point the ends of the sides that begin there
    let mut firsts = vec![0u32; mesh.points.len() + 1];
    for &corner in mesh.triangles.iter().flatten() {
        firsts[corner as usize + 1] += 1;
    }
    for i in 0..mesh.points.len() {
        firsts[i + 1] += firsts[i];
    }
    let (mut free, mut ends) = (firsts.clone(), vec![0u32; 3 * mesh.triangles.len()]);
    let sides = || mesh.triangles.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
    for (from, to) in sides() {
        ends[free[from as usize] as usize] = to;
        free[from as usize] += 1;
    }
    let of = |point: u32| &ends[firsts[point as usize] as usize..firsts[point as usize + 1] as usize];
    let mut next: HashMap<u32, u32> = HashMap::new();
    let mut starts = Vec::new();
    for (from, to) in sides().filter(|&(from, to)| !of(to).contains(&from)) {
        starts.push(from);
        if next.insert(from, to).is_some() {
            return Err(Error::broken("a rim that touches itself"));
        }
    }
    let mut rims = Vec::new();
    for start in starts {
        let mut rim = Vec::new();
        let mut here = start;
        while let Some(to) = next.remove(&here) {
            rim.push(here);
            here = to;
        }
        if !rim.is_empty() {
            rims.push(rim);
        }
    }
    Ok(rims)
}

/// Whether the triangles from a number on go along none of these rims in the direction of the triangles before.
fn goes_on(mesh: &Mesh, from: usize, rims: &[Vec<u32>]) -> bool {
    let next = |rim: &[u32], i: usize| (rim[i], rim[(i + 1) % rim.len()]);
    let own: HashSet<(u32, u32)> = rims.iter().flat_map(|rim| (0..rim.len()).map(|i| next(rim, i))).collect();
    let sides = |t: &[u32; 3]| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
    !mesh.triangles[from..].iter().flat_map(sides).any(|side| own.contains(&side))
}

/// The part of a run with its open rims in one plane closed by it.
fn closed(mesh: Mesh, place: &Frame, cap: u32) -> Result<Body> {
    let rims = rims(&mesh)?;
    // Which way round depends on the side of the plane on which the part lies
    for first in [true, false] {
        let mut mesh = mesh.clone();
        close(&mut mesh, place, rims.iter(), first, cap)?;
        if mesh.check().is_ok() {
            return Ok(Body { mesh, solid: true });
        }
    }
    Err(Error::broken("a row of points that does not close a run"))
}

/// The body with the skins that were set aside. The outer border has the first ones, those of holes look inwards. `None`
/// when the joined part does not end in the same points any more. There are so many `rings`.
pub(super) fn whole(near: Body, skins: &[(Skin, bool)], rings: usize) -> Result<Option<Body>> {
    // A free end goes around all rings, so all of them have to end in it
    for end in 0..2 {
        let count = skins.iter().filter(|(skin, _)| skin.free[end].is_some()).count();
        if count != 0 && count != rings {
            return Ok(None);
        }
    }
    let mut ends: [Option<(Frame, u32)>; 2] = [None, None];
    let caps: Vec<u32> = skins.iter().flat_map(|(skin, _)| skin.caps.iter().copied()).collect();
    let Mesh { points, triangles, surfaces, .. } = near.mesh;
    let mut mesh = Mesh::default();
    let mut numbers = vec![u32::MAX; points.len()];
    for (triangle, surface) in triangles.iter().zip(&surfaces).filter(|(_, surface)| !caps.contains(surface)) {
        mesh.triangles.push(triangle.map(|point| {
            let number = &mut numbers[point as usize];
            if *number == u32::MAX {
                *number = mesh.points.len() as u32;
                mesh.points.push(points[point as usize]);
            }
            *number
        }));
        mesh.surfaces.push(*surface);
    }
    let cell = |p: Vec3| [p.x, p.y, p.z].map(|v| (v / (4.0 * ONE)).round() as i64);
    let mut open: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    let mut left = 0;
    for point in rims(&mesh)?.into_iter().flatten() {
        open.entry(cell(mesh.points[point as usize])).or_default().push(point);
        left += 1;
    }
    for (skin, is_hole) in skins.iter().map(|(skin, is_hole)| (skin, *is_hole)) {
        let mut numbers = vec![u32::MAX; skin.mesh.points.len()];
        let free: HashSet<u32> = skin.free.iter().flatten().flat_map(|end| end.rim.iter().copied()).collect();
        for (end, own) in ends.iter_mut().zip(&skin.free) {
            if let (Some(own), false) = (own, is_hole) {
                *end = Some((own.place, own.surface));
            }
        }
        for point in rims(&skin.mesh)?.into_iter().flatten().filter(|point| !free.contains(point)) {
            let place = skin.mesh.points[point as usize];
            let [x, y, z] = cell(place);
            let mut found = None;
            for at in 0..27 {
                let cell = [x + at % 3 - 1, y + at / 3 % 3 - 1, z + at / 9 - 1];
                for &other in open.get(&cell).into_iter().flatten() {
                    if (mesh.points[other as usize] - place).length() <= ONE {
                        found = Some(other);
                    }
                }
            }
            let Some(found) = found else { return Ok(None) };
            mesh.points[found as usize] = place;
            numbers[point as usize] = found;
            left -= 1;
        }
        for (number, &point) in numbers.iter_mut().zip(&skin.mesh.points) {
            if *number == u32::MAX {
                *number = mesh.points.len() as u32;
                mesh.points.push(point);
            }
        }
        mesh.triangles.extend(skin.mesh.triangles.iter().map(|t| {
            let [a, b, c] = t.map(|point| numbers[point as usize]);
            if is_hole { [a, c, b] } else { [a, b, c] }
        }));
        mesh.surfaces.extend(&skin.mesh.surfaces);
    }
    if left != 0 {
        return Ok(None);
    }
    // What is open now are the free ends, one plane each
    for (place, surface) in ends.into_iter().flatten() {
        let mut rims: Vec<Vec<u32>> = rims(&mesh)?
            .into_iter()
            .filter(|rim| rim.iter().all(|&point| place.local(mesh.points[point as usize]).z.abs() <= ONE))
            .collect();
        // The outer one first
        let size = |rim: &Vec<u32>| {
            let points = rim.iter().map(|&point| place.local(mesh.points[point as usize]));
            points.map(|p| p.x).fold(f64::NEG_INFINITY, f64::max)
        };
        rims.sort_by(|a, b| size(b).total_cmp(&size(a)));
        let from = mesh.triangles.len();
        close(&mut mesh, &place, rims.iter(), true, surface)?;
        if !goes_on(&mesh, from, &rims) {
            mesh.triangles[from..].iter_mut().for_each(|t| t.swap(1, 2));
        }
    }
    Ok(mesh.check().is_ok().then_some(Body { mesh, solid: true }))
}
