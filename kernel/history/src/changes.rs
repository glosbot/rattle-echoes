// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a step did to faces and edges, by number: which are new, which are changed and into what, which are lost.

use crate::names::neighbours;
use crate::{Named, Origins, Shown, choose};
use body::{Edge, Shapes, Topology, traced};
use geom::DISTANCE;
use num::{Result, Vec3};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A face or an edge of a body: the number of the body in its list, and its own in the topology of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    /// In `Changes::before` or in `Changes::after`.
    pub body: u32,
    /// In the list of faces or edges of the body.
    pub number: u32,
}

/// What became of the bodies that a step worked on. Bodies that it did not touch are not in here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// The names of the bodies that the step changed or used up.
    pub before: Vec<String>,
    /// The names of the bodies that it gave back.
    pub after: Vec<String>,
    /// Their faces.
    pub faces: Fates,
    /// Their edges.
    pub edges: Fates,
    /// New faces that stand where an edge was, such as a rounding, and that edge.
    pub grown: Vec<(At, At)>,
}

/// What became of the faces, or of the edges, of the bodies before. Every one of them is in exactly one of `same`, `changed`
/// and `lost`, and every one of the bodies after is new or comes from one before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fates {
    /// Came through whole: before and after.
    pub same: Vec<(At, At)>,
    /// Lost a piece, became larger, was divided, moved or went into another one: before, and all that is there of it.
    pub changed: Vec<(At, Vec<At>)>,
    /// Nothing is left of it.
    pub lost: Vec<At>,
    /// It comes from none that was there before.
    pub new: Vec<At>,
}

/// A curve of the body after lies on one from before when it is this close, in millimetres: an edge that is a spline is
/// not more exact than that.
const NEAR: f64 = DISTANCE;

/// Compares bodies with those that a step made out of them. All of them count on the same `shapes`. Faces are the same when
/// they lie on one surface and cover each other, edges when one lies on the other. What lies at another place now is found by
/// its name, as long as only one has that name.
///
/// OpenCascade calls the same `Modified`, `Generated` and `IsDeleted`; it tells nothing about the faces that a step left as
/// they were.
pub fn changes(shapes: &Shapes, before: &[(&str, &Named)], after: &[(&str, &Named)]) -> Result<Changes> {
    let names = |list: &[(&str, &Named)]| list.iter().map(|(name, _)| name.to_string()).collect();
    let mut faces = Links::new(before, after, |own| own.faces.len());
    let mut edges = Links::new(before, after, |own| own.edges.len());
    let given: Vec<_> = before.iter().map(|(_, one)| (&one.body, &one.topology)).collect();
    for (k, (_, made)) in after.iter().enumerate() {
        let traced = traced(shapes, &given, (&made.body, &made.topology))?;
        for (i, left) in traced.left.iter().enumerate() {
            for (j, left) in left.iter().enumerate() {
                left.iter().for_each(|face| faces.link(at(i, j), at(k, *face as usize), traced.unchanged[i][j]));
            }
        }
        let new: Vec<Traced> = made.topology.edges.iter().map(Traced::new).collect();
        for (i, (_, one)) in before.iter().enumerate() {
            for (j, edge) in one.topology.edges.iter().enumerate() {
                let old = Traced::new(edge);
                for (l, new) in new.iter().enumerate().filter(|(_, new)| old.is_near(new) && old.covers(new)) {
                    edges.link(at(i, j), at(k, l), old.is_same(new));
                }
            }
        }
    }
    let called = |list: &[(&str, &Named)], place: At| list[place.body as usize].1.names[place.number as usize].clone();
    faces.by_name(|place| Some(vec![called(before, place)]), |place| Some(vec![called(after, place)]));
    let pair = |list: &[(&str, &Named)], place: At| {
        let one = list[place.body as usize].1;
        choose::pair(&one.topology, &one.names, place.number as usize).map(|pair| pair.to_vec())
    };
    edges.by_name(|place| pair(before, place), |place| pair(after, place));

    let mut grown = Vec::new();
    for (k, (_, made)) in after.iter().enumerate() {
        for (face, body, edge) in &made.grown {
            if let Some(i) = before.iter().position(|(name, _)| name == body) {
                grown.push((at(k, *face as usize), at(i, *edge as usize)));
            }
        }
    }
    let (faces, edges) = (faces.fates(), edges.fates());
    Ok(Changes { before: names(before), after: names(after), faces, edges, grown })
}

impl Changes {
    /// The faces of the bodies after that touch a face there: where a new face lies.
    pub fn beside(after: &Topology, face: u32) -> Vec<u32> {
        neighbours(after).get(face as usize).into_iter().flatten().map(|other| *other as u32).collect()
    }
}

fn at(body: usize, number: usize) -> At {
    At { body: body as u32, number: number as u32 }
}

/// Which one leads to which.
struct Links {
    /// To which new ones, and whether it is the same there.
    old: BTreeMap<At, Vec<(At, bool)>>,
    /// Whether it comes from an old one.
    new: BTreeMap<At, bool>,
}

impl Links {
    fn new(before: &[(&str, &Named)], after: &[(&str, &Named)], count: fn(&Topology) -> usize) -> Links {
        let all = |list: &[(&str, &Named)]| -> Vec<At> {
            let numbers = list.iter().enumerate().map(|(body, (_, own))| (body, count(&own.topology)));
            numbers.flat_map(|(body, count)| (0..count).map(move |number| at(body, number))).collect()
        };
        Links {
            old: all(before).into_iter().map(|place| (place, Vec::new())).collect(),
            new: all(after).into_iter().map(|place| (place, false)).collect(),
        }
    }

    fn link(&mut self, old: At, new: At, same: bool) {
        self.old.entry(old).or_default().push((new, same));
        self.new.insert(new, true);
    }

    /// Links what is left over on both sides when it has the same name, and the name is there once.
    fn by_name(&mut self, before: impl Fn(At) -> Option<Vec<Origins>>, after: impl Fn(At) -> Option<Vec<Origins>>) {
        let free: Vec<(At, Vec<Origins>)> = self
            .new
            .iter()
            .filter(|(_, known)| !**known)
            .filter_map(|(place, _)| Some((*place, after(*place)?)))
            .collect();
        let lost: Vec<(At, Vec<Origins>)> = self
            .old
            .iter()
            .filter(|(_, to)| to.is_empty())
            .filter_map(|(place, _)| Some((*place, before(*place)?)))
            .collect();
        let share = |one: &[Origins], other: &[Origins]| {
            one.len() == other.len() && one.iter().zip(other).all(|(a, b)| a.iter().any(|name| b.contains(name)))
        };
        for (place, names) in &lost {
            let alike = lost.iter().filter(|(_, other)| share(names, other)).count();
            let found: Vec<At> = free.iter().filter(|(_, other)| share(names, other)).map(|(new, _)| *new).collect();
            if alike == 1 {
                found.into_iter().for_each(|new| self.link(*place, new, false));
            }
        }
    }

    fn fates(self) -> Fates {
        let mut fates = Fates::default();
        for (old, to) in self.old {
            match to[..] {
                [] => fates.lost.push(old),
                [(new, true)] => fates.same.push((old, new)),
                _ => fates.changed.push((old, to.into_iter().map(|(new, _)| new).collect())),
            }
        }
        fates.new = self.new.into_iter().filter(|(_, known)| !known).map(|(place, _)| place).collect();
        fates
    }
}

/// An edge with places on it and the box around them.
struct Traced<'a> {
    edge: &'a Edge,
    inner: [Vec3; 3],
    ends: [Vec3; 2],
    low: Vec3,
    high: Vec3,
}

impl<'a> Traced<'a> {
    fn new(edge: &'a Edge) -> Traced<'a> {
        let (from, to) = (edge.curve.start, edge.curve.end);
        let place = |share: f64| edge.curve.curve.point(from + (to - from) * share);
        let mut low = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut high = -low;
        // An arc bulges less than an eighth of its length beyond places that are an eighth of it apart
        let more = edge.length / 8.0 + NEAR;
        for p in (0..=8).map(|i| place(f64::from(i) / 8.0)) {
            low = Vec3::new(low.x.min(p.x - more), low.y.min(p.y - more), low.z.min(p.z - more));
            high = Vec3::new(high.x.max(p.x + more), high.y.max(p.y + more), high.z.max(p.z + more));
        }
        Traced { edge, inner: [0.21, 0.5, 0.83].map(place), ends: [place(0.0), place(1.0)], low, high }
    }

    fn is_near(&self, other: &Traced) -> bool {
        let apart = |low: Vec3, high: Vec3| low.x > high.x || low.y > high.y || low.z > high.z;
        !(apart(self.low, other.high) || apart(other.low, self.high))
    }

    /// Whether one of the two lies on the other. Edges that only cross have one place in common, not two.
    fn covers(&self, other: &Traced) -> bool {
        self.has(other) >= 2 || other.has(self) >= 2
    }

    /// How many of the three inner places of the other one lie on this.
    fn has(&self, other: &Traced) -> usize {
        let curve = &self.edge.curve;
        other.inner.iter().filter(|p| (curve.curve.point(curve.nearest(**p)) - **p).length() <= NEAR).count()
    }

    fn is_same(&self, other: &Traced) -> bool {
        let [a, b] = self.ends;
        let [c, d] = other.ends;
        let near = |p: Vec3, q: Vec3| (p - q).length() <= NEAR;
        // A closed edge without a corner can begin anywhere
        let open = self.edge.corners.is_some() || other.edge.corners.is_some();
        (self.edge.length - other.edge.length).abs() <= NEAR
            && self.has(other) == 3
            && other.has(self) == 3
            && (!open || near(a, c) && near(b, d) || near(a, d) && near(b, c))
    }
}

/// The list for bodies that came from outside: everything is new.
pub(crate) fn all_new(bodies: &[(String, Arc<Shown>)]) -> Changes {
    let all = |count: fn(&Topology) -> usize| {
        let numbers = bodies.iter().enumerate().map(|(i, (_, body))| (i, count(&body.topology)));
        let new = numbers.flat_map(|(i, count)| (0..count).map(move |number| at(i, number))).collect();
        Fates { new, ..Fates::default() }
    };
    Changes {
        after: bodies.iter().map(|(name, _)| name.clone()).collect(),
        faces: all(|own| own.faces.len()),
        edges: all(|own| own.edges.len()),
        ..Changes::default()
    }
}
