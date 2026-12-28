// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::{inside, pick};
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{Attributes, BASE, Base, Collection, Curve3D, Error, Give, Item, Object, Point3D, Result, Surface, Take};
use ::body::Topology;
use ::body::measure::point_on_face;
use design::BodyId;
use geom::Segment;
use num::Matrix;
use std::rc::Rc;

class!(BRepFace: Base, BREP_FACE);

pub static BREP_FACE: Class = table!(
    fusion,
    "BRepFace",
    Some(&BASE),
    &[
        get_set(
            "appearance",
            |o| BRepFace::of(o).appearance().give(),
            |o, a| BRepFace::of(o).set_appearance(a.option(0)?.as_ref()),
        ),
        get("area", |o| BRepFace::of(o).area().give()),
        get("attributes", |o| BRepFace::of(o).attributes().give()),
        get("boundingBox", |o| BRepFace::of(o).bounding_box().give()),
        get("centroid", |o| BRepFace::of(o).centroid().give()),
        get("edges", |o| BRepFace::of(o).edges().give()),
        get("entityToken", |o| BRepFace::of(o).entity_token().give()),
        get("evaluator", |o| BRepFace::of(o).evaluator().give()),
        get("geometry", |o| BRepFace::of(o).geometry().give()),
        get("loops", |o| BRepFace::of(o).loops().give()),
        get("nativeObject", |o| BRepFace::of(o).native_object().give()),
        get("pointOnFace", |o| BRepFace::of(o).point_on_face().give()),
        get("tempId", |o| BRepFace::of(o).temp_id().give()),
        get("vertices", |o| BRepFace::of(o).vertices().give())
    ],
);

impl BRepFace {
    /// "The collection of attributes associated with this face." A move of the body keeps them. Fusion keeps them through
    /// every other change too, and gives them to each piece of a face that was split. Here they are not followed: once
    /// a body with such attributes was changed, a face on which nothing is written says that this is missing.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// The face in its own component, when this one is seen through an occurrence. None "in the case where this object is
    /// not in the context of an assembly but is already the native object".
    pub fn native_object(&self) -> Result<Option<BRepFace>> {
        Ok((!self.through().is_empty()).then(|| BRepFace::of(&self.seen_through(&[]))))
    }

    /// Its area in cm².
    pub fn area(&self) -> Result<f64> {
        Ok(self.face(|face, _| face.area)? / (CM * CM))
    }

    /// The middle of its area.
    pub fn centroid(&self) -> Result<Point3D> {
        let centre = self.face(|face, _| face.centre)?;
        self.app()?.read(|session| Ok(Point3D::from_mm(self.outwards(session)?.point(centre))))
    }

    /// The exact surface: a `Plane`, a `Cylinder`, ... Its normal may point into the body.
    pub fn geometry(&self) -> Result<Surface> {
        let surface = self.face(|face, shapes| shapes.surfaces.get(face.surface as usize).cloned())?;
        let surface = surface.ok_or_else(|| Error::broken("a face lies on a surface that nobody knows"))?;
        Ok(Surface::from_kernel(&self.where_seen(surface, geom::Surface::moved)?))
    }

    /// Its borders: the outer one and one for each hole.
    pub fn loops(&self) -> Result<BRepLoops> {
        self.same()
    }

    /// Its edges.
    pub fn edges(&self) -> Result<BRepEdges> {
        self.same()
    }

    /// Some point on the face, even when its centre lies in a hole.
    pub fn point_on_face(&self) -> Result<Point3D> {
        let Item::Face(_, _, index) = *self.item() else {
            return Err(self.strange());
        };
        let (id, _, topology) = self.shape()?;
        let point = self.app()?.read(|session| {
            let point = point_on_face(&session.shapes, &session.body(id)?.shape.mesh, &topology, index as usize)?;
            Ok(self.outwards(session)?.point(point))
        })?;
        Ok(Point3D::from_mm(point))
    }
}

class!(
    /// The borders of a face: the outer one and one for every hole.
    BRepLoops: Base, BREP_LOOPS
);

pub static BREP_LOOPS: Class = table!(
    fusion,
    "BRepLoops",
    Some(&BASE),
    &[
        get("count", |o| BRepLoops::of(o).count().give()),
        call("item", &["index"], |o, a| BRepLoops::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for BRepLoops {
    type Part = BRepLoop;

    fn count(&self) -> Result<usize> {
        self.face(|face, _| face.loops.len())
    }

    fn item(&self, index: usize) -> Result<BRepLoop> {
        let Item::Face(id, version, face) = *self.0.item() else {
            return Err(self.strange());
        };
        self.other(Item::Loop(id, version, face, inside(index, self.count()?)?))
    }
}

class!(BRepLoop: Base, BREP_LOOP);

pub static BREP_LOOP: Class = table!(
    fusion,
    "BRepLoop",
    Some(&BASE),
    &[
        get("boundingBox", |o| BRepLoop::of(o).bounding_box().give()),
        get("coEdges", |o| BRepLoop::of(o).co_edges().give()),
        get("edges", |o| BRepLoop::of(o).edges().give()),
        get("isOuter", |o| BRepLoop::of(o).is_outer().give())
    ]
);

class!(
    /// The edges of a body, a face or a loop.
    BRepEdges: Base, BREP_EDGES
);

pub static BREP_EDGES: Class = table!(
    fusion,
    "BRepEdges",
    Some(&BASE),
    &[
        get("count", |o| BRepEdges::of(o).count().give()),
        call("item", &["index"], |o, a| BRepEdges::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for BRepEdges {
    type Part = BRepEdge;

    fn count(&self) -> Result<usize> {
        Ok(self.numbers()?.len())
    }

    fn item(&self, index: usize) -> Result<BRepEdge> {
        let edge = pick(&self.numbers()?, index)?;
        let (id, version, _) = self.shape()?;
        self.other(Item::Edge(id, version, edge))
    }
}

class!(BRepEdge: Base, BREP_EDGE);

pub static BREP_EDGE: Class = table!(
    fusion,
    "BRepEdge",
    Some(&BASE),
    &[
        get("boundingBox", |o| BRepEdge::of(o).bounding_box().give()),
        get("endVertex", |o| BRepEdge::of(o).end_vertex().give()),
        get("entityToken", |o| BRepEdge::of(o).entity_token().give()),
        get("evaluator", |o| BRepEdge::of(o).evaluator().give()),
        get("faces", |o| BRepEdge::of(o).faces().give()),
        get("geometry", |o| BRepEdge::of(o).geometry().give()),
        get("length", |o| BRepEdge::of(o).length().give()),
        get("startVertex", |o| BRepEdge::of(o).start_vertex().give()),
        get("tangentiallyConnectedEdges", |o| BRepEdge::of(o).tangentially_connected_edges().give()),
        get("tempId", |o| BRepEdge::of(o).temp_id().give())
    ],
);

impl BRepEdge {
    /// Its shape alone, without the thing itself.
    pub fn geometry(&self) -> Result<Curve3D> {
        Ok(Curve3D::from_kernel(&self.where_seen(self.edge()?.curve, Segment::moved)?))
    }

    /// The corner where it begins.
    pub fn start_vertex(&self) -> Result<BRepVertex> {
        self.corner(0)
    }

    /// The corner where it ends.
    pub fn end_vertex(&self) -> Result<BRepVertex> {
        self.corner(1)
    }
}

class!(
    /// A corner of a body.
    BRepVertex: Base, BREP_VERTEX
);

pub static BREP_VERTEX: Class =
    table!(fusion, "BRepVertex", Some(&BASE), &[get("geometry", |o| BRepVertex::of(o).geometry().give())]);

impl BRepVertex {
    /// Where it is.
    pub fn geometry(&self) -> Result<Point3D> {
        let Item::Corner(_, _, corner) = *self.0.item() else {
            return Err(self.strange());
        };
        let (_, _, topology) = self.shape()?;
        let place = match (corner as usize).checked_sub(topology.corners.len()) {
            None => topology.corners[corner as usize],
            Some(edge) => {
                let curve = pick(&topology.edges, edge)?.curve;
                curve.curve.point(curve.start)
            }
        };
        self.app()?.read(|session| Ok(Point3D::from_mm(self.outwards(session)?.point(place))))
    }
}

impl Base {
    /// A curve or a surface of a body in the coordinates in which the body is seen. Without a way through occurrences it
    /// stays as it is, to the last digit.
    fn where_seen<T>(&self, shape: T, moved: fn(&T, &Matrix) -> Option<T>) -> Result<T> {
        if self.through().is_empty() {
            return Ok(shape);
        }
        let place = self.app()?.read(|session| self.outwards(session))?;
        moved(&shape, &place).ok_or_else(|| Error::broken("an occurrence does more than turn and shift"))
    }
}

class!(
    /// The faces of a body, or those that a feature made.
    BRepFaces: Base, BREP_FACES
);

pub static BREP_FACES: Class = table!(
    fusion,
    "BRepFaces",
    Some(&BASE),
    &[
        get("count", |o| BRepFaces::of(o).count().give()),
        call("item", &["index"], |o, a| BRepFaces::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for BRepFaces {
    type Part = BRepFace;

    fn count(&self) -> Result<usize> {
        if let Item::List(faces) = self.0.item() {
            return Ok(faces.borrow().len());
        }
        let id = self.body_id()?;
        self.app()?.change(|session| Ok(session.topology(id)?.faces.len()))
    }

    fn item(&self, index: usize) -> Result<BRepFace> {
        if let Item::List(faces) = self.0.item() {
            return BRepFace::take(&pick(&faces.borrow(), index)?);
        }
        let id = self.body_id()?;
        let version = self.app()?.change(|session| {
            pick(&session.topology(id)?.faces, index)?;
            Ok(session.body(id)?.version)
        })?;
        self.other(Item::Face(id, version, index as u32))
    }
}

impl BRepEdges {
    /// The numbers of the edges of a body, a face or a border, each once.
    fn numbers(&self) -> Result<Vec<u32>> {
        let (id, version, topology) = self.shape()?;
        let mut walked: Vec<u32> = match *self.0.item() {
            Item::Body(_) => return Ok((0..topology.edges.len() as u32).collect()),
            Item::Face(_, _, face) => {
                let face = pick(&topology.faces, face as usize)?;
                face.loops.iter().flat_map(|l| l.edges.iter().map(|e| e.0)).collect()
            }
            Item::Loop(_, _, face, border) => {
                let border = pick(&pick(&topology.faces, face as usize)?.loops, border as usize)?;
                border.edges.iter().map(|e| e.0).collect()
            }
            _ => return Err(self.strange()),
        };
        if let Item::Face(_, _, face) | Item::Loop(_, _, face, _) = *self.0.item()
            && let Some(known) = self.app()?.first_edges(id, version)
            && let Some(first) = known.iter().find(|first| first.is_of(&topology.faces[face as usize]))
            && let Some(at) = walked.iter().position(|&edge| first.is_at(&topology.edges[edge as usize].curve))
        {
            walked.rotate_left(at);
        }
        let mut once: Vec<u32> = Vec::new();
        for edge in walked {
            if !once.contains(&edge) {
                once.push(edge);
            }
        }
        Ok(once)
    }
}

impl BRepEdge {
    fn edge(&self) -> Result<body::Edge> {
        pick(&self.shape()?.2.edges, self.number()? as usize)
    }

    /// Its place among the edges of its body, in the version to which it belongs.
    pub(crate) fn number(&self) -> Result<u32> {
        match *self.0.item() {
            Item::Edge(_, _, edge) => Ok(edge),
            _ => Err(self.strange()),
        }
    }

    fn corner(&self, end: usize) -> Result<BRepVertex> {
        let (id, version, topology) = self.shape()?;
        let Item::Edge(_, _, edge) = *self.0.item() else {
            return Err(self.strange());
        };
        // Fusion gives a closed edge one vertex, where its curve starts. These count on from the corners of the body.
        let number = match self.edge()?.corners {
            Some(corners) => corners[end],
            None => topology.corners.len() as u32 + edge,
        };
        self.other(Item::Corner(id, version, number))
    }
}

impl Base {
    /// The body of a face, an edge, a corner or a border, its version and its parts. Refused when the body has changed
    /// since then.
    pub(crate) fn shape(&self) -> Result<(BodyId, u32, Rc<Topology>)> {
        let (id, then) = match *self.item() {
            Item::Body(id) => (id, None),
            Item::Face(id, version, _)
            | Item::Edge(id, version, _)
            | Item::Corner(id, version, _)
            | Item::Lump(id, version, _)
            | Item::CoEdge(id, version, _)
            | Item::Loop(id, version, _, _) => (id, Some(version)),
            _ => return Err(self.strange()),
        };
        self.app()?.change(|session| {
            let version = session.body(id)?.version;
            if then.is_some_and(|then| then != version) {
                return Err(Error::refused(format!(
                    "the {} is no longer valid: its body was changed",
                    self.class().name
                )));
            }
            Ok((id, version, session.topology(id)?))
        })
    }

    fn face<T>(&self, look: impl FnOnce(&body::Face, &body::Shapes) -> T) -> Result<T> {
        let Item::Face(_, _, index) = *self.item() else {
            return Err(self.strange());
        };
        let (_, _, topology) = self.shape()?;
        let face = topology.faces.get(index as usize).ok_or_else(|| Error::broken("there is no such face"))?;
        self.app()?.read(|session| Ok(look(face, &session.shapes)))
    }
}
