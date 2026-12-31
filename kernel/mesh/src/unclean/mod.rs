// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Joins, cuts and intersects meshes as they come from files: ones that cross themselves, whose parts overlap or lie on
//! each other, with triangles without area and points that lie on sides.
//!
//! 1. The corners go onto a grid whose step is a 10^-13th part of the size of the whole (`place`). All decisions after
//!    this are made with whole numbers, however long they get (`int`), so none of them is ever wrong.
//! 2. Every pair of triangles that touches is looked at (`boxes`, `meet`), and each triangle is divided along the lines
//!    that the others leave on it (`flat`, `net`). Triangles that lie on each other become one tile (`heap`).
//! 3. The tiles enclose rooms. For each room is counted how often every mesh goes around it (`rooms`).
//! 4. The tiles between the rooms that are wanted and the others are the result (`skin`): closed, with two triangles at
//!    every side, and without any crossing.
//!
//! The mesh may have any faults but one: it must be closed. [`crate::repair`] closes it.

mod boxes;
mod flat;
mod groups;
mod heap;
mod int;
mod meet;
mod net;
mod place;
mod rooms;
mod skin;

use body::Mesh;
pub(crate) use boxes::{Box3, Tree};
pub(crate) use groups::Groups;
use heap::{Heap, Item};
use num::{Error, Result, Vec3};
pub(crate) use rooms::solid_angle;
use rooms::{Side, Turns};

/// Which places lie inside a mesh that goes around some of them more than once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Inside {
    /// Those that it goes around more often to the left than to the right: parts that overlap are one, a part that is
    /// turned inside out is a hollow. This is what most files mean.
    #[default]
    Positive,
    /// Those that it goes around at all, whichever way: a part that is turned inside out counts like any other.
    NotZero,
    /// Those that it goes around an odd number of times: where two parts overlap there is a hollow.
    Odd,
}

impl Inside {
    fn holds(self, turns: i32) -> bool {
        match self {
            Inside::Positive => turns > 0,
            Inside::NotZero => turns != 0,
            Inside::Odd => turns % 2 != 0,
        }
    }
}

/// A place where a mesh crosses itself or touches itself elsewhere than in common corners and sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// The numbers of the two triangles, the smaller one first.
    pub triangles: [u32; 2],
}

/// Meshes that have divided each other. Whoever wants several results of the same meshes makes it once.
pub struct Arranged {
    heap: Heap,
    items: Vec<Item>,
    surfaces: Vec<u32>,
    sides: Vec<Side>,
    turns: Vec<[Turns; 2]>,
}

fn broken(text: String) -> Error {
    Error::broken(format!("mesh: {text}"))
}

/// The triangles of the meshes in one list, and their surfaces.
fn items(meshes: &[&Mesh]) -> Result<(Vec<Item>, Vec<u32>)> {
    let mut items = Vec::new();
    let mut surfaces = Vec::new();
    for (m, mesh) in meshes.iter().enumerate() {
        crate::sound(mesh).map_err(|what| Error::argument(format!("mesh {} {what}", m + 1)))?;
        for (t, corners) in mesh.triangles.iter().enumerate() {
            let corners = corners.map(|corner| mesh.points[corner as usize]);
            items.push(Item { corners, mesh: m as u32 });
            surfaces.push(mesh.surfaces[t]);
        }
    }
    if u32::try_from(3 * items.len()).is_err() {
        return Err(Error::limit("more than a billion triangles"));
    }
    Ok((items, surfaces))
}

impl Arranged {
    /// Divides the meshes by each other and by themselves. Time and memory grow with the number of triangles and with that
    /// of the pairs that touch.
    ///
    /// Refused: a mesh that is not closed, with a place where it is open. An `Argument`: a mesh whose numbers lead nowhere.
    pub fn new(meshes: &[&Mesh]) -> Result<Arranged> {
        let (items, surfaces) = items(meshes)?;
        if items.is_empty() {
            let heap = Heap::new(&[]).map_err(broken)?;
            return Ok(Arranged { heap, items, surfaces, sides: Vec::new(), turns: Vec::new() });
        }
        let heap = Heap::new(&items).map_err(broken)?;
        let sides = rooms::sides(&heap).map_err(broken)?;
        closed(&heap, &items, meshes.len(), &sides)?;
        let turns = rooms::turns(&heap, &items, meshes.len(), &sides).map_err(broken)?;
        Ok(Arranged { heap, items, surfaces, sides, turns })
    }

    /// The solid that is made of all places for which `inside` says so. It is asked with one number for each mesh: how
    /// often that one goes around the place, counted from outside as counter-clockwise.
    ///
    /// The result is closed, every side has two triangles, and it does not cross itself. Where it only touches itself, the
    /// points stay apart. Each triangle has the surface number of the one that it is a part of. `Refused` when `inside`
    /// takes the endless space around everything.
    pub fn solid(&self, inside: impl Fn(&[i32]) -> bool) -> Result<Mesh> {
        let meshes = self.items.last().map_or(0, |item| item.mesh as usize + 1);
        if meshes > 0 && inside(&vec![0; self.turns.first().map_or(meshes, |turns| turns[0].len())]) {
            return Err(Error::refused("a solid that has no end"));
        }
        skin::skin(&self.heap, &self.sides, &self.turns, inside, |item| self.surfaces[item as usize]).map_err(broken)
    }
}

/// Every mesh has at each side as many triangles that run one way as the other.
fn closed(heap: &Heap, items: &[Item], meshes: usize, sides: &[Side]) -> Result<()> {
    let mut count = vec![0i32; meshes];
    for side in sides {
        for wing in &side.wings {
            for &(item, same) in &heap.tiles[wing.tile as usize].of {
                count[items[item as usize].mesh as usize] += if wing.forward == same { 1 } else { -1 };
            }
        }
        if let Some(mesh) = count.iter().position(|&n| n != 0) {
            let [a, b] = side.ends.map(|p| heap.place(p));
            return Err(Error::refused(format!(
                "mesh {} is not closed: it has a border from ({}, {}, {}) to ({}, {}, {}); repair it first",
                mesh + 1,
                a.x,
                a.y,
                a.z,
                b.x,
                b.y,
                b.z
            )));
        }
    }
    Ok(())
}

/// All meshes as one solid. What lies in several of them is there once, and nothing is left inside.
///
/// The meshes may cross themselves; `inside` says what counts as their inside. An empty one adds nothing. Refused: a mesh
/// that is not closed.
pub fn join(meshes: &[&Mesh], inside: Inside) -> Result<Mesh> {
    Arranged::new(meshes)?.solid(|turns| turns.iter().any(|&n| inside.holds(n)))
}

/// What is left of a mesh without the others. See [`join`]. It may be empty or in several pieces.
pub fn cut(mesh: &Mesh, tools: &[&Mesh], inside: Inside) -> Result<Mesh> {
    let all: Vec<&Mesh> = [mesh].into_iter().chain(tools.iter().copied()).collect();
    Arranged::new(&all)?.solid(|turns| inside.holds(turns[0]) && !turns[1..].iter().any(|&n| inside.holds(n)))
}

/// What all meshes have in common. See [`join`]. Refused without any mesh.
pub fn common(meshes: &[&Mesh], inside: Inside) -> Result<Mesh> {
    if meshes.is_empty() {
        return Err(Error::refused("there is no mesh to intersect"));
    }
    Arranged::new(meshes)?.solid(|turns| turns.iter().all(|&n| inside.holds(n)))
}

/// The pairs of triangles that cross each other, lie on each other, or touch elsewhere than in common corners and
/// sides. Two points in one place count as one corner. The mesh need not be closed.
pub fn touches(mesh: &Mesh) -> Result<Vec<Touch>> {
    let (items, _) = items(&[mesh])?;
    let mut found: Vec<Touch> = heap::touching(&items).into_iter().map(|(a, b)| Touch { triangles: [a, b] }).collect();
    found.sort_unstable_by_key(|touch| touch.triangles);
    Ok(found)
}

/// Six times the volume that triangles enclose, counted from the first corner.
pub(crate) fn six_volumes(triangles: impl Iterator<Item = [Vec3; 3]>) -> f64 {
    let mut from = None;
    triangles
        .map(|t| {
            let from = *from.get_or_insert(t[0]);
            let [a, b, c] = t.map(|p| p - from);
            a.dot(b.cross(c))
        })
        .sum()
}
