// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Names for faces that last: a face is called after the step that made it and what it is there, never by a number.
//!
//! | Name | What it is |
//! | --- | --- |
//! | `#1.top` | what step 1 made as its top |
//! | `#5.on(#1.top\|#1.side 2)` | what step 5 put in the place of the edge between these two, such as a rounding |
//! | `#5.by(#1.top\|#5.wall)` | another face of step 5, called after the faces beside it |
//! | `#5.in(#1.top)` | the inner side that a shell gave to the top |
//! | `#4:2(#1.top)` | the top in copy 2 of step 4 |
//! | `#6>§1.top` | the top of a body that step 6 took from another design, by whose step 1 it was made |
//! | `#7.face 3 of 14` | a face of a step that tells nothing about its faces; the name is gone when their number changes |
//!
//! A step has its number for ever: it stays when the step is moved or gets another name. What a step only cuts, joins or
//! moves keeps the names that it has. Pieces of one face have the same name; [`Among`](crate::Among) tells them apart.

use crate::{Drawn, Named, Origins};
use body::measure::Patch;
use body::{Body, Edge, Face, Shapes, Topology, topology, traced};
use geom::DISTANCE;
use num::{Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// A longer name is written as its checksum.
const LONGEST: usize = 240;
/// A place that a step gives for a face lies on it when it is this close, in millimetres. Spline surfaces are laid
/// through their curves this exactly.
const ON: f64 = DISTANCE;

/// What a step knows about a face that it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// Places on the face: its surface goes through all of them, and at least one lies inside of its borders.
    pub points: Vec<Vec3>,
    /// What the face is.
    pub name: MarkName,
    /// A face counts also when none of the places lies inside of its borders, as long as only one face fits.
    pub loose: bool,
}

/// What a face with a mark is called.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkName {
    /// What it is in this step: "top", "side 3".
    Role(String),
    /// The same face as before, at another place.
    Same(Origins),
}

impl Mark {
    /// A face with this role.
    pub fn role(role: impl Into<String>, points: Vec<Vec3>) -> Mark {
        Mark { points, name: MarkName::Role(role.into()), loose: false }
    }

    /// A face that was there before and lies somewhere else now.
    pub fn same(origins: &Origins, points: Vec<Vec3>) -> Mark {
        Mark { points, name: MarkName::Same(origins.clone()), loose: true }
    }
}

/// Marks for the walls over the sides of a sketch: "side 1" for the side with the name 1. `goes` leads from a point of the
/// sketch to points on the wall over it.
pub(crate) fn walls(drawn: &Drawn, goes: impl Fn(Vec3) -> Vec<Vec3>) -> Vec<Mark> {
    let mark = |(name, segment): (&str, &geom::Segment)| {
        // Not the ends: there the next wall begins
        let at = |share: f64| segment.curve.point(segment.start + (segment.end - segment.start) * share);
        let points = [0.5, 0.27, 0.71].map(|share| drawn.place.point(at(share)));
        Mark::role(format!("side {name}"), points.into_iter().flat_map(&goes).collect())
    };
    drawn.sides().map(mark).collect()
}

/// Names the faces of a body that comes out of others.
pub(crate) struct Naming<'a> {
    pub step: u32,
    pub shapes: &'a Shapes,
    /// Whose faces it may still have.
    pub from: &'a [&'a Named],
    pub marks: &'a [Mark],
    /// Edges that the step worked on: the place of the body in `from`, its name, and the number of the edge.
    pub edges: &'a [(usize, String, u32)],
    /// Put before the names of new faces: "hole 2 ".
    pub part: &'a dyn Fn(Vec3) -> String,
}

impl Naming<'_> {
    pub fn name(&self, body: Body) -> Result<Named> {
        let own = topology(self.shapes, &body)?;
        let count = own.faces.len();
        let given: Vec<_> = self.from.iter().map(|one| (&one.body, &one.topology)).collect();
        let traced = traced(self.shapes, &given, (&body, &own))?;
        let sources = traced.sources.iter().map(|sources| {
            let all = sources.iter().flat_map(|from| &self.from[from.body as usize].names[from.face as usize]);
            all.cloned().collect::<BTreeSet<String>>()
        });
        let mut names: Vec<BTreeSet<String>> = sources.collect();
        let new: Vec<bool> = names.iter().map(BTreeSet::is_empty).collect();
        for mark in self.marks {
            for face in self.marked(&body, &own, mark)? {
                match &mark.name {
                    MarkName::Role(role) if new[face] => {
                        names[face].insert(format!("#{}.{role}", self.step));
                    }
                    MarkName::Same(origins) => names[face].extend(origins.iter().cloned()),
                    MarkName::Role(_) => {}
                }
            }
        }

        let beside = neighbours(&own);
        let mut grown = Vec::new();
        for face in 0..count {
            if !names[face].is_empty() {
                continue;
            }
            // An edge between two faces that both touch the new one, and nearer to it than all others like that
            let mut best: Option<(f64, usize)> = None;
            for (i, (from, _, edge)) in self.edges.iter().enumerate() {
                let one = self.from[*from];
                let edge = &one.topology.edges[*edge as usize];
                let touches = |number: &u32| {
                    let wanted = &one.names[*number as usize];
                    beside[face]
                        .iter()
                        .any(|other| !new[*other] && wanted.iter().any(|name| names[*other].contains(name)))
                };
                if edge.faces.iter().all(touches) {
                    let far = apart(&body, &own.faces[face], edge);
                    if best.is_none_or(|(least, _)| far < least) {
                        best = Some((far, i));
                    }
                }
            }
            if let Some((_, i)) = best {
                let (from, name, edge) = &self.edges[i];
                grown.push((face as u32, name.clone(), *edge));
                let one = self.from[*from];
                let [a, b] = [0, 1].map(|side| {
                    one.topology.edges[*edge as usize].faces.get(side).map(|face| one.names[*face as usize].join("+"))
                });
                let mut sides = [a.unwrap_or_default(), b.unwrap_or_default()];
                sides.sort();
                names[face].insert(short(format!("#{}.on({})", self.step, sides.join("|")), self.step));
            }
        }

        // The rest is called after its neighbours, from those with a name inwards
        for _ in 0..count {
            let mut found = Vec::new();
            for face in (0..count).filter(|face| names[*face].is_empty()) {
                let around: BTreeSet<String> = beside[face]
                    .iter()
                    .filter(|other| !names[**other].is_empty())
                    .map(|other| names[*other].iter().cloned().collect::<Vec<_>>().join("+"))
                    .collect();
                if !around.is_empty() {
                    let around = around.into_iter().collect::<Vec<_>>().join("|");
                    let part = (self.part)(middle(&body, &own.faces[face]));
                    found.push((face, short(format!("#{}.{part}by({around})", self.step), self.step)));
                }
            }
            if found.is_empty() {
                break;
            }
            found.into_iter().for_each(|(face, name)| {
                names[face].insert(name);
            });
        }
        for (face, names) in names.iter_mut().enumerate().filter(|(_, names)| names.is_empty()) {
            names.insert(format!("#{}.face {} of {count}", self.step, face + 1));
        }
        let names = names.into_iter().map(|names| names.into_iter().collect()).collect();
        Ok(Named { body, topology: own, names, grown })
    }

    /// The faces that a mark means: several, where the face is in pieces.
    fn marked(&self, body: &Body, own: &Topology, mark: &Mark) -> Result<Vec<usize>> {
        let mut inside = Vec::new();
        let mut through = Vec::new();
        for (number, face) in own.faces.iter().enumerate() {
            let surface = &self.shapes.surfaces[face.surface as usize];
            let feet: Vec<_> = mark.points.iter().map(|p| surface.nearest(*p)).collect();
            if feet.is_empty() || feet.iter().any(|foot| foot.distance.abs() > ON) {
                continue;
            }
            through.push(number);
            let patch = Patch::new(self.shapes, &body.mesh, own, number)?;
            if feet.iter().any(|foot| patch.has(foot.u, foot.v)) {
                inside.push(number);
            }
        }
        if inside.is_empty() && mark.loose && through.len() == 1 {
            return Ok(through);
        }
        Ok(inside)
    }
}

/// The names of a body after it was moved, turned, mirrored or scaled: triangles and faces keep their order.
pub(crate) fn copied(shapes: &Shapes, one: &Named, body: Body, copy: Option<(u32, String)>) -> Result<Named> {
    let topology = topology(shapes, &body)?;
    let name = |origins: &Origins| match &copy {
        None => origins.clone(),
        Some((step, copy)) => origins.iter().map(|name| short(format!("#{step}:{copy}({name})"), *step)).collect(),
    };
    if topology.faces.len() != one.names.len() {
        return Err(num::Error::broken("a moved body has another number of faces"));
    }
    Ok(Named { body, topology, names: one.names.iter().map(name).collect(), grown: Vec::new() })
}

fn short(name: String, step: u32) -> String {
    if name.len() <= LONGEST {
        return name;
    }
    format!("#{step}.~{}", &io::sha256(name.as_bytes())[..24])
}

/// For each face those that share an edge with it.
pub(crate) fn neighbours(own: &Topology) -> Vec<BTreeSet<usize>> {
    let mut beside = vec![BTreeSet::new(); own.faces.len()];
    for edge in &own.edges {
        if let [a, b] = edge.faces[..]
            && a != b
        {
            beside[a as usize].insert(b as usize);
            beside[b as usize].insert(a as usize);
        }
    }
    beside
}

/// How far the middle of an edge is from the corners of the triangles of a face.
fn apart(body: &Body, face: &Face, edge: &Edge) -> f64 {
    let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
    let corners = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
    corners.map(|corner| (body.mesh.points[corner as usize] - middle).length()).fold(f64::INFINITY, f64::min)
}

/// The middle of the corners of a face.
fn middle(body: &Body, face: &Face) -> Vec3 {
    let corners = face.triangles.iter().flat_map(|t| body.mesh.triangles[*t as usize]);
    let (sum, count) =
        corners.fold((Vec3::ZERO, 0.0), |(sum, count), corner| (sum + body.mesh.points[corner as usize], count + 1.0));
    sum / f64::max(count, 1.0)
}

/// Places on a face, as far from its borders as its triangles allow: the middles of its largest triangles.
pub(crate) fn places(body: &Body, face: &Face) -> Vec<Vec3> {
    let mut all: Vec<(f64, Vec3)> = face
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = body.mesh.triangles[*t as usize].map(|corner| body.mesh.points[corner as usize]);
            ((b - a).cross(c - a).length(), (a + b + c) / 3.0)
        })
        .collect();
    all.sort_by(|one, other| other.0.total_cmp(&one.0));
    all.into_iter().take(6).map(|(_, middle)| middle).collect()
}

/// A name with the names of the steps in the place of their numbers, for a person to read.
pub(crate) fn readable(name: &str, steps: &BTreeMap<u32, String>) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        let digits = rest[at + 1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - at - 1);
        let (number, behind) = rest[at + 1..].split_at(digits);
        match number.parse().ok().and_then(|number: u32| steps.get(&number)) {
            Some(step) => out.push_str(step),
            None => out.push_str(&format!("step {number}")),
        }
        rest = behind;
    }
    (out + rest).replace('§', "step ")
}
