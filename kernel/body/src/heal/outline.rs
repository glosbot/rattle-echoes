// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts single outlines in order.

use super::map::{Drawn, Map};
use super::soup::{Patch, Ring, Soup, Way, spot};
use super::{Kind, LEAST};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// Takes out edges that are too small. Their ends come together.
pub(super) fn shrink(soup: &mut Soup) {
    let most = soup.limits.reach;
    let mut small: BTreeMap<usize, (f64, [usize; 2], Vec3, u32)> = BTreeMap::new();
    for patch in &soup.patches {
        for way in patch.ways() {
            let [a, b] = way.ends;
            // Where the ends are far apart the curve is long, too
            if soup.root(a) != soup.root(b) && (way.at(0.0) - way.at(1.0)).length() >= soup.limits.edge.max(LEAST) {
                continue;
            }
            // A small circle is as long as it is wide
            let round = soup.root(a) == soup.root(b);
            let length = if round { (way.at(0.5) - way.at(0.0)).length() } else { way.curve.length() };
            if (length < soup.limits.edge || length < LEAST) && length <= most {
                small.entry(way.edge).or_insert((length, way.ends, way.middle(), patch.face));
            }
        }
    }
    let mut gone = BTreeSet::new();
    for (edge, (length, [a, b], place, face)) in small {
        if soup.merge(a, b) {
            gone.insert(edge);
            soup.log(Kind::ShortEdge, Some(face), place, length, length);
        }
    }
    if gone.is_empty() {
        return;
    }
    let mut lost = Vec::new();
    for patch in &mut soup.patches {
        let had = !patch.rings.is_empty();
        let place = patch.ways().next().map_or(Vec3::ZERO, Way::middle);
        let long: f64 = patch.ways().map(|way| way.curve.length()).sum();
        for ring in &mut patch.rings {
            ring.ways.retain(|way| !gone.contains(&way.edge));
        }
        patch.rings.retain(|ring| !ring.ways.is_empty());
        if had && patch.rings.is_empty() {
            lost.push((patch.face, place, long));
        }
    }
    for (face, place, long) in lost {
        soup.patches.retain(|patch| patch.face != face || !patch.rings.is_empty());
        soup.log(Kind::NarrowFace, Some(face), place, long / 2.0, long / 2.0);
    }
}

/// Do the sides follow each other?
pub(super) fn follows(soup: &Soup, ring: &[Way]) -> bool {
    (0..ring.len()).all(|i| soup.root(ring[i].ends[1]) == soup.root(ring[(i + 1) % ring.len()].ends[0]))
}

/// Closes all outlines: brings ends together, sorts the sides, turns those that run backwards, and takes a side that is
/// missing from the faces around.
pub(super) fn close(soup: &mut Soup) -> Result<()> {
    for number in 0..soup.patches.len() {
        let rings = std::mem::take(&mut soup.patches[number].rings);
        let (good, broken): (Vec<Ring>, Vec<Ring>) = rings.into_iter().partition(|ring| follows(soup, &ring.ways));
        soup.patches[number].rings = good;
        if broken.is_empty() {
            continue;
        }
        let face = soup.patches[number].face;
        join_ends(soup, &broken, face);
        let mut open = Vec::new();
        for ring in &broken {
            if follows(soup, &ring.ways) {
                soup.patches[number].rings.push(ring.clone());
                continue;
            }
            open.push(ring);
        }
        if open.is_empty() {
            continue;
        }
        let place = open[0].ways[0].at(0.0);
        let round = Map::new(&soup.patches[number].surface, &[]).period != [0.0; 2];
        let pool: Vec<Way> = open.iter().flat_map(|ring| ring.ways.iter().cloned()).collect();
        let (closed, mut chains) = chained(soup, pool, round);
        let sorted = !closed.is_empty() || chains.len() != open.len();
        if sorted {
            soup.log(Kind::Order, Some(face), place, 0.0, 0.0);
        }
        soup.patches[number].rings.extend(closed);
        while let Some(chain) = chains.pop() {
            let ring = with_missing(soup, number, chain, &mut chains)?;
            soup.patches[number].rings.push(ring);
        }
    }
    rounded(soup);
    (0..soup.patches.len()).for_each(|number| untwist(soup, number));
    Ok(())
}

/// Lets sides that go around go all the way: a circle that stops short of its own beginning.
fn rounded(soup: &mut Soup) {
    let mut whole: BTreeMap<usize, (Segment, u32, f64)> = BTreeMap::new();
    for patch in &soup.patches {
        for way in patch.ways().filter(|way| soup.root(way.ends[0]) == soup.root(way.ends[1])) {
            let curve = &way.curve;
            let open = (curve.start_point() - curve.end_point()).length();
            // Of two ends that come together the longer way around stays
            if open <= LEAST || open > soup.limits.reach || curve.length() < 3.0 * open || whole.contains_key(&way.edge)
            {
                continue;
            }
            let sign = if curve.end < curve.start { -1.0 } else { 1.0 };
            let new = match curve.curve.period() {
                Some(period) => Segment { end: curve.start + sign * period, ..curve.clone() },
                None => match curve.extended_to(true, curve.start_point(), 1) {
                    Ok(longer) => longer,
                    Err(_) => continue,
                },
            };
            whole.insert(way.edge, (if way.forward { new } else { new.reversed() }, patch.face, open));
        }
    }
    for (edge, (curve, face, open)) in whole {
        for way in soup.patches.iter_mut().flat_map(|patch| patch.ways_mut()).filter(|way| way.edge == edge) {
            way.curve = if way.forward { curve.clone() } else { curve.reversed() };
        }
        let place = curve.end_point();
        let known = |change: &super::Change| {
            change.finding.kind == Kind::Open && (change.finding.place - place).length() <= soup.limits.reach
        };
        if !soup.changes.iter().any(known) {
            soup.log(Kind::Open, Some(face), place, open, open);
        }
    }
}

/// So many sides together are looked at as one that comes back to its beginning.
const RUN: usize = 12;

/// Turns round sides of outlines that would go around their surface twice. Such a side meets itself, so its ends do not
/// tell its direction.
fn untwist(soup: &mut Soup, number: usize) {
    let surface = soup.patches[number].surface.clone();
    let map = Map::new(&surface, &[]);
    if map.period == [0.0; 2] {
        return;
    }
    for r in 0..soup.patches[number].rings.len() {
        let turns = |ways: &[Way]| map.draw(ways).turns.iter().map(|turn| turn.abs()).sum::<i32>();
        let mut ways = soup.patches[number].rings[r].ways.clone();
        let mut least = turns(&ways);
        if least < 2 {
            continue;
        }
        // Sides that come back to their beginning, one alone or a few that follow each other
        let count = ways.len();
        for (i, long) in (1..count.min(RUN)).flat_map(|long| (0..count).map(move |i| (i, long))) {
            if least < 2 || soup.root(ways[i].ends[0]) != soup.root(ways[(i + long - 1) % count].ends[1]) {
                continue;
            }
            let mut turned = ways.clone();
            turned.rotate_left(i);
            let run: Vec<Way> = turned[..long].iter().rev().map(Way::reversed).collect();
            turned.splice(..long, run);
            let now = turns(&turned);
            if now < least {
                (least, ways) = (now, turned);
                soup.log(Kind::Order, Some(soup.patches[number].face), ways[0].middle(), 0.0, 0.0);
            }
        }
        soup.patches[number].rings[r].ways = ways;
    }
}

/// Brings together the ends that meet no other one, the nearest first.
fn join_ends(soup: &mut Soup, rings: &[Ring], face: u32) {
    let mut count: BTreeMap<usize, usize> = BTreeMap::new();
    for end in rings.iter().flat_map(|ring| &ring.ways).flat_map(|way| way.ends) {
        *count.entry(soup.root(end)).or_default() += 1;
    }
    let loose: Vec<usize> = count.into_iter().filter(|(_, count)| count % 2 == 1).map(|(node, _)| node).collect();
    let mut pairs = Vec::new();
    for (i, &a) in loose.iter().enumerate() {
        for &b in &loose[..i] {
            let apart = (soup.at(a) - soup.at(b)).length();
            if apart <= soup.limits.reach {
                pairs.push((apart, a, b));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut done = BTreeSet::new();
    for (apart, a, b) in pairs {
        if !done.contains(&a) && !done.contains(&b) && soup.merge(a, b) {
            done.extend([a, b]);
            let place = (soup.points[a] + soup.points[b]) * 0.5;
            soup.log(Kind::Open, Some(face), place, apart, apart);
        }
    }
}

/// Lines the sides up into closed rings, and into chains that stay open. A side is turned only where none runs the right
/// way.
fn chained(soup: &Soup, pool: Vec<Way>, round: bool) -> (Vec<Ring>, Vec<Vec<Way>>) {
    let mut left: Vec<Option<Way>> = pool.into_iter().map(Some).collect();
    let (mut closed, mut open) = (Vec::new(), Vec::new());
    // A chain that stays open begins at an end that no other side has
    let loose = |left: &[Option<Way>]| {
        let ends = |way: &Way| soup.ends(way);
        let count = |node: usize| left.iter().flatten().flat_map(ends).filter(|end| *end == node).count();
        let at = |k: usize| left.iter().position(|way| way.as_ref().is_some_and(|way| count(ends(way)[k]) % 2 == 1));
        at(0).map(|i| (i, false)).or_else(|| at(1).map(|i| (i, true)))
    };
    while left.iter().any(Option::is_some) {
        let (first, backwards) =
            loose(&left).unwrap_or_else(|| (left.iter().position(Option::is_some).unwrap_or(0), false));
        let Some(way) = left[first].take() else { break };
        let mut chain = vec![if backwards { way.reversed() } else { way }];
        let start = soup.root(chain[0].ends[0]);
        let mut last = first;
        loop {
            let here = soup.root(chain[chain.len() - 1].ends[1]);
            let count = left.len();
            let next = (0..count)
                .map(|step| (last + 1 + step) % count)
                .filter_map(|i| {
                    let [a, b] = soup.ends(left[i].as_ref()?);
                    (a == here || b == here).then_some((a != here, i))
                })
                // `min_by_key` keeps the first of equal ones, which is the next one in the file
                .min_by_key(|(backwards, _)| *backwards);
            // A single round edge may have a seam behind it
            if here == start && (chain.len() > 1 || next.is_none()) {
                closed.push(Ring { ways: chain, turned: false });
                break;
            }
            let Some((backwards, i)) = next else {
                open.push(chain);
                break;
            };
            let Some(way) = left[i].take() else { break };
            chain.push(if backwards { way.reversed() } else { way });
            last = i;
        }
    }
    // A closed one that a chain touches was left out on its way, such as the circle at the end of a seam
    for chain in &mut open {
        for i in (0..closed.len()).rev() {
            let starts = |way: &Way| soup.root(way.ends[0]);
            let on = |node: usize| closed[i].ways.iter().position(|way| starts(way) == node);
            let nodes = chain.iter().map(starts).chain([soup.root(chain[chain.len() - 1].ends[1])]);
            let Some((at, first)) = nodes.enumerate().find_map(|(at, node)| Some((at, on(node)?))) else { continue };
            let mut ways = closed.remove(i).ways;
            ways.rotate_left(first);
            chain.splice(at..at, ways);
        }
    }
    if round {
        at_tips(soup, &mut closed);
    }
    (closed, open)
}

/// Where a ring turns back on its own seam, and another ring begins there, that one was left out on the way: the circle
/// at the end of a seam.
fn at_tips(soup: &Soup, rings: &mut Vec<Ring>) {
    let starts = |way: &Way, node: usize| soup.root(way.ends[0]) == node;
    let mut found = true;
    while found && rings.len() > 1 {
        found = false;
        'search: for r in 0..rings.len() {
            for w in 0..rings[r].ways.len() {
                let ways = &rings[r].ways;
                let next = (w + 1) % ways.len();
                if next == w || ways[w].edge != ways[next].edge {
                    continue;
                }
                let node = soup.root(ways[next].ends[0]);
                let other = |(n, ring): (usize, &Ring)| {
                    (n != r).then_some(())?;
                    Some((n, ring.ways.iter().position(|way| starts(way, node))?))
                };
                let Some((n, first)) = rings.iter().enumerate().find_map(other) else { continue };
                let mut around = std::mem::take(&mut rings[n].ways);
                around.rotate_left(first);
                rings[r].ways.splice(w + 1..w + 1, around);
                rings.remove(n);
                found = true;
                break 'search;
            }
        }
    }
    // A seam with nothing around it has no width
    let alone = |ring: &Ring| ring.ways.len() == 2 && ring.ways[0].edge == ring.ways[1].edge;
    if rings.iter().any(|ring| !alone(ring)) {
        rings.retain(|ring| !alone(ring));
    }
}

/// Closes a chain with sides that only one other face has, or with the way back along its own seam.
fn with_missing(soup: &mut Soup, number: usize, chain: Vec<Way>, others: &mut Vec<Vec<Way>>) -> Result<Ring> {
    let reach = soup.limits.reach;
    let face = soup.patches[number].face;
    let surface = soup.patches[number].surface.clone();
    let mut chain = chain;
    for _ in 0..1 + others.len() {
        let from = chain[chain.len() - 1].ends[1];
        let mut goals: Vec<usize> = vec![chain[0].ends[0]];
        goals.extend(others.iter().map(|chain| chain[0].ends[0]));
        let mut offers: Vec<Way> = Vec::new();
        let round = Map::new(&surface, &[]).period != [0.0; 2];
        if round {
            // The seam is there once
            let single = |way: &&Way| chain.iter().filter(|other| other.edge == way.edge).count() == 1;
            offers.extend(chain.iter().filter(single).map(Way::reversed));
        }
        let on_it = |way: &Way| {
            [0.0, 0.3, 0.7, 1.0].iter().all(|share| surface.nearest(way.at(*share)).distance.abs() <= reach)
        };
        for sides in soup.sides().into_values().filter(|sides| sides.len() == 1 && sides[0][0] != number) {
            let way = soup.way(sides[0]);
            let own = chain.iter().chain(others.iter().flatten()).chain(soup.patches[number].ways());
            let there = |other: &Way| {
                let p = way.middle();
                (other.curve.curve.point(other.curve.nearest(p)) - p).length() <= reach
            };
            if on_it(way) && !own.into_iter().any(there) {
                offers.extend([way.clone(), way.reversed()]);
            }
        }
        let Some((found, goal)) = shortest(soup, &offers, from, &goals) else {
            let [a, b] = [soup.at(from), soup.at(goals[0])];
            return Err(Error::refused(format!(
                "heal: an outline of face {face} is open by {:.6} mm from {} to {}, farther than the reach of {reach} mm, \
                 and no other face has the missing side",
                (a - b).length(),
                spot(a),
                spot(b)
            )));
        };
        let size = (soup.at(from) - soup.at(goals[goal])).length();
        let seam = found.iter().any(|way| chain.iter().any(|own| own.edge == way.edge));
        soup.log(if seam { Kind::Seam } else { Kind::Open }, Some(face), soup.at(from), size, 0.0);
        // The ends of the new sides are those of the chain, too
        let mut at = from;
        for way in found {
            soup.merge(at, way.ends[0]);
            at = way.ends[1];
            chain.push(way);
        }
        soup.merge(at, goals[goal]);
        if goal == 0 {
            return Ok(Ring { ways: chain, turned: false });
        }
        chain.extend(others.remove(goal - 1));
    }
    Err(Error::broken("heal: an outline did not close"))
}

/// The shortest way over some sides from one node to one of the goals, and which one that is.
fn shortest(soup: &Soup, offers: &[Way], from: usize, goals: &[usize]) -> Option<(Vec<Way>, usize)> {
    let reach = soup.limits.reach;
    let near = |a: Vec3, b: Vec3| (a - b).length() <= reach;
    // Lengths as whole numbers of a millionth, which can be sorted
    let mut waiting = BinaryHeap::new();
    let mut best: Vec<Option<(u64, Option<usize>)>> = vec![None; offers.len()];
    let long: Vec<u64> = offers.iter().map(|way| (way.curve.length() * 1e6) as u64).collect();
    for (i, way) in offers.iter().enumerate().filter(|(_, way)| near(soup.at(way.ends[0]), soup.at(from))) {
        debug_assert!(way.curve.length() >= 0.0);
        best[i] = Some((long[i], None));
        waiting.push((std::cmp::Reverse(long[i]), i));
    }
    while let Some((std::cmp::Reverse(length), i)) = waiting.pop() {
        if best[i].is_none_or(|(least, _)| least < length) {
            continue;
        }
        let end = soup.at(offers[i].ends[1]);
        if let Some(goal) = goals.iter().position(|goal| near(end, soup.at(*goal))) {
            let (mut path, mut at) = (Vec::new(), Some(i));
            while let Some(i) = at {
                path.push(offers[i].clone());
                at = best[i].and_then(|(_, before)| before);
            }
            path.reverse();
            return Some((path, goal));
        }
        for j in (0..offers.len()).filter(|j| offers[*j].edge != offers[i].edge) {
            let total = length + long[j];
            if near(end, soup.at(offers[j].ends[0])) && best[j].is_none_or(|(least, _)| total < least) {
                best[j] = Some((total, Some(i)));
                waiting.push((std::cmp::Reverse(total), j));
            }
        }
    }
    None
}

/// Takes out what an outline goes out and comes back. The seam to the tip of a cone or to a pole stays.
pub(super) fn tails(soup: &mut Soup) {
    let limit = soup.limits.near.min(soup.limits.reach).max(LEAST);
    for number in 0..soup.patches.len() {
        let poles: Vec<Vec3> = poles(&soup.patches[number].surface);
        for r in 0..soup.patches[number].rings.len() {
            while let Some((i, length)) = tail(soup, &soup.patches[number].rings[r].ways, &poles, limit) {
                let ways = &mut soup.patches[number].rings[r].ways;
                let j = (i + 1) % ways.len();
                let (tip, a) = (ways[i].at(1.0), ways[i].ends[0]);
                let b = ways[j].ends[1];
                ways.remove(i.max(j));
                ways.remove(i.min(j));
                soup.merge(a, b);
                let face = soup.patches[number].face;
                soup.log(Kind::Tail, Some(face), tip, length, 0.0);
            }
        }
    }
}

fn tail(soup: &Soup, ways: &[Way], poles: &[Vec3], limit: f64) -> Option<(usize, f64)> {
    if ways.len() < 3 {
        return None;
    }
    (0..ways.len()).find_map(|i| {
        let (out, back) = (&ways[i], &ways[(i + 1) % ways.len()]);
        let [a, tip] = soup.ends(out);
        let same = a != tip && soup.root(back.ends[1]) == a && soup.root(back.ends[0]) == tip;
        let pole = poles.iter().any(|pole| (*pole - soup.at(tip)).length() <= soup.limits.reach);
        let there = same && !pole && (out.edge == back.edge || out.off(&back.curve).max(back.off(&out.curve)) <= limit);
        there.then(|| (i, out.curve.length()))
    })
}

/// The points in which a surface shrinks to nothing.
fn poles(surface: &Surface) -> Vec<Vec3> {
    if let Surface::Sphere { frame, radius } = surface {
        return vec![frame.origin + frame.z * *radius, frame.origin - frame.z * *radius];
    }
    crate::faces::tips(surface).into_iter().map(|tip| tip.point).collect()
}

/// What the outlines of a face have to look like.
pub(super) struct Sorted {
    /// Which rings run the wrong way.
    pub wrong: Vec<bool>,
    /// The rings of each connected area.
    pub areas: Vec<Vec<usize>>,
    /// Both sides of an outline could be the face, so nothing was said about the direction.
    pub unsure: bool,
}

/// Which outlines run around the face and which around its holes, and whether each does so in the right direction.
pub(super) fn sorted(map: &Map, surface: &Surface, drawn: &[Drawn]) -> Sorted {
    let count = drawn.len();
    let mut wrong = vec![false; count];
    let around: Vec<usize> = (0..count).filter(|i| drawn[*i].runs_around()).collect();
    let both = map.period[0] > 0.0 && map.period[1] > 0.0;
    if matches!(surface, Surface::Sphere { .. }) || both {
        // Where a seam goes, there is the face
        if let ([ring], [out]) = (drawn, &mut wrong[..])
            && ring.seam
            && let Some(turned) = beside_seam(map, ring)
        {
            *out = turned;
            return Sorted { wrong, areas: vec![vec![0]], unsure: false };
        }
        return Sorted { wrong, areas: vec![(0..count).collect()], unsure: true };
    }
    let mut areas: Vec<Vec<usize>> = Vec::new();
    if around.is_empty() {
        // Rings in rings: the outermost one, a hole in it, a piece in the hole
        let inside = |i: usize, j: usize| {
            // Not where the two may touch
            let away = |p: &&num::Vec2| drawn[j].away(**p);
            let Some(&p) = drawn[i].at.iter().max_by(|a, b| away(a).total_cmp(&away(b))) else { return false };
            let shifts = |period: f64| if period > 0.0 { vec![-period, 0.0, period] } else { vec![0.0] };
            shifts(map.period[0])
                .iter()
                .any(|x| shifts(map.period[1]).iter().any(|y| drawn[j].holds(p + num::Vec2::new(*x, *y))))
        };
        let size: Vec<f64> = drawn.iter().map(|ring| ring.area().abs()).collect();
        let holders: Vec<Vec<usize>> =
            (0..count).map(|i| (0..count).filter(|&j| j != i && size[j] > size[i] && inside(i, j)).collect()).collect();
        for i in 0..count {
            let outer = holders[i].len().is_multiple_of(2);
            wrong[i] = (drawn[i].area() > 0.0) != outer;
            if outer {
                let holes = (0..count).filter(|&j| holders[j].len() == holders[i].len() + 1 && holders[j].contains(&i));
                areas.push([i].into_iter().chain(holes).collect());
            }
        }
        return Sorted { wrong, areas, unsure: false };
    }
    // Rings around the surface, from the lowest to the highest: between the first two is a face, and so on
    let axis = usize::from(drawn[around[0]].turns[0] == 0);
    let height = |i: usize| {
        let of = |p: &num::Vec2| if axis == 0 { p.y } else { p.x };
        drawn[i].at.iter().map(of).sum::<f64>() / drawn[i].at.len() as f64
    };
    let mut order = around.clone();
    order.sort_by(|a, b| height(*a).total_cmp(&height(*b)));
    // The face lies on the left: above a ring that goes along u, and below one that goes along v, where v is the way up
    let mut say = |i: usize, below: bool| {
        let turn = drawn[i].turns[axis];
        wrong[i] = (turn > 0) != (below == (axis == 0));
    };
    if order.len() == 1 {
        let tips = crate::faces::tips(surface);
        // With a tip at each end nobody knows which one belongs to the face
        if let Some(tip) = tips.first().filter(|tip| tips.iter().all(|t| (t.point - tip.point).length() < LEAST)) {
            let tip = map.place(tip.point, None);
            say(order[0], height(order[0]) < if axis == 0 { tip.y } else { tip.x });
        }
        return Sorted { wrong: holes_too(drawn, wrong), areas: vec![(0..count).collect()], unsure: false };
    }
    for (place, &i) in order.iter().enumerate() {
        say(i, place % 2 == 0);
    }
    let wrong = holes_too(drawn, wrong);
    for pair in order.chunks(2) {
        areas.push(pair.to_vec());
    }
    for i in (0..count).filter(|i| !around.contains(i)) {
        let own = height(i);
        let at = areas.iter().position(|pair| pair.len() > 1 && height(pair[0]) < own && own < height(pair[1]));
        areas[at.unwrap_or(0)].push(i);
    }
    Sorted { wrong, areas, unsure: false }
}

/// Whether an outline with a seam runs the wrong way around, on a ball or a whole ring. `None` where that cannot be told.
fn beside_seam(map: &Map, ring: &Drawn) -> Option<bool> {
    if !ring.runs_around() {
        return (map.period[1] > 0.0).then(|| ring.area() < 0.0);
    }
    // On a ball the seam ends in a pole, and the face lies around that one
    let quarter = std::f64::consts::FRAC_PI_2 * map.scale[1];
    let at = |pole: f64| ring.at.iter().any(|p| (p.y - pole * quarter).abs() < 1e-6 * map.scale[1]);
    let north = match (at(1.0), at(-1.0)) {
        (true, false) => true,
        (false, true) => false,
        _ => return None,
    };
    (map.period[1] == 0.0).then_some((ring.turns[0] > 0) != north)
}

/// Beside rings that run around the surface all others are holes, which run clockwise.
fn holes_too(drawn: &[Drawn], mut wrong: Vec<bool>) -> Vec<bool> {
    for (i, ring) in drawn.iter().enumerate() {
        if !ring.runs_around() {
            wrong[i] = ring.area() > 0.0;
        }
    }
    wrong
}

/// Turns the outlines that run the wrong way, and makes a face of each area that hangs together.
pub(super) fn direct(soup: &mut Soup) -> Result<()> {
    let mut result = Vec::with_capacity(soup.patches.len());
    for mut patch in std::mem::take(&mut soup.patches) {
        if patch.rings.is_empty() {
            result.push(patch);
            continue;
        }
        let surface = patch.surface.clone();
        let map = Map::new(&surface, &patch.near());
        let drawn: Vec<Drawn> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
        let sorted = sorted(&map, &surface, &drawn);
        for (ring, wrong) in patch.rings.iter_mut().zip(&sorted.wrong) {
            if *wrong {
                ring.turn();
            }
        }
        patch.unsure = sorted.unsure;
        let open = matches!(surface, Surface::Cylinder { .. });
        for area in sorted.areas {
            if open && area.iter().filter(|i| drawn[**i].runs_around()).count() == 1 {
                return Err(Error::refused(format!(
                    "heal: face {} runs around a cylinder and has a border on one side only, at {}",
                    patch.face,
                    spot(drawn[area[0]].points[0])
                )));
            }
            let rings = area.iter().map(|i| patch.rings[*i].clone()).collect();
            result.push(Patch { rings, ..patch.clone() });
        }
    }
    soup.patches = result;
    Ok(())
}
