// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a session keeps for each thing in it, and how it is found by its id.

use crate::doubt::Asked;
use crate::history::Change;
use crate::{
    AxisId, BodyId, CanvasId, ComponentId, FeatureId, JointId, JointNode, OccurrenceId, OccurrenceNode, PlaneId,
    PointId, Rules, Session, SketchId,
};
use body::{Body, Measure, Topology};
use feature::Axis;
use geom::Frame;
use num::{Error, Result, Vec3};
use sketch::{Area, Drawing};
use std::collections::BTreeMap;
use std::rc::Rc;

/// One area of a sketch as it was when the sketch had this version. A later change makes it stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AreaId {
    /// The sketch that has the area.
    pub sketch: SketchId,
    /// The sketch's `version` when the area was worked out.
    pub version: u32,
    /// Its place in the answer of `Session::areas`.
    pub index: u32,
}

/// What a design is for: the kind of its document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    /// The kind of document is left open, as in every new session: nobody has said which one the design needs. It takes
    /// components like an assembly. Whoever asks for the kind hears "part", which is what a new document is in Fusion.
    Open,
    /// One component with everything in it. A second one is refused.
    Part,
    /// Other designs put together.
    Assembly,
    /// Both.
    Hybrid,
}

/// A component: a coordinate system with everything that was made in it. Where it stands, its occurrences say.
#[derive(Clone, Debug)]
pub struct ComponentNode {
    /// No two components have the same name.
    pub name: String,
    /// The planes XY, XZ and YZ through its origin.
    pub origin_planes: [PlaneId; 3],
    /// The axes X, Y and Z.
    pub origin_axes: [AxisId; 3],
    /// The point where all coordinates are 0.
    pub origin_point: PointId,
    /// The components that stand in this one. Here and in the other lists only what was not deleted, in the order in
    /// which it was made.
    pub occurrences: Vec<OccurrenceId>,
    /// Its own bodies, without those of the components in it.
    pub bodies: Vec<BodyId>,
    /// Without those of the origin, as the axes and points.
    pub planes: Vec<PlaneId>,
    /// The construction axes.
    pub axes: Vec<AxisId>,
    /// The construction points.
    pub points: Vec<PointId>,
    /// Its sketches.
    pub sketches: Vec<SketchId>,
    /// The steps that made its bodies.
    pub features: Vec<FeatureId>,
    /// The joints between occurrences in it, as-built ones too.
    pub joints: Vec<JointId>,
    /// The pictures on its planes.
    pub canvases: Vec<CanvasId>,
    /// Which of its folders are shown.
    pub folders: Folders,
    /// Free text.
    pub description: String,
    /// Free text.
    pub part_number: String,
    /// False once it was deleted: with its last occurrence.
    pub alive: bool,
    /// It is gone, and nothing further on in the history brings it back.
    pub(crate) lost: bool,
    /// How many names like `Body1` were given for each word. What is deleted keeps its number; a step
    /// that failed does not.
    pub(crate) counts: BTreeMap<String, u32>,
}

/// Which folders of a component are shown. A hidden folder hides what is in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Folders {
    /// The three planes, the three axes and the point of the origin.
    pub origin: bool,
    /// The construction planes, axes and points.
    pub construction: bool,
    /// The sketches.
    pub sketches: bool,
    /// The bodies.
    pub bodies: bool,
    /// The marks of the joints.
    pub joints: bool,
    /// The pictures.
    pub canvases: bool,
}

/// A solid or a surface in a component, or a temporary one.
#[derive(Clone, Debug)]
pub struct BodyNode {
    /// The component that it belongs to. For a temporary body it is the root, which does not list it.
    pub component: ComponentId,
    /// It stands in no component and in no history: material for other bodies.
    pub temporary: bool,
    /// Two bodies of a component can have the same name after a renaming.
    pub name: String,
    /// In the coordinates of its component. `Session::change_body` gives it another one.
    pub shape: Rc<Body>,
    /// Every new shape gets a new number. A face or an edge belongs to one version.
    pub version: u32,
    /// False when it was deleted or used up by a step.
    pub alive: bool,
    /// Its own switch. It is seen when its folder and all occurrences around it are shown too.
    pub visible: bool,
    /// The highest version so far. It is above `version` after a step was undone.
    pub(crate) last: u32,
    pub(crate) measure: Option<Measure>,
    pub(crate) topology: Option<Rc<Topology>>,
}

/// A construction plane, or one of the origin.
#[derive(Clone, Debug)]
pub struct PlaneNode {
    /// The component that it belongs to.
    pub component: ComponentId,
    /// `Plane1`, `Plane2`, ... until it is renamed.
    pub name: String,
    /// x and y are the axes that a sketch on this plane gets.
    pub place: Frame,
    /// Its own switch, beside the one of its folder.
    pub visible: bool,
    /// False once it was deleted.
    pub alive: bool,
}

/// A construction axis, or one of the origin.
#[derive(Clone, Debug)]
pub struct AxisNode {
    /// The component that it belongs to.
    pub component: ComponentId,
    /// `Axis1`, `Axis2`, ... until it is renamed.
    pub name: String,
    /// Without ends, in the coordinates of the component.
    pub line: Axis,
    /// Its own switch, beside the one of its folder.
    pub visible: bool,
    /// False once it was deleted.
    pub alive: bool,
}

/// A construction point, or the origin.
#[derive(Clone, Debug)]
pub struct PointNode {
    /// The component that it belongs to.
    pub component: ComponentId,
    /// `Point1`, `Point2`, ... until it is renamed.
    pub name: String,
    /// In the coordinates of the component.
    pub place: Vec3,
    /// Its own switch, beside the one of its folder.
    pub visible: bool,
    /// False once it was deleted.
    pub alive: bool,
}

/// A flat drawing in a component.
#[derive(Clone, Debug)]
pub struct SketchNode {
    /// The component that it belongs to.
    pub component: ComponentId,
    /// `Sketch1`, `Sketch2`, ... until it is renamed.
    pub name: String,
    /// The plane it lies in, with the axes of its coordinates.
    pub place: Frame,
    /// Its points and curves. `Session::draw` changes it.
    pub drawing: Drawing,
    /// Its constraints and dimensions. `Session::change_rules` and its like change them and solve the sketch.
    pub rules: Rules,
    /// Counts the changes of the drawing.
    pub version: u32,
    /// Its own switch, beside the one of its folder.
    pub visible: bool,
    /// The program asked to work out the areas later. They are only worked out when somebody asks for them anyway.
    pub deferred: bool,
    /// False once it was deleted.
    pub alive: bool,
    pub(crate) areas: Option<Rc<Vec<Area>>>,
    pub(crate) asked: Asked,
}

/// How well a step went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    /// It did all it should.
    Healthy,
    /// It did its work, but the message tells of something to look at.
    Warning,
    /// It could not do its work.
    Error,
}

/// One step of the history.
#[derive(Clone, Debug)]
pub struct FeatureNode {
    /// The component that it was made in.
    pub component: ComponentId,
    /// The kind of step as in its first name: `Extrude`, `Combine`, `BaseFeature`.
    pub word: String,
    /// The kind and a number, until it is renamed.
    pub name: String,
    /// What the step made or changed. Some may be gone by now, see `Session::feature_bodies`.
    pub bodies: Vec<BodyId>,
    /// How well it went.
    pub health: Health,
    /// Why it is not healthy, otherwise empty.
    pub message: String,
    /// It is in the history, but does nothing. `Session::suppress` changes that.
    pub suppressed: bool,
    /// False once it was undone.
    pub alive: bool,
    pub(crate) changes: Vec<Change>,
}

impl SketchNode {
    /// The number of the point at 0,0 with which every drawing begins. Nothing moves it.
    pub const ORIGIN: u32 = 0;
}

impl BodyNode {
    /// Gives it a shape. What was measured on the old one is forgotten.
    pub(crate) fn show(&mut self, shape: Rc<Body>, version: u32) {
        self.shape = shape;
        self.version = version;
        self.measure = None;
        self.topology = None;
    }
}

/// The things with these numbers. All answer with an error once the thing was deleted.
impl Session {
    /// A component.
    pub fn component(&self, id: ComponentId) -> Result<&ComponentNode> {
        let node = self.components.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "component"))
    }

    /// The same to change it: its name is changed with `Session::rename`.
    pub fn component_mut(&mut self, id: ComponentId) -> Result<&mut ComponentNode> {
        self.component(id)?;
        Ok(&mut self.components[id.0 as usize])
    }

    /// An occurrence.
    pub fn occurrence(&self, id: OccurrenceId) -> Result<&OccurrenceNode> {
        let node = self.occurrences.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "occurrence"))
    }

    /// The same to change it: its place is that in the component around it.
    pub fn occurrence_mut(&mut self, id: OccurrenceId) -> Result<&mut OccurrenceNode> {
        self.occurrence(id)?;
        Ok(&mut self.occurrences[id.0 as usize])
    }

    /// A body.
    pub fn body(&self, id: BodyId) -> Result<&BodyNode> {
        let node = self.bodies.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "body"))
    }

    /// The same to change it: its shape is changed with `Session::change_body`.
    pub fn body_mut(&mut self, id: BodyId) -> Result<&mut BodyNode> {
        self.body(id)?;
        Ok(&mut self.bodies[id.0 as usize])
    }

    /// A plane, also one of the origin.
    pub fn plane(&self, id: PlaneId) -> Result<&PlaneNode> {
        let node = self.planes.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "construction plane"))
    }

    /// The same to change it: to move, rename or hide it.
    pub fn plane_mut(&mut self, id: PlaneId) -> Result<&mut PlaneNode> {
        self.plane(id)?;
        Ok(&mut self.planes[id.0 as usize])
    }

    /// An axis, also one of the origin.
    pub fn axis(&self, id: AxisId) -> Result<&AxisNode> {
        let node = self.axes.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "construction axis"))
    }

    /// The same to change it: to move, rename or hide it.
    pub fn axis_mut(&mut self, id: AxisId) -> Result<&mut AxisNode> {
        self.axis(id)?;
        Ok(&mut self.axes[id.0 as usize])
    }

    /// A point, also one of the origin.
    pub fn point(&self, id: PointId) -> Result<&PointNode> {
        let node = self.points.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "construction point"))
    }

    /// The same to change it: to move, rename or hide it.
    pub fn point_mut(&mut self, id: PointId) -> Result<&mut PointNode> {
        self.point(id)?;
        Ok(&mut self.points[id.0 as usize])
    }

    /// A sketch.
    pub fn sketch(&self, id: SketchId) -> Result<&SketchNode> {
        let node = self.sketches.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "sketch"))
    }

    /// The same to change it: its drawing is changed with `Session::draw`.
    pub fn sketch_mut(&mut self, id: SketchId) -> Result<&mut SketchNode> {
        self.sketch(id)?;
        Ok(&mut self.sketches[id.0 as usize])
    }

    /// A step of the history.
    pub fn feature(&self, id: FeatureId) -> Result<&FeatureNode> {
        let node = self.features.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "feature"))
    }

    /// The same to change it: to write down its bodies and its health.
    pub fn feature_mut(&mut self, id: FeatureId) -> Result<&mut FeatureNode> {
        self.feature(id)?;
        Ok(&mut self.features[id.0 as usize])
    }

    /// A joint.
    pub fn joint(&self, id: JointId) -> Result<&JointNode> {
        let node = self.joints.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "joint"))
    }

    /// The same to change it: `Session::change_joint` also moves the parts.
    pub fn joint_mut(&mut self, id: JointId) -> Result<&mut JointNode> {
        self.joint(id)?;
        Ok(&mut self.joints[id.0 as usize])
    }
}

pub(crate) fn gone(was_there: bool, what: &str) -> Error {
    if was_there {
        return Error::refused(format!("the {what} is no longer valid"));
    }
    Error::broken(format!("there is no such {what}"))
}
