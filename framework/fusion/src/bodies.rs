// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::app::Gone;
use crate::base::{class, numbers};
use crate::collection::{inside, pick};
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{
    BASE, BRepEdges, BRepFaces, Base, BaseFeature, BoundingBox3D, CalculationAccuracy, Collection, Component, Error,
    Give, Item, Object, Occurrence, Point3D, Result, Take, Value,
};
use ::body::measure::{Place, Thing as Measured, bounds, exact_place};
use design::{BodyId, ComponentId, OccurrenceId};
use geom::Frame;
use std::rc::Rc;

class!(
    /// The bodies of a component, or those that a feature made or changed.
    BRepBodies: Base, BREP_BODIES
);

pub static BREP_BODIES: Class = table!(
    fusion,
    "BRepBodies",
    Some(&BASE),
    &[
        call("add", &["body", "targetBaseFeature?"], |o, a| {
            BRepBodies::of(o).add(&a.at(0)?, a.option::<BaseFeature>(1)?.as_ref()).give()
        }),
        get("count", |o| BRepBodies::of(o).count().give()),
        call("item", &["index"], |o, a| BRepBodies::of(o).at(a.at(0)?).give()),
    ],
);

impl BRepBodies {
    fn look<T>(&self, look: impl FnOnce(&[BodyId]) -> Result<T>) -> Result<T> {
        self.app()?.read(|session| match self.0.item() {
            Item::Component(id) => look(&session.component(*id)?.bodies),
            Item::Feature(id) => look(&session.feature_bodies(*id)?),
            _ => Err(self.strange()),
        })
    }

    /// Puts a copy of a body into the component, with all that it wears. A parametric design needs a base feature for it,
    /// which has the copy among its bodies then. A body in several pieces gives one for each, and the answer is the
    /// first of them; what the faces of such a body wear is lost.
    pub fn add(&self, body: &BRepBody, target_base_feature: Option<&BaseFeature>) -> Result<BRepBody> {
        let (component, source) = (self.component_id()?, body.body_id()?);
        let base = target_base_feature.map(|base| base.feature_id()).transpose()?;
        let made = self.app()?.change(|session| {
            match base {
                Some(base) if session.feature(base)?.component != component => {
                    return Err(Error::refused("the base feature belongs to another component"));
                }
                None if session.is_parametric() => {
                    return Err(Error::refused("a parametric design needs a base feature to add a temporary body"));
                }
                _ => {}
            }
            let shape = session.shape_at(source, &body.outwards(session)?)?;
            let pieces = session.kernel.pieces(&shape)?;
            let whole = pieces.len() < 2;
            let shapes = if whole { vec![shape] } else { pieces.into_iter().map(Rc::new).collect() };
            base.map(|base| session.reopen_step(base)).transpose()?;
            let mut made = Vec::new();
            for shape in shapes {
                let copy = session.add_body(component, shape)?;
                session.dress_like(copy, source, whole)?;
                made.push(copy);
            }
            session.close_step();
            if let Some(base) = base {
                session.feature_mut(base)?.bodies.extend(&made);
            }
            Ok(made)
        })?;
        let first: BRepBody = self.other(Item::Body(pick(&made, 0)?))?;
        match base {
            Some(base) => Ok(BRepBody::of(&first.taken_in_by(base)?)),
            None => Ok(first),
        }
    }
}

impl Collection for BRepBodies {
    type Part = BRepBody;

    fn count(&self) -> Result<usize> {
        self.look(|bodies| Ok(bodies.len()))
    }

    fn item(&self, index: usize) -> Result<BRepBody> {
        let body = self.look(|bodies| pick(bodies, index))?;
        self.other(Item::Body(body))
    }
}

class!(
    /// A solid or a surface body.
    BRepBody: Base, BREP_BODY
);

pub static BREP_BODY: Class = table!(
    fusion,
    "BRepBody",
    Some(&BASE),
    &[
        get_set(
            "appearance",
            |o| BRepBody::of(o).appearance().give(),
            |o, a| BRepBody::of(o).set_appearance(a.option(0)?.as_ref()),
        ),
        get("area", |o| BRepBody::of(o).area().give()),
        get("attributes", |o| BRepBody::of(o).attributes().give()),
        get("boundingBox", |o| BRepBody::of(o).bounding_box().give()),
        call("copyToComponent", &["target"], |o, a| BRepBody::of(o).copy_to_component(&a.at::<Base>(0)?).give()),
        call("createForAssemblyContext", &["occurrence"], |o, a| BRepBody::of(o)
            .create_for_assembly_context(&a.at(0)?)
            .give()),
        call("deleteMe", &[], |o, _| BRepBody::of(o).delete_me().give()),
        get("edges", |o| BRepBody::of(o).edges().give()),
        get("entityToken", |o| BRepBody::of(o).entity_token().give()),
        get("faces", |o| BRepBody::of(o).faces().give()),
        call("getPhysicalProperties", &["accuracy?"], |o, a| BRepBody::of(o)
            .get_physical_properties(a.or(0, CalculationAccuracy::LowCalculationAccuracy)?)
            .give()),
        get_set(
            "isLightBulbOn",
            |o| BRepBody::of(o).is_light_bulb_on().give(),
            |o, a| BRepBody::of(o).set_is_light_bulb_on(a.at(0)?),
        ),
        get("isSolid", |o| BRepBody::of(o).is_solid().give()),
        get_set("isVisible", |o| BRepBody::of(o).is_visible().give(), |o, a| BRepBody::of(o).set_is_visible(a.at(0)?)),
        get("lumps", |o| BRepBody::of(o).lumps().give()),
        get_set("material", |o| BRepBody::of(o).material().give(), |o, a| BRepBody::of(o).set_material(&a.at(0)?)),
        get("meshManager", |o| BRepBody::of(o).mesh_manager().give()),
        call("moveToComponent", &["target"], |o, a| BRepBody::of(o).move_to_component(&a.at::<Base>(0)?).give()),
        get_set("name", |o| BRepBody::of(o).name().give(), |o, a| BRepBody::of(o).set_name(&a.at::<String>(0)?)),
        get("nativeObject", |o| BRepBody::of(o).native_object().give()),
        get_set("opacity", |o| BRepBody::of(o).opacity().give(), |o, a| BRepBody::of(o).set_opacity(a.at(0)?)),
        get("parentComponent", |o| BRepBody::of(o).parent_component().give()),
        get("physicalProperties", |o| BRepBody::of(o).physical_properties().give()),
        call("pointContainment", &["point"], |o, a| BRepBody::of(o).point_containment(&a.at(0)?).give()),
        get("revisionId", |o| BRepBody::of(o).revision_id().give()),
        get("vertices", |o| BRepBody::of(o).vertices().give()),
        get("volume", |o| BRepBody::of(o).volume().give())
    ],
);

impl BRepBody {
    /// Its faces.
    pub fn faces(&self) -> Result<BRepFaces> {
        self.other(Item::Body(self.body_id()?))
    }

    /// A body that a combine used up, or that went to another component, still says how it was called.
    pub fn name(&self) -> Result<String> {
        match self.app()?.gone(self.body_id()?)? {
            Some(last) => Ok(last.name),
            None => self.thing_name(),
        }
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.rename(name)
    }

    /// With the accuracy that Fusion takes by itself, the low one.
    pub fn physical_properties(&self) -> Result<PhysicalProperties> {
        self.get_physical_properties(CalculationAccuracy::LowCalculationAccuracy)
    }

    /// In cubic centimetres.
    pub fn volume(&self) -> Result<f64> {
        self.physical_properties()?.volume()
    }

    /// Its edges.
    pub fn edges(&self) -> Result<BRepEdges> {
        self.same()
    }

    /// Its pieces that do not touch each other. A usual body has one.
    pub fn lumps(&self) -> Result<BRepLumps> {
        self.same()
    }

    /// Whether its light bulb in the browser is on. It can still be hidden by what it is in.
    pub fn is_light_bulb_on(&self) -> Result<bool> {
        let id = self.body_id()?;
        self.app()?.read(|session| Ok(session.body(id)?.visible))
    }

    /// Sets whether its light bulb in the browser is on.
    pub fn set_is_light_bulb_on(&self, is_light_bulb_on: bool) -> Result<()> {
        let id = self.body_id()?;
        self.app()?.change(|session| {
            session.body_mut(id)?.visible = is_light_bulb_on;
            Ok(())
        })
    }

    /// Into a component, or into an occurrence. The copy stays in its place in space and keeps the name.
    pub fn copy_to_component(&self, target: &impl Object) -> Result<BRepBody> {
        let (component, path) = component_and_path(target)?;
        let id = self.body_id()?;
        let copy = self.app()?.change(|session| session.copy_body(id, self.through(), component, &path))?;
        Ok(BRepBody::of(&Base::new::<BRepBody>(self.app()?, Item::Body(copy)).seen_through(&path)))
    }

    /// Into a component, or into an occurrence. The body stays in its place in space and keeps its name, its looks and
    /// its attributes, and so do its faces. Only the answer is the body from then on: the old reference is stale.
    pub fn move_to_component(&self, target: &impl Object) -> Result<BRepBody> {
        let (component, path) = component_and_path(target)?;
        let id = self.body_id()?;
        let (moved, name) = self.app()?.change(|session| {
            if session.component_of(id)? == component {
                return Err(Error::refused("the body is in this component already"));
            }
            let matrix = session.between_seen(session.component_of(id)?, self.through(), component, &path)?;
            let old = session.body(id)?;
            let (name, visible, mut new) = (old.name.clone(), old.visible, id);
            session.step(component, "CopyPasteBodies", |session, step| {
                let shape = session.shape_at(id, &matrix)?;
                new = session.add_named_body(component, &name, shape)?;
                session.dress_like(new, id, true)?;
                session.write_like(new, id)?;
                session.body_mut(new)?.visible = visible;
                session.feature_mut(step)?.bodies.push(new);
                session.remove_body(id)
            })?;
            Ok((new, name))
        })?;
        self.app()?.keep_gone(id, Gone { name, shape: None });
        Ok(BRepBody::of(&Base::new::<BRepBody>(self.app()?, Item::Body(moved)).seen_through(&path)))
    }

    /// Takes it out of the design.
    pub fn delete_me(&self) -> Result<bool> {
        self.delete()
    }

    /// A name for the body that `Design.findEntityByToken` understands. A temporary body has none.
    pub fn entity_token(&self) -> Result<String> {
        let id = self.body_id()?;
        self.app()?.read(|session| session.component_of(id))?;
        self.token()
    }

    /// Another text after every change of the shape.
    pub fn revision_id(&self) -> Result<String> {
        let (id, token) = (self.body_id()?, self.token()?);
        self.app()?.read(|session| Ok(format!("{token}.{}", session.body(id)?.version)))
    }

    /// Where it is seen.
    fn measured(&self) -> Result<body::Measure> {
        let id = self.body_id()?;
        self.app()?.change(|session| {
            let matrix = self.outwards(session)?;
            session.measure_at(id, &matrix)
        })
    }

    /// A body that a combine used up still says where it was.
    pub fn bounding_box(&self) -> Result<BoundingBox3D> {
        let id = self.body_id()?;
        let (low, high) = if self.through().is_empty() {
            let last = self.app()?.gone(id)?.and_then(|last| last.shape);
            let shape = last.map_or_else(|| self.app()?.read(|session| Ok(session.body(id)?.shape.clone())), Ok)?;
            // The volume would take far longer, and many models only ask for boxes.
            let bounds = bounds(&shape.mesh, &Frame::WORLD)?;
            (bounds.min, bounds.max)
        } else {
            let measure = self.measured()?;
            (measure.low, measure.high)
        };
        BoundingBox3D::between(&Point3D::from_mm(low), &Point3D::from_mm(high))
    }

    /// None for a temporary body.
    pub fn parent_component(&self) -> Result<Option<Component>> {
        let id = self.body_id()?;
        let parent = self.app()?.read(|session| {
            let body = session.body(id)?;
            Ok((!body.temporary).then_some(body.component))
        })?;
        let Some(parent) = parent else { return Ok(None) };
        Ok(Some(Component::of(&Base::new::<Component>(self.app()?, Item::Component(parent)))))
    }

    /// The body in its own component, when this one is seen through an occurrence. Otherwise None.
    pub fn native_object(&self) -> Result<Option<BRepBody>> {
        Ok((!self.through().is_empty()).then(|| BRepBody::of(&self.seen_through(&[]))))
    }

    /// It and everything above it is switched on.
    pub fn is_visible(&self) -> Result<bool> {
        let id = self.body_id()?;
        self.app()?.read(|session| {
            let body = session.body(id)?;
            Ok(body.visible
                && session.component(body.component)?.folders.bodies
                && session.path_visible(self.through())?)
        })
    }

    /// Sets whether it is shown.
    pub fn set_is_visible(&self, is_visible: bool) -> Result<()> {
        self.set_is_light_bulb_on(is_visible)
    }

    /// False for a surface body.
    pub fn is_solid(&self) -> Result<bool> {
        let id = self.body_id()?;
        self.app()?.read(|session| Ok(session.body(id)?.shape.solid))
    }

    /// Whether a point is inside, on the skin or outside.
    pub fn point_containment(&self, point: &Point3D) -> Result<PointContainment> {
        let (id, point) = (self.body_id()?, point.mm()?);
        let inwards = self.app()?.read(|session| design::inverse(&self.outwards(session)?))?;
        let (tree, point) = (self.app()?.tree(id)?, inwards.point(point));
        let place = match tree.place_apart(point) {
            None if self.is_solid()? => {
                let topology = self.shape()?.2;
                let (place, is_assumed) = self.app()?.read(|session| {
                    let (shapes, mesh) = (&session.shapes, &session.body(id)?.shape.mesh);
                    let body = Measured::Body { shapes, mesh, topology: &topology, tree: &tree };
                    let place = |tolerance| exact_place(&body, point, tolerance);
                    let widest = place(ON_AT_MOST)?;
                    if widest != Some(Place::On) || place(ON_AT_LEAST)? == widest {
                        return Ok((widest, false));
                    }
                    Ok((place(ON)?, true))
                })?;
                if is_assumed {
                    self.app()?.change(|session| {
                        crate::loft::assume(session, "how close to a surface a point is on it: 1e-6 cm");
                        Ok(())
                    })?;
                }
                place
            }
            place => place,
        };
        Ok(match place {
            Some(Place::Inside) => PointContainment::PointInsidePointContainment,
            Some(Place::On) => PointContainment::PointOnPointContainment,
            Some(Place::Outside) => PointContainment::PointOutsidePointContainment,
            None => PointContainment::UnknownPointContainment,
        })
    }
}

/// How close to the exact surface a point is "on" it, in mm. Assumed: Fusion's own files name such a tolerance,
/// `Application.pointTolerance`, but do not say how large it is.
const ON: f64 = 1e-5;

/// Whatever the tolerance is, a point this close to the surface, in mm, is taken to be on it, and one farther off than
/// `ON_AT_MOST` is not. The answer for a point between the two rests on `ON`, and the report of the build says so. Of
/// Fusion it is only known that a point 0.002 mm off is not on the surface.
const ON_AT_LEAST: f64 = 1e-6;
const ON_AT_MOST: f64 = 1e-4;

/// The component that is meant, and the way to it: none for a component itself.
fn component_and_path(target: &impl Object) -> Result<(ComponentId, Vec<OccurrenceId>)> {
    Ok(match Occurrence::cast(target) {
        Some(occurrence) => (occurrence.node()?.component, occurrence.path()?),
        None => (target.base().component_id()?, Vec::new()),
    })
}

numbers!(
    PointContainment, POINT_CONTAINMENT, fusion {
        PointInsidePointContainment = 0,
        PointOnPointContainment = 1,
        PointOutsidePointContainment = 2,
        UnknownPointContainment = 3,
    }
);

class!(PhysicalProperties: Base, PHYSICAL_PROPERTIES);

pub static PHYSICAL_PROPERTIES: Class = table!(
    fusion,
    "PhysicalProperties",
    Some(&BASE),
    &[
        get("accuracy", |o| PhysicalProperties::of(o).accuracy().give()),
        get("area", |o| PhysicalProperties::of(o).area().give()),
        get("centerOfMass", |o| PhysicalProperties::of(o).center_of_mass().give()),
        get("volume", |o| PhysicalProperties::of(o).volume().give())
    ],
);

impl PhysicalProperties {
    /// Its area in cm².
    pub fn area(&self) -> Result<f64> {
        Ok(self.measure()?.area / (CM * CM))
    }

    /// Where it would balance.
    pub fn center_of_mass(&self) -> Result<Point3D> {
        Ok(Point3D::from_mm(self.measure()?.centre))
    }

    /// Its volume in cm³.
    pub fn volume(&self) -> Result<f64> {
        Ok(self.measure()?.volume / (CM * CM * CM))
    }

    fn measure(&self) -> Result<body::Measure> {
        self.field::<BRepBody>("_body")?.measured()
    }
}

class!(
    /// The pieces of a body that do not touch.
    BRepLumps: Base, BREP_LUMPS
);

pub static BREP_LUMPS: Class = table!(
    fusion,
    "BRepLumps",
    Some(&BASE),
    &[
        get("count", |o| BRepLumps::of(o).count().give()),
        call("item", &["index"], |o, a| BRepLumps::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for BRepLumps {
    type Part = BRepLump;

    fn count(&self) -> Result<usize> {
        let id = self.body_id()?;
        self.app()?.read(|session| Ok(session.kernel.pieces(&session.body(id)?.shape)?.len()))
    }

    fn item(&self, index: usize) -> Result<BRepLump> {
        let id = self.body_id()?;
        let count = self.count()?;
        let (version, number) = self.app()?.read(|session| Ok((session.body(id)?.version, inside(index, count)?)))?;
        self.other(Item::Lump(id, version, number))
    }
}

class!(BRepLump: Base, BREP_LUMP);

pub static BREP_LUMP: Class = table!(
    fusion,
    "BRepLump",
    Some(&BASE),
    &[
        get("area", |o| BRepLump::of(o).area().give()),
        get("boundingBox", |o| BRepLump::of(o).bounding_box().give()),
        get("shells", |o| BRepLump::of(o).shells().give())
    ]
);
