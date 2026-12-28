// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Whether the parts fit: every body is closed and has a volume, and no two parts take the same space.

use crate::kit::Car;
use crate::looks::Look;
use crate::solids::bounds;
use echoes_kernel::{Body, Error, Matrix, Result, Shapes, Vec3, common, measure, moved, pieces, surface::Surface};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fmt::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What is nearer than this touches, as in the kernel. Nothing deeper is passed over before the boolean has looked at it.
const TOUCH: f64 = 1e-6;
/// A common volume below this does not count, in cubic millimetres.
const SMALL: f64 = 1.0;
/// How many threads work.
const AT_ONCE: usize = 6;

/// What the check found.
#[derive(Debug, Default)]
pub struct Found {
    /// The report, line by line.
    pub text: String,
    /// The pairs that share space.
    pub shared: Vec<Shared>,
    /// The numbers of the parts that are not one piece.
    pub scattered: Vec<usize>,
}

/// Two parts that share space.
#[derive(Clone, Copy, Debug)]
pub struct Shared {
    /// Their numbers in `Car::parts`.
    pub pair: (usize, usize),
    /// How much they share, in cubic millimetres.
    pub volume: f64,
    /// The middle of it.
    pub at: Vec3,
}

/// A body as the check sees it.
struct Seen {
    points: Vec<Vec3>,
    /// The planes that have the whole body on one side: a point and the direction out.
    planes: Vec<(Vec3, Vec3)>,
    /// How far the body reaches in each of the `ways`.
    spans: Vec<(f64, f64)>,
    low: Vec3,
    high: Vec3,
    volume: f64,
    /// Of how many pieces it consists.
    pieces: usize,
}

fn seen(shapes: &Shapes, body: &Body) -> Result<Seen> {
    body.mesh.check().map_err(Error::broken)?;
    if !body.solid {
        return Err(Error::broken("a surface body among the solids"));
    }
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
            let reach = |p: &Vec3| (*p - frame.origin).dot(frame.z);
            if points.iter().all(|p| reach(p) < TOUCH) {
                planes.push((frame.origin, frame.z));
            } else if points.iter().all(|p| reach(p) > -TOUCH) {
                planes.push((frame.origin, -frame.z));
            }
        }
    }
    let (low, high) = bounds(&points);
    let spans = ways().map(|way| span(&points, way)).collect();
    Ok(Seen { points, planes, spans, low, high, volume, pieces: pieces(body)?.len() })
}

/// Some directions square to the axes of the car.
fn ways() -> impl Iterator<Item = Vec3> {
    let turned = (0..12).map(|i| f64::from(i) * PI / 12.0);
    let flat = turned.clone().map(|a| Vec3::new(a.cos(), a.sin(), 0.0));
    let up = turned.clone().map(|a| Vec3::new(a.cos(), 0.0, a.sin()));
    flat.chain(up).chain(turned.map(|a| Vec3::new(0.0, a.cos(), a.sin())))
}

/// How far points reach in a direction.
fn span(points: &[Vec3], way: Vec3) -> (f64, f64) {
    points.iter().map(|p| p.dot(way)).fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(x), b.max(x)))
}

/// Whether a plane of the first body has all of the second one on its other side. `by` is the way from the first to the
/// second.
fn apart(one: &Seen, two: &Seen, by: Vec3) -> bool {
    one.planes.iter().any(|(at, out)| two.points.iter().all(|p| (*p + by - *at).dot(*out) > -TOUCH))
}

/// Whether the bodies lie apart along the line between their middles, or square to it in one of some directions. This
/// spares the boolean where two round bodies are near each other.
fn beside(one: &Seen, two: &Seen, by: Vec3) -> bool {
    let free = |a: (f64, f64), b: (f64, f64), shift: f64| a.1 - TOUCH < b.0 + shift || b.1 + shift - TOUCH < a.0;
    let mut spans = ways().zip(one.spans.iter().zip(&two.spans));
    if spans.any(|(way, (a, b))| free(*a, *b, by.dot(way))) {
        return true;
    }
    let way = by.unit().unwrap_or(Vec3::Z);
    free(span(&one.points, way), span(&two.points, way), by.dot(way))
}

/// Looks at everything.
pub fn check(car: &Car) -> Result<Found> {
    let mut found = Found::default();
    let bodies = in_parts(&car.bodies, |body| seen(&car.shapes, body))?;
    let pairs = pairs(car, &bodies);
    let close: Vec<(usize, usize)> = pairs
        .iter()
        .copied()
        .filter(|(a, b)| {
            let (a, b) = (&car.parts[*a], &car.parts[*b]);
            let by = b.at - a.at;
            let (one, two) = (&bodies[a.body], &bodies[b.body]);
            !beside(one, two, by) && !apart(one, two, by) && !apart(two, one, -by)
        })
        .collect();
    let twins: BTreeMap<usize, usize> = car.mirrored.iter().map(|(right, left)| (*left, *right)).collect();
    let mut kinds: BTreeMap<Kind, Vec<Near>> = BTreeMap::new();
    for pair in close {
        let (kind, left) = kind(car, &twins, pair);
        kinds.entry(kind).or_default().push(Near { pair, left });
    }
    let kinds: Vec<Vec<Near>> = kinds.into_values().collect();
    let different = kinds.len();

    let common = shared(car, &kinds)?;
    let mut kinds: BTreeMap<(&str, &str), (usize, f64, Vec3)> = BTreeMap::new();
    for Shared { pair: (a, b), volume, at: place } in &common {
        let (a, b) = (car.parts[*a].tag.name, car.parts[*b].tag.name);
        let entry = kinds.entry((a.min(b), a.max(b))).or_insert((0, 0.0, *place));
        entry.0 += 1;
        entry.1 += volume;
        if *volume >= entry.1 / entry.0 as f64 {
            entry.2 = *place;
        }
    }
    let mut say = |line: String| writeln!(found.text, "{line}").map_err(|_| Error::broken("a line of text"));
    say(format!("{} parts of {} shapes, each a closed solid", car.parts.len(), bodies.len()))?;
    let (low, high) = car.size();
    let size = high - low;
    say(format!("{:.0} mm long, {:.0} wide without mirrors, top at {:.0}", size.x, size.y, high.z))?;
    say(format!("{} pairs of parts are near each other, {} different ones needed a boolean", pairs.len(), different))?;
    say(format!("{} pairs share space", common.len()))?;
    for ((a, b), (count, volume, at)) in &kinds {
        say(format!(
            "SHARED {a} + {b}: {count} times, {volume:.0} mm3, such as at {:.0} {:.0} {:.0}",
            at.x, at.y, at.z
        ))?;
    }
    let scattered: Vec<usize> = (0..car.parts.len()).filter(|i| bodies[car.parts[*i].body].pieces > 1).collect();
    for part in scattered.iter().map(|i| &car.parts[*i]) {
        say(format!("SCATTERED {}: {} pieces that do not hang together", part.tag.name, bodies[part.body].pieces))?;
    }
    say(String::new())?;
    let mut looks: BTreeMap<Look, (usize, f64)> = BTreeMap::new();
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for part in &car.parts {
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
    found.shared = common;
    found.scattered = scattered;
    Ok(found)
}

/// Does the same for each of many things, with several threads, and gives the answers in their order.
pub(crate) fn in_parts<'a, T: Sync, U: Send>(
    things: &'a [T],
    work: impl Fn(&'a T) -> Result<U> + Sync,
) -> Result<Vec<U>> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Result<U>)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(thing) = things.get(i) else { break };
                    let answer = work(thing);
                    if let Ok(mut done) = done.lock() {
                        done.push((i, answer));
                    }
                }
            });
        }
    });
    let mut done = done.into_inner().map_err(|_| Error::broken("a thread stopped"))?;
    done.sort_by_key(|answer| answer.0);
    done.into_iter().map(|answer| answer.1).collect()
}

/// The pairs of parts whose boxes share space.
fn pairs(car: &Car, bodies: &[Seen]) -> Vec<(usize, usize)> {
    let place = |i: usize| {
        let part = &car.parts[i];
        (bodies[part.body].low + part.at, bodies[part.body].high + part.at)
    };
    let mut order: Vec<usize> = (0..car.parts.len()).collect();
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

/// Two bodies and the way from one to the other in millionths of a millimetre.
type Kind = (usize, usize, [i64; 3]);

/// Two parts near each other. On the left they are the mirror image of their kind.
#[derive(Clone, Copy)]
struct Near {
    pair: (usize, usize),
    left: bool,
}

/// Pairs of one kind look the same, so that one of them stands for all. A pair on the left counts as its twin on the
/// right; the second answer says so.
fn kind(car: &Car, twins: &BTreeMap<usize, usize>, (a, b): (usize, usize)) -> (Kind, bool) {
    let (a, b) = (&car.parts[a], &car.parts[b]);
    let by = b.at - a.at;
    let whole = |x: f64| (x / TOUCH).round() as i64;
    match (twins.get(&a.body), twins.get(&b.body)) {
        (Some(one), Some(two)) => ((*one, *two, [whole(by.x), whole(-by.y), whole(by.z)]), true),
        _ => ((a.body, b.body, [whole(by.x), whole(by.y), whole(by.z)]), false),
    }
}

/// What two parts have in common, and the middle of it as seen from the first one. `shapes` begins as that of the car
/// and is afterwards what it was before, also after an error, so that the next pair can use it.
pub fn overlap(car: &Car, shapes: &mut Shapes, pair: (usize, usize)) -> Result<(f64, Vec3)> {
    let (surfaces, borders) = (shapes.surfaces.len(), shapes.borders.len());
    let found = common_of(car, shapes, pair);
    // The borders name their surfaces by number, so both go together
    shapes.surfaces.truncate(surfaces);
    shapes.borders.truncate(borders);
    found
}

fn common_of(car: &Car, shapes: &mut Shapes, (a, b): (usize, usize)) -> Result<(f64, Vec3)> {
    let (first, second) = (&car.parts[a], &car.parts[b]);
    let by = Matrix { origin: second.at - first.at, ..Matrix::IDENTITY };
    let other = moved(shapes, &car.bodies[second.body], &by)?;
    let both = common(shapes, &[&car.bodies[first.body], &other])?;
    if both.mesh.triangles.is_empty() {
        return Ok((0.0, Vec3::ZERO));
    }
    let (low, high) = bounds(&both.mesh.points);
    Ok((measure(shapes, &both)?.volume, (low + high) / 2.0))
}

/// The common volume of each pair, as the kernel finds it for one of each kind.
fn shared(car: &Car, kinds: &[Vec<Near>]) -> Result<Vec<Shared>> {
    let next = AtomicUsize::new(0);
    let all: Mutex<Vec<Result<Shared>>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                let mut shapes = car.shapes.clone();
                while let Some(pairs) = kinds.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let one = pairs[0];
                    let answer = overlap(car, &mut shapes, one.pair);
                    let Ok(mut all) = all.lock() else { break };
                    match answer {
                        Ok((volume, middle)) if volume > SMALL => all.extend(pairs.iter().map(|near| {
                            let side = if near.left == one.left { middle.y } else { -middle.y };
                            let place = car.parts[near.pair.0].at + Vec3::new(middle.x, side, middle.z);
                            Ok(Shared { pair: near.pair, volume, at: place })
                        })),
                        Ok(_) => {}
                        Err(error) => {
                            let [a, b] = [one.pair.0, one.pair.1].map(|part| car.parts[part].tag.name);
                            all.push(Err(Error::refused(format!("{a} + {b}: {error}"))));
                        }
                    }
                }
            });
        }
    });
    let all = all.into_inner().map_err(|_| Error::broken("a thread stopped"))?;
    let mut all = all.into_iter().collect::<Result<Vec<_>>>()?;
    all.sort_by_key(|shared| shared.pair);
    Ok(all)
}
