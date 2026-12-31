// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From the bodies of a scene to exact faces.

use super::FACET;
use super::chart::{Chart, is_across};
use super::facets::flat;
use super::{borders, ends, laid, reading, seams, slivers};
use crate::exact::{Body, Edge, Face, Instance, Loop, Model, Product, Shell, Side};
use crate::{Error, Look, Part, Scene};
use body::measure::{Place, Tree};
use body::{Mesh, Shapes, Topology, topology_and_astray};
use geom::{Segment, Surface};
use num::{Matrix, Vec3};
use std::collections::BTreeMap;

/// An edge that ended farther than this beside its corner is worth a note, in millimetres.
const BENT: f64 = 1e-3;
/// So is an edge that lies farther than this beside one of its faces.
const ROUGH: f64 = 1e-4;

/// Whether every edge of the mesh is walked as often forwards as back: a solid has no gap.
pub(crate) fn closed(mesh: &Mesh) -> bool {
    let mut balance: BTreeMap<(u32, u32), i64> = BTreeMap::new();
    for &[a, b, c] in &mesh.triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *balance.entry((from.min(to), from.max(to))).or_default() += if from < to { 1 } else { -1 };
        }
    }
    balance.values().all(|&sum| sum == 0)
}

/// The model of a scene, and what a reader of the file should know about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// Ready for `write`.
    pub model: Model,
    /// What is not as it should be: bodies whose curved faces became flat facets, each with the reason, those with a face
    /// around a surface that has no seam, those with an edge that had to be bent to reach its corner, and those with
    /// faces that another program reads as another part of their surface. Empty when all is exact.
    pub notes: Vec<String>,
}

/// A scene as a model for `write`: a product for each part, and one around them when there are several items or one that
/// is moved.
///
/// Every face lies on its exact surface, and its edges are the exact curves that `body::topology` finds. When that finds
/// no faces, because a surface is a spline for example, the whole body becomes flat: its plane faces stay as they are,
/// and every other triangle, joined with its neighbours in the same plane, is a face with the name `FACET`. That is
/// 0.002 mm beside the true shape, as the triangles are.
///
/// A note tells where an edge takes another way than the triangles, see `body::astray`: the file is wrong there. Another one
/// tells where an edge lies more than 0.0001 mm beside its faces, because only triangles have given it. One that lies more
/// than 0.01 mm beside its faces or its corners, the most that the car industry allows, has that in its note: parts from
/// other programs can be so. More than 0.02 mm is an error that names the place.
pub fn model(scene: &Scene) -> Result<Made, Error> {
    scene.check()?;
    let mut made = Made { model: Model::default(), notes: Vec::new() };
    for part in &scene.parts {
        let (bodies, note) = bodies(scene.shapes, part, &scene.looks)?;
        made.notes.extend(note);
        made.model.products.push(Product { name: part.name.to_string(), bodies, parts: Vec::new() });
    }
    let alone = scene.items.len() == 1 && scene.parts.len() == 1;
    if alone && scene.items[0].place.is_none_or(|place| place == Matrix::IDENTITY) {
        made.model.roots = vec![0];
        return Ok(made);
    }
    let instance = |item: &crate::Item| Instance {
        name: item.name.to_string(),
        product: item.part,
        place: item.place.unwrap_or(Matrix::IDENTITY),
    };
    let parts = scene.items.iter().map(instance).collect();
    // The outer product comes first, as in the files of other programs
    made.model.products.insert(0, Product { name: scene.name.to_string(), bodies: Vec::new(), parts });
    for part in &mut made.model.products[0].parts {
        part.product += 1;
    }
    made.model.roots = vec![0];
    Ok(made)
}

/// The faces of one body, for a caller who puts products together: one solid for each piece that hangs together, all with
/// the name and the look of the part. The text is a note as in `Made`.
pub fn bodies(shapes: &Shapes, part: &Part, looks: &[Look]) -> Result<(Vec<Body>, Option<String>), Error> {
    bodies_on(shapes, part, None, looks)
}

/// The same for a body whose faces and edges are known, which saves the time to look for them.
pub(super) fn bodies_on(
    shapes: &Shapes,
    part: &Part,
    topology: Option<&Topology>,
    looks: &[Look],
) -> Result<(Vec<Body>, Option<String>), Error> {
    part.check(looks.len())?;
    let wrong = |what: String| Error::new(part.name, what);
    let color = |look: usize| looks[look].color.clone();
    let (mut notes, mut is_exact) = (Vec::new(), true);
    let mut pieces = match exact(shapes, part.body, topology) {
        Ok((pieces, astray)) => {
            if let Some(&edge) = astray.first() {
                let Segment { curve, start, end } = &pieces.edges[edge as usize].curve;
                let p = curve.point((start + end) / 2.0);
                notes.push(format!(
                    "the way of {} of its edges is not that of its triangles, so the file is wrong there, the first at \
                     {:.4}, {:.4}, {:.4}",
                    astray.len(),
                    p.x,
                    p.y,
                    p.z
                ));
            }
            pieces
        }
        Err(reason) => {
            if !part.faces.is_empty() {
                return Err(wrong(format!("single faces have looks, but {reason}")));
            }
            is_exact = false;
            if part.body.solid && !closed(&part.body.mesh) {
                return Err(wrong(format!("the solid is open: {reason}")));
            }
            let pieces = flat(shapes, part.body).map_err(wrong)?;
            if pieces.faces.iter().any(|face| face.name == FACET) {
                notes.push(format!("its curved faces are flat facets, because {reason}"));
            }
            pieces
        }
    };
    for &(face, look) in &part.faces {
        let Some(face) = pieces.faces.get_mut(face as usize) else {
            return Err(wrong(format!("the body has no face {face}")));
        };
        if part.look != Some(look) {
            face.color = Some(color(look));
        }
    }
    if is_exact {
        borders::shorten(&mut pieces);
        slivers::take_out(&mut pieces).map_err(wrong)?;
        let without = seams::add(&mut pieces);
        if let Some(&face) = without.first() {
            let (count, p) = (without.len(), slivers::middle(&pieces, face));
            notes.push(format!(
                "no place for a seam on {count} faces, the first at {:.4}, {:.4}, {:.4}; other programs can take them for \
                 another part of their surface",
                p.x, p.y, p.z
            ));
        }
        let (gap, p) = ends::meet(&mut pieces);
        if gap > ends::MOST {
            return Err(wrong(ends::too_far(gap, p)));
        }
        if gap > BENT {
            notes.push(format!(
                "an edge ended {gap:.4} mm beside its corner at {:.4}, {:.4}, {:.4} and is bent to reach it{}",
                p.x,
                p.y,
                p.z,
                ends::above(gap)
            ));
        }
        laid::again(&mut pieces);
        ends::close(&mut pieces).map_err(|p| {
            wrong(format!(
                "an edge begins and ends in the corner at {:.4}, {:.4}, {:.4}, and its curve does not",
                p.x, p.y, p.z
            ))
        })?;
        if let Some(reading::Misread { faces, area: [own, found] }) = reading::misread(&pieces, &without) {
            let p = slivers::middle(&pieces, faces[0]);
            notes.push(format!(
                "other programs read {} faces as another part of their surface, the first at {:.4}, {:.4}, {:.4}: the \
                 body has {found:.4} mm² for them instead of {own:.4} mm²",
                faces.len(),
                p.x,
                p.y,
                p.z
            ));
        }
    }
    pieces.faces.iter_mut().for_each(|face| face.flipped ^= is_across(face, &pieces.edges));
    let bodies = split(pieces, &part.body.mesh, part.body.solid).map_err(wrong)?;
    let named = |body| Body { name: part.name.to_string(), color: part.look.map(color), ..body };
    let (far, p) = ends::farthest(&bodies);
    if far > ends::MOST {
        return Err(wrong(ends::too_far(far, p)));
    }
    if is_exact && far > ROUGH {
        let above = ends::above(far);
        notes.push(format!("an edge lies {far:.4} mm beside a face at {:.4}, {:.4}, {:.4}{above}", p.x, p.y, p.z));
    }
    let note = (!notes.is_empty()).then(|| format!("{}: {}", part.name, notes.join("; ")));
    Ok((bodies.into_iter().map(named).collect(), note))
}

/// All faces of a body in one table, with the triangles that each came from and its area.
#[derive(Clone, Default)]
pub struct Pieces {
    /// `flipped` tells here how u and v turn, not the normal; see `is_across`.
    pub faces: Vec<Face>,
    pub triangles: Vec<Vec<u32>>,
    pub areas: Vec<f64>,
    pub edges: Vec<Edge>,
    pub corners: Vec<Vec3>,
}

/// The faces on their exact surfaces, in the order of `body::Topology`, and the numbers of the edges that are astray. Of
/// faces that are known nobody asks that again.
fn exact(shapes: &Shapes, body: &body::Body, known: Option<&Topology>) -> Result<(Pieces, Vec<u32>), String> {
    let (found, astray) = match known {
        Some(known) => (known.clone(), Vec::new()),
        None => topology_and_astray(shapes, body).map_err(|error| error.to_string())?,
    };
    let mut pieces = Pieces { corners: found.corners, ..Pieces::default() };
    for edge in found.edges {
        let [start, end] = edge.corners.unwrap_or_else(|| {
            // A closed curve has a corner in a file, where it begins
            pieces.corners.push(edge.curve.start_point());
            [pieces.corners.len() as u32 - 1; 2]
        });
        pieces.edges.push(Edge { curve: edge.curve, start, end });
    }
    for face in found.faces {
        let surface = shapes.surfaces[face.surface as usize].clone();
        let side = |&(edge, back): &(u32, bool)| Side { edge, forward: !back };
        let mut loops: Vec<Loop> =
            face.loops.iter().map(|border| Loop::Edges(border.edges.iter().map(side).collect())).collect();
        if let Some(tip) = tip_inside(&surface, &face.triangles, &body.mesh, &loops, &pieces) {
            pieces.corners.push(tip);
            loops.push(Loop::Corner(pieces.corners.len() as u32 - 1));
        }
        if loops.is_empty()
            && let Some(line) = tip_to_tip(&surface, &face.triangles, &body.mesh)
        {
            pieces.corners.extend([line.start_point(), line.end_point()]);
            let corner = pieces.corners.len() as u32 - 2;
            pieces.edges.push(Edge { curve: line, start: corner, end: corner + 1 });
            let edge = pieces.edges.len() as u32 - 1;
            loops.push(Loop::Edges([true, false].map(|forward| Side { edge, forward }).to_vec()));
        }
        let mut made = Face { name: String::new(), color: None, surface, flipped: face.reversed, loops };
        made.flipped ^= is_across(&made, &pieces.edges);
        pieces.faces.push(made);
        pieces.triangles.push(face.triangles);
        pieces.areas.push(face.area);
    }
    Ok((pieces, astray))
}

/// The tip of a cone, when the face goes over it. The edges around do not say so, and a file must: without it the face
/// could as well be the endless other side of its border.
fn tip_inside(surface: &Surface, triangles: &[u32], mesh: &Mesh, loops: &[Loop], pieces: &Pieces) -> Option<Vec3> {
    let Surface::Cone { frame, radius, half_angle } = surface else {
        return None;
    };
    let tip = frame.origin - frame.z * (radius / half_angle.tan());
    let near = |p: Vec3| (p - tip).length() < 1e-5;
    let mut corners = triangles.iter().flat_map(|&t| mesh.triangles[t as usize]);
    if !corners.any(|corner| near(mesh.points[corner as usize])) {
        return None;
    }
    let on_border = loops.iter().any(|border| match border {
        Loop::Corner(corner) => near(pieces.corners[*corner as usize]),
        Loop::Edges(sides) => sides.iter().any(|side| {
            let edge = &pieces.edges[side.edge as usize];
            [edge.start, edge.end].iter().any(|&corner| near(pieces.corners[corner as usize]))
        }),
    });
    (!on_border).then_some(tip)
}

/// A line between the tips of a lemon or an apple that is a whole face, as the seam of it. Without a border a file would
/// name the ring as a whole, which goes through itself.
fn tip_to_tip(surface: &Surface, triangles: &[u32], mesh: &Mesh) -> Option<Segment> {
    let Surface::Torus { frame, major, minor } = surface else { return None };
    if major >= minor {
        return None;
    }
    let out = |p: &Vec3| (*p - frame.origin).cross(frame.z).length();
    let corners = triangles.iter().flat_map(|&t| mesh.triangles[t as usize]).map(|i| mesh.points[i as usize]);
    let chart = Chart::new(surface, corners.max_by(|a, b| out(a).total_cmp(&out(b)))?)?;
    chart.line(0, 0.0, chart.range[1])
}

/// One body for each piece that hangs together: a solid is one shell outside and its hollows.
fn split(pieces: Pieces, mesh: &Mesh, solid: bool) -> Result<Vec<Body>, String> {
    let mut shells = shells(&pieces);
    if !solid {
        let sheet = |faces: &Vec<u32>| {
            let mut walks = vec![0i32; pieces.edges.len()];
            for side in sides(&pieces, faces) {
                walks[side.edge as usize] += if side.forward { 1 } else { -1 };
            }
            take(&pieces, &[faces], false, walks.iter().all(|&walks| walks == 0))
        };
        return Ok(shells.iter().map(sheet).collect());
    }
    if shells.len() == 1 {
        return Ok(vec![take(&pieces, &[&shells[0]], true, true)]);
    }
    // A hollow has its faces the other way round, so its volume counts as negative
    let part = |faces: &Vec<u32>| {
        // Only the points that it needs: a body can be thousands of balls
        let (mut part, mut numbers) = (Mesh::default(), BTreeMap::new());
        for &triangle in faces.iter().flat_map(|&face| &pieces.triangles[face as usize]) {
            part.triangles.push(mesh.triangles[triangle as usize].map(|old| {
                *numbers.entry(old).or_insert_with(|| {
                    part.points.push(mesh.points[old as usize]);
                    part.points.len() as u32 - 1
                })
            }));
            part.surfaces.push(mesh.surfaces[triangle as usize]);
        }
        part
    };
    let base = mesh.points[0];
    let volume = |part: &Mesh| {
        let one = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|corner| part.points[corner as usize] - base);
            a.dot(b.cross(c)) / 6.0
        };
        part.triangles.iter().map(one).sum::<f64>()
    };
    let mut parts: Vec<Mesh> = shells.iter().map(part).collect();
    // The walls of a slit without width are nothing
    let size = |part: &Mesh| {
        let one = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a).length() / 2.0;
        part.triangles.iter().map(|t| one(t.map(|corner| part.points[corner as usize]))).sum::<f64>()
    };
    let stays: Vec<bool> =
        parts.iter().map(|part| volume(part).abs() > slivers::NOTHING * (size(part) + 1e-3)).collect();
    let (mut a, mut b) = (stays.iter(), stays.iter());
    shells.retain(|_| a.next() == Some(&true));
    parts.retain(|_| b.next() == Some(&true));
    if shells.is_empty() {
        return Err("none of its pieces has a width".into());
    }
    let volumes: Vec<f64> = parts.iter().map(volume).collect();
    let mut outer: Vec<(usize, Vec<&Vec<u32>>)> =
        (0..shells.len()).filter(|&i| volumes[i] > 0.0).map(|i| (i, vec![&shells[i]])).collect();
    // The smallest solid around a hollow is the one that it belongs to
    outer.sort_by(|a, b| volumes[a.0].total_cmp(&volumes[b.0]));
    let mut trees = Vec::with_capacity(outer.len());
    for (i, _) in &outer {
        trees.push(Tree::new(&parts[*i]).map_err(|error| error.to_string())?);
    }
    for i in (0..shells.len()).filter(|&i| volumes[i] <= 0.0) {
        let corners = || parts[i].triangles.iter().flatten().map(|&corner| parts[i].points[corner as usize]);
        // A hollow can touch the outside in single points, so more than one may have to be asked
        let inside = |tree: &Tree| {
            corners().find_map(|p| match tree.place(p, 1e-6) {
                Some(Place::Inside) => Some(true),
                Some(Place::Outside) => Some(false),
                _ => None,
            })
        };
        let Some(k) = trees.iter().position(|tree| inside(tree) == Some(true)) else {
            return Err("a hollow of the body is not inside of it".into());
        };
        outer[k].1.push(&shells[i]);
    }
    outer.sort_by_key(|(i, _)| *i);
    Ok(outer.iter().map(|(_, shells)| take(&pieces, shells, true, true)).collect())
}

fn sides<'a>(pieces: &'a Pieces, faces: &'a [u32]) -> impl Iterator<Item = &'a Side> {
    let loops = faces.iter().flat_map(|&face| &pieces.faces[face as usize].loops);
    loops.flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] })
}

/// The faces that hang together by their edges, in the order of their first faces.
pub fn shells(pieces: &Pieces) -> Vec<Vec<u32>> {
    let mut of_edge: Vec<Vec<u32>> = vec![Vec::new(); pieces.edges.len()];
    let all: Vec<u32> = (0..pieces.faces.len() as u32).collect();
    for face in &all {
        for side in sides(pieces, &[*face]) {
            of_edge[side.edge as usize].push(*face);
        }
    }
    let mut seen = vec![false; all.len()];
    let mut result = Vec::new();
    for &first in &all {
        if seen[first as usize] {
            continue;
        }
        seen[first as usize] = true;
        let mut shell = vec![first];
        let mut next = 0;
        while next < shell.len() {
            let face = shell[next];
            for side in sides(pieces, &[face]) {
                for &other in &of_edge[side.edge as usize] {
                    if !seen[other as usize] {
                        seen[other as usize] = true;
                        shell.push(other);
                    }
                }
            }
            next += 1;
        }
        shell.sort_unstable();
        result.push(shell);
    }
    result
}

/// A body from some of the faces, with only the edges and corners that they need.
pub fn take(pieces: &Pieces, shells: &[&Vec<u32>], solid: bool, closed: bool) -> Body {
    let mut body = Body { solid, ..Body::default() };
    let (mut edges, mut corners): (BTreeMap<u32, u32>, BTreeMap<u32, u32>) = (BTreeMap::new(), BTreeMap::new());
    let mut corner = |body: &mut Body, old: u32| {
        *corners.entry(old).or_insert_with(|| {
            body.corners.push(pieces.corners[old as usize]);
            body.corners.len() as u32 - 1
        })
    };
    for shell in shells {
        let first = body.faces.len() as u32;
        for &face in *shell {
            let mut face = pieces.faces[face as usize].clone();
            for border in &mut face.loops {
                let sides = match border {
                    Loop::Corner(number) => {
                        *number = corner(&mut body, *number);
                        continue;
                    }
                    Loop::Edges(sides) => sides,
                };
                for side in sides {
                    side.edge = if let Some(&edge) = edges.get(&side.edge) {
                        edge
                    } else {
                        let Edge { curve, start, end } = pieces.edges[side.edge as usize].clone();
                        let (start, end) = (corner(&mut body, start), corner(&mut body, end));
                        for (p, number) in [(curve.start_point(), start), (curve.end_point(), end)] {
                            body.gap = body.gap.max((p - body.corners[number as usize]).length());
                        }
                        body.edges.push(Edge { curve, start, end });
                        edges.insert(side.edge, body.edges.len() as u32 - 1);
                        body.edges.len() as u32 - 1
                    };
                }
            }
            body.faces.push(face);
        }
        body.shells.push(Shell { closed, faces: (first..body.faces.len() as u32).collect() });
    }
    body
}
