// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Whether the parts fit: every body is closed and has a volume, and no two parts take the same space.

use crate::kit::{House, bounds};
use crate::looks::Look;
use echoes_kernel::{Body, Error, Matrix, Result, Shapes, Vec3, common, measure, moved, surface::Surface};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Parts may reach into each other by less than this: the box of a body may be 0.002 too small.
const TOUCH: f64 = 0.003;
/// A common volume below this does not count, in cubic millimetres.
const SMALL: f64 = 1.0;
/// How many threads work.
const AT_ONCE: usize = 6;

/// What the check found.
#[derive(Debug, Default)]
pub struct Found {
    /// The report, line by line.
    pub text: String,
    /// The number of faults.
    pub faults: usize,
}

/// A body as the check sees it.
struct Seen {
    points: Vec<Vec3>,
    /// The planes that have the whole body on one side: a point and the direction out.
    planes: Vec<(Vec3, Vec3)>,
    low: Vec3,
    high: Vec3,
    volume: f64,
}

fn seen(shapes: &Shapes, body: &Body) -> Result<Seen> {
    body.mesh.check().map_err(Error::broken)?;
    let volume = measure(shapes, body)?.volume;
    if volume <= 0.0 {
        return Err(Error::broken(format!("a solid with the volume {volume}")));
    }
    let points = body.mesh.points.clone();
    let mut numbers = body.mesh.surfaces.clone();
    numbers.sort_unstable();
    numbers.dedup();
    let mut planes = Vec::new();
    for number in numbers {
        if let Surface::Plane { frame } = &shapes.surfaces[number as usize] {
            let reach = points.iter().map(|p| (*p - frame.origin).dot(frame.z));
            let (least, most) = reach.fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)));
            if most < 1e-3 {
                planes.push((frame.origin, frame.z));
            } else if least > -1e-3 {
                planes.push((frame.origin, -frame.z));
            }
        }
    }
    let (low, high) = bounds(&points);
    Ok(Seen { points, planes, low, high, volume })
}

/// Whether a plane of the first body has all of the second one on its other side. `by` is the way from the first to the
/// second.
fn apart(one: &Seen, two: &Seen, by: Vec3) -> bool {
    one.planes.iter().any(|(at, out)| two.points.iter().all(|p| (*p + by - *at).dot(*out) > -TOUCH))
}

/// Looks at everything.
pub fn check(house: &House) -> Result<Found> {
    let mut found = Found::default();
    let bodies: Vec<Seen> = house.bodies.iter().map(|body| seen(&house.shapes, body)).collect::<Result<_>>()?;
    let pairs = pairs(house, &bodies);
    let close: Vec<(usize, usize)> = pairs
        .iter()
        .copied()
        .filter(|(a, b)| {
            let (a, b) = (&house.parts[*a], &house.parts[*b]);
            let by = b.at - a.at;
            let (one, two) = (&bodies[a.body], &bodies[b.body]);
            !apart(one, two, by) && !apart(two, one, -by)
        })
        .collect();
    let common = shared(house, &close)?;
    let mut kinds: BTreeMap<(&str, &str), (usize, f64, Vec3)> = BTreeMap::new();
    for ((a, b), volume, place) in &common {
        let (a, b) = (house.parts[*a].tag.name, house.parts[*b].tag.name);
        let entry = kinds.entry((a.min(b), a.max(b))).or_insert((0, 0.0, *place));
        entry.0 += 1;
        entry.1 += volume;
        if *volume >= entry.1 / entry.0 as f64 {
            entry.2 = *place;
        }
    }
    let mut say = |line: String| writeln!(found.text, "{line}").map_err(|_| Error::broken("a line of text"));
    say(format!("{} parts of {} shapes, each a closed solid", house.parts.len(), bodies.len()))?;
    say(format!("{} pairs of parts are near each other, {} needed a boolean", pairs.len(), close.len()))?;
    say(format!("{} pairs share space", common.len()))?;
    for ((a, b), (count, volume, at)) in &kinds {
        say(format!(
            "SHARED {a} + {b}: {count} times, {volume:.0} mm3, such as at {:.0} {:.0} {:.0}",
            at.x, at.y, at.z
        ))?;
    }
    say(String::new())?;
    let mut looks: BTreeMap<Look, (usize, f64)> = BTreeMap::new();
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for part in &house.parts {
        let entry = looks.entry(part.tag.look).or_default();
        entry.0 += 1;
        entry.1 += bodies[part.body].volume;
        *names.entry(part.tag.name).or_default() += 1;
    }
    for (look, (count, volume)) in looks {
        say(format!("{:<22} {count:>6} parts {:>10.4} m3", look.facts().0, volume / 1e9))?;
    }
    say(String::new())?;
    for (name, count) in names {
        say(format!("{count:>6} {name}"))?;
    }
    found.faults = common.len();
    Ok(found)
}

/// The pairs of parts whose boxes share space.
fn pairs(house: &House, bodies: &[Seen]) -> Vec<(usize, usize)> {
    let place = |i: usize| {
        let part = &house.parts[i];
        (bodies[part.body].low + part.at, bodies[part.body].high + part.at)
    };
    let mut order: Vec<usize> = (0..house.parts.len()).collect();
    order.sort_by(|a, b| place(*a).0.x.total_cmp(&place(*b).0.x));
    let mut pairs = Vec::new();
    for (i, a) in order.iter().enumerate() {
        let (low, high) = place(*a);
        for b in &order[i + 1..] {
            let (other, end) = place(*b);
            if other.x > high.x - TOUCH {
                break;
            }
            let meet = |a: f64, b: f64, c: f64, d: f64| a.max(c) + TOUCH < b.min(d);
            if meet(low.x, high.x, other.x, end.x)
                && meet(low.y, high.y, other.y, end.y)
                && meet(low.z, high.z, other.z, end.z)
            {
                pairs.push((*a, *b));
            }
        }
    }
    pairs
}

type Shared = ((usize, usize), f64, Vec3);

/// The common volume of each pair, as the kernel finds it.
fn shared(house: &House, close: &[(usize, usize)]) -> Result<Vec<Shared>> {
    let next = AtomicUsize::new(0);
    let all: Mutex<Vec<Result<Shared>>> = Mutex::new(Vec::new());
    let one = |shapes: &mut Shapes, (a, b): (usize, usize)| -> Result<Option<Shared>> {
        let (first, second) = (&house.parts[a], &house.parts[b]);
        let by = Matrix { origin: second.at - first.at, ..Matrix::IDENTITY };
        let before = (shapes.surfaces.len(), shapes.borders.len());
        let other = moved(shapes, &house.bodies[second.body], &by)?;
        let both = common(shapes, &[&house.bodies[first.body], &other])
            .map_err(|error| Error::refused(format!("{} + {}: {error}", first.tag.name, second.tag.name)))?;
        let volume = if both.mesh.triangles.is_empty() { 0.0 } else { measure(shapes, &both)?.volume };
        let (low, high) = bounds(&both.mesh.points);
        shapes.surfaces.truncate(before.0);
        // A border names its surfaces by number, so it must not outlive them
        shapes.borders.truncate(before.1);
        Ok((volume > SMALL).then(|| ((a, b), volume, (low + high) / 2.0 + first.at)))
    };
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                let mut shapes = house.shapes.clone();
                while let Some(pair) = close.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let answer = one(&mut shapes, *pair).transpose();
                    if let (Some(answer), Ok(mut all)) = (answer, all.lock()) {
                        all.push(answer);
                    }
                }
            });
        }
    });
    let all = all.into_inner().map_err(|_| Error::broken("a thread stopped"))?;
    let mut all = all.into_iter().collect::<Result<Vec<_>>>()?;
    all.sort_by_key(|shared| shared.0);
    Ok(all)
}
