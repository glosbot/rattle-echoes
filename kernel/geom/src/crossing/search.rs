// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds all lines in which two surfaces cross.

use super::area::{Area, Side, TOUCH};
use super::borders::{Beside, OnBorders, beside_borders, on_borders};
use super::cells::{Cell, Cells, holds};
use super::known::{cut_known, known};
use super::meet::{Parts, Place, Third, closest, direction, place_quickly};
use super::pairs::{MOST, Pair, each};
use super::pieces::{cut, finished, locate, long, near, once, to_borders, touch_point};
use super::trace::{self, Tracer};
use super::{Crossing, Touch};
use crate::{Curve, Segment, Surface};
use num::Vec3;

/// Cells are not cut smaller than this, in millimetres: `TOUCH` would soon be as large as they are.
const SMALL: f64 = 3e-5;

/// Up to this far from a line on which the surfaces touch, places on both are no area that they share, in millimetres.
const WIDE: f64 = 0.1;

/// What is at most this far from a line on which the surfaces touch belongs to it, in millimetres. `Contact` is a line of
/// chords, up to 1e-4 mm beside the true one.
const BESIDE: f64 = 2e-4;

/// Below this sine of the angle between two surfaces nobody can tell on which side of each other they are: their places
/// are known to about 1e-10 mm, so that a crossing could lie 1e-6 mm and more beside the one that was found.
const LEAST: f64 = 1e-4;

/// Where two areas cross, with lines that are at most `tolerance` from the true ones. An error for surfaces that are none,
/// such as a ball without a radius; `Surface::check` says which.
pub fn surfaces(a: &Area, b: &Area, tolerance: f64) -> Result<Crossing, &'static str> {
    if !tolerance.is_finite() || tolerance < 1e-9 {
        return Err("the tolerance must be at least 1e-9 mm");
    }
    a.check()?;
    b.check()?;
    if let Some(known) = known(&a.surface, &b.surface) {
        return cut_known(known, a, b);
    }
    let (reach_a, reach_b) = match (a.reach(), b.reach()) {
        (None, None) => {
            let Some(reach) = both_endless(&a.surface, &b.surface) else {
                return Err("both surfaces go on without an end: give one of them borders");
            };
            (reach, reach)
        }
        (Some(reach), None) => (reach, reach),
        (None, Some(reach)) => (reach, reach),
        (Some(one), Some(two)) => (one, two),
    };
    let (Some(side_a), Some(side_b)) = (a.side(Some(reach_b)), b.side(Some(reach_a))) else {
        return Err("a surface has no end");
    };
    general(&side_a, &side_b, tolerance)
}

/// The box that holds the crossing of two endless cylinders whose axes are not parallel.
fn both_endless(a: &Surface, b: &Surface) -> Option<(Vec3, Vec3)> {
    let (Surface::Cylinder { frame: one, radius: r }, Surface::Cylinder { frame: two, radius: s }) = (a, b) else {
        return None;
    };
    let normal = one.z.cross(two.z);
    let square = normal.dot(normal);
    let along = (two.origin - one.origin).cross(two.z).dot(normal) / square;
    let middle = one.origin + one.z * along;
    // A place of the crossing is at most r + s from both axes together
    let far = (r + s) / square.sqrt() + r;
    let corner = Vec3::new(far, far, far);
    Some((middle - corner, middle + corner))
}

/// A line on which the surfaces touch, found before the search or in it.
struct Contact {
    points: Vec<Vec3>,
}

impl Contact {
    fn of(segment: &Segment) -> Contact {
        let spline = segment.to_spline();
        Contact { points: spline.facets(1e-4).into_iter().map(|t| spline.point(t)).collect() }
    }

    fn passes(&self, a: &Cell, b: &Cell) -> bool {
        let margin = 1.5e-4;
        let most = |x: Vec3, y: Vec3| Vec3::new(x.x.max(y.x), x.y.max(y.y), x.z.max(y.z));
        let low = most(a.low, b.low) - Vec3::new(margin, margin, margin);
        let high = -most(-a.high, -b.high) + Vec3::new(margin, margin, margin);
        self.points.windows(2).any(|pair| {
            let (p, way) = (pair[0], pair[1] - pair[0]);
            let mut from = 0.0f64;
            let mut to = 1.0f64;
            for (p, way, low, high) in
                [(p.x, way.x, low.x, high.x), (p.y, way.y, low.y, high.y), (p.z, way.z, low.z, high.z)]
            {
                if way == 0.0 {
                    if p < low || p > high {
                        return false;
                    }
                    continue;
                }
                let (first, second) = ((low - p) / way, (high - p) / way);
                from = from.max(first.min(second));
                to = to.min(first.max(second));
            }
            from <= to
        })
    }
}

/// The parts of a line that are no line on which the surfaces touch: rounding can make a trace run along one. It is cut
/// where it comes to such a line and where it leaves it.
fn beside_contacts(line: trace::Line, on_contact: &dyn Fn(Vec3) -> bool) -> Vec<trace::Line> {
    let on: Vec<bool> = line.nodes.iter().map(|node| node.sine < LEAST && on_contact(node.place.point)).collect();
    // A step belongs to the contact with both of its ends and its middle
    let steps: Vec<bool> = line
        .nodes
        .windows(2)
        .zip(on.windows(2))
        .map(|(ends, on)| on[0] && on[1] && on_contact(trace::between(&ends[0], &ends[1], 0.5).0))
        .collect();
    if !steps.contains(&true) {
        return vec![line];
    }
    let mut parts: Vec<Vec<trace::Node>> = Vec::new();
    for (i, _) in steps.iter().enumerate().filter(|(_, on)| !**on) {
        match parts.last_mut().filter(|_| i > 0 && !steps[i - 1]) {
            Some(part) => part.push(line.nodes[i + 1]),
            None => parts.push(vec![line.nodes[i], line.nodes[i + 1]]),
        }
    }
    // The last node of a closed line is its first one
    if line.closed && parts.len() > 1 && !steps[0] && !steps[steps.len() - 1] {
        let first = parts.remove(0);
        if let Some(last) = parts.last_mut() {
            last.extend(first.into_iter().skip(1));
        }
    }
    parts.into_iter().map(|nodes| trace::Line { nodes, closed: false }).collect()
}

/// How a cell of A lies on B, seen at nine places.
#[derive(PartialEq)]
enum Lies {
    On(Vec3),
    Off,
    /// All feet are on the border of the other side.
    Beside,
}

fn lies(cells: &Cells, cell: usize, net: &crate::SplineSurface, own: &Side, other: &Side, near: (f64, f64)) -> Lies {
    let [a, b, c, d] = cells.window(cell);
    let mut last = near;
    let mut on = None;
    // From the middle around it: most cells show there that they are apart
    for (i, j) in [(1, 1), (1, 0), (0, 0), (0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (2, 0)] {
        {
            let at = own.of_net(net, a + (b - a) * (0.03 + 0.47 * i as f64), c + (d - c) * (0.03 + 0.47 * j as f64));
            let p = own.surface.point(at.0, at.1);
            last = other.foot(p, last);
            let foot = other.to_window(last);
            let d = other.surface.derivatives(foot.0, foot.1);
            let gap = p - d.point;
            if !strictly_inside(other, foot, &d) {
                continue;
            }
            if gap.length() > TOUCH {
                return Lies::Off;
            }
            on = on.or(Some(p));
        }
    }
    on.map_or(Lies::Beside, Lies::On)
}

/// Nine places of a cell: how far each is from a line on which the surfaces touch, and how far A is there in front of B
/// or (negative) behind it. Without those whose foot is outside of the other side.
fn around_contact(
    of_a: bool,
    (cells, cell): (&Cells, usize),
    net: &crate::SplineSurface,
    own: &Side,
    other: &Side,
    near_foot: (f64, f64),
    contacts: &[&Contact],
) -> Vec<(f64, f64)> {
    let mut places = Vec::with_capacity(9);
    let [a, b, c, d] = cells.window(cell);
    let mut last = near_foot;
    for i in 0..9 {
        let (s, t) = (0.05 + 0.45 * (i / 3) as f64, 0.05 + 0.45 * (i % 3) as f64);
        let at = own.of_net(net, a + (b - a) * s, c + (d - c) * t);
        let p = own.surface.point(at.0, at.1);
        last = other.foot(p, last);
        let foot = other.to_window(last);
        let d = other.surface.derivatives(foot.0, foot.1);
        if let Some(normal) = d.u.cross(d.v).unit()
            && strictly_inside(other, foot, &d)
        {
            // Seen from B, A is in front when B is behind it, or before it when the normals are opposite
            let level = own.surface.normal(at.0, at.1).is_none_or(|own| own.dot(normal) >= 0.0);
            let sign = if of_a || !level { 1.0 } else { -1.0 };
            let away = contacts.iter().map(|contact| near(&contact.points, p)).fold(f64::INFINITY, f64::min);
            places.push((away, (p - d.point).dot(normal) * sign));
        }
    }
    places
}

/// Do the places around a line of contact show that the surfaces only come together there? Then their distance grows
/// with the square of the distance from that line, at much the same rate everywhere and to one side.
fn explained(places: &[(f64, f64)], small: bool) -> bool {
    let rates: Vec<f64> = places.iter().filter(|place| place.0 > 1e-3).map(|(x, d)| d / (x * x)).collect();
    let (Some(least), Some(most)) = (rates.iter().copied().reduce(f64::min), rates.iter().copied().reduce(f64::max))
    else {
        return small;
    };
    if least > 0.0 { most < 8.0 * least } else { most < 0.0 && least > 8.0 * most }
}

/// Is a place in the window and not on its border?
fn strictly_inside(side: &Side, at: (f64, f64), d: &crate::Derivatives) -> bool {
    let [low_u, high_u, low_v, high_v] = side.window;
    let inside =
        |around: bool, t: f64, low: f64, high: f64, way: Vec3| around || (t - low).min(high - t) * way.length() > TOUCH;
    inside(side.around[0] || side.endless[0], at.0, low_u, high_u, d.u)
        && inside(side.around[1] || side.endless[1], at.1, low_v, high_v, d.v)
}

/// A place a little beside its part of a surface, seen from the part in which it lies. `None` where the surfaces stay
/// just apart at a kink.
fn in_own_part(sides: (&Side, &Side), parts: Parts, found: Place, line: Vec3, size: f64) -> Option<Place> {
    let (mut parts, mut found) = (parts, found);
    for _ in 0..4 {
        let next = (sides.0.next_part(found.a, &parts.0), sides.1.next_part(found.b, &parts.1));
        if next.0.is_none() && next.1.is_none() {
            return Some(found);
        }
        if let Some((at, part)) = next.0 {
            (found.a, parts.0) = (at, part);
        }
        if let Some((at, part)) = next.1 {
            (found.b, parts.1) = (at, part);
        }
        found = place_quickly(sides, &parts, &found, Third::Plane(found.point, line), size)?;
    }
    None
}

/// The middle of the box that two cells share.
fn common_middle(a: &Cell, b: &Cell) -> Vec3 {
    let middle = |low: f64, other: f64, high: f64, last: f64| (low.max(other) + high.min(last)) * 0.5;
    Vec3::new(
        middle(a.low.x, b.low.x, a.high.x, b.high.x),
        middle(a.low.y, b.low.y, a.high.y, b.high.y),
        middle(a.low.z, b.low.z, a.high.z, b.high.z),
    )
}

fn general(a: &Side, b: &Side, tolerance: f64) -> Result<Crossing, &'static str> {
    let sides = (a, b);
    let borders = on_borders(sides)?;
    let ((net_a, mut cells_a), (net_b, mut cells_b)) = (a.cells(), b.cells());
    let size = {
        let diagonal = |cells: &Cells| (cells.get(0).high - cells.get(0).low).length();
        diagonal(&cells_a).min(diagonal(&cells_b))
    };
    let mut tracer = Tracer { sides, tolerance, size, stops: Vec::new() };
    let mut contacts: Vec<Contact> = borders.touching.iter().map(Contact::of).collect();
    let mut touching: Vec<trace::Line> = Vec::new();
    let mut seeds: Vec<Place> = Vec::new();
    let mut areas: Vec<Vec3> = Vec::new();
    let mut unclear: Vec<Vec3> = Vec::new();
    let mut tips: Vec<Vec3> = Vec::new();
    let mut spots: Vec<Vec3> = Vec::new();
    let mut settled = |pair: &Pair| {
        let (cell_a, cell_b) = (pair.a.0.get(pair.a.1), pair.b.0.get(pair.b.1));
        let in_both = |p: Vec3| holds(cell_a, p, TOUCH) && holds(cell_b, p, TOUCH);
        let (u, v) = pair.a.0.middle(pair.a.1);
        let at_a = a.of_net(&net_a, u, v);
        let (u, v) = pair.b.0.middle(pair.b.1);
        let at_b = b.of_net(&net_b, u, v);
        let point = a.surface.point(at_a.0, at_a.1);
        let start = Place { point, a: at_a, b: at_b };
        if pair.simple {
            if let Some(line) = pair.line {
                let middle = common_middle(cell_a, cell_b);
                let parts = (a.part(at_a), b.part(at_b));
                let found = place_quickly(sides, &parts, &start, Third::Plane(middle, line), 1.5 * pair.size);
                if let Some(found) = found
                    && in_both(found.point)
                    && a.in_part(found.a, &parts.0)
                    && b.in_part(found.b, &parts.1)
                {
                    seeds.extend(in_own_part(sides, parts, found, line, pair.size));
                    return true;
                }
            }
            // A line that only clips the corners of these cells is found in their neighbours
            return pair.size < SMALL;
        }
        if pair.size < 1e-3 && tracer.stops.iter().any(|stop| in_both(stop.place.point)) {
            return true;
        }
        if !pair.calm {
            // The tip of a cone stays pointed in the smallest cell
            let point = common_middle(cell_a, cell_b);
            if pair.size < SMALL && tips.iter().all(|&p| (p - point).length() > 1e-3) {
                tips.push(point);
            }
            return pair.size < SMALL;
        }
        // What the cuts of a few rounds have in common is looked at once
        if !pair.depth.is_multiple_of(4) && pair.size >= SMALL {
            return false;
        }
        let passing: Vec<&Contact> = contacts.iter().filter(|contact| contact.passes(cell_a, cell_b)).collect();
        let on = match lies(pair.a.0, pair.a.1, &net_a, a, b, at_b) {
            Lies::On(p) => Some(p),
            Lies::Off => None,
            Lies::Beside => match lies(pair.b.0, pair.b.1, &net_b, b, a, at_a) {
                Lies::On(p) => Some(p),
                _ => None,
            },
        };
        if let Some(p) = on {
            // Beside a place or a line on which they touch, the surfaces stay together for a little
            if pair.size > if passing.is_empty() { 0.02 } else { WIDE } {
                areas.push(p);
            } else if passing.is_empty() {
                spots.push(p);
            }
            return true;
        }
        if !passing.is_empty() {
            let mut places = around_contact(true, pair.a, &net_a, a, b, at_b, &passing);
            places.extend(around_contact(false, pair.b, &net_b, b, a, at_a, &passing));
            if pair.size < 2e-3 || explained(&places, pair.size < 0.05 * size) {
                return true;
            }
        }
        if let Some(found) = closest(sides, &start, 1.5 * pair.size)
            && tracer.touches(&found)
            && in_both(found.place.point)
        {
            let known = tracer.stops.iter().any(|stop| (stop.place.point - found.place.point).length() < 1e-4)
                || passing.iter().any(|contact| near(&contact.points, found.place.point) < BESIDE);
            if !known && found.bends[1].abs() <= 1e-3 * found.bends[0].abs() {
                let line = tracer.touch_line(&found);
                if line.nodes.len() > 2 && long(&line.nodes) > 1e-3 {
                    let segment = {
                        let (spline, places) = trace::spline(&line.nodes);
                        Segment { curve: Curve::Spline(spline.into()), start: 0.0, end: places[places.len() - 1] }
                    };
                    contacts.push(Contact::of(&segment));
                    touching.push(line);
                    return true;
                }
            }
            if !known {
                tracer.stops.push(found);
            }
        }
        if pair.size < SMALL {
            if unclear.iter().all(|&p| (p - point).length() > 1e-3) {
                unclear.push(point);
            }
            return unclear.len() < 1000;
        }
        false
    };
    let angle = |x: Vec3, y: Vec3| x.cross(y).length().min(1.0).asin();
    // Beside a line at a small angle the surfaces stay within `TOUCH` for a while: that is no reason to search there
    let ended = each(&mut cells_a, &mut cells_b, &angle, 1e-9, MOST, &mut settled);
    ended?;

    // Where a touching place is the top of a hill, the tiny loop that rounding can leave there is no line
    let on_a_top = |p: Vec3| {
        tracer.stops.iter().any(|stop| {
            let [k1, k2] = stop.bends;
            k1 * k2 > 0.0 && (stop.place.point - p).length() < (4.0 * TOUCH / k2.abs()).sqrt()
        })
    };
    let mut lines: Vec<trace::Line> = Vec::new();
    let mut points: Vec<Place> = Vec::new();
    let on_contact = |p: Vec3| contacts.iter().any(|contact| near(&contact.points, p) <= BESIDE);
    let level = |place: &Place| {
        let parts = (a.part(place.a), b.part(place.b));
        direction(sides, &parts, place).is_none_or(|(_, sine)| sine < LEAST)
    };
    for seed in borders.seeds.iter().chain(&seeds) {
        if on_a_top(seed.point)
            || on_contact(seed.point) && level(seed)
            || lines.iter().any(|line| tracer.find(line, seed).is_some())
        {
            continue;
        }
        match tracer.line(seed) {
            Some((line, lost)) => {
                let known = |p: Vec3| tips.iter().any(|&tip| (tip - p).length() < 1e-4) || on_contact(p);
                unclear.extend(lost.filter(|&p| !known(p)));
                for line in beside_contacts(line, &on_contact) {
                    if line.nodes.iter().all(|node| node.sine < LEAST) {
                        unclear.push(line.nodes[line.nodes.len() / 2].place.point);
                    } else {
                        lines.push(line);
                    }
                }
            }
            None => points.push(*seed),
        }
    }
    for (at, way, far) in beside_borders(sides, &borders) {
        let parts = (a.part(at.a), b.part(at.b));
        let on_line = place_quickly(sides, &parts, &at, Third::Plane(at.point, way), far)
            .filter(|place| tracer.within(place, &parts));
        if let Some(seed) = on_line
            && !lines.iter().any(|line| tracer.find(line, &seed).is_some())
            && let Some((line, lost)) = tracer.line(&seed)
        {
            unclear.extend(lost);
            lines.push(line);
        }
    }
    let mut result = Crossing { lines: Vec::new(), touches: Vec::new(), unclear };
    let cuts = borders.places.clone();
    let pieces: Vec<trace::Line> = lines
        .iter()
        .flat_map(|line| cut(&tracer, line, &cuts, &borders, &|line, place| tracer.find(line, place)))
        .collect();
    for piece in &once(&tracer, pieces) {
        if !piece.closed && long(&piece.nodes) <= 10.0 * TOUCH {
            // It only clips a corner of the borders
            touch_point(&mut result.touches, piece.nodes[piece.nodes.len() / 2].place.point);
            continue;
        }
        result.lines.push(finished(piece));
        for node in [&piece.nodes[0], &piece.nodes[piece.nodes.len() - 1]] {
            if !piece.closed && node.sine < 1e-4 {
                touch_point(&mut result.touches, node.place.point);
            }
        }
    }
    let mut known: Vec<Beside> = Vec::new();
    for beside in &borders.along {
        beside.add_to(sides, &mut known, &mut result);
    }
    // Places in which only a corner or a turn of a border meets the other surface
    for place in points {
        let known = lines.iter().any(|line| tracer.find(line, &place).is_some()) || on_contact(place.point);
        if !known && a.holds(place.a, place.point) && b.holds(place.b, place.point) {
            touch_point(&mut result.touches, place.point);
        }
    }
    // Beside a line on which they touch the surfaces stay together for a while, too. Not every such line was known when
    // the search came by
    let beside = |p: Vec3, far: f64| contacts.iter().any(|contact| near(&contact.points, p) <= far);
    areas.retain(|&p| !beside(p, WIDE) && a.holds(a.find(p), p) && b.holds(b.find(p), p));
    // Beside a line at a small angle the surfaces stay together for a while
    spots.retain(|&p| lines.iter().all(|line| locate(line, p, 0.02).is_none()) && !beside(p, 0.02));
    for p in apart(sides, &areas, tracer.stops.iter().map(|stop| stop.place.point).chain(tips).chain(spots)) {
        touch_point(&mut result.touches, p);
    }
    // A single place on a line on which they touch says nothing new
    result.touches.retain(|touch| !matches!(touch, Touch::Point(p) if on_contact(*p)));
    for line in &touching {
        let line = to_borders(line, &cuts);
        for piece in cut(&tracer, &line, &cuts, &OnBorders::default(), &|line, place| locate(line, place.point, 1e-5)) {
            let line = finished(&piece);
            result.touches.push(Touch::Curve { segment: line.segment, closed: line.closed, exact: false });
        }
    }
    for segment in borders.touching.iter().cloned() {
        let closed = (segment.start_point() - segment.end_point()).length() <= TOUCH;
        result.touches.push(Touch::Curve { segment, closed, exact: true });
    }
    // Right beside a line or a touching place that was found, the smallest cells say nothing new
    let mut unclear = std::mem::take(&mut result.unclear);
    unclear.retain(|&p| {
        !lines.iter().any(|line| locate(line, p, 1e-4).is_some())
            && !result.touches.iter().any(|touch| matches!(touch, Touch::Point(q) if (*q - p).length() <= 1e-4))
    });
    result.unclear = unclear;
    if !areas.is_empty() {
        result.touches.push(Touch::Area { points: areas });
    }
    Ok(result)
}

/// The places in both areas, each once: those between which the surfaces stay together are one place, and what belongs
/// to an area is none.
fn apart(sides: (&Side, &Side), areas: &[Vec3], places: impl Iterator<Item = Vec3>) -> Vec<Vec3> {
    let (a, b) = sides;
    let on_both = |p: Vec3| Place { point: p, a: a.find(p), b: b.find(p) };
    let mut known: Vec<Place> = areas.iter().map(|&p| on_both(p)).collect();
    let mut result = Vec::new();
    for p in places {
        let place = on_both(p);
        if !a.holds(place.a, p) || !b.holds(place.b, p) {
            continue;
        }
        let linked = |q: &Place| {
            let way = p - q.point;
            let mut feet = (q.a, q.b);
            way.length() < 1.0
                && (1..8).all(|i| {
                    let r = q.point + way * (i as f64 / 8.0);
                    feet = (a.foot(r, feet.0), b.foot(r, feet.1));
                    let on = (a.surface.point(feet.0.0, feet.0.1), b.surface.point(feet.1.0, feet.1.1));
                    (on.0 - on.1).length() <= 2.0 * TOUCH
                })
        };
        // The nearest ones first
        let far = |q: &Place| (q.point - p).length();
        known.sort_by(|x, y| far(x).total_cmp(&far(y)));
        if !known.iter().any(linked) {
            known.push(place);
            result.push(p);
        }
    }
    result
}
