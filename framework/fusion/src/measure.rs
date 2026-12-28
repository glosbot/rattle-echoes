// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::{inside, pick};
use crate::entity::{owner, seen_in};
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, get};
use crate::{
    Application, Attributes, BASE, BRepBody, BRepEdge, BRepEdges, BRepFace, BRepFaces, BRepLoop, BRepLump, BRepVertex,
    Base, BoundingBox3D, CalculationAccuracy, Collection, Component, ConstructionAxis, CurveEvaluator3D, Error, Give,
    Item, Joints, MeshBodies, MeshManager, Object, ObjectCollection, Occurrence, OrientedBoundingBox3D,
    PhysicalProperties, Point3D, Result, SurfaceEvaluator, Vector3D,
};
use body::measure::{Bounds, Gap, Patch, Thing, Tree, apart, bounds};
use body::{Body, Measure, Shapes, Topology};
use design::{BodyId, ComponentId, OccurrenceId};
use feature::Axis;
use geom::Frame;
use num::{Matrix, Vec3};
use std::rc::Rc;

impl Application {
    /// What measures between two things.
    pub fn measure_manager(&self) -> Result<MeasureManager> {
        self.front()
    }

    /// Tells listeners outside of the design about something. Missing here: it ends the build.
    pub fn fire_custom_event(&self, _event_id: &str, _additional_info: &str) -> Result<bool> {
        Err(self.missing("Application.fireCustomEvent", "fusion"))
    }
}

class!(MeasureManager: Base, MEASURE_MANAGER);

pub static MEASURE_MANAGER: Class = table!(
    core,
    "MeasureManager",
    Some(&BASE),
    &[
        call("getOrientedBoundingBox", &["geometry", "lengthVector", "widthVector"], |o, a| MeasureManager::of(o)
            .get_oriented_bounding_box(&a.at::<Base>(0)?, &a.at(1)?, &a.at(2)?)
            .give()),
        call("measureMinimumDistance", &["geometryOne", "geometryTwo"], |o, a| MeasureManager::of(o)
            .measure_minimum_distance(&a.at::<Base>(0)?, &a.at::<Base>(1)?)
            .give())
    ]
);

impl MeasureManager {
    /// The shortest way between two things: bodies, faces, edges, corners, points and axes, which have no ends. A solid
    /// is full, so what lies inside it is 0 away from it. `body::measure::apart` says how exact the answer is.
    ///
    /// The places are in the coordinates of the root. Only for two things of one component, neither seen through an
    /// occurrence, and for one of them and a `Point3D`, they are those of the component.
    pub fn measure_minimum_distance(
        &self,
        geometry_one: &impl Object,
        geometry_two: &impl Object,
    ) -> Result<MeasureResults> {
        let (one, two) = (geometry_one.base(), geometry_two.base());
        let parts = [self.part(one)?, self.part(two)?];
        let homes = [home(one)?, home(two)?];
        let is_at_home = one.through().is_empty() && two.through().is_empty();
        let share = is_at_home && (homes[0] == homes[1] || homes.contains(&None));
        let gap = self.app()?.read(|session| {
            let place = |entity: &Base, home: Option<ComponentId>| match home {
                Some(home) if !share => session.between(home, entity.through(), session.root()),
                _ => Ok(Matrix::IDENTITY),
            };
            let (place, other) = (place(one, homes[0])?, place(two, homes[1])?);
            let there = other.then(&design::inverse(&place)?);
            let gap = apart(&parts[0].thing(&session.shapes), &parts[1].thing(&session.shapes), &there)?;
            Ok(Gap { points: gap.points.map(|p| place.point(p)), ..gap })
        })?;
        let results: MeasureResults = self.other(Item::no_fields())?;
        results.set_field("value", gap.distance / CM)?;
        results.set_field("positionOne", Point3D::from_mm(gap.points[0]))?;
        results.set_field("positionTwo", Point3D::from_mm(gap.points[1]))?;
        Ok(results)
    }

    /// In the coordinates of its own component.
    fn part(&self, geometry: &Base) -> Result<Part> {
        let shape = |id: BodyId| self.app()?.read(|session| Ok(session.body(id)?.shape.clone()));
        Ok(match *geometry.item() {
            Item::Body(id) => Part::Body(shape(id)?, geometry.shape()?.2, self.app()?.tree(id)?),
            Item::Face(id, _, face) => Part::Face(shape(id)?, geometry.shape()?.2, face as usize),
            Item::Edge(_, _, edge) => Part::Other(Thing::Edge(pick(&geometry.shape()?.2.edges, edge as usize)?.curve)),
            Item::Corner(..) => {
                Part::Other(Thing::Point(BRepVertex::of(&geometry.seen_through(&[])).geometry()?.mm()?))
            }
            Item::Point(_) => Part::Other(Thing::Point(geometry.mm()?)),
            Item::ConstructionPoint(id) => {
                Part::Other(Thing::Point(self.app()?.read(|session| Ok(session.point(id)?.place))?))
            }
            Item::Axis(id) => {
                let Axis { origin, direction } = self.app()?.read(|session| Ok(session.axis(id)?.line))?;
                Part::Other(Thing::Axis { origin, direction })
            }
            _ => {
                let what = format!("MeasureManager.measureMinimumDistance with a {}", geometry.class().name);
                return Err(self.missing(&what, "body"));
            }
        })
    }

    /// The smallest box with these directions around a body. As `BRepBody.boundingBox`, it is up to 0.002 mm too small
    /// on a curved surface. Refused for directions that are not at a right angle: what Fusion makes of them is not
    /// known.
    pub fn get_oriented_bounding_box(
        &self,
        geometry: &impl Object,
        length_vector: &Vector3D,
        width_vector: &Vector3D,
    ) -> Result<OrientedBoundingBox3D> {
        /// So far from a right angle is still rounding, in radians: 0.000001 mm on a metre.
        const ROUNDING: f64 = 1e-9;
        let Some(body) = BRepBody::cast(geometry) else {
            return Err(self.missing("MeasureManager.getOrientedBoundingBox of anything but a body", "body"));
        };
        let unit = |v: &Vector3D| v.cm()?.unit().ok_or_else(|| Error::refused("a direction without a length"));
        let (length, width) = (unit(length_vector)?, unit(width_vector)?);
        if length.dot(width).abs() > ROUNDING {
            return Err(Error::refused("the directions of length and width are not at a right angle"));
        }
        let (id, height) = (body.body_id()?, length.cross(width));
        let bounds = self.app()?.read(|session| {
            // The directions as the component of the body sees them.
            let inwards = design::inverse(&session.path_matrix(body.through())?)?;
            let frame = Frame::new(inwards.point(Vec3::ZERO), inwards.vector(height), inwards.vector(length));
            let frame = frame.ok_or_else(|| Error::broken("an occurrence without a direction"))?;
            bounds(&session.body(id)?.shape.mesh, &frame)
        })?;
        let (middle, size) = (bounds.middle(), bounds.size() / CM);
        let centre = Point3D::from_mm(length * middle.x + width * middle.y + height * middle.z);
        let (length, width) = (Vector3D::from_cm(length), Vector3D::from_cm(width));
        OrientedBoundingBox3D::create(&centre, &length, &width, size.x, size.y, size.z)
    }
}

/// What the kernel needs to measure from something.
enum Part {
    Body(Rc<Body>, Rc<Topology>, Rc<Tree>),
    Face(Rc<Body>, Rc<Topology>, usize),
    Other(Thing<'static>),
}

impl Part {
    fn thing<'a>(&'a self, shapes: &'a Shapes) -> Thing<'a> {
        match self {
            Part::Body(shape, topology, tree) => Thing::Body { shapes, mesh: &shape.mesh, topology, tree },
            Part::Face(shape, topology, face) => Thing::Face { shapes, mesh: &shape.mesh, topology, face: *face },
            Part::Other(thing) => thing.clone(),
        }
    }
}

/// The component in which something stands. `None` for a point that belongs to nothing.
fn home(entity: &Base) -> Result<Option<ComponentId>> {
    if let Item::Point(_) = entity.item() { Ok(None) } else { owner(entity).map(Some) }
}

class!(MeasureResults: Base, MEASURE_RESULTS);

pub static MEASURE_RESULTS: Class = table!(
    core,
    "MeasureResults",
    Some(&BASE),
    &[
        get("positionOne", |o| MeasureResults::of(o).position_one().give()),
        get("positionTwo", |o| MeasureResults::of(o).position_two().give()),
        get("value", |o| MeasureResults::of(o).value().give())
    ]
);

impl MeasureResults {
    /// In centimetres or radians.
    pub fn value(&self) -> Result<f64> {
        self.field("value")
    }

    /// The nearest place on the first thing.
    pub fn position_one(&self) -> Result<Point3D> {
        self.field("positionOne")
    }

    /// The nearest place on the second thing.
    pub fn position_two(&self) -> Result<Point3D> {
        self.field("positionTwo")
    }
}

impl BRepBody {
    /// Its corners.
    pub fn vertices(&self) -> Result<BRepVertices> {
        self.same()
    }

    /// Its area in cm².
    pub fn area(&self) -> Result<f64> {
        let id = self.body_id()?;
        Ok(self.app()?.change(|session| Ok(session.measure(id)?.area))? / (CM * CM))
    }

    /// The accuracy changes nothing: the numbers are always those of the exact surfaces.
    pub fn get_physical_properties(&self, accuracy: CalculationAccuracy) -> Result<PhysicalProperties> {
        self.body_id()?;
        let properties: PhysicalProperties = self.other(Item::no_fields())?;
        properties.set_field("_body", self.same::<BRepBody>()?)?;
        properties.set_field("accuracy", accuracy)?;
        Ok(properties)
    }

    /// What makes triangles of the body.
    pub fn mesh_manager(&self) -> Result<MeshManager> {
        self.same()
    }

    /// The texts that a program has written on it.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// The same body, seen through an occurrence of its component.
    pub fn create_for_assembly_context(&self, occurrence: &Occurrence) -> Result<BRepBody> {
        Ok(BRepBody::of(&seen_in(self, occurrence)?))
    }
}

impl PhysicalProperties {
    /// The one that was asked for.
    pub fn accuracy(&self) -> Result<CalculationAccuracy> {
        self.field("accuracy")
    }
}

impl BRepLump {
    /// In square centimetres, with that of its cavities.
    pub fn area(&self) -> Result<f64> {
        Ok(measured(self, self.part()?)?.area / (CM * CM))
    }

    /// The box around it, along the axes.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        box_of(&measured(self, self.part()?)?)
    }

    /// Its closed skins: the outer one, and one for each hollow inside.
    pub fn shells(&self) -> Result<BRepShells> {
        self.same()
    }

    /// Its shape in the coordinates of its component.
    fn part(&self) -> Result<Body> {
        let Item::Lump(_, _, number) = *self.item() else {
            return Err(self.strange());
        };
        let (id, _, _) = self.shape()?;
        self.app()?.read(|session| pick(&session.kernel.pieces(&session.body(id)?.shape)?, number as usize))
    }

    /// Its skins as surface bodies. The pieces of a solid keep their cavities, but those of a surface body are what hangs
    /// together.
    fn skins(&self) -> Result<Vec<Body>> {
        let skins = Body { solid: false, ..self.part()? };
        self.app()?.read(|session| session.kernel.pieces(&skins))
    }
}

/// Volume, area and box of a part of a body, where the body is seen.
fn measured(seen: &Base, part: Body) -> Result<Measure> {
    seen.app()?.change(|session| {
        let place = seen.outwards(session)?;
        let kernel = session.kernel.clone();
        let part = if place == Matrix::IDENTITY { part } else { kernel.moved(&mut session.shapes, &part, &place)? };
        kernel.measure(&session.shapes, &part)
    })
}

fn box_of(Measure { low, high, .. }: &Measure) -> Result<BoundingBox3D> {
    BoundingBox3D::between(&Point3D::from_mm(*low), &Point3D::from_mm(*high))
}

class!(
    /// One closed skin of a body. A cavity has its own.
    BRepShell: Base, BREP_SHELL
);

pub static BREP_SHELL: Class = table!(
    fusion,
    "BRepShell",
    Some(&BASE),
    &[get("area", |o| BRepShell::of(o).area().give()), get("boundingBox", |o| BRepShell::of(o).bounding_box().give())]
);

impl BRepShell {
    /// In square centimetres.
    pub fn area(&self) -> Result<f64> {
        Ok(self.measured()?.area / (CM * CM))
    }

    /// The box around it, along the axes.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        box_of(&self.measured()?)
    }

    fn measured(&self) -> Result<Measure> {
        let lump: BRepLump = self.field("_lump")?;
        measured(&lump, pick(&lump.skins()?, self.field::<i64>("_number")? as usize)?)
    }
}

class!(BRepShells: Base, BREP_SHELLS);

pub static BREP_SHELLS: Class = table!(
    fusion,
    "BRepShells",
    Some(&BASE),
    &[
        get("count", |o| BRepShells::of(o).count().give()),
        call("item", &["index"], |o, a| BRepShells::of(o).at(a.at(0)?).give())
    ]
);

impl Collection for BRepShells {
    type Part = BRepShell;

    /// The skin around a cavity counts as one of its own.
    fn count(&self) -> Result<usize> {
        Ok(self.same::<BRepLump>()?.skins()?.len())
    }

    /// The one around everything comes first, the largest cavity next. Fusion's order is not known.
    fn item(&self, index: usize) -> Result<BRepShell> {
        inside(index, self.count()?)?;
        let shell: BRepShell = self.other(Item::no_fields())?;
        shell.set_field("_lump", self.same::<BRepLump>()?)?;
        shell.set_field("_number", index as i64)?;
        Ok(shell)
    }
}

class!(
    /// The corners of a body or a face.
    BRepVertices: Base, BREP_VERTICES
);

pub static BREP_VERTICES: Class = table!(
    fusion,
    "BRepVertices",
    Some(&BASE),
    &[
        get("count", |o| BRepVertices::of(o).count().give()),
        call("item", &["index"], |o, a| BRepVertices::of(o).at(a.at(0)?).give())
    ]
);

impl Collection for BRepVertices {
    type Part = BRepVertex;

    fn count(&self) -> Result<usize> {
        Ok(self.numbers()?.len())
    }

    fn item(&self, index: usize) -> Result<BRepVertex> {
        let corner = pick(&self.numbers()?, index)?;
        let (id, version, _) = self.shape()?;
        self.other(Item::Corner(id, version, corner))
    }
}

impl BRepVertices {
    /// The numbers of the corners where the edges of the body or the face begin and end, each once, in the order in
    /// which the edges come. Fusion's order is not known.
    fn numbers(&self) -> Result<Vec<u32>> {
        let mut once = Vec::new();
        for edge in self.same::<BRepEdges>()?.all()? {
            for end in [edge.start_vertex()?, edge.end_vertex()?] {
                match *end.item() {
                    Item::Corner(_, _, corner) if !once.contains(&corner) => once.push(corner),
                    _ => {}
                }
            }
        }
        Ok(once)
    }
}

impl BRepEdge {
    /// The box around it, along the axes.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        let (id, _, topology) = self.shape()?;
        around_edges(self, id, &topology, [self.number()?])
    }

    /// Its length in centimetres.
    pub fn length(&self) -> Result<f64> {
        let Item::Edge(_, _, edge) = *self.item() else {
            return Err(self.strange());
        };
        let (_, _, topology) = self.shape()?;
        Ok(pick(&topology.edges, edge as usize)?.length / CM)
    }

    /// What computes places and directions on it.
    pub fn evaluator(&self) -> Result<CurveEvaluator3D> {
        self.same()
    }

    /// The two faces that meet there, or one at a free border. The one that comes first in the body is the first; which
    /// one it is in Fusion is not known.
    pub fn faces(&self) -> Result<BRepFaces> {
        let (id, version, topology) = self.shape()?;
        let mut faces = pick(&topology.edges, self.number()? as usize)?.faces;
        faces.sort_unstable();
        let faces = faces.into_iter().map(|face| self.other::<BRepFace>(Item::Face(id, version, face))?.give());
        self.other(Item::list(faces.collect::<Result<_>>()?))
    }

    /// Counts within one version of the body. Fusion's own numbers are others.
    pub fn temp_id(&self) -> Result<i64> {
        match *self.item() {
            Item::Edge(_, _, number) => Ok(number.into()),
            _ => Err(self.strange()),
        }
    }

    /// The edge with everything that runs on smoothly from it, as a chamfer or a fillet with a chain takes it, in the
    /// order in which they hang together.
    ///
    /// Fusion does not tell where it begins. In a closed chain the edge is the second one here:
    /// designs leave out the first three when they want to leave out an edge with the round corners on both sides of it.
    pub fn tangentially_connected_edges(&self) -> Result<ObjectCollection> {
        let ((id, version, topology), number) = (self.shape()?, self.number()?);
        let edges = self.app()?.change(|session| {
            let edges = session.kernel.tangent_run(&session.shapes, &topology, number)?;
            if edges.len() > 1 {
                session.report.assume(
                    "with which edge BRepEdge.tangentiallyConnectedEdges begins, and in which direction it goes on",
                );
            }
            Ok(edges)
        })?;
        let edges = edges.into_iter().map(|edge| self.other::<BRepEdge>(Item::Edge(id, version, edge))?.give());
        self.other(Item::list(edges.collect::<Result<_>>()?))
    }
}

/// The box around some edges of a body, in the coordinates in which it is seen.
fn around_edges(
    seen: &Base,
    id: BodyId,
    topology: &Topology,
    edges: impl IntoIterator<Item = u32>,
) -> Result<BoundingBox3D> {
    let matrix = seen.app()?.read(|session| seen.outwards(session))?;
    let strange = || Error::broken(format!("an edge of {id:?} cannot be moved"));
    let moved = |edge: u32| pick(&topology.edges, edge as usize)?.curve.moved(&matrix).ok_or_else(strange);
    let curves = edges.into_iter().map(moved).collect::<Result<Vec<_>>>()?;
    BoundingBox3D::around(Bounds::of_curves(&curves).ok_or_else(|| Error::broken("a border without edges"))?)
}

impl BRepFace {
    /// The smallest one, from the exact surface and its edges.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        let Item::Face(_, _, face) = *self.item() else {
            return Err(self.strange());
        };
        let (id, _, topology) = self.shape()?;
        let bounds = self.app()?.read(|session| {
            let patch = Patch::new(&session.shapes, &session.body(id)?.shape.mesh, &topology, face as usize)?;
            patch.bounds(&self.outwards(session)?)
        })?;
        BoundingBox3D::around(bounds)
    }

    /// What computes places and directions on it.
    pub fn evaluator(&self) -> Result<SurfaceEvaluator> {
        self.same()
    }

    /// Its corners.
    pub fn vertices(&self) -> Result<BRepVertices> {
        self.same()
    }

    /// Counts within one version of the body. Fusion's own numbers are others.
    pub fn temp_id(&self) -> Result<i64> {
        match *self.item() {
            Item::Face(_, _, number) => Ok(number.into()),
            _ => Err(self.strange()),
        }
    }
}

impl BRepLoop {
    /// The box around it, along the axes.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        let Item::Loop(_, _, face, border) = *self.item() else {
            return Err(self.strange());
        };
        let (id, _, topology) = self.shape()?;
        let border = pick(&pick(&topology.faces, face as usize)?.loops, border as usize)?;
        around_edges(self, id, &topology, border.edges.iter().map(|(edge, _)| *edge))
    }

    /// Its edges.
    pub fn edges(&self) -> Result<BRepEdges> {
        self.same()
    }

    /// Whether it is the outer border of its face, not the one of a hole.
    pub fn is_outer(&self) -> Result<bool> {
        let Item::Loop(_, _, face, border) = *self.item() else {
            return Err(self.strange());
        };
        let (_, _, topology) = self.shape()?;
        let border = topology.faces.get(face as usize).and_then(|face| face.loops.get(border as usize));
        border.map(|border| border.outer).ok_or_else(|| Error::broken("there is no such border"))
    }
}

impl Component {
    /// Around all that is in the component.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        around(self, self.component_id()?, self.through())
    }

    /// Its bodies of triangles.
    pub fn mesh_bodies(&self) -> Result<MeshBodies> {
        self.same()
    }

    /// The axis x through its origin.
    pub fn x_construction_axis(&self) -> Result<ConstructionAxis> {
        self.origin_axis(0)
    }

    /// The axis y through its origin.
    pub fn y_construction_axis(&self) -> Result<ConstructionAxis> {
        self.origin_axis(1)
    }

    /// The joints that bring one part to another.
    pub fn joints(&self) -> Result<Joints> {
        self.same()
    }
}

impl Occurrence {
    /// The box around it, along the axes.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        around(self, self.node()?.component, &self.path()?)
    }

    /// A text that finds the same thing again later in this design.
    pub fn entity_token(&self) -> Result<String> {
        self.token()
    }

    /// The names of the occurrences on the way from the root, with `+` between them.
    pub fn full_path_name(&self) -> Result<String> {
        let path = self.path()?;
        self.app()?.read(|session| session.path_name(&path))
    }
}

/// The box around all bodies of a component and of those that stand in it. Without bodies it is the origin.
fn around(design: &Base, component: ComponentId, path: &[OccurrenceId]) -> Result<BoundingBox3D> {
    let boxes = design.app()?.change(|session| {
        let mut paths = session.paths(component)?;
        paths.insert(0, Vec::new());
        let mut boxes = Vec::new();
        for inner in paths {
            let own = match inner.last() {
                Some(id) => session.occurrence(*id)?.component,
                None => component,
            };
            let matrix = session.path_matrix(&[path, &inner[..]].concat())?;
            for body in session.component(own)?.bodies.clone() {
                boxes.push(session.measure_at(body, &matrix)?);
            }
        }
        Ok(boxes)
    })?;
    let mut boxes = boxes.into_iter().map(|measure| (measure.low, measure.high));
    let first = boxes.next().unwrap_or((Vec3::ZERO, Vec3::ZERO));
    let (low, high) = boxes.fold(first, |(low, high), (l, h)| {
        let low = Vec3::new(low.x.min(l.x), low.y.min(l.y), low.z.min(l.z));
        (low, Vec3::new(high.x.max(h.x), high.y.max(h.y), high.z.max(h.z)))
    });
    BoundingBox3D::between(&Point3D::from_mm(low), &Point3D::from_mm(high))
}
