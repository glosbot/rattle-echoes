// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From faces that share their edges to bodies that look outwards.

use super::map::Map;
use super::soup::{Patch, Soup};
use super::{Kind, Part};
use crate::exact::{self, Edge, Face, Loop, Shell, Side};
use crate::faces::{Kept, made};
use crate::measure::{Place, Tree};
use crate::{Body, Mesh, Shapes};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// Faces that hang together.
struct Group {
    patches: Vec<usize>,
    closed: bool,
    /// All faces have a common side.
    agrees: bool,
}

/// The bodies of all faces, the solids first.
pub(super) fn build(shapes: &mut Shapes, soup: &mut Soup, exact: &exact::Body) -> Result<Vec<Part>> {
    soup.patches.iter().try_for_each(|patch| on_its_surface(patch, soup.limits.reach))?;
    if soup.patches.is_empty() {
        return Err(Error::refused("heal: nothing is left of this body, all of its faces are too small"));
    }
    let before: Vec<bool> = soup.patches.iter().map(|patch| patch.flipped).collect();
    let groups = grouped(soup);
    let nothing = Mesh::default();
    // Closed ones first by themselves: which of them look outwards, and which lies in which
    let mut closed: Vec<(Vec<usize>, Body)> = Vec::new();
    let mut open = Vec::new();
    for group in groups {
        if !group.closed || !group.agrees {
            open.push(group.patches);
            continue;
        }
        let own = table(soup, std::slice::from_ref(&group.patches), true, exact);
        let (mut body, outwards) = made(shapes, &own, &Kept::nothing(&nothing), None)?;
        if !outwards {
            for number in &group.patches {
                turn(&mut soup.patches[*number]);
            }
            body.mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }
        closed.push((group.patches, body));
    }
    let count = closed.len();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); count];
    if count > 1 {
        let trees = closed.iter().map(|(_, body)| Tree::new(&body.mesh)).collect::<Result<Vec<_>>>()?;
        for i in 0..count {
            let p = closed[i].1.mesh.points[0];
            around[i] = (0..count).filter(|&j| j != i && trees[j].place(p, 0.0) == Some(Place::Inside)).collect();
        }
    }
    let mut parts = Vec::new();
    for i in (0..count).filter(|i| around[*i].len().is_multiple_of(2)) {
        let holds = |j: &usize| around[*j].len() == around[i].len() + 1 && around[*j].contains(&i);
        let hollows: Vec<usize> = (0..count).filter(holds).collect();
        let mut shells = vec![closed[i].0.clone()];
        for &j in &hollows {
            // What lies around a hollow looks into it
            for number in &closed[j].0 {
                turn(&mut soup.patches[*number]);
            }
            shells.push(closed[j].0.clone());
        }
        let faces = table(soup, &shells, true, exact);
        let body = if hollows.is_empty() {
            closed[i].1.clone()
        } else {
            made(shapes, &faces, &Kept::nothing(&nothing), None)?.0
        };
        parts.push(Part { faces, body });
    }
    for patches in open {
        let faces = table(soup, &[patches], false, exact);
        let (body, _) = made(shapes, &faces, &Kept::nothing(&nothing), None)?;
        parts.push(Part { faces, body });
    }
    tell(soup, &before);
    Ok(parts)
}

/// Writes down which faces were turned, and which outlines only ran the wrong way.
fn tell(soup: &mut Soup, before: &[bool]) {
    let known: Vec<usize> = (0..soup.patches.len()).filter(|i| soup.patches[*i].face != u32::MAX).collect();
    let turned = |i: &usize| soup.patches[*i].flipped != before[*i];
    let place = |patch: &Patch| patch.ways().next().map_or(Vec3::ZERO, |way| way.middle());
    let mut lines = Vec::new();
    if !known.is_empty() && known.iter().all(turned) {
        lines.push((Kind::Inwards, None, place(&soup.patches[known[0]])));
    } else {
        for i in known.iter().filter(|i| turned(i)) {
            lines.push((Kind::Turned, Some(soup.patches[*i].face), place(&soup.patches[*i])));
        }
        for i in known.iter().filter(|i| !turned(i)) {
            for ring in soup.patches[*i].rings.iter().filter(|ring| ring.turned) {
                lines.push((Kind::Direction, Some(soup.patches[*i].face), ring.ways[0].middle()));
            }
        }
    }
    for (kind, face, place) in lines {
        soup.log(kind, face, place, 0.0, 0.0);
    }
}

/// The same face seen from its other side.
fn turn(patch: &mut Patch) {
    patch.flipped = !patch.flipped;
}

/// Finds the faces that hang together, and turns them until neighbours look to the same side. As few as possible turn.
fn grouped(soup: &mut Soup) -> Vec<Group> {
    let count = soup.patches.len();
    let sides = soup.sides();
    let mut beside: Vec<Vec<(usize, bool)>> = vec![Vec::new(); count];
    let mut free = vec![false; count];
    // Over an edge with two sides one knows how they lie; over one with more, only that they touch
    for sides in sides.values() {
        if let [a, b] = sides[..] {
            let same = soup.way(a).forward == soup.way(b).forward;
            beside[a[0]].push((b[0], same));
            beside[b[0]].push((a[0], same));
        } else {
            let forward = |side: &&[usize; 3]| soup.way(**side).forward != soup.patches[side[0]].flipped;
            if sides.iter().filter(forward).count() * 2 != sides.len() {
                sides.iter().for_each(|side| free[side[0]] = true);
            }
        }
    }
    let mut side: Vec<Option<bool>> = vec![None; count];
    let mut groups = Vec::new();
    for first in 0..count {
        if side[first].is_some() {
            continue;
        }
        side[first] = Some(soup.patches[first].flipped);
        let (mut patches, mut next, mut agrees) = (vec![first], 0, true);
        while next < patches.len() {
            let own = patches[next];
            next += 1;
            for &(other, same) in &beside[own] {
                // Two that go along an edge in the same direction look to different sides
                let wanted = side[own].map(|own| own != same);
                match side[other] {
                    None => {
                        side[other] = wanted;
                        patches.push(other);
                    }
                    known => agrees &= known == wanted,
                }
            }
        }
        patches.sort_unstable();
        if agrees {
            let turned = patches.iter().filter(|i| side[**i] != Some(soup.patches[**i].flipped)).count();
            for i in &patches {
                let flipped = side[*i] == Some(true);
                let flipped = flipped != (turned * 2 > patches.len());
                if flipped != soup.patches[*i].flipped {
                    // On a closed surface the outline may be what is wrong, and not the side
                    if soup.patches[*i].unsure && smaller(&soup.patches[*i]) {
                        soup.patches[*i].rings.iter_mut().for_each(super::soup::Ring::turn);
                    } else {
                        soup.patches[*i].flipped = flipped;
                    }
                }
            }
        }
        let closed = patches.iter().all(|i| !free[*i]);
        groups.push(Group { patches, closed, agrees });
    }
    groups
}

/// Whether the outlines run so that the face is all of its surface but a small part.
fn smaller(patch: &Patch) -> bool {
    let map = Map::new(&patch.surface, &patch.near());
    let drawn: Vec<_> = patch.rings.iter().map(|ring| map.draw(&ring.ways)).collect();
    drawn.len() == 1 && !drawn[0].runs_around() && drawn[0].area() < 0.0
}

/// The faces of some shells as a file holds them.
fn table(soup: &Soup, shells: &[Vec<usize>], solid: bool, exact: &exact::Body) -> exact::Body {
    let mut result = exact::Body { name: exact.name.clone(), color: exact.color.clone(), solid, ..Default::default() };
    let mut corners: BTreeMap<usize, u32> = BTreeMap::new();
    let mut edges: BTreeMap<usize, u32> = BTreeMap::new();
    for patches in shells {
        let mut shell = Shell { closed: solid, faces: Vec::new() };
        for number in patches {
            let patch = &soup.patches[*number];
            let mut loops = Vec::new();
            for ring in &patch.rings {
                let mut sides = Vec::with_capacity(ring.ways.len());
                for way in &ring.ways {
                    let [start, end] = soup.ends(way).map(|node| corner(soup, &mut result, &mut corners, node));
                    let edge = *edges.entry(way.edge).or_insert_with(|| {
                        let (curve, start, end) = if way.forward {
                            (way.curve.clone(), start, end)
                        } else {
                            (way.curve.reversed(), end, start)
                        };
                        let far = |corner: u32, p: Vec3| (result.corners[corner as usize] - p).length();
                        result.gap = result.gap.max(far(start, curve.start_point())).max(far(end, curve.end_point()));
                        result.edges.push(Edge { curve, start, end });
                        result.edges.len() as u32 - 1
                    });
                    sides.push(Side { edge, forward: way.forward });
                }
                if patch.flipped {
                    sides.reverse();
                    sides.iter_mut().for_each(|side| side.forward = !side.forward);
                }
                loops.push(Loop::Edges(sides));
            }
            for tip in &patch.tips {
                loops.push(Loop::Corner(corner(soup, &mut result, &mut corners, soup.root(*tip))));
            }
            shell.faces.push(result.faces.len() as u32);
            result.faces.push(Face {
                name: patch.name.clone(),
                color: patch.color.clone(),
                surface: patch.surface.clone(),
                flipped: patch.flipped,
                loops,
            });
        }
        result.shells.push(shell);
    }
    result
}

fn corner(soup: &Soup, body: &mut exact::Body, corners: &mut BTreeMap<usize, u32>, node: usize) -> u32 {
    *corners.entry(node).or_insert_with(|| {
        body.corners.push(soup.place[node]);
        body.corners.len() as u32 - 1
    })
}

/// How far an outline may be from its surface, as a part of the size of the face, for triangles to mean anything.
const HOPELESS: f64 = 0.05;

/// Says no to a face whose outline belongs to another surface. Closer faults are named in the answer.
fn on_its_surface(patch: &Patch, reach: f64) -> Result<()> {
    let (low, high) = super::small::bounds(patch);
    let most = reach.max(HOPELESS * (high - low).length());
    for way in patch.ways() {
        let (away, place) = super::settle::off(way, &patch.surface);
        if away > most {
            return Err(Error::refused(format!(
                "heal: an edge of face {} lies {away:.6} mm beside its surface, at {}",
                patch.face,
                super::soup::spot(place)
            )));
        }
    }
    Ok(())
}
