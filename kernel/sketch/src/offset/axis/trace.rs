// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Follows the ball around the borders of an area, and finds where it leaves one side for another.

use super::site::{Joint, Shape, Site, ball};
use num::{Error, Result, Vec3};
use std::collections::HashMap;

/// Centres that are nearer to each other than this, in millimetres, are one node.
const SAME: f64 = 1e-6;
/// Keeps a node from moving where the sites say nothing about its place.
const SOFT: f64 = 1e-10;
/// So near to the ends of a side, as a part of it, is asked what the ball touches there.
const BESIDE: f64 = 1e-9;
/// The same at a corner that points outwards, where the ball has no size.
const TIP: f64 = 1e-6;
/// Into so many places a side is divided at first, and so often that is doubled.
const PLACES: usize = 8;
const ROUNDS: u32 = 6;

/// The ball touches the same two sites while it rolls along one of them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Roll {
    pub site: usize,
    pub from: f64,
    pub to: f64,
    pub partner: usize,
}

/// A line of the axis, seen from both of its sides. Both views run from the first node to the second.
pub(super) struct Link {
    pub views: [Roll; 2],
    pub nodes: [usize; 2],
}

pub(super) struct Trace {
    /// Centre and radius.
    pub nodes: Vec<(Vec3, f64)>,
    pub links: Vec<Link>,
}

/// The axis of an area with so many borders. No ball in it is larger than `most`.
pub(super) fn trace(sites: &[Site], borders: usize, most: f64) -> Result<Trace> {
    let mut seeds: Vec<Vec<f64>> = vec![Vec::new(); sites.len()];
    for round in 0..ROUNDS {
        let count = PLACES << round;
        let mut nodes: Vec<(Vec3, f64)> = Vec::new();
        let mut rolls = Vec::new();
        for site in 0..sites.len() {
            rolls.extend(around(sites, site, most, count, &seeds[site], &mut nodes));
        }
        // Each line of the axis has to be seen from both of its sides, and in one piece it has as many rounds as the area
        // has holes.
        if let Some(links) = paired(&rolls) {
            let mut used: Vec<usize> = links.iter().flat_map(|link| link.nodes).collect();
            used.sort_unstable();
            used.dedup();
            let count = if links.is_empty() { nodes.len() } else { used.len() };
            if count + borders == links.len() + 2 {
                settled(sites, &links, &mut nodes);
                return Ok(Trace { nodes, links });
            }
        }
        for (roll, _) in rolls {
            for u in [roll.from, (roll.from + roll.to) / 2.0, roll.to] {
                let centre = ball(sites, roll.site, u, most).centre;
                seeds[roll.partner].push(sites[roll.partner].nearest(centre).1);
            }
        }
    }
    Err(Error::broken("the two sides of the middle line of an area do not agree"))
}

/// One site from its start to its end, without the parts in which the ball stands still.
fn around(
    sites: &[Site],
    site: usize,
    most: f64,
    count: usize,
    seeds: &[f64],
    nodes: &mut Vec<(Vec3, f64)>,
) -> Vec<(Roll, [usize; 2])> {
    let own = &sites[site];
    let is_tip = |end: usize| matches!(own.shape, Shape::Piece(_)) && own.joints[end] == Joint::Outer;
    let partner = |u: f64| ball(sites, site, u, most).partner;
    let beside = |end: usize| if is_tip(end) { TIP } else { BESIDE };
    let (low, high) = (beside(0), 1.0 - beside(1));
    let mut places: Vec<f64> = (0..count).map(|i| (i as f64 + 0.5) / count as f64).collect();
    places.extend(seeds.iter().copied().filter(|&u| u > low && u < high));
    places.extend([low, high]);
    places.sort_by(f64::total_cmp);
    places.dedup();
    let looks: Vec<(f64, Option<usize>)> = places.into_iter().map(|u| (u, partner(u))).collect();
    // Where the partner changes, and to which.
    let mut changes = Vec::new();
    for pair in looks.windows(2) {
        between(&partner, pair[0], pair[1], &mut changes);
    }
    let mut node = |u: f64| {
        if (u == 0.0 && is_tip(0)) || (u == 1.0 && is_tip(1)) {
            return numbered(nodes, (own.at(u).0, 0.0), true);
        }
        let ball = ball(sites, site, u, most);
        numbered(nodes, (ball.centre, ball.radius), u == 0.0 || u == 1.0)
    };
    let mut stops = vec![(0.0, looks[0].1, node(0.0))];
    stops.extend(changes.into_iter().map(|(u, next)| (u, next, node(u))));
    stops.push((1.0, None, node(1.0)));
    let mut found: Vec<(Roll, [usize; 2])> = Vec::new();
    for pair in stops.windows(2) {
        let ((from, partner, first), (to, _, last)) = (pair[0], pair[1]);
        let Some(partner) = partner else { continue };
        if first == last {
            let middle = ball(sites, site, (from + to) / 2.0, most).centre;
            if (middle - nodes[first].0).length() < SAME {
                continue;
            }
        }
        // It may have touched a third site for a moment, in one place.
        match found.last_mut() {
            Some((before, ends)) if before.partner == partner && ends[1] == first => {
                (before.to, ends[1]) = (to, last);
            }
            _ => found.push((Roll { site, from, to, partner }, [first, last])),
        }
    }
    found
}

/// Moves each node to where all sites that meet there are equally far, as far as that can be told: one side alone sees
/// the place less exactly when two others go on nearly straight into each other.
fn settled(sites: &[Site], links: &[Link], nodes: &mut [(Vec3, f64)]) {
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for link in links {
        link.nodes.iter().for_each(|&node| around[node].extend(link.views.map(|view| view.site)));
    }
    for (node, mut touched) in nodes.iter_mut().zip(around) {
        touched.sort_unstable();
        touched.dedup();
        for _ in 0..3 {
            let (place, radius) = *node;
            let ways: Vec<Vec3> = touched.iter().map(|&site| place - sites[site].nearest(place).0).collect();
            if touched.len() < 2 || radius == 0.0 || ways.iter().any(|way| way.length() <= SAME) {
                break;
            }
            // The least squares of the differences to their middle.
            let part = 1.0 / ways.len() as f64;
            let middle = ways.iter().map(|way| way.length()).sum::<f64>() * part;
            let way = ways.iter().fold(Vec3::ZERO, |sum, way| sum + *way * (part / way.length()));
            let (mut xx, mut xy, mut yy, mut to) = (SOFT, 0.0, SOFT, Vec3::ZERO);
            for one in &ways {
                let (off, by) = (one.length() - middle, *one / one.length() - way);
                (xx, xy, yy) = (xx + by.x * by.x, xy + by.x * by.y, yy + by.y * by.y);
                to = to - by * off;
            }
            let size = xx * yy - xy * xy;
            let step = Vec3::new(to.x * yy - to.y * xy, to.y * xx - to.x * xy, 0.0) / size;
            if step.length() > SAME {
                break;
            }
            *node = (place + step, middle + way.dot(step));
        }
    }
}

/// The number of the node at a place. One that was found at the end of a side is `sure`: a place where the ball goes from
/// one side to another gently is known less exactly.
fn numbered(nodes: &mut Vec<(Vec3, f64)>, place: (Vec3, f64), sure: bool) -> usize {
    let known = nodes.iter().position(|node| (node.0 - place.0).length() < SAME);
    match known {
        Some(known) if sure => nodes[known] = place,
        Some(_) => {}
        None => nodes.push(place),
    }
    known.unwrap_or(nodes.len() - 1)
}

/// Halves the way between two places until the partner changes at one place, and notes that with the new partner.
fn between(
    partner: &impl Fn(f64) -> Option<usize>,
    one: (f64, Option<usize>),
    other: (f64, Option<usize>),
    found: &mut Vec<(f64, Option<usize>)>,
) {
    if one.1 == other.1 {
        return;
    }
    let middle = (one.0 + other.0) / 2.0;
    if other.0 - one.0 < 1e-14 || middle <= one.0 || middle >= other.0 {
        found.push((other.0, other.1));
        return;
    }
    let middle = (middle, partner(middle));
    between(partner, one, middle, found);
    between(partner, middle, other, found);
}

/// Puts the two views of each line together. None when a view has no other one.
fn paired(rolls: &[(Roll, [usize; 2])]) -> Option<Vec<Link>> {
    let mut open: HashMap<(usize, usize, [usize; 2]), Vec<Roll>> = HashMap::new();
    let mut links = Vec::new();
    for &(roll, ends) in rolls {
        // Seen from the other side the walk runs the other way.
        let back = (roll.partner, roll.site, [ends[1], ends[0]]);
        if let Some(other) = open.get_mut(&back).and_then(Vec::pop) {
            let turned = Roll { from: other.to, to: other.from, ..other };
            links.push(Link { views: [roll, turned], nodes: ends });
        } else {
            open.entry((roll.site, roll.partner, ends)).or_default().push(roll);
        }
    }
    open.values().all(Vec::is_empty).then_some(links)
}
