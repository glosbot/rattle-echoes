// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The session and how things are added to it.

use crate::doubt::Asked;
use crate::history::{Entry, Group};
use crate::look::Worn;
use crate::thing::numbered;
use crate::{
    Attribute, AxisId, AxisNode, Bearer, BodyId, BodyNode, CanvasNode, ComponentId, ComponentNode, FeatureId,
    FeatureNode, Folders, Intent, JointNode, Kernel, OccurrenceId, OccurrenceNode, ParameterNode, PlaneId, PlaneNode,
    PointId, PointNode, Report, Rules, SketchId, SketchNode, SnapshotNode, Thing, Unit, ViewNode, Window,
};
use body::{Body, Measure, Shapes, Topology};
use feature::Axis;
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};
use sketch::{Area, Drawing};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Who says which unit the document of a design has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitFrom {
    /// The design itself, or whoever has looked it up in its document.
    Design,
    /// The setting for new documents.
    Setting,
    /// Nobody: it is only assumed.
    Nobody,
}

/// Everything that one build knows. Ids are places in its lists; what is deleted stays there, marked, so an old
/// reference is recognised and never points to something else.
pub struct Session {
    /// Computes the shapes.
    pub kernel: Rc<dyn Kernel>,
    /// The surfaces and curves that the bodies share.
    pub shapes: Shapes,
    /// What went wrong so far.
    pub report: Report,
    /// The first one is the root. This list and those after it also hold what was deleted; `Session::component` and
    /// its like do not give that out.
    pub components: Vec<ComponentNode>,
    /// The number of an `OccurrenceId` is the place in this list, and so on for the others.
    pub occurrences: Vec<OccurrenceNode>,
    /// The bodies of all components.
    pub bodies: Vec<BodyNode>,
    /// The planes of all components, those of the origins too.
    pub planes: Vec<PlaneNode>,
    /// The axes of all components, those of the origins too.
    pub axes: Vec<AxisNode>,
    /// The points of all components, the origins too.
    pub points: Vec<PointNode>,
    /// The sketches of all components.
    pub sketches: Vec<SketchNode>,
    /// The steps of all components.
    pub features: Vec<FeatureNode>,
    /// The joints of all components.
    pub joints: Vec<JointNode>,
    /// The pictures of all components.
    pub canvases: Vec<CanvasNode>,
    /// The component that new things go into when a person works on the design.
    pub active: ComponentId,
    /// What the design is for. `set_intent` changes it.
    pub(crate) intent: Intent,
    /// How a length without a unit is meant.
    pub length_unit: Unit,
    /// Who says so. As long as the design itself does not, the report names each kind of place where the unit decides.
    pub unit_from: UnitFrom,
    /// What the document with the design is called. The root component has a name of its own.
    pub document: String,
    /// How the design is seen.
    pub window: Window,
    pub(crate) views: Vec<ViewNode>,
    pub(crate) attributes: Vec<(Bearer, Attribute)>,
    /// See `faces_followed`.
    pub(crate) lost_faces: bool,
    pub(crate) worn: Vec<Worn>,
    pub(crate) parameters: Vec<ParameterNode>,
    pub(crate) parametric: bool,
    pub(crate) history: Vec<Entry>,
    pub(crate) snapshots: Vec<SnapshotNode>,
    /// What was moved by hand since the last snapshot, and where the history has it.
    pub(crate) moved: Vec<(OccurrenceId, Matrix)>,
    /// How many entries of the history are done.
    pub(crate) marker: usize,
    pub(crate) groups: Vec<Group>,
    /// The step that is being made: changes of bodies belong to it.
    pub(crate) open: Option<FeatureId>,
    /// How many components got a name like `Component1`.
    pub(crate) named_components: u32,
}

impl Session {
    /// Tells the report what the unit of the document decides at this place, unless the design itself says the unit.
    /// `what` goes on after "the unit of the document, ".
    pub fn unit_decides(&mut self, what: &str) {
        let why = match self.unit_from {
            UnitFrom::Design => return,
            UnitFrom::Setting => "as the setting for new documents says",
            UnitFrom::Nobody => "but nobody has looked it up",
        };
        let unit = self.length_unit.name;
        self.report.assume(format!("the unit of the document, {what}: {unit}, {why}"));
    }

    /// An empty design: a document and a root component called `Untitled` with its origin, in which the lengths are
    /// millimetres.
    pub fn new(kernel: Rc<dyn Kernel>) -> Session {
        let mut session = Session {
            kernel,
            shapes: Shapes::default(),
            report: Report::default(),
            components: Vec::new(),
            occurrences: Vec::new(),
            bodies: Vec::new(),
            planes: Vec::new(),
            axes: Vec::new(),
            points: Vec::new(),
            sketches: Vec::new(),
            features: Vec::new(),
            joints: Vec::new(),
            canvases: Vec::new(),
            active: ComponentId(0),
            intent: Intent::Open,
            length_unit: Unit::MM,
            unit_from: UnitFrom::Design,
            document: "Untitled".to_string(),
            window: Window::default(),
            views: Vec::new(),
            attributes: Vec::new(),
            lost_faces: false,
            worn: Vec::new(),
            parameters: Vec::new(),
            parametric: true,
            history: Vec::new(),
            snapshots: Vec::new(),
            moved: Vec::new(),
            marker: 0,
            groups: Vec::new(),
            open: None,
            named_components: 0,
        };
        session.add_component("Untitled");
        session
    }

    /// The component that everything else stands in. It cannot be deleted.
    pub fn root(&self) -> ComponentId {
        ComponentId(0)
    }

    /// A component that stands nowhere yet. `add_new_component` also places it.
    pub fn add_component(&mut self, name: &str) -> ComponentId {
        let id = ComponentId(self.components.len() as u32);
        let down = Vec3::ZERO - Vec3::Z;
        let xz = Frame { origin: Vec3::ZERO, x: Vec3::X, y: down, z: Vec3::Y };
        let yz = Frame { origin: Vec3::ZERO, x: down, y: Vec3::Y, z: Vec3::X };
        let origin_planes = [("XY", Frame::WORLD), ("XZ", xz), ("YZ", yz)].map(|(name, place)| {
            self.planes.push(PlaneNode { component: id, name: name.to_string(), place, visible: true, alive: true });
            PlaneId((self.planes.len() - 1) as u32)
        });
        let origin_axes = [("X", Vec3::X), ("Y", Vec3::Y), ("Z", Vec3::Z)].map(|(name, direction)| {
            let line = Axis { origin: Vec3::ZERO, direction };
            self.axes.push(AxisNode { component: id, name: name.to_string(), line, visible: true, alive: true });
            AxisId((self.axes.len() - 1) as u32)
        });
        let origin_point = PointId(self.points.len() as u32);
        self.points.push(PointNode {
            component: id,
            name: "Origin".to_string(),
            place: Vec3::ZERO,
            visible: true,
            alive: true,
        });
        self.components.push(ComponentNode {
            name: name.to_string(),
            origin_planes,
            origin_axes,
            origin_point,
            occurrences: Vec::new(),
            bodies: Vec::new(),
            planes: Vec::new(),
            axes: Vec::new(),
            points: Vec::new(),
            sketches: Vec::new(),
            features: Vec::new(),
            joints: Vec::new(),
            canvases: Vec::new(),
            folders: Folders {
                origin: false,
                construction: true,
                sketches: true,
                bodies: true,
                joints: true,
                canvases: true,
            },
            description: String::new(),
            part_number: String::new(),
            alive: true,
            lost: false,
            counts: BTreeMap::new(),
        });
        id
    }

    /// All components that were not deleted, the root first.
    pub fn all_components(&self) -> Vec<ComponentId> {
        (0..self.components.len() as u32).map(ComponentId).filter(|id| self.component(*id).is_ok()).collect()
    }

    /// The next name of a kind in a component: `Body1`, `Body2`, ... A number is never given twice; only
    /// a step that fails gives its number back.
    pub fn next_name(&mut self, component: ComponentId, word: &str) -> Result<String> {
        let count = self.component_mut(component)?.counts.entry(word.to_string()).or_insert(0u32);
        *count += 1;
        Ok(format!("{word}{count}"))
    }

    /// A construction plane, called `Plane1`, `Plane2`, ...
    pub fn add_plane(&mut self, component: ComponentId, place: Frame) -> Result<PlaneId> {
        let id = PlaneId(self.planes.len() as u32);
        let name = self.next_name(component, "Plane")?;
        self.component_mut(component)?.planes.push(id);
        self.planes.push(PlaneNode { component, name, place, visible: true, alive: true });
        self.enter_history(Thing::Plane(id));
        Ok(id)
    }

    /// A construction axis, called `Axis1`, `Axis2`, ...
    pub fn add_axis(&mut self, component: ComponentId, line: Axis) -> Result<AxisId> {
        let id = AxisId(self.axes.len() as u32);
        let name = self.next_name(component, "Axis")?;
        self.component_mut(component)?.axes.push(id);
        self.axes.push(AxisNode { component, name, line, visible: true, alive: true });
        self.enter_history(Thing::Axis(id));
        Ok(id)
    }

    /// A construction point, called `Point1`, `Point2`, ...
    pub fn add_point(&mut self, component: ComponentId, place: Vec3) -> Result<PointId> {
        let id = PointId(self.points.len() as u32);
        let name = self.next_name(component, "Point")?;
        self.component_mut(component)?.points.push(id);
        self.points.push(PointNode { component, name, place, visible: true, alive: true });
        self.enter_history(Thing::Point(id));
        Ok(id)
    }

    /// A sketch in this plane with nothing but the point `SketchNode::ORIGIN`, called `Sketch1`, `Sketch2`, ...
    pub fn add_sketch(&mut self, component: ComponentId, place: Frame) -> Result<SketchId> {
        let id = SketchId(self.sketches.len() as u32);
        let name = self.next_name(component, "Sketch")?;
        self.component_mut(component)?.sketches.push(id);
        self.sketches.push(SketchNode {
            component,
            name,
            place,
            drawing: Drawing { points: vec![Vec3::ZERO], ..Drawing::default() },
            rules: Rules::default(),
            version: 0,
            visible: true,
            deferred: false,
            alive: true,
            areas: None,
            asked: Asked::default(),
        });
        self.enter_history(Thing::Sketch(id));
        Ok(id)
    }

    /// Changes what is drawn. Everything that was read from the old drawing becomes stale. Constraints and dimensions
    /// take effect again with the next change of them.
    pub fn draw<T>(&mut self, id: SketchId, change: impl FnOnce(&mut Drawing) -> T) -> Result<T> {
        self.forget_areas(id)?;
        let sketch = self.sketch_mut(id)?;
        sketch.version += 1;
        let answer = change(&mut sketch.drawing);
        self.look_at_points(id)?;
        Ok(answer)
    }

    /// The areas that the curves of a sketch enclose. They are worked out once for each version of the drawing.
    pub fn areas(&mut self, id: SketchId) -> Result<Rc<Vec<Area>>> {
        let sketch = self.sketch(id)?;
        if let Some(areas) = &sketch.areas {
            return Ok(areas.clone());
        }
        let areas = Rc::new(self.kernel.areas(&sketch.drawing)?);
        self.sketch_mut(id)?.areas = Some(areas.clone());
        Ok(areas)
    }

    /// A new body called `Body1`, `Body2`, ...
    pub fn add_body(&mut self, component: ComponentId, shape: impl Into<Rc<Body>>) -> Result<BodyId> {
        let name = self.next_name(component, "Body")?;
        self.put_body(component, name, shape.into())
    }

    /// A new body with this name, or `name (1)` when the component has one of this name already: a piece of a body that
    /// was split, or a copy.
    pub fn add_named_body(&mut self, component: ComponentId, name: &str, shape: Rc<Body>) -> Result<BodyId> {
        let bodies = &self.component(component)?.bodies;
        let name = numbered(name, |name| bodies.iter().any(|b| self.body(*b).is_ok_and(|b| b.name == name)));
        self.put_body(component, name, shape)
    }

    /// Calls a body so, or `name (1)` when another body of its component has the name already: a body that became a
    /// piece of that one.
    pub fn rename_as_piece(&mut self, id: BodyId, name: &str) -> Result<()> {
        let others = &self.component(self.body(id)?.component)?.bodies;
        let taken = |name: &str| others.iter().any(|b| *b != id && self.body(*b).is_ok_and(|b| b.name == name));
        let name = numbered(name, taken);
        self.body_mut(id)?.name = name;
        Ok(())
    }

    /// A body without a name that stands in no component and in no history. Nobody sees it, and it wears only what was
    /// set on itself. No step can change it. `add_body` with its shape makes a lasting one.
    pub fn add_temporary_body(&mut self, shape: impl Into<Rc<Body>>) -> BodyId {
        self.keep_body(BodyNode { temporary: true, visible: false, ..node(self.root(), String::new(), shape.into()) })
    }

    fn put_body(&mut self, component: ComponentId, name: String, shape: Rc<Body>) -> Result<BodyId> {
        self.component(component)?;
        let id = self.keep_body(node(component, name, shape));
        self.component_mut(component)?.bodies.push(id);
        self.note_change(id, None);
        Ok(id)
    }

    fn keep_body(&mut self, node: BodyNode) -> BodyId {
        let id = BodyId(self.bodies.len() as u32);
        self.bodies.push(node);
        id
    }

    /// The component that a body stands in. Refused for a temporary body, which stands in none.
    pub fn component_of(&self, id: BodyId) -> Result<ComponentId> {
        let body = self.body(id)?;
        if body.temporary {
            return Err(Error::refused("a temporary body stands in no component"));
        }
        Ok(body.component)
    }

    /// A step could not take back what it does to a temporary body.
    fn can_change(&self, id: BodyId) -> Result<()> {
        if self.body(id)?.temporary && self.open.is_some() {
            return Err(Error::refused("a temporary body cannot be changed by a step of the history"));
        }
        Ok(())
    }

    /// Gives a body a new shape. Its faces and edges become stale, and the looks and attributes that were set on them
    /// are lost. A body that only stands somewhere else after it keeps them with `move_body`.
    pub fn change_body(&mut self, id: BodyId, shape: Body) -> Result<()> {
        self.lose_faces(id);
        self.reshape(id, Rc::new(shape))
    }

    /// Moves a body to where a matrix puts it, in the coordinates of its component. Its faces and edges become stale,
    /// but they keep their numbers, and the faces keep their looks and attributes.
    pub fn move_body(&mut self, id: BodyId, matrix: &Matrix) -> Result<()> {
        let (shape, old) = (self.shape_at(id, matrix)?, self.body(id)?.version);
        let written = self.written_on_faces(id);
        self.reshape(id, shape)?;
        // The older version keeps them too, because a step can be taken back.
        self.write_on_faces(id, written)?;
        self.keep_faces_dressed(id, old)
    }

    fn reshape(&mut self, id: BodyId, shape: Rc<Body>) -> Result<()> {
        self.can_change(id)?;
        let before = self.shape_now(id);
        let body = self.body_mut(id)?;
        body.last += 1;
        let version = body.last;
        body.show(shape, version);
        self.note_change(id, before);
        Ok(())
    }

    /// Takes a body away as part of a step. `delete` is what a person does.
    pub fn remove_body(&mut self, id: BodyId) -> Result<()> {
        self.can_change(id)?;
        let before = self.shape_now(id);
        self.put(Thing::Body(id), false);
        self.note_change(id, before);
        Ok(())
    }

    /// Takes a body away that a step used up: what is left of it belongs to another body.
    pub fn use_up_body(&mut self, id: BodyId) -> Result<()> {
        self.lose_faces(id);
        self.remove_body(id)
    }

    /// The shape and its version, or nothing for a body that is not in its component.
    pub(crate) fn shape_now(&self, id: BodyId) -> Option<(Rc<Body>, u32)> {
        let body = self.bodies.get(id.0 as usize)?;
        let inside = self.components[body.component.0 as usize].bodies.binary_search(&id).is_ok();
        inside.then(|| (body.shape.clone(), body.version))
    }

    /// Puts a body back to how it was.
    pub(crate) fn put_back(&mut self, id: BodyId, state: Option<(Rc<Body>, u32)>) {
        let written = self.written_on_faces(id);
        self.put(Thing::Body(id), state.is_some());
        if let Some((shape, version)) = state {
            self.bodies[id.0 as usize].show(shape, version);
            // What was written on the faces in the meantime is not on these.
            let now = self.written_on_faces(id);
            self.lost_faces |= written.iter().any(|note| !now.contains(note));
        }
    }

    /// Volume, area, centre and box of a body in the coordinates of its component. They are worked out once for each
    /// version of the body.
    pub fn measure(&mut self, id: BodyId) -> Result<Measure> {
        let body = self.body(id)?;
        if let Some(measure) = body.measure {
            return Ok(measure);
        }
        self.examine(id)?.1
    }

    /// The faces and edges of a body. They are worked out once for each version of the body, and their numbers belong
    /// to this version.
    pub fn topology(&mut self, id: BodyId) -> Result<Rc<Topology>> {
        let body = self.body(id)?;
        if let Some(topology) = &body.topology {
            return Ok(topology.clone());
        }
        Ok(self.examine(id)?.0)
    }

    /// Works out both and remembers them: a design that asks for one mostly asks for the other, too.
    fn examine(&mut self, id: BodyId) -> Result<(Rc<Topology>, Result<Measure>)> {
        let (topology, measure) = self.kernel.examine(&self.shapes, &self.body(id)?.shape)?;
        let topology = Rc::new(topology);
        let body = self.body_mut(id)?;
        body.topology = Some(topology.clone());
        body.measure = measure.as_ref().ok().copied();
        Ok((topology, measure))
    }
}

/// A new body that is switched on.
fn node(component: ComponentId, name: String, shape: Rc<Body>) -> BodyNode {
    BodyNode {
        component,
        temporary: false,
        name,
        shape,
        version: 0,
        alive: true,
        visible: true,
        last: 0,
        measure: None,
        topology: None,
    }
}
