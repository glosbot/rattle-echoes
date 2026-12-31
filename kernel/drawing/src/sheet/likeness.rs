// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether two bodies are the same shape apart from their place.

use body::{Body, Shapes};
use num::{Error, Result, Vec3};

/// What [`likeness`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Likeness {
    /// One can be moved and turned onto the other. A shape that is its own mirror image is this, too.
    Same,
    /// Only a mirror image of one can be put onto the other: a left and a right part.
    Mirrored,
    /// Not the same shape.
    Different,
}

/// The most places of one body that are compared.
const PLACES: usize = 4000;
/// The most work of the search: tries times places squared.
const WORK: f64 = 2e8;

/// A place of a body that moves with it: a corner, the centre of a face with its area, the middle of an edge with its
/// length. Seen from the centre of the body.
#[derive(Clone, Copy, Debug)]
struct Mark {
    at: Vec3,
    kind: u8,
    size: f64,
}

struct Sizes {
    volume: f64,
    area: f64,
    moments: [f64; 3],
    faces: usize,
    edges: usize,
    marks: Vec<Mark>,
    reach: f64,
}

fn sizes(shapes: &Shapes, body: &Body) -> Result<Sizes> {
    let measure = body::measure(shapes, body)?;
    let topology = body::topology(shapes, body)?;
    let moments = if body.solid {
        let axes = body::measure::inertia(body)?.main_axes();
        [axes[0].0, axes[1].0, axes[2].0]
    } else {
        [0.0; 3]
    };
    let centre = measure.centre;
    let mut marks = Vec::new();
    marks.extend(topology.corners.iter().map(|&p| Mark { at: p - centre, kind: 0, size: 0.0 }));
    marks.extend(topology.faces.iter().map(|f| Mark { at: f.centre - centre, kind: 1, size: f.area }));
    for edge in &topology.edges {
        let segment = &edge.curve;
        let point = |share: f64| segment.curve.point(segment.start + (segment.end - segment.start) * share);
        // A closed edge has no middle of its own: the mean of places around it is that of its centre
        let at = if edge.corners.is_some() {
            point(0.5)
        } else {
            (0..16).fold(Vec3::ZERO, |sum, i| sum + point(f64::from(i) / 16.0)) / 16.0
        };
        marks.push(Mark { at: at - centre, kind: 2, size: edge.length });
    }
    if marks.len() > PLACES {
        return Err(Error::limit("a body with more than 4000 corners, faces and edges is not compared"));
    }
    let reach = marks.iter().map(|m| m.at.length()).fold(0.0, f64::max);
    Ok(Sizes {
        volume: measure.volume,
        area: measure.area,
        moments,
        faces: topology.faces.len(),
        edges: topology.edges.len(),
        marks,
        reach,
    })
}

fn near(a: f64, b: f64, part: f64) -> bool {
    (a - b).abs() <= part * a.abs().max(b.abs()) + 1e-9
}

/// Whether two bodies are the same shape apart from place, mirror images told apart.
///
/// Compared are the volume, the area, the three main moments of inertia, the numbers of faces and edges, and then
/// whether a turn (or a mirror) takes every corner, face centre and edge middle of one onto one of the other with the
/// same area or length. What it cannot tell: shapes that agree in all of these but differ between them, such as a free
/// surface with the same borders, area and centre, or a left and a right hand thread on a round bolt whose faces and
/// edges all sit on the axis; such a pair is `Same`.
pub fn likeness(one_shapes: &Shapes, one: &Body, two_shapes: &Shapes, two: &Body) -> Result<Likeness> {
    let (a, b) = (sizes(one_shapes, one)?, sizes(two_shapes, two)?);
    // The measures are right to about a millionth
    let part = 2e-5;
    if one.solid != two.solid
        || a.faces != b.faces
        || a.edges != b.edges
        || a.marks.len() != b.marks.len()
        || !near(a.volume, b.volume, part)
        || !near(a.area, b.area, part)
        // The moments are those of the facets, so two equal round bodies differ a little in them
        || !a.moments.iter().zip(&b.moments).all(|(x, y)| (x - y).abs() <= 5e-3 * a.moments[2].abs())
    {
        return Ok(Likeness::Different);
    }
    let room = 1e-3 + 1e-5 * a.reach;
    matched(&a.marks, &b.marks, room)
}

/// Whether two marks may be one and the same, wherever they are.
fn alike(a: &Mark, b: &Mark, room: f64) -> bool {
    a.kind == b.kind && near(a.size, b.size, 1e-4) && (a.at.length() - b.at.length()).abs() <= room
}

/// The mark that the fewest others are alike, of those that `wanted` takes.
fn anchor(marks: &[Mark], room: f64, wanted: impl Fn(&Mark) -> bool) -> Option<&Mark> {
    let count = |m: &Mark| marks.iter().filter(|o| alike(m, o, room)).count();
    let found = marks.iter().filter(|m| wanted(m)).map(|m| (count(m), m));
    found.min_by(|a, b| a.0.cmp(&b.0).then(b.1.at.length().total_cmp(&a.1.at.length()))).map(|f| f.1)
}

/// The three axes that two places give, the third one to the left when `mirrored`.
fn axes(a: Vec3, b: Vec3, mirrored: bool) -> Option<[Vec3; 3]> {
    let x = a.unit()?;
    let y = (b - x * b.dot(x)).unit()?;
    let z = x.cross(y);
    Some([x, y, if mirrored { -z } else { z }])
}

/// Whether the move from one set of axes to the other takes each mark of `a` onto one of `b`, each once.
fn lands(a: &[Mark], b: &[Mark], from: [Vec3; 3], to: [Vec3; 3], room: f64) -> bool {
    let mut used = vec![false; b.len()];
    a.iter().all(|mark| {
        let p = mark.at;
        let moved = to[0] * p.dot(from[0]) + to[1] * p.dot(from[1]) + to[2] * p.dot(from[2]);
        let found = b
            .iter()
            .enumerate()
            .find(|(i, o)| !used[*i] && alike(mark, o, room) && (o.at - moved).length() <= 4.0 * room);
        if let Some((i, _)) = found {
            used[i] = true;
        }
        found.is_some()
    })
}

fn matched(a: &[Mark], b: &[Mark], room: f64) -> Result<Likeness> {
    let Some(first) = anchor(a, room, |m| m.at.length() > room) else {
        return Ok(Likeness::Same);
    };
    let way = first.at / first.at.length();
    let Some(second) = anchor(a, room, |m| m.at.cross(way).length() > 10.0 * room) else {
        // All on one line through the centre: compare the places along it, either way round
        let along = |marks: &[Mark], sign: f64, towards: Vec3| {
            let mut found: Vec<(f64, u8, f64)> =
                marks.iter().map(|m| (sign * m.at.dot(towards), m.kind, m.size)).collect();
            found.sort_by(|x, y| x.1.cmp(&y.1).then(x.0.total_cmp(&y.0)));
            found
        };
        let ours = along(a, 1.0, way);
        let Some(far) = anchor(b, room, |m| alike(first, m, room)) else {
            return Ok(Likeness::Different);
        };
        let towards = far.at / far.at.length();
        let same = [1.0, -1.0].iter().any(|&sign| {
            let theirs = along(b, sign, towards);
            ours.iter().zip(&theirs).all(|(x, y)| x.1 == y.1 && (x.0 - y.0).abs() <= 4.0 * room && near(x.2, y.2, 1e-4))
        });
        return Ok(if same { Likeness::Same } else { Likeness::Different });
    };
    let gap = (first.at - second.at).length();
    let firsts: Vec<&Mark> = b.iter().filter(|m| alike(first, m, room)).collect();
    let seconds: Vec<&Mark> = b.iter().filter(|m| alike(second, m, room)).collect();
    let mut tries = 0.0;
    let mut mirrored = false;
    for p in &firsts {
        for q in seconds.iter().filter(|q| ((p.at - q.at).length() - gap).abs() <= 4.0 * room) {
            for mirror in [false, true] {
                if mirror && mirrored {
                    continue;
                }
                tries += 1.0;
                if tries * (a.len() * a.len()) as f64 > WORK {
                    return Err(Error::limit("two bodies with too many places that look alike to compare"));
                }
                let (Some(from), Some(to)) = (axes(first.at, second.at, false), axes(p.at, q.at, mirror)) else {
                    continue;
                };
                if lands(a, b, from, to, room) {
                    if !mirror {
                        return Ok(Likeness::Same);
                    }
                    mirrored = true;
                }
            }
        }
    }
    Ok(if mirrored { Likeness::Mirrored } else { Likeness::Different })
}
