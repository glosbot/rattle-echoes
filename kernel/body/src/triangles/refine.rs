// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Divides the net of a face until every limit holds, and evens it out.

use super::grid::TURN;
use super::net::{NONE, Net, before, next};
use super::wanted::{Fineness, Limits, size};
use crate::faces::sheet::Sheet;
use geom::Surface;
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::TAU;

/// The part of the distance that a net keeps to: a triangle is looked at in some places, and between them it can lie a
/// little farther from the surface.
const SAMPLED: f64 = 0.98;
/// So often a side may be turned instead of divided when it lies too far from the surface. The turned one can be the
/// better side for another reason, and then it would turn back for ever.
const ROUNDS_TO_TURN: usize = 12;
/// The most triangles of one face that is not a regular grid.
const MOST: usize = 12_000_000;
/// A triangle on the map is flat when its height is less than this part of its longest side.
const FLAT: f64 = 0.02;
/// A side is divided when it is so many times as long as it should be in an even net, and drawn together below.
const LONG: f64 = 1.36;
const SHORT: f64 = 0.62;
/// How often an even net is divided, drawn together and smoothed.
const ROUNDS: usize = 7;
/// Each round of dividing halves what does not hold, so far fewer are enough.
const ROUNDS_TO_HOLD: usize = 200;

/// What a face needs, with what is known about its surface.
pub(super) struct Wanted<'a> {
    pub fineness: &'a Fineness,
    pub limits: Limits,
    pub surface: &'a Surface,
    /// The number of the face, for the places that are to be finer.
    pub face: u32,
}

/// Whether the borders of the face are fine enough.
pub(super) enum Refined {
    /// The net is finished.
    Yes,
    /// The points of these borders have to lie closer first; each as its two ends.
    Closer(Vec<[u32; 2]>),
    /// Folds become more and more, however often they are divided: the surface itself is folded there.
    Folded,
}

impl Wanted<'_> {
    /// The longest side that the bend of the surface and the wishes for places allow at a point of the map.
    pub fn step(&self, net: &Net, dot: u32) -> f64 {
        let place = net.place(dot);
        // Sides may grow a little longer than their steps
        (0.75 * self.fineness.near(place, &[self.face], None)).min(self.by_bend(net, dot))
    }

    fn by_bend(&self, net: &Net, dot: u32) -> f64 {
        // The ring around the tip of a cone says how long sides are there
        if steep(self.surface).is_some() && net.dots[dot as usize].normal == Vec3::ZERO {
            return 0.75 * self.limits.longest;
        }
        let side = net.dots[dot as usize].side;
        let at = || net.sheet.parameters(net.at(side));
        step_by_bend(self.surface, &self.limits, net.place(dot), at)
    }

    /// Whether a side ends at the tip of a cone, where long thin triangles are the only ones that turn little enough.
    fn at_tip(&self, net: &Net, side: u32) -> bool {
        let is_tip = |dot: u32| net.dots[dot as usize].normal == Vec3::ZERO;
        (steep(self.surface).is_some() || matches!(net.sheet, Sheet::Fan(_))) && net.ends(side).into_iter().any(is_tip)
    }

    /// Whether a point in the middle of a side leaves no side shorter than the smallest.
    fn can_divide(&self, net: &Net, side: u32) -> bool {
        let smallest = self.limits.smallest;
        if smallest == 0.0 {
            return true;
        }
        let (far, turn) = net.way(side);
        if self.limits.is_short(net.length(side), far, turn) {
            return false;
        }
        let [a, b] = net.ends(side).map(|dot| net.place(dot));
        let middle = (a + b) * 0.5;
        let clear = |side: u32| side == NONE || size(net.place(net.from(before(side))) - middle) >= smallest;
        clear(side) && clear(net.beyond(side))
    }

    /// How many times as long as allowed a side is, or how many times too far away or bent too much. Above 1 it has to
    /// be divided.
    fn excess(&self, net: &Net, side: u32, off: &mut f64) -> f64 {
        let length = net.length(side);
        *off = 0.0;
        if !self.can_divide(net, side) {
            return 0.0;
        }
        let mut most = length / self.limits.longest;
        if !self.fineness.finer.is_empty() {
            // The steps of an even net are wishes, and those near a place are limits
            let steps = net.ends(side).map(|dot| match self.fineness.slope() {
                None => net.dots[dot as usize].step,
                Some(_) => self.fineness.near(net.place(dot), &[self.face], None),
            });
            most = most.max(length / steps[0].max(steps[1]));
        }
        if self.limits.steps.is_none() || matches!(self.surface, Surface::Spline(_)) {
            let (far, turn) = net.way(side);
            *off = far;
            most = most.max(far / (self.limits.distance * SAMPLED)).max(turn / (self.limits.angle * (1.0 + 1e-9)));
        } else if let Some(radius) = radius(self.surface) {
            let (_, turn) = net.way(side);
            most = most.max(turn / (self.limits.turn(radius, 1.0, true) * (1.0 + 1e-9)));
        }
        if self.fineness.ratio.is_finite() && !self.at_tip(net, side) {
            // The height above a side is what the triangle has for its length
            for side in [side, net.beyond(side)].into_iter().filter(|side| *side != NONE) {
                let corners = [side, next(side), before(side)].map(|side| net.place(net.from(side)));
                let (to, on) = (corners[1] - corners[0], corners[2] - corners[0]);
                let height = size(to.cross(on)) / length.max(f64::MIN_POSITIVE);
                let longest = net.length(next(side)).max(net.length(before(side))) <= length * (1.0 + 1e-9);
                if longest {
                    most = most.max(length / height.max(f64::MIN_POSITIVE) / self.fineness.ratio);
                }
            }
        }
        most
    }
}

/// How long a side may be in every direction at a place where the surface bends like this; `at` gives the parameters there.
pub(super) fn step_by_bend(surface: &Surface, limits: &Limits, place: Vec3, at: impl Fn() -> [f64; 2]) -> f64 {
    // The middle of an even triangle lies four thirds as far away as those of its sides
    let round = |radius: f64, share: f64| 2.0 * radius * (limits.turn(radius, share, true) * 0.5).sin();
    let step = match surface {
        Surface::Plane { .. } => f64::INFINITY,
        Surface::Cylinder { radius, .. } => round(*radius, 1.0),
        Surface::Cone { frame, half_angle, .. } => {
            let away = place - frame.origin;
            let around = size(away - frame.z * away.dot(frame.z));
            round((around / half_angle.cos()).max(1e-6), 1.0)
        }
        Surface::Sphere { radius, .. } => round(*radius, 0.7),
        Surface::Torus { frame, major, minor } => {
            // Close to the axis the way around it bends more than the tube does
            let away = place - frame.origin;
            let out = size(away - frame.z * away.dot(frame.z));
            let around = out * minor / (out - major).abs().max(1e-6 * minor);
            round(around.clamp(1e-3 * minor, *minor), 0.7)
        }
        Surface::Spline(spline) => {
            let [u, v] = at();
            let d = spline.derivatives(u, v);
            let Some(normal) = d.u.cross(d.v).unit() else { return limits.longest };
            let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
            let (l, m, n) = (d.uu.dot(normal), d.uv.dot(normal), d.vv.dot(normal));
            let area = (e * g - f * f).max(f64::MIN_POSITIVE);
            let mean = (e * n - 2.0 * f * m + g * l) / (2.0 * area);
            let gauss = (l * n - m * m) / area;
            // Where one of the parameters shrinks to a point only the other one tells the bend
            let bend = if e.min(g) < 1e-8 * e.max(g) {
                if e > g { (l / e).abs() } else { (n / g).abs() }
            } else {
                mean.abs() + (mean * mean - gauss).max(0.0).sqrt()
            };
            if bend > 1e-9 { round(1.0 / bend, 0.7) } else { f64::INFINITY }
        }
    };
    step.max(limits.smallest).min(0.75 * limits.longest)
}

/// How far from the axis a point is that lies one away from the tip of a surface that runs around it; `None` without a tip.
fn steep(surface: &Surface) -> Option<f64> {
    match surface {
        Surface::Cone { half_angle, .. } => Some(half_angle.sin().abs()),
        Surface::Torus { major, minor, .. } if major < minor => Some((1.0 - (major / minor) * (major / minor)).sqrt()),
        _ => None,
    }
}

/// A free surface can come to a point like a cone. Its tip has no normal then, and sides that end there turn by nothing.
fn pointed_tip(net: &mut Net, wanted: &Wanted) {
    if !matches!((&net.sheet, wanted.surface), (Sheet::Fan(_), Surface::Spline(_))) {
        return;
    }
    let tips = (0..3 * net.tiles.len() as u32).filter(|side| net.at(*side) == Vec2::ZERO).map(|side| net.from(side));
    let Some(tip) = tips.min() else { return };
    let mut around: Vec<Vec3> = Vec::new();
    for side in 0..3 * net.tiles.len() as u32 {
        if net.from(side) == tip {
            // Very close to the tip, on the way to each neighbour
            for other in [next(side), before(side)] {
                around.extend(net.sheet.point(net.at(other) * 1e-3).1);
            }
        }
    }
    let turn = |a: &Vec3, b: &Vec3| size(a.cross(*b)).atan2(a.dot(*b));
    if around.iter().any(|a| around.iter().any(|b| turn(a, b) > 0.25 * wanted.limits.angle)) {
        // On a border the sides beside it lead away from the tip; inside of the face it needs a ring
        let on_border = (0..3 * net.tiles.len() as u32).any(|side| net.beyond(side) == NONE && net.from(side) == tip);
        if on_border {
            net.dots[tip as usize].normal = Vec3::ZERO;
        } else {
            around_tip(net, wanted, 1.0);
        }
    }
}

/// The radius with which a round surface bends the most.
fn radius(surface: &Surface) -> Option<f64> {
    match surface {
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => Some(*radius),
        Surface::Torus { minor, .. } => Some(*minor),
        Surface::Cone { radius, .. } => Some(radius.abs().max(1e-6)),
        _ => None,
    }
}

/// Divides and evens out until every limit holds.
pub(super) fn refine(net: &mut Net, wanted: &Wanted) -> Result<Refined> {
    net.open_out();
    let mut waiting: Vec<u32> = (0..3 * net.tiles.len() as u32).filter(|side| net.beyond(*side) > *side).collect();
    let first = |net: &Net, dot: u32| {
        let step = wanted.fineness.near(net.place(dot), &[wanted.face], None);
        step.min(wanted.limits.longest)
    };
    if let Some(steep) = steep(wanted.surface) {
        net.even_out(&mut waiting, wanted.limits.distance);
        around_tip(net, wanted, steep);
        waiting = (0..3 * net.tiles.len() as u32).filter(|side| net.beyond(*side) > *side).collect();
    }
    if matches!(wanted.surface, Surface::Spline(_)) {
        net.even_out(&mut waiting, wanted.limits.distance);
        pointed_tip(net, wanted);
        waiting = (0..3 * net.tiles.len() as u32).filter(|side| net.beyond(*side) > *side).collect();
    }
    net.even_out(&mut waiting, wanted.limits.distance);
    match wanted.fineness.slope() {
        None => {
            for dot in 0..net.dots.len() as u32 {
                net.dots[dot as usize].step = first(net, dot);
            }
        }
        Some(slope) => even(net, wanted, slope)?,
    }
    hold(net, wanted)
}

/// Puts a ring of points around the tip of a cone that lies in the face or on its border. Between the ring and the tip
/// there are only triangles as narrow as the angle allows; without it ever smaller ones would crowd towards the tip.
fn around_tip(net: &mut Net, wanted: &Wanted, steep: f64) {
    if let (Sheet::Slice(_), Surface::Torus { frame, .. }) = (&net.sheet, wanted.surface) {
        // A slice ends in both tips, on its border
        for dot in &mut net.dots {
            let away = dot.place - frame.origin;
            if size(away - frame.z * away.dot(frame.z)) < 1e-6 {
                dot.normal = Vec3::ZERO;
            }
        }
    }
    if !matches!(net.sheet, Sheet::Fan(_)) {
        return;
    }
    let mut tip = None;
    let mut nearest = f64::INFINITY;
    let mut borders = Vec::new();
    for side in 0..3 * net.tiles.len() as u32 {
        let at = net.at(side);
        if at == Vec2::ZERO {
            tip = Some(net.from(side));
        }
        if net.beyond(side) == NONE {
            let to = net.at(next(side));
            if at != Vec2::ZERO && to != Vec2::ZERO {
                let way = to - at;
                let part = (-at.dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
                let foot = at + way * part;
                // Those that run straight to the tip do not go around it
                if at.cross(to).abs() > 1e-6 * at.dot(at).max(to.dot(to)) {
                    nearest = nearest.min(foot.dot(foot).sqrt());
                }
            }
            borders.push((at, to));
        }
    }
    let Some(tip) = tip else { return };
    net.dots[tip as usize].normal = Vec3::ZERO;
    // On the map a point is as far from the tip as from the axis. Inside of this radius only the angle counts
    let limits = &wanted.limits;
    let by_distance = 0.5 * limits.distance / (1.0 - (limits.angle * 0.5).min(1.5).cos()).max(1e-12);
    let near = wanted.fineness.near(net.place(tip), &[wanted.face], None).min(limits.longest);
    let radius = (0.5 * nearest).min(by_distance).min(0.7 * near * steep);
    if !(radius.is_finite() && radius > 1e-3) {
        return;
    }
    let turn = limits.turn(radius, 1.0, true);
    let count = (TAU / turn - 1e-9).ceil().max(5.0);
    if count > 1e5 {
        return;
    }
    let first = net.dots.len() as u32;
    for i in 0..count as u32 {
        let (sin, cos) = (TAU * f64::from(i) / count).sin_cos();
        let at = Vec2::new(cos, sin) * radius;
        let close = borders.iter().any(|(a, b)| {
            let way = *b - *a;
            let part = ((at - *a).dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            let away = at - (*a + way * part);
            away.dot(away).sqrt() < 0.4 * radius * TAU / count
        });
        if !close {
            net.insert(at, net.sheet.point(at).0);
        }
    }
    // Only the ring and the borders hang on the tip, and that stays so
    let mut around = Vec::new();
    for _ in 0..net.tiles.len() {
        net.ring(tip, &mut around);
        let other = |side: u32| net.from(next(side));
        let on_ring = |dot: u32| dot >= first || size(net.place(dot) - net.place(tip)) * steep < radius;
        let Some((side, _)) = around.iter().find(|(side, _)| !on_ring(other(*side)) && net.can_turn(*side)) else {
            break;
        };
        net.turn(*side);
    }
    net.tip = tip;
}

/// The sides between two triangles, each once, that `asks` gives a number above 0, the largest first.
fn sides(net: &Net, mut asks: impl FnMut(u32) -> f64) -> Vec<(f64, u32, [u32; 2])> {
    let mut found = Vec::new();
    for side in 0..3 * net.tiles.len() as u32 {
        if net.is_there(side / 3) && net.beyond(side) != NONE && net.beyond(side) > side {
            let order = asks(side);
            if order > 0.0 {
                found.push((order, side, net.ends(side)));
            }
        }
    }
    found.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    found
}

fn not_too_many(net: &Net, face: u32) -> Result<()> {
    if net.tiles.len() > MOST {
        return Err(Error::limit(format!("face {face} is no regular grid and needs more than {MOST} triangles")));
    }
    Ok(())
}

/// Divides what does not hold the limits.
fn hold(net: &mut Net, wanted: &Wanted) -> Result<Refined> {
    let most = wanted.limits.distance * SAMPLED;
    let mut waiting = Vec::new();
    // Folds in the last round, and for how many rounds they have grown
    let (mut folds, mut grown) = (0, 0);
    for round in 0..=ROUNDS_TO_HOLD {
        let mut closer: Vec<[u32; 2]> = Vec::new();
        let mut off = 0.0;
        let bad = sides(net, |side| if wanted.excess(net, side, &mut off) > 1.0 { net.length(side) } else { 0.0 });
        let mut divided = 0;
        for (_, side, ends) in bad {
            if !net.is_there(side / 3) || net.ends(side) != ends || net.beyond(side) == NONE {
                continue;
            }
            // It may have been settled from the other side meanwhile
            if wanted.excess(net, side, &mut off) <= 1.0 {
                continue;
            }
            if round < ROUNDS_TO_TURN && off > most && net.turn_closer(side, off) {
                let other = net.beyond(before(side));
                waiting.extend([3 * (side / 3), 3 * (side / 3) + 1]);
                if other != NONE {
                    waiting.push(3 * (other / 3));
                }
                net.even_out(&mut waiting, most);
                divided += 1;
                continue;
            }
            let side = flat_or(net, side);
            if net.beyond(side) == NONE {
                closer.push(net.ends(side).map(|dot| net.dots[dot as usize].number));
                continue;
            }
            divide(net, wanted, side, &mut waiting, most);
            divided += 1;
        }
        if round == 0 && wanted.limits.steps.is_none() {
            closer.extend(borders_off(net, wanted));
        }
        // The sides are fine. The middle of a triangle may still be off
        if divided == 0 && closer.is_empty() && wanted.limits.steps.is_none() {
            for tile in 0..net.tiles.len() as u32 {
                if !net.is_there(tile) || net.middle(tile, most) <= most {
                    continue;
                }
                // Between straight sides and steps that are as short as they may be nothing can be done
                let settled = |side: u32| {
                    let (far, turn) = net.way(side);
                    far < 1e-9 && turn < 1e-6 || wanted.limits.is_short(net.length(side), far, turn)
                };
                if wanted.limits.smallest > 0.0 && (0..3).all(|k| settled(3 * tile + k)) {
                    continue;
                }
                let sides = (0..3).map(|k| 3 * tile + k).filter(|side| wanted.can_divide(net, *side));
                let longest = sides.max_by(|a, b| net.length(*a).total_cmp(&net.length(*b)));
                let Some(longest) = longest else { continue };
                if net.beyond(longest) == NONE {
                    let dot = net.insert_middle(tile);
                    net.dots[dot as usize].step = wanted.fineness.near(net.place(dot), &[wanted.face], None);
                    let side = net.dots[dot as usize].side;
                    waiting.extend([before(side), next(side)]);
                    net.even_out(&mut waiting, most);
                } else {
                    divide(net, wanted, longest, &mut waiting, most);
                }
                divided += 1;
            }
        }
        if divided == 0 && closer.is_empty() {
            divided = unfold(net, wanted, &mut waiting, &mut closer);
            grown = if divided > 50 && divided > folds + folds / 4 { grown + 1 } else { 0 };
            folds = divided;
            if grown > 3 {
                return Ok(Refined::Folded);
            }
        }
        not_too_many(net, wanted.face)?;
        if !closer.is_empty() {
            return Ok(Refined::Closer(closer));
        }
        if divided == 0 {
            return Ok(Refined::Yes);
        }
        if round == ROUNDS_TO_HOLD {
            break;
        }
    }
    Err(Error::limit(format!("a face does not come within the limits after {ROUNDS_TO_HOLD} rounds of dividing")))
}

/// Draws a point into the neighbour that gives the best triangles, if any gives good ones.
fn vanish(net: &mut Net, dot: u32) -> bool {
    let mut ring = Vec::new();
    if !net.ring(dot, &mut ring) {
        return false;
    }
    let sides: Vec<u32> = ring.iter().map(|(side, _)| *side).collect();
    [0.3, 0.1, 0.01, 1e-6]
        .into_iter()
        .any(|least| sides.iter().any(|side| net.draw_in(*side, f64::INFINITY, least, &mut ring)))
}

/// The sides on the borders that lie too far from this face or along which it turns too much: an edge is divided by its own
/// bend and that of the faces beside it, which can change on the way.
fn borders_off(net: &Net, wanted: &Wanted) -> Vec<[u32; 2]> {
    let mut found = Vec::new();
    for side in 0..3 * net.tiles.len() as u32 {
        if !net.is_there(side / 3) || net.beyond(side) != NONE {
            continue;
        }
        let (far, turn) = net.way(side);
        if wanted.limits.is_short(net.length(side), far, turn) {
            continue;
        }
        if far > (1.0 + 1e-6) * wanted.limits.distance || turn > TURN * wanted.limits.angle {
            found.push(net.ends(side).map(|dot| net.dots[dot as usize].number));
        }
    }
    found
}

/// Mends triangles that look the wrong way: three places in a row on the map can lie bent in space. One of their sides is
/// turned, or the longest divided.
fn unfold(net: &mut Net, wanted: &Wanted, waiting: &mut Vec<u32>, closer: &mut Vec<[u32; 2]>) -> usize {
    let most = wanted.limits.distance;
    let mut mended = 0;
    for tile in 0..net.tiles.len() as u32 {
        if !net.is_there(tile) || !net.is_folded(net.tiles[tile as usize].dots) {
            continue;
        }
        let mut sides = [0, 1, 2].map(|k| 3 * tile + k);
        sides.sort_by(|a, b| net.length(*b).total_cmp(&net.length(*a)));
        mended += 1;
        if sides.into_iter().any(|side| net.unfold(side)) {
            continue;
        }
        // A point too close to a border may lie beyond the straight way between two points there
        let free = net.tiles[tile as usize].dots.into_iter().filter(|dot| !net.dots[*dot as usize].fixed);
        if free.collect::<Vec<u32>>().into_iter().any(|dot| vanish(net, dot)) {
            continue;
        }
        if net.beyond(sides[0]) == NONE {
            closer.push(net.ends(sides[0]).map(|dot| net.dots[dot as usize].number));
        } else {
            divide(net, wanted, sides[0], waiting, most);
        }
    }
    mended
}

/// In a flat triangle beside a side its longest side is divided instead: where a surface bends to both sides, a long way
/// can be close to it while its parts are not, and dividing the parts brings back the same triangle, flatter each time.
fn flat_or(net: &Net, side: u32) -> u32 {
    for side in [side, net.beyond(side)] {
        let t = &net.tiles[side as usize / 3];
        let ways = [0, 1, 2].map(|k| t.at[(k + 1) % 3] - t.at[k]);
        let squares = ways.map(|way| way.dot(way));
        let own = side as usize % 3;
        let longest = (0..3).fold(own, |best, k| if squares[k] > squares[best] * 1.000001 { k } else { best });
        if longest != own && ways[0].cross(ways[1]).abs() < FLAT * squares[longest] {
            return side - own as u32 + longest as u32;
        }
    }
    side
}

/// Puts a point on a side and turns the sides around it where that is better.
fn divide(net: &mut Net, wanted: &Wanted, side: u32, waiting: &mut Vec<u32>, most: f64) -> u32 {
    let dot = net.divide(side);
    if wanted.fineness.slope().is_none() {
        let near = wanted.fineness.near(net.place(dot), &[wanted.face], None);
        net.dots[dot as usize].step = near.min(wanted.limits.longest);
    }
    let first = net.dots[dot as usize].side;
    let mut around = first;
    loop {
        waiting.push(next(around));
        around = net.beyond(before(around));
        if around == NONE || around == first {
            break;
        }
    }
    net.even_out(waiting, most);
    dot
}

/// Lets no point have a longer step than a neighbour with what `slope` adds on the way there.
fn grade(net: &mut Net, slope: f64) {
    for _ in 0..3 {
        let mut changed = false;
        for side in 0..3 * net.tiles.len() as u32 {
            if !net.is_there(side / 3) {
                continue;
            }
            let [a, b] = net.ends(side);
            let most = net.dots[a as usize].step + slope * net.length(side);
            for (to, most) in [(b, most), (a, net.dots[b as usize].step + slope * net.length(side))] {
                if net.dots[to as usize].step > most * 1.001 {
                    net.dots[to as usize].step = most;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

/// Whether a border has a longer side beside this one, or one to which the middle of this side would come too close. The
/// points of a border are given, and dividing the shorter sides there makes ever thinner triangles, most of all where two
/// borders run into each other.
fn beside_longer(net: &Net, side: u32, length: f64) -> bool {
    [side, net.beyond(side)].into_iter().flat_map(|side| [next(side), before(side)]).any(|other| {
        if net.beyond(other) != NONE {
            return false;
        }
        let long = net.length(other);
        let [a, b, c] = [other, next(other), before(other)].map(|side| net.place(net.from(side)));
        // Half of the height would be left
        long > length || size((b - a).cross(c - a)) < 0.6 * long * long
    })
}

/// An even net: its sides are about as long as the steps of its points, which change slowly from the borders inwards.
///
/// The way of Botsch and Kobbelt, "A remeshing approach to multiresolution modeling" (2004), on the exact surface:
/// divide what is too long, draw together what is too short, turn sides, move points to the middle of their neighbours.
fn even(net: &mut Net, wanted: &Wanted, slope: f64) -> Result<()> {
    let most = wanted.limits.distance;
    // Points on the borders have the steps that lie beside them there
    let mut own = vec![(0.0, 0); net.dots.len()];
    for side in 0..3 * net.tiles.len() as u32 {
        if net.beyond(side) == NONE {
            let length = net.length(side);
            for dot in net.ends(side) {
                let (sum, count) = &mut own[dot as usize];
                (*sum, *count) = (*sum + length, *count + 1);
            }
        }
    }
    for (dot, (sum, count)) in own.into_iter().enumerate() {
        let step = if count > 0 { sum / f64::from(count) } else { f64::INFINITY };
        net.dots[dot].step = step.min(wanted.step(net, dot as u32));
    }
    grade(net, slope);
    let mut waiting = Vec::new();
    let mut ring = Vec::new();
    let target = |net: &Net, side: u32| {
        let [a, b] = net.ends(side).map(|dot| net.dots[dot as usize].step);
        a.min(b)
    };
    let new_step = |net: &mut Net, dot: u32, ring: &mut Vec<(u32, Vec2)>| {
        let mut step = wanted.step(net, dot);
        net.ring(dot, ring);
        for (side, _) in ring.iter() {
            let other = net.dots[net.from(next(*side)) as usize].step;
            step = step.min(other + slope * net.length(*side));
        }
        net.dots[dot as usize].step = step;
    };
    for round in 0..ROUNDS + 1 {
        // First everything that is much too long, later each time what is a little too long
        for _ in 0..40 {
            let long = sides(net, |side| {
                let length = net.length(side);
                if length > LONG * target(net, side) && !wanted.at_tip(net, side) && !beside_longer(net, side, length) {
                    length
                } else {
                    0.0
                }
            });
            let mut divided = 0;
            for (_, side, ends) in long {
                if !net.is_there(side / 3) || net.ends(side) != ends || net.beyond(side) == NONE || net.spoils(side) {
                    continue;
                }
                let dot = divide(net, wanted, side, &mut waiting, most);
                new_step(net, dot, &mut ring);
                divided += 1;
            }
            not_too_many(net, wanted.face)?;
            if divided == 0 {
                break;
            }
        }
        if round == ROUNDS {
            break;
        }
        // From the shortest side on
        let mut short = sides(net, |side| {
            let part = net.length(side) / target(net, side);
            if part < SHORT { 1.0 / part.max(1e-9) } else { 0.0 }
        });
        for (_, side, ends) in short.drain(..) {
            if !net.is_there(side / 3) || net.ends(side) != ends {
                continue;
            }
            let _ = net.draw_in(side, LONG, 0.25, &mut ring) || net.draw_in(net.beyond(side), LONG, 0.25, &mut ring);
        }
        waiting.extend((0..3 * net.tiles.len() as u32).filter(|s| net.is_there(s / 3) && net.beyond(*s) > *s));
        waiting.retain(|side| net.beyond(*side) != NONE);
        net.even_out(&mut waiting, most);
        for _ in 0..3 {
            for dot in 0..net.dots.len() as u32 {
                if net.dots[dot as usize].side != NONE {
                    net.relax(dot, &mut ring);
                }
            }
        }
        waiting.extend((0..3 * net.tiles.len() as u32).filter(|s| net.is_there(s / 3) && net.beyond(*s) > *s));
        waiting.retain(|side| net.beyond(*side) != NONE);
        net.even_out(&mut waiting, most);
        // Moved points can bend more or less
        if !matches!(net.sheet, Sheet::Flat(_)) || !wanted.fineness.finer.is_empty() {
            for dot in 0..net.dots.len() as u32 {
                if net.dots[dot as usize].side != NONE && !net.dots[dot as usize].fixed {
                    new_step(net, dot, &mut ring);
                }
            }
        }
    }
    Ok(())
}
