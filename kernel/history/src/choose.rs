// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces and edges that were chosen, and how they are found again after the design has changed.
//!
//! A face is found by its name, an edge by the names of its two faces. Where a face is in pieces, or two faces meet in
//! several edges, what lies beside the chosen one and beside none of the others tells them apart. What is found is certain;
//! otherwise there is an error that names what is missing.

use crate::names::neighbours;
use crate::{Origins, Shown};
use body::Topology;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// A chosen face.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceRef {
    /// The name of its body.
    pub body: String,
    /// What it was made as. One of these names is enough to find it.
    pub names: Origins,
    /// Which piece it is, where there are several.
    pub among: Among,
}

/// A chosen edge.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeRef {
    /// The name of its body.
    pub body: String,
    /// What its two faces were made as.
    pub between: [Origins; 2],
    /// Which piece it is, where there are several.
    pub among: Among,
}

/// What tells one of several pieces with the same name from the others. Empty where there was only one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Among {
    /// What lies beside this piece and beside no other one.
    pub with: Vec<String>,
    /// What lies beside others and not beside this one.
    pub without: Vec<String>,
    /// How many other pieces had none of both beside them. When there are more of them later, one of them can be a part
    /// of this piece, and nobody knows which.
    pub unlike: u32,
    /// Where the same lies beside several pieces: its place among them by x, y and z of their middles, and their number.
    /// It counts only as long as there are so many.
    pub place: Option<(u32, u32)>,
}

/// One piece that may be meant: its number, what lies beside it, and its middle.
struct Piece {
    number: u32,
    beside: BTreeSet<String>,
    middle: Vec3,
}

impl FaceRef {
    /// The face that was made as `name`: all its pieces, where it is divided.
    pub fn named(body: &str, name: &str) -> FaceRef {
        FaceRef { body: body.into(), names: vec![name.into()], among: Among::default() }
    }

    /// The face with this number in the topology of a body.
    pub fn of(name: &str, shown: &Shown, face: u32) -> Result<FaceRef> {
        let names = shown.names.get(face as usize);
        let names = names.ok_or_else(|| Error::argument(format!("{name} has no face {face}")))?;
        let among = Among::tell(face, &faces_called(shown, names));
        Ok(FaceRef { body: name.into(), names: names.clone(), among })
    }

    /// The numbers of the face, or of its pieces, in the body as it is now.
    pub fn find(&self, shown: &Shown) -> Result<Vec<u32>> {
        self.among.choose(&faces_called(shown, &self.names)).map_err(|what| self.wrong(what))
    }

    fn wrong(&self, what: &str) -> Error {
        Error::refused(format!("the face {} of {} {what}", self.names.join("+"), self.body))
    }
}

impl EdgeRef {
    /// The edge between two faces that were made as these names: all of them, where there are several.
    pub fn named(body: &str, one: &str, other: &str) -> EdgeRef {
        EdgeRef { body: body.into(), between: [vec![one.into()], vec![other.into()]], among: Among::default() }
    }

    /// The edge with this number in the topology of a body.
    pub fn of(name: &str, shown: &Shown, edge: u32) -> Result<EdgeRef> {
        let found = shown.topology.edges.get(edge as usize);
        let found = found.ok_or_else(|| Error::argument(format!("{name} has no edge {edge}")))?;
        let [first, .., last] = found.faces[..] else {
            return Err(Error::refused(format!(
                "the edge {edge} of {name} is a free border and lies between no two faces"
            )));
        };
        let mut between = [first, last].map(|face| shown.names[face as usize].clone());
        between.sort();
        let among = Among::tell(edge, &edges_between(shown, &between));
        Ok(EdgeRef { body: name.into(), between, among })
    }

    /// The numbers of the edge, or of its pieces, in the body as it is now.
    pub fn find(&self, shown: &Shown) -> Result<Vec<u32>> {
        self.among.choose(&edges_between(shown, &self.between)).map_err(|what| self.wrong(what))
    }

    fn wrong(&self, what: &str) -> Error {
        let [one, other] = [0, 1].map(|side| self.between[side].join("+"));
        Error::refused(format!("the edge between {one} and {other} of {} {what}", self.body))
    }
}

impl Among {
    /// What tells the piece with this number from the others.
    fn tell(number: u32, pieces: &[Piece]) -> Among {
        let Some(own) = pieces.iter().find(|piece| piece.number == number) else { return Among::default() };
        if pieces.len() == 1 {
            return Among::default();
        }
        let others = || pieces.iter().filter(|piece| piece.number != number);
        let around: BTreeSet<&String> = others().flat_map(|piece| &piece.beside).collect();
        let with = own.beside.iter().filter(|name| !around.contains(name)).cloned().collect::<Vec<_>>();
        let without = around.into_iter().filter(|name| !own.beside.contains(*name)).cloned().collect::<Vec<_>>();
        let among = Among { with, without, unlike: 0, place: None };
        let count = |wanted| pieces.iter().filter(|piece| among.fits(piece) == wanted).count() as u32;
        if count(Some(true)) == 1 && among.fits(own) == Some(true) {
            return Among { unlike: count(None), ..among };
        }
        // Nothing tells it from all the others: then its place among those with the same beside them does
        let same: Vec<&Piece> = pieces.iter().filter(|piece| piece.beside == own.beside).collect();
        let place = same.iter().filter(|piece| before(piece.middle, own.middle)).count() as u32;
        let with = own.beside.iter().cloned().collect();
        Among { with, without: Vec::new(), unlike: 0, place: Some((place, same.len() as u32)) }
    }

    /// Whether this is the chosen piece; `None` when nothing says so.
    fn fits(&self, piece: &Piece) -> Option<bool> {
        if self.without.iter().any(|name| piece.beside.contains(name)) {
            return Some(false);
        }
        if self.with.is_empty() || self.with.iter().any(|name| piece.beside.contains(name)) {
            return Some(true);
        }
        None
    }

    fn choose(&self, pieces: &[Piece]) -> std::result::Result<Vec<u32>, &'static str> {
        if pieces.is_empty() {
            return Err("is gone");
        }
        if let Some((place, count)) = self.place {
            let mut same: Vec<&Piece> =
                pieces.iter().filter(|piece| piece.beside.iter().eq(self.with.iter())).collect();
            if same.len() != count as usize {
                return Err(
                    "is gone: it was one of several that only their place tells apart, and their number changed",
                );
            }
            same.sort_by_key(|piece| place_key(piece.middle));
            let own = same.get(place as usize).ok_or("has a place that is not among its pieces")?;
            return Ok(vec![own.number]);
        }
        let known: Vec<(u32, Option<bool>)> = pieces.iter().map(|piece| (piece.number, self.fits(piece))).collect();
        if known.iter().filter(|(_, fits)| fits.is_none()).count() > self.unlike as usize {
            return Err("is in pieces, and nothing beside them tells which one is meant");
        }
        let found: Vec<u32> = known.iter().filter(|(_, fits)| *fits == Some(true)).map(|(number, _)| *number).collect();
        if found.is_empty() { Err("is gone; others with this name are there") } else { Ok(found) }
    }
}

/// By x, then y, then z. Less than a thousandth of a millimetre counts as nothing, because it is noise.
fn before(one: Vec3, other: Vec3) -> bool {
    place_key(one) < place_key(other)
}

fn place_key(p: Vec3) -> [i64; 3] {
    [p.x, p.y, p.z].map(|x| (x * 1000.0).round() as i64)
}

fn share(one: &Origins, other: &Origins) -> bool {
    one.iter().any(|name| other.contains(name))
}

fn faces_called(shown: &Shown, names: &Origins) -> Vec<Piece> {
    let beside = neighbours(&shown.topology);
    let called = (0..shown.names.len()).filter(|face| share(&shown.names[*face], names));
    called
        .map(|face| Piece {
            number: face as u32,
            beside: beside[face].iter().flat_map(|other| shown.names[*other].clone()).collect(),
            middle: shown.topology.faces[face].centre,
        })
        .collect()
}

fn edges_between(shown: &Shown, between: &[Origins; 2]) -> Vec<Piece> {
    let own = &shown.topology;
    let mut found = Vec::new();
    for (number, edge) in (0..).zip(&own.edges) {
        let [a, b] = edge.faces[..] else { continue };
        let is = |face: u32, side: usize| share(&shown.names[face as usize], &between[side]);
        let first = if is(a, 0) && is(b, 1) {
            a
        } else if is(b, 0) && is(a, 1) {
            b
        } else {
            continue;
        };
        let middle = edge.curve.curve.point((edge.curve.start + edge.curve.end) / 2.0);
        found.push(Piece { number, beside: around(shown, own, number, first, [a, b]), middle });
    }
    found
}

/// What lies around an edge, seen from its first face: the faces at its beginning and at its end, when one walks with the
/// first face on the left, and whether it is a hole in that face.
fn around(shown: &Shown, own: &Topology, number: u32, first: u32, sides: [u32; 2]) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    let edge = &own.edges[number as usize];
    let walked = own.faces[first as usize].loops.iter().find_map(|border| {
        border.edges.iter().find(|(one, _)| *one == number).map(|(_, against)| (border.outer, *against))
    });
    let Some((outer, against)) = walked else { return all };
    if !outer {
        all.insert("hole".into());
    }
    let Some([start, end]) = edge.corners else { return all };
    let [start, end] = if against { [end, start] } else { [start, end] };
    for (word, corner) in [("from ", start), ("to ", end)] {
        for other in own.edges.iter().filter(|other| other.corners.is_some_and(|ends| ends.contains(&corner))) {
            for face in other.faces.iter().filter(|face| !sides.contains(face)) {
                all.extend(shown.names[*face as usize].iter().map(|name| format!("{word}{name}")));
            }
        }
    }
    all
}

/// The names of an edge's two faces, as a [`EdgeRef`] has them.
pub(crate) fn pair(own: &Topology, names: &[Origins], edge: usize) -> Option<[Origins; 2]> {
    let [a, b] = own.edges[edge].faces[..] else { return None };
    let mut pair = [names[a as usize].clone(), names[b as usize].clone()];
    pair.sort();
    Some(pair)
}
