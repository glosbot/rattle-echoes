// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What all things of a design have in common: a token, an owner, a name, attributes, and that they can be deleted.

use crate::Session;
use num::{Error, Result};

/// The number of a component in `Session::components`. It is never given to another one, as with all ids here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComponentId(pub u32);
/// One place where a component stands in another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OccurrenceId(pub u32);
/// A solid or a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BodyId(pub u32);
/// A construction plane, or one of the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaneId(pub u32);
/// A construction axis, or one of the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AxisId(pub u32);
/// A construction point, or the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PointId(pub u32);
/// A sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SketchId(pub u32);
/// A step of the history that works on bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeatureId(pub u32);
/// A joint between two occurrences.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JointId(pub u32);
/// A picture on a plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CanvasId(pub u32);
/// Places of occurrences that were kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u32);

/// Anything in the tree of the design. The history, the tokens and the attributes speak of all kinds alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    /// The whole design. Only attributes use it.
    Design,
    /// A component. It is deleted with its last occurrence.
    Component(ComponentId),
    /// One place where a component stands in another one.
    Occurrence(OccurrenceId),
    /// A solid or a surface.
    Body(BodyId),
    /// A construction plane, or one of the origin.
    Plane(PlaneId),
    /// A construction axis, or one of the origin.
    Axis(AxisId),
    /// A construction point, or the origin.
    Point(PointId),
    /// A sketch.
    Sketch(SketchId),
    /// A step that works on bodies.
    Feature(FeatureId),
    /// A joint between two occurrences.
    Joint(JointId),
    /// A picture on a plane.
    Canvas(CanvasId),
    /// Places of occurrences that were kept. It belongs to the root.
    Snapshot(SnapshotId),
}

/// What can bear attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bearer {
    /// Something in the tree of the design.
    Thing(Thing),
    /// A face: its body, the version of the body, and its number there. A move keeps the attributes of the faces. After
    /// any other change of the body nobody knows which face has them, see `Session::faces_followed`.
    Face(BodyId, u32, u32),
}

impl From<Thing> for Bearer {
    fn from(thing: Thing) -> Bearer {
        Bearer::Thing(thing)
    }
}

/// A text that a program leaves on a thing, to find it again or to remember something about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    /// Who wrote it, so that programs do not get in each other's way.
    pub group: String,
    /// There is one of this name in a group on a thing.
    pub name: String,
    /// Never empty.
    pub value: String,
}

impl Thing {
    /// The first word of its token, and its number.
    fn parts(self) -> (&'static str, u32) {
        match self {
            Thing::Design => ("design", 0),
            Thing::Component(id) => ("component", id.0),
            Thing::Occurrence(id) => ("occurrence", id.0),
            Thing::Body(id) => ("body", id.0),
            Thing::Plane(id) => ("plane", id.0),
            Thing::Axis(id) => ("axis", id.0),
            Thing::Point(id) => ("point", id.0),
            Thing::Sketch(id) => ("sketch", id.0),
            Thing::Feature(id) => ("feature", id.0),
            Thing::Joint(id) => ("joint", id.0),
            Thing::Canvas(id) => ("canvas", id.0),
            Thing::Snapshot(id) => ("snapshot", id.0),
        }
    }

    /// A text that stands for this thing as long as the design is open.
    pub fn token(self) -> String {
        let (word, number) = self.parts();
        format!("{word}-{:06}", number + 1)
    }
}

impl Session {
    /// The thing with this token, unless it was deleted.
    pub fn find(&self, token: &str) -> Option<Thing> {
        let (word, number) = token.split_once('-')?;
        let number = number.parse::<u32>().ok()?.checked_sub(1)?;
        let thing = match word {
            "design" => Thing::Design,
            "component" => Thing::Component(ComponentId(number)),
            "occurrence" => Thing::Occurrence(OccurrenceId(number)),
            "body" => Thing::Body(BodyId(number)),
            "plane" => Thing::Plane(PlaneId(number)),
            "axis" => Thing::Axis(AxisId(number)),
            "point" => Thing::Point(PointId(number)),
            "sketch" => Thing::Sketch(SketchId(number)),
            "feature" => Thing::Feature(FeatureId(number)),
            "joint" => Thing::Joint(JointId(number)),
            "canvas" => Thing::Canvas(CanvasId(number)),
            "snapshot" => Thing::Snapshot(SnapshotId(number)),
            _ => return None,
        };
        (thing.token() == token && self.is_alive(thing)).then_some(thing)
    }

    /// False once it was deleted.
    pub fn is_alive(&self, thing: Thing) -> bool {
        self.owner(thing).is_ok()
    }

    /// The component that holds it. A component holds itself, and an occurrence belongs to the component around it.
    /// The error says that the thing was deleted.
    pub fn owner(&self, thing: Thing) -> Result<ComponentId> {
        Ok(match thing {
            Thing::Design => self.root(),
            Thing::Component(id) => self.component(id).map(|_| id)?,
            Thing::Occurrence(id) => self.occurrence(id)?.parent,
            Thing::Body(id) => self.body(id)?.component,
            Thing::Plane(id) => self.plane(id)?.component,
            Thing::Axis(id) => self.axis(id)?.component,
            Thing::Point(id) => self.point(id)?.component,
            Thing::Sketch(id) => self.sketch(id)?.component,
            Thing::Feature(id) => self.feature(id)?.component,
            Thing::Joint(id) => self.joint(id)?.component,
            Thing::Canvas(id) => self.canvas(id)?.component,
            Thing::Snapshot(id) => self.snapshot(id).map(|_| self.root())?,
        })
    }

    /// An occurrence is called after its component: `Lid:1`.
    pub fn name(&self, thing: Thing) -> Result<String> {
        Ok(match thing {
            Thing::Design => self.component(self.root())?.name.clone(),
            Thing::Component(id) => self.component(id)?.name.clone(),
            Thing::Occurrence(id) => {
                let occurrence = self.occurrence(id)?;
                format!("{}:{}", self.component(occurrence.component)?.name, occurrence.number)
            }
            Thing::Body(id) => self.body(id)?.name.clone(),
            Thing::Plane(id) => self.plane(id)?.name.clone(),
            Thing::Axis(id) => self.axis(id)?.name.clone(),
            Thing::Point(id) => self.point(id)?.name.clone(),
            Thing::Sketch(id) => self.sketch(id)?.name.clone(),
            Thing::Feature(id) => self.feature(id)?.name.clone(),
            Thing::Joint(id) => self.joint(id)?.name.clone(),
            Thing::Canvas(id) => self.canvas(id)?.name.clone(),
            Thing::Snapshot(id) => self.snapshot(id)?.name.clone(),
        })
    }

    /// Two bodies, sketches or features of a component may have the same name. A component whose name another one has
    /// already is numbered: `Lid (1)`.
    pub fn rename(&mut self, thing: Thing, name: &str) -> Result<()> {
        let name = name.to_string();
        match thing {
            Thing::Design | Thing::Occurrence(_) => {
                return Err(Error::refused("it is called after its component, which can be renamed"));
            }
            Thing::Component(id) => {
                let others = self.components.iter().enumerate().filter(|(i, c)| c.alive && *i != id.0 as usize);
                let others: Vec<&str> = others.map(|(_, c)| c.name.as_str()).collect();
                let name = numbered(&name, |name| others.contains(&name));
                self.component_mut(id)?.name = name;
            }
            Thing::Body(id) => self.body_mut(id)?.name = name,
            Thing::Plane(id) => self.plane_mut(id)?.name = name,
            Thing::Axis(id) => self.axis_mut(id)?.name = name,
            Thing::Point(id) => self.point_mut(id)?.name = name,
            Thing::Sketch(id) => self.sketch_mut(id)?.name = name,
            Thing::Feature(id) => self.feature_mut(id)?.name = name,
            Thing::Joint(id) => self.joint_mut(id)?.name = name,
            Thing::Canvas(id) => self.canvas_mut(id)?.name = name,
            Thing::Snapshot(id) => self.snapshot_mut(id)?.name = name,
        }
        Ok(())
    }

    /// Deletes one thing and what cannot be without it: a component with its last occurrence, a joint with one of its
    /// parts, the parameters of dimensions with their sketch. A step gives its bodies back as they were, which is
    /// refused when a later step changed them. A body that is all a step has done goes with that step, see
    /// `Session::goes_with`. A joint lets go of what it has moved, which goes back to where it stood before, and so
    /// does a snapshot. The origin and the root cannot be deleted.
    pub fn delete(&mut self, thing: Thing) -> Result<()> {
        let component = self.component(self.owner(thing)?)?;
        match thing {
            Thing::Design | Thing::Component(_) => {
                return Err(Error::refused("a component goes with its last occurrence"));
            }
            Thing::Feature(id) => return self.undo(id),
            Thing::Joint(id) => self.remove_joint(id)?,
            Thing::Occurrence(_) => {
                self.put(thing, false);
                self.forget_unused();
            }
            Thing::Body(id) => {
                self.close_step();
                match self.goes_with(id) {
                    Some(step) => return self.undo(step),
                    None => self.remove_body(id)?,
                }
            }
            Thing::Plane(id) => {
                if component.origin_planes.contains(&id) {
                    return Err(Error::refused("a plane of the origin cannot be deleted"));
                }
                self.put(thing, false);
            }
            Thing::Axis(id) => {
                if component.origin_axes.contains(&id) {
                    return Err(Error::refused("an axis of the origin cannot be deleted"));
                }
                self.put(thing, false);
            }
            Thing::Point(id) => {
                if component.origin_point == id {
                    return Err(Error::refused("the origin cannot be deleted"));
                }
                self.put(thing, false);
            }
            Thing::Sketch(id) => {
                self.forget_dimensions(&[id])?;
                self.put(thing, false);
            }
            Thing::Canvas(_) => self.put(thing, false),
            Thing::Snapshot(id) => {
                self.pass_snapshot(id, false);
                self.put(thing, false);
            }
        }
        self.leave_history(thing);
        Ok(())
    }

    /// What programs have written on a thing or a face, in the order in which it was added.
    pub fn attributes(&self, on: impl Into<Bearer>) -> Vec<&Attribute> {
        let on = on.into();
        self.attributes.iter().filter(|(bearer, _)| *bearer == on).map(|(_, attribute)| attribute).collect()
    }

    /// The attribute of this group and name on a thing or a face, if there is one.
    pub fn attribute(&self, on: impl Into<Bearer>, group: &str, name: &str) -> Option<&Attribute> {
        self.attributes(on).into_iter().find(|a| a.group == group && a.name == name)
    }

    /// Writes an attribute, or a new value into the one that has this group and name. An empty value is not kept, and
    /// the answer is `false` then, as in Fusion.
    pub fn set_attribute(&mut self, on: impl Into<Bearer>, group: &str, name: &str, value: &str) -> Result<bool> {
        let on = on.into();
        match on {
            Bearer::Thing(thing) => {
                self.owner(thing)?;
            }
            Bearer::Face(id, version, _) if self.body(id)?.version != version => {
                return Err(Error::refused("the face is no longer valid: its body was changed"));
            }
            Bearer::Face(..) => {}
        }
        if value.is_empty() {
            return Ok(false);
        }
        let new = Attribute { group: group.to_string(), name: name.to_string(), value: value.to_string() };
        match self.attributes.iter_mut().find(|(bearer, a)| *bearer == on && a.group == group && a.name == name) {
            Some((_, old)) => *old = new,
            None => self.attributes.push((on, new)),
        }
        Ok(true)
    }

    /// False once a body whose faces had attributes got another shape or was used up by a step. Fusion's faces keep
    /// their attributes then, and the pieces of a face that was split all have them. Here they are not followed: a face
    /// on which nothing is written may be one of those.
    pub fn faces_followed(&self) -> bool {
        !self.lost_faces
    }

    /// The attributes on the faces of a body as it is now, each with the number of its face.
    pub(crate) fn written_on_faces(&self, body: BodyId) -> Vec<(u32, Attribute)> {
        let now = self.body(body).map(|body| body.version).ok();
        let of_face = |(on, attribute): &(Bearer, Attribute)| match on {
            Bearer::Face(id, version, face) if *id == body && Some(*version) == now => Some((*face, attribute.clone())),
            _ => None,
        };
        self.attributes.iter().filter_map(of_face).collect()
    }

    /// To be called before a body gets another shape or is used up.
    pub(crate) fn lose_faces(&mut self, body: BodyId) {
        self.lost_faces |= !self.written_on_faces(body).is_empty();
    }

    /// Writes this on the faces of a body as it is now.
    pub(crate) fn write_on_faces(&mut self, body: BodyId, written: Vec<(u32, Attribute)>) -> Result<()> {
        let version = self.body(body)?.version;
        self.attributes.extend(written.into_iter().map(|(face, note)| (Bearer::Face(body, version, face), note)));
        Ok(())
    }

    /// Writes on a new body and its faces what is written on another one. Both have the same faces with the same numbers.
    pub fn write_like(&mut self, body: BodyId, other: BodyId) -> Result<()> {
        let own: Vec<Attribute> = self.attributes(Thing::Body(other)).into_iter().cloned().collect();
        self.attributes.extend(own.into_iter().map(|note| (Thing::Body(body).into(), note)));
        self.write_on_faces(body, self.written_on_faces(other))
    }
}

/// The name itself, or the first of `name (1)`, `name (2)`, ... that is not taken.
pub(crate) fn numbered(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut out = name.to_string();
    let mut number = 0u32;
    while taken(&out) {
        number += 1;
        out = format!("{name} ({number})");
    }
    out
}
