// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces without a width, and faces that are there twice.

use super::map::{Drawn, Map};
use super::soup::{Patch, Soup, Way};
use super::{Kind, LEAST};
use geom::Surface;
use num::{Result, Vec2, Vec3};

/// The mean width of a face: twice its area through the length of its border. `None` without a border, or where the area
/// cannot be told.
pub(super) fn width(patch: &Patch) -> Option<(f64, Vec3)> {
    if patch.rings.is_empty() {
        return None;
    }
    let map = Map::new(&patch.surface, &patch.near());
    let drawn: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    if patch.unsure && drawn.iter().any(Drawn::runs_around) && matches!(patch.surface, Surface::Sphere { .. }) {
        return None;
    }
    // Along each piece the area below it: what runs around the surface counts, too
    let mut area = 0.0;
    let axis = usize::from(drawn.iter().any(|ring| ring.turns[1] != 0));
    for ring in &drawn {
        for i in 0..ring.at.len() {
            let (a, b) = (ring.at[i], *ring.at.get(i + 1).unwrap_or(&ring.end));
            area += if axis == 0 { (a.x - b.x) * (a.y + b.y) * 0.5 } else { (b.y - a.y) * (a.x + b.x) * 0.5 };
        }
    }
    let long: f64 = drawn.iter().map(Drawn::length).sum();
    // Around a tube a band may begin on one side of the map and end on the other
    let around = if patch.unsure && area < 0.0 { return None } else { area };
    Some((2.0 * around.abs() / long.max(1e-300), drawn[0].points[drawn[0].points.len() / 2]))
}

/// Takes out faces that are too narrow. The faces beside them meet where they were.
pub(super) fn narrow(soup: &mut Soup) -> Result<()> {
    let mut gone = Vec::new();
    for (number, patch) in soup.patches.iter().enumerate() {
        let Some((width, place)) = width(patch) else { continue };
        // The wall behind a loop that was cut off from the lids has to go with it
        let on_lost = |way: &&Way| soup.lost.iter().any(|lost| way.off(lost) <= soup.limits.gap.max(LEAST));
        let lost = width <= soup.limits.reach && patch.ways().filter(on_lost).count() > 1;
        if width >= soup.limits.width.max(LEAST) && !lost {
            continue;
        }
        // Every place of its border has to have another part of the border within the reach
        let ways: Vec<&Way> = patch.ways().collect();
        let mut most: f64 = 0.0;
        for (i, way) in ways.iter().enumerate() {
            for share in [0.0, 0.25, 0.5, 0.75] {
                let p = way.at(share);
                let near = |other: &&Way| (other.curve.curve.point(other.curve.nearest(p)) - p).length();
                let others = ways.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, other)| near(other));
                let alone = if share == 0.0 { 0.0 } else { (p - way.at(0.0)).length() };
                most = most.max(others.fold(f64::INFINITY, f64::min).min(if ways.len() == 1 {
                    alone
                } else {
                    f64::INFINITY
                }));
            }
        }
        if most <= soup.limits.reach {
            gone.push((number, width, place, most));
        }
    }
    // Where all is thin nothing would be left
    if gone.len() == soup.patches.len() {
        return Ok(());
    }
    for (number, width, place, most) in gone.into_iter().rev() {
        let patch = soup.patches.remove(number);
        soup.log(Kind::NarrowFace, Some(patch.face), place, width, most);
    }
    Ok(())
}

/// How far two faces lie from each other when they cover the same place: outlines beside each other, and surfaces, too.
pub(super) fn same_place(one: &Patch, two: &Patch, limit: f64) -> Option<f64> {
    let far = |a: &Patch, b: &Patch| -> Option<f64> {
        let mut most: f64 = 0.0;
        for way in a.ways() {
            for share in [0.0, 0.2, 0.5, 0.8] {
                let p = way.at(share);
                let near = b.ways().map(|other| (other.curve.curve.point(other.curve.nearest(p)) - p).length());
                most = most.max(near.fold(f64::INFINITY, f64::min));
                if most > limit {
                    return None;
                }
            }
        }
        Some(most)
    };
    if one.rings.is_empty() || two.rings.is_empty() {
        let whole = one.rings.is_empty() && two.rings.is_empty();
        return if whole { one.surface.same(&two.surface) } else { None };
    }
    let most = far(one, two)?.max(far(two, one)?);
    // The two halves of a ball have the same outline and lie apart in the middle
    let p = inner(one)?;
    let away = two.surface.nearest(p).distance.abs();
    let map = Map::new(&two.surface, &two.near());
    let drawn: Vec<Drawn> = two.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    if away > limit || (!two.unsure && !holds(&map, &drawn, map.place(p, None))) {
        return None;
    }
    if two.unsure && two.ways().map(|way| way.curve.length()).sum::<f64>() > 0.0 {
        let q = inner(two)?;
        // On a ball the two parts beside one circle have their middles far apart
        if (p - q).length() > limit.max(LEAST) * 4.0 {
            return None;
        }
    }
    Some(most.max(away))
}

/// Does a face hold a place of the map, in whichever copy? For faces whose outlines run in the right direction.
pub(super) fn holds(map: &Map, drawn: &[Drawn], p: Vec2) -> bool {
    let shifts = |period: f64| if period > 0.0 { vec![0.0, period, -period] } else { vec![0.0] };
    let around: Vec<&Drawn> = drawn.iter().filter(|ring| ring.runs_around()).collect();
    if !around.is_empty() {
        // Between the rings, and in none of the holes
        let axis = usize::from(around[0].turns[0] == 0);
        let of = |p: Vec2| if axis == 0 { p.y } else { p.x };
        let heights = |ring: &&Drawn| {
            let place = |q: &Vec2| {
                let (own, other) = if axis == 0 { (p.x, q.x) } else { (p.y, q.y) };
                let d = own - other;
                (d - (d / map.period[axis]).round() * map.period[axis]).abs()
            };
            let near = ring.at.iter().min_by(|a, b| place(a).total_cmp(&place(b)));
            near.map_or(0.0, |q| of(*q))
        };
        let below = around.iter().filter(|ring| heights(ring) < of(p)).count();
        if around.len() > 1 && below % 2 == 0 {
            return false;
        }
    }
    let inside = |ring: &Drawn| {
        shifts(map.period[0]).iter().any(|x| shifts(map.period[1]).iter().any(|y| ring.holds(p + Vec2::new(*x, *y))))
    };
    let count = drawn.iter().filter(|ring| !ring.runs_around() && inside(ring)).count();
    if around.is_empty() { count % 2 == 1 } else { count == 0 }
}

/// A point inside of a face, away from its border. `None` where none was found.
pub(super) fn inner(patch: &Patch) -> Option<Vec3> {
    let map = Map::new(&patch.surface, &patch.near());
    let drawn: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    let all = || drawn.iter().flat_map(|ring| ring.at.iter().chain([&ring.end]));
    let (low, high) = all()
        .fold((Vec2::new(f64::INFINITY, f64::INFINITY), Vec2::new(-f64::INFINITY, -f64::INFINITY)), |(l, h), p| {
            (Vec2::new(l.x.min(p.x), l.y.min(p.y)), Vec2::new(h.x.max(p.x), h.y.max(p.y)))
        });
    let mut best: Option<(f64, Vec2)> = None;
    // Finer and finer, until a place is found
    for count in [7, 19, 61] {
        for i in 0..count * count {
            let part = |k: i32| (f64::from(k) + 0.5) / f64::from(count);
            let p = Vec2::new(low.x + (high.x - low.x) * part(i / count), low.y + (high.y - low.y) * part(i % count));
            if !holds(&map, &drawn, p) {
                continue;
            }
            let away = drawn.iter().map(|ring| ring.away(p)).fold(f64::INFINITY, f64::min);
            if best.is_none_or(|(most, _)| away > most) {
                best = Some((away, p));
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| map.point(p))
}

/// Of two faces in one place only one stays: the one that shares more edges with others, or the first.
pub(super) fn doubled(soup: &mut Soup) -> Result<()> {
    let limit = soup.limits.near.min(soup.limits.reach).max(LEAST);
    let sides = soup.sides();
    let bounds: Vec<(Vec3, Vec3)> = soup.patches.iter().map(bounds).collect();
    let mut order: Vec<usize> = (0..soup.patches.len()).collect();
    order.sort_by(|a, b| bounds[*a].0.x.total_cmp(&bounds[*b].0.x));
    let near =
        |a: Vec3, b: Vec3| (a.x - b.x).abs() <= limit && (a.y - b.y).abs() <= limit && (a.z - b.z).abs() <= limit;
    let mut gone: Vec<(usize, f64)> = Vec::new();
    for (at, &i) in order.iter().enumerate() {
        for &j in order[at + 1..].iter().take_while(|j| bounds[**j].0.x - bounds[i].0.x <= limit) {
            let out = |k: usize| gone.iter().any(|(gone, _)| *gone == k);
            if out(i) || out(j) || !near(bounds[i].0, bounds[j].0) || !near(bounds[i].1, bounds[j].1) {
                continue;
            }
            let Some(apart) = same_place(&soup.patches[i], &soup.patches[j], limit) else { continue };
            // Sides that nobody else goes along
            let alone = |k: usize| {
                let single =
                    |way: &&Way| sides.get(&way.edge).is_some_and(|sides| sides.iter().all(|side| side[0] == k));
                soup.patches[k].ways().filter(single).count()
            };
            let (a, b) = (alone(i), alone(j));
            gone.push((if a > b || (a == b && i > j) { i } else { j }, apart));
        }
    }
    gone.sort_by_key(|(number, _)| *number);
    for (number, apart) in gone.into_iter().rev() {
        let patch = soup.patches.remove(number);
        let place = patch.ways().next().map_or(Vec3::ZERO, Way::middle);
        soup.log(Kind::Doubled, Some(patch.face), place, apart, 0.0);
    }
    Ok(())
}

/// The box around the outlines of a face.
pub(super) fn bounds(patch: &Patch) -> (Vec3, Vec3) {
    if patch.rings.is_empty()
        && let Surface::Sphere { frame, radius } = &patch.surface
    {
        let size = Vec3::new(*radius, *radius, *radius);
        return (frame.origin - size, frame.origin + size);
    }
    let far = f64::INFINITY;
    let start = (Vec3::new(far, far, far), Vec3::new(-far, -far, -far));
    patch.ways().map(|way| way.curve.bounds()).fold(start, |(low, high), (a, b)| {
        let least = Vec3::new(low.x.min(a.x), low.y.min(a.y), low.z.min(a.z));
        (least, Vec3::new(high.x.max(b.x), high.y.max(b.y), high.z.max(b.z)))
    })
}
