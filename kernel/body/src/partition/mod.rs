// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All pieces into which bodies divide each other, and what is made of them.
//!
//! `net` divides the triangles of all bodies until they meet only in common corners and sides, `cells` finds the rooms
//! between them, `skin` makes the bodies of a result from the rooms and faces that were chosen. Everything here is one
//! choice or another among the same pieces, so results of one partition always fit together.

mod cells;
mod choose;
mod curves;
mod extend;
mod faces;
mod flat;
mod follow;
mod heap;
mod level;
mod net;
mod pinch;
mod pool;
mod rims;
mod skin;

pub use choose::{
    Choice, Part, Parts, Side, common_sheet, cut_sheet, divide, join_sheets, select, split_solid, together,
};
pub use curves::{CurvePart, divide_curves};
pub use extend::{split_extended, split_sheet};
pub use faces::{Shared, common_face, crossings, faces_alone, split_faces, with_common_faces};
pub use heap::from_heap;

use crate::solid::check::Size;
use crate::solid::grid::share;
use crate::{Body, Mesh, Shapes, solid};
use cells::{Cells, OUTSIDE};
use net::{NEARLY, Net, Tag};
use num::{Error, Result};
use skin::{NOBODY, Tile};
use std::collections::BTreeMap;

/// What is closer together than this, in millimetres, counts as touching. As in `solid`, where points and edges are
/// joined over twice the tolerance.
const REACH: f64 = 2.0 * solid::TOLERANCE;
/// The reaches that are tried, one after the other, as parts of the first one.
const REACHES: [f64; 5] = [1.0, 2.5, 6.0, 0.4, 15.0];
/// Others between these, tried last. Which triangles become one changes with the reach, and where many equal bars leave
/// one corner a net comes out right with some and not with others.
const BETWEEN: [f64; 6] = [1.6, 4.0, 0.6, 9.0, 3.2, 12.0];
/// So often crumbs of a net become points: what has become one can leave the next one beside it.
const PINCHES: usize = 8;

/// Any number of solids and surface bodies, divided by each other.
pub struct Partition {
    net: Net,
    cells: Cells,
    solid: Vec<bool>,
    /// As they came in.
    bodies: Vec<Body>,
}

/// A closed space that no face goes through.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// The numbers of the solids that it is a part of, in rising order. None for a space between surface bodies, or for a
    /// cavity.
    pub inside: Vec<u32>,
    /// In mm³, between the facets. The exact one is that of the body.
    pub volume: f64,
}

/// A piece of the faces of one body that nothing divides any further.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The number of the body.
    pub body: u32,
    /// Its surface in `Shapes`.
    pub surface: u32,
    /// The rooms in front of it and behind it; the front is where the face looks. `None` is the endless space.
    pub rooms: [Option<u32>; 2],
    /// All bodies that have a face here, `body` too, in rising order.
    pub shared: Vec<u32>,
    triangles: Vec<u32>,
}

fn broken(text: String) -> Error {
    Error::broken(format!("partition: {text}"))
}

impl Partition {
    /// Divides the bodies by each other. A solid counts as what its skin encloses, a surface body as its faces.
    ///
    /// Round surfaces that several bodies share get the same facets first. What is closer together than 0.000002 mm
    /// counts as touching, and up to 0.00003 mm where that leads to no end. A body whose own faces cross each other away
    /// from the other bodies is not noticed. A solid that belongs to another table is an `Argument`. The surfaces of a
    /// surface body are not looked at: it may be there only to divide the others. `Missing`: faces that run beside each
    /// other so nearly, within some 0.0001 mm, that their facets cross over and over.
    pub fn new(shapes: &Shapes, bodies: &[&Body]) -> Result<Partition> {
        for (i, body) in bodies.iter().enumerate() {
            if !body.mesh.points.iter().all(|p| p.is_finite()) {
                return Err(Error::refused(format!("partition: body {} has a point that is no number", i + 1)));
            }
            if body.solid { solid::belongs(shapes, &body.mesh) } else { solid::sound(&body.mesh) }
                .map_err(|what| Error::argument(format!("partition: body {} {what}", i + 1)))?;
            if body.solid {
                body.mesh
                    .check()
                    .map_err(|why| Error::refused(format!("partition: body {} is no solid: {why}", i + 1)))?;
            }
        }
        let meshes: Vec<&Mesh> = bodies.iter().map(|body| &body.mesh).collect();
        let shared = share(&shapes.surfaces, &meshes, solid::TOLERANCE);
        let meshes: Vec<(&Mesh, bool)> =
            bodies.iter().zip(&shared).map(|(body, new)| (new.as_ref().unwrap_or(&body.mesh), body.solid)).collect();
        // Points that lie in a row just outside of the reach of a side can keep making new ones beside them. With
        // another reach they are not just outside of it.
        let mut found = Err(String::new());
        // Only when no reach does it, crumbs that lie on both sides of a skin become points
        let mut again = Vec::new();
        let first = REACHES.map(|part| (part, 0)).into_iter().chain(REACHES.map(|part| (part, PINCHES)));
        for (part, pinches) in first.chain(BETWEEN.map(|part| (part, PINCHES))) {
            if again.is_empty() && BETWEEN.contains(&part) {
                break;
            }
            if pinches > 0 && REACHES.contains(&part) && !again.contains(&part) {
                continue;
            }
            let mut net = Net::new(&meshes, part * REACH);
            if let Err(why) = net.settle(&shapes.surfaces) {
                found = Err(why);
                continue;
            }
            let mut cells = Cells::new(&net);
            for _ in 0..pinches {
                if cells.is_ok() || !net.pinch() {
                    break;
                }
                cells = Cells::new(&net);
            }
            again.push(part);
            found = cells.map(|cells| (net, cells));
            if found.is_ok() {
                break;
            }
        }
        let (net, cells) =
            found.map_err(|why| if why == NEARLY { Error::missing(NEARLY, "body") } else { broken(why) })?;
        let solid = bodies.iter().map(|body| body.solid).collect();
        Ok(Partition { net, cells, solid, bodies: bodies.iter().map(|&body| body.clone()).collect() })
    }

    /// The closed spaces. Their numbers are those of `Piece::rooms` and `bodies`.
    pub fn rooms(&self) -> Vec<Room> {
        let rooms = self.cells.inside.iter().zip(&self.cells.volume).skip(1);
        rooms.map(|(inside, &volume)| Room { inside: inside.clone(), volume }).collect()
    }

    /// The solids that the endless space around everything lies in would be none; this is the number of rooms.
    fn count(&self) -> usize {
        self.cells.volume.len() - 1
    }

    /// The pieces of all faces, body by body. A piece ends at the edges of its face and where another body meets it.
    pub fn pieces(&self) -> Vec<Piece> {
        let net = &self.net;
        let list = |t: u32| &net.lists[net.tags[t as usize] as usize];
        // Each triangle once for each body that it belongs to, one after the other
        let mut start = Vec::with_capacity(net.triangles.len());
        let mut count = 0;
        for &tags in &net.tags {
            start.push(count);
            count += net.lists[tags as usize].len() as u32;
        }
        let mut group = solid::meet::Groups::new(count as usize);
        for side in cells::sides(net) {
            let [(_, a, _), (_, b, _)] = side[..] else { continue };
            let (one, other) = (list(a), list(b));
            if one.len() != other.len() || one.iter().zip(other).any(|(one, other)| one.thing != other.thing) {
                continue;
            }
            for (i, _) in one.iter().zip(other).enumerate().filter(|(_, (one, other))| one.surface == other.surface) {
                group.join(start[a as usize] + i as u32, start[b as usize] + i as u32);
            }
        }
        let mut found: Vec<BTreeMap<u32, Piece>> = vec![BTreeMap::new(); self.solid.len()];
        for t in 0..net.triangles.len() as u32 {
            for (i, tag) in list(t).iter().enumerate() {
                let new = || Piece {
                    body: tag.thing,
                    surface: tag.surface,
                    rooms: self.beside(t, tag),
                    shared: self.shared(t),
                    triangles: Vec::new(),
                };
                let root = group.of(start[t as usize] + i as u32);
                found[tag.thing as usize].entry(root).or_insert_with(new).triangles.push(t);
            }
        }
        found.into_iter().flat_map(BTreeMap::into_values).collect()
    }

    /// Whether the piece can be one of this partition.
    fn has(&self, piece: &Piece) -> bool {
        piece.triangles.iter().all(|&t| (t as usize) < self.net.triangles.len())
    }

    /// The area of a piece, in mm², on its facets. NaN for a piece of another partition that is found out.
    pub fn area(&self, piece: &Piece) -> f64 {
        if !self.has(piece) {
            return f64::NAN;
        }
        let area = |&t: &u32| {
            let [a, b, c] = self.net.place(t as usize);
            (b - a).cross(c - a).length() / 2.0
        };
        piece.triangles.iter().map(area).sum()
    }

    fn shared(&self, t: u32) -> Vec<u32> {
        let mut all: Vec<u32> =
            self.net.lists[self.net.tags[t as usize] as usize].iter().map(|tag| tag.thing).collect();
        all.dedup();
        all
    }

    fn beside(&self, t: u32, tag: &Tag) -> [Option<u32>; 2] {
        let [front, back] =
            self.cells.beside[t as usize].map(|room| if room == OUTSIDE { None } else { Some(room - 1) });
        if tag.forward { [front, back] } else { [back, front] }
    }

    /// Joins rooms to solids: one for each list of `rooms`. Rooms of one list have no wall between them; two solids that
    /// touch have the same triangles in the face that they share. A list whose rooms do not hang together gives one body
    /// in several parts, and an empty one an empty body.
    pub fn solids(&self, shapes: &Shapes, rooms: &[Vec<u32>]) -> Result<Vec<Body>> {
        let mut owner = vec![NOBODY; self.count() + 1];
        for (body, own) in rooms.iter().enumerate() {
            for &room in own {
                let place = owner.get_mut(room as usize + 1);
                let place = place.ok_or_else(|| Error::argument(format!("partition: there is no room {room}")))?;
                if *place != NOBODY {
                    return Err(Error::argument(format!("partition: room {room} is asked for twice")));
                }
                *place = body as u32;
            }
        }
        let mut tiles = Vec::new();
        for (t, &beside) in self.cells.beside.iter().enumerate() {
            let owners = beside.map(|room| owner[room as usize]);
            if owners[0] != owners[1] {
                let surface = self.net.lists[self.net.tags[t] as usize][0].surface;
                tiles.push(Tile { corners: self.net.triangles[t], owners, surface });
            }
        }
        let mut pool = self.net.pool.clone();
        let tiles = skin::simpler(&mut pool, &shapes.surfaces, tiles);
        let mut skins: Vec<Vec<Tile>> = vec![Vec::new(); rooms.len()];
        for tile in tiles {
            tile.owners.iter().filter(|&&owner| owner != NOBODY).for_each(|&owner| skins[owner as usize].push(tile));
        }
        // The volume of a crumb comes from sums over the whole net, with their rounding
        let far = pool.points.iter().fold(0.0f64, |far, p| far.max((*p - pool.middle).length()));
        let rounding = 1e-15 * far.powi(3);
        let mut bodies = Vec::with_capacity(rooms.len());
        for (body, (own, tiles)) in rooms.iter().zip(&skins).enumerate() {
            let mesh = skin::solid(&pool, tiles, body as u32).map_err(broken)?;
            mesh.check().map_err(broken)?;
            let wanted: f64 = own.iter().map(|&room| self.cells.volume[room as usize + 1]).sum();
            let size = Size::of(&mesh);
            let slack = 8.0 * self.net.pool.reach * size.area + 1e-9 * wanted + rounding;
            if (size.volume - wanted).abs() > slack {
                return Err(broken(format!("a body has the volume {}, and its rooms have {wanted}", size.volume)));
            }
            bodies.push(Body { mesh, solid: true });
        }
        Ok(bodies)
    }

    /// Joins pieces of faces to surface bodies. Neighbours hang together where exactly two of them meet at an edge; where
    /// there are more, all of them end. Each part that hangs together is a body of its own, the largest first.
    /// Their free borders are stored in `shapes`.
    pub fn sheets(&self, shapes: &mut Shapes, pieces: &[&Piece]) -> Result<Vec<Body>> {
        if pieces.iter().any(|piece| !self.has(piece)) {
            return Err(Error::argument("partition: a piece is one of another partition"));
        }
        let mut chosen: BTreeMap<u32, Tile> = BTreeMap::new();
        for piece in pieces {
            for &t in &piece.triangles {
                let list = &self.net.lists[self.net.tags[t as usize] as usize];
                let tag = list.iter().find(|tag| tag.thing == piece.body);
                let [a, b, c] = self.net.triangles[t as usize];
                let corners = if tag.is_some_and(|tag| tag.forward) { [a, b, c] } else { [a, c, b] };
                // A piece that several bodies share is there once
                chosen.entry(t).or_insert(Tile { corners, owners: [0, 0], surface: piece.surface });
            }
        }
        self.store_rims(shapes, &chosen.iter().map(|(&t, tile)| (t, tile.surface)).collect())?;
        let mut pool = self.net.pool.clone();
        let tiles = skin::simpler(&mut pool, &shapes.surfaces, chosen.into_values().collect());
        let mut sheets: Vec<(f64, Mesh)> =
            skin::sheets(&pool, &tiles).into_iter().map(|mesh| (Size::of(&mesh).area, mesh)).collect();
        sheets.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(sheets.into_iter().map(|(_, mesh)| Body { mesh, solid: false }).collect())
    }
}
