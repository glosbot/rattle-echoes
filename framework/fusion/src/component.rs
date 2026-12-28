// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::collection::pick;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    AsBuiltJointList, AsBuiltJoints, Attributes, BASE, BRepBodies, Base, Collection, ConstructionAxis,
    ConstructionPlane, ConstructionPlanes, ConstructionPoint, Design, Error, Features, Give, Item, Matrix3D, Object,
    Result, Sketches, Take, Value,
};
use design::{OccurrenceId, OccurrenceNode, Thing};

class!(BaseComponent: Base, BASE_COMPONENT);

pub static BASE_COMPONENT: Class = table!(
    fusion,
    "BaseComponent",
    Some(&BASE),
    &[
        get("allOccurrences", |o| BaseComponent::of(o).all_occurrences().give()),
        get("bRepBodies", |o| BaseComponent::of(o).b_rep_bodies().give()),
        get("canvases", |o| BaseComponent::of(o).canvases().give()),
        get("constructionAxes", |o| BaseComponent::of(o).construction_axes().give()),
        get("constructionPlanes", |o| BaseComponent::of(o).construction_planes().give()),
        get_set(
            "name",
            |o| BaseComponent::of(o).name().give(),
            |o, a| BaseComponent::of(o).set_name(&a.at::<String>(0)?),
        ),
        get("occurrences", |o| BaseComponent::of(o).occurrences().give()),
        call("occurrencesByComponent", &["component"], |o, a| BaseComponent::of(o)
            .occurrences_by_component(&a.at(0)?)
            .give()),
        get("parentDesign", |o| BaseComponent::of(o).parent_design().give())
    ],
);

impl BaseComponent {
    /// Its bodies, in the order in which they were made.
    pub fn b_rep_bodies(&self) -> Result<BRepBodies> {
        self.same()
    }

    /// Its planes for help.
    pub fn construction_planes(&self) -> Result<ConstructionPlanes> {
        self.same()
    }

    /// The components that are placed in it.
    pub fn occurrences(&self) -> Result<Occurrences> {
        self.same()
    }

    /// Its name, as the browser shows it.
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.rename(name)
    }

    /// The design that it belongs to.
    pub fn parent_design(&self) -> Result<Design> {
        self.whole()
    }

    /// Every place of a component below this one, on all levels.
    pub fn all_occurrences(&self) -> Result<OccurrenceList> {
        let id = self.component_id()?;
        let paths = self.app()?.read(|session| session.paths(id))?;
        OccurrenceList::along(self, &paths)
    }
}

class!(Component: BaseComponent, COMPONENT);

pub static COMPONENT: Class = table!(
    fusion,
    "Component",
    Some(&BASE_COMPONENT),
    &[
        get("asBuiltJoints", |o| Component::of(o).as_built_joints().give()),
        get("attributes", |o| Component::of(o).attributes().give()),
        get("boundingBox", |o| Component::of(o).bounding_box().give()),
        call("createOpenProfile", &["curves", "chainCurves?"], |o, a| Component::of(o)
            .create_open_profile(&a.at::<Base>(0)?, a.or(1, true)?)
            .give()),
        get("features", |o| Component::of(o).features().give()),
        get_set(
            "isConstructionFolderLightBulbOn",
            |o| Component::of(o).is_construction_folder_light_bulb_on().give(),
            |o, a| Component::of(o).set_is_construction_folder_light_bulb_on(a.at(0)?),
        ),
        get_set(
            "isSketchFolderLightBulbOn",
            |o| Component::of(o).is_sketch_folder_light_bulb_on().give(),
            |o, a| Component::of(o).set_is_sketch_folder_light_bulb_on(a.at(0)?),
        ),
        get("joints", |o| Component::of(o).joints().give()),
        get_set("material", |o| Component::of(o).material().give(), |o, a| Component::of(o).set_material(&a.at(0)?)),
        get("meshBodies", |o| Component::of(o).mesh_bodies().give()),
        get_set("opacity", |o| Component::of(o).opacity().give(), |o, a| Component::of(o).set_opacity(a.at(0)?)),
        get("originConstructionPoint", |o| Component::of(o).origin_construction_point().give()),
        get("sketches", |o| Component::of(o).sketches().give()),
        get("xConstructionAxis", |o| Component::of(o).x_construction_axis().give()),
        get("xYConstructionPlane", |o| Component::of(o).x_y_construction_plane().give()),
        get("xZConstructionPlane", |o| Component::of(o).x_z_construction_plane().give()),
        get("yConstructionAxis", |o| Component::of(o).y_construction_axis().give()),
        get("yZConstructionPlane", |o| Component::of(o).y_z_construction_plane().give()),
        get("zConstructionAxis", |o| Component::of(o).z_construction_axis().give())
    ],
);

impl Component {
    /// The steps that can be done in it.
    pub fn features(&self) -> Result<Features> {
        self.same()
    }

    /// Its sketches.
    pub fn sketches(&self) -> Result<Sketches> {
        self.same()
    }

    /// The plane through its origin in which x and y lie.
    pub fn x_y_construction_plane(&self) -> Result<ConstructionPlane> {
        self.origin_plane(0)
    }

    /// The plane through its origin in which x and z lie.
    pub fn x_z_construction_plane(&self) -> Result<ConstructionPlane> {
        self.origin_plane(1)
    }

    /// The plane through its origin in which y and z lie.
    pub fn y_z_construction_plane(&self) -> Result<ConstructionPlane> {
        self.origin_plane(2)
    }

    fn origin_plane(&self, index: usize) -> Result<ConstructionPlane> {
        let id = self.component_id()?;
        let plane = self.app()?.read(|session| Ok(session.component(id)?.origin_planes[index]))?;
        self.other(Item::Plane(plane))
    }

    /// The joints that keep two parts where they are.
    pub fn as_built_joints(&self) -> Result<AsBuiltJoints> {
        self.same()
    }

    /// The texts that a program has written on it.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// The point where its axes meet.
    pub fn origin_construction_point(&self) -> Result<ConstructionPoint> {
        let id = self.component_id()?;
        let point = self.app()?.read(|session| Ok(session.component(id)?.origin_point))?;
        self.other(Item::ConstructionPoint(point))
    }

    /// The axis z through its origin.
    pub fn z_construction_axis(&self) -> Result<ConstructionAxis> {
        self.origin_axis(2)
    }

    pub(crate) fn origin_axis(&self, index: usize) -> Result<ConstructionAxis> {
        let id = self.component_id()?;
        let axis = self.app()?.read(|session| Ok(session.component(id)?.origin_axes[index]))?;
        self.other(Item::Axis(axis))
    }

    /// Whether the folder with its planes, axes and points is shown.
    pub fn is_construction_folder_light_bulb_on(&self) -> Result<bool> {
        let id = self.component_id()?;
        self.app()?.read(|session| Ok(session.component(id)?.folders.construction))
    }

    /// Sets whether the folder with its planes, axes and points is shown.
    pub fn set_is_construction_folder_light_bulb_on(&self, is_construction_folder_light_bulb_on: bool) -> Result<()> {
        let id = self.component_id()?;
        self.app()?.change(|session| {
            session.component_mut(id)?.folders.construction = is_construction_folder_light_bulb_on;
            Ok(())
        })
    }

    /// Whether the folder with its sketches is shown.
    pub fn is_sketch_folder_light_bulb_on(&self) -> Result<bool> {
        let id = self.component_id()?;
        self.app()?.read(|session| Ok(session.component(id)?.folders.sketches))
    }

    /// Sets whether the folder with its sketches is shown.
    pub fn set_is_sketch_folder_light_bulb_on(&self, is_sketch_folder_light_bulb_on: bool) -> Result<()> {
        let id = self.component_id()?;
        self.app()?.change(|session| {
            session.component_mut(id)?.folders.sketches = is_sketch_folder_light_bulb_on;
            Ok(())
        })
    }
}

class!(Components: Base, COMPONENTS);

pub static COMPONENTS: Class = table!(
    fusion,
    "Components",
    Some(&BASE),
    &[
        get("count", |o| Components::of(o).count().give()),
        call("item", &["index"], |o, a| Components::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for Components {
    type Part = Component;

    fn count(&self) -> Result<usize> {
        self.app()?.read(|session| Ok(session.all_components().len()))
    }

    fn item(&self, index: usize) -> Result<Component> {
        let id = self.app()?.read(|session| pick(&session.all_components(), index))?;
        self.other(Item::Component(id))
    }
}

class!(
    /// The parts that stand directly in a component.
    Occurrences: Base, OCCURRENCES
);

pub static OCCURRENCES: Class = table!(
    fusion,
    "Occurrences",
    Some(&BASE),
    &[
        call("addExistingComponent", &["component", "transform"], |o, a| {
            Occurrences::of(o).add_existing_component(&a.at(0)?, &a.at(1)?).give()
        }),
        call("addNewComponent", &["transform"], |o, a| Occurrences::of(o).add_new_component(&a.at(0)?).give()),
        get("count", |o| Occurrences::of(o).count().give()),
        call("item", &["index"], |o, a| Occurrences::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for Occurrences {
    type Part = Occurrence;

    fn count(&self) -> Result<usize> {
        let id = self.component_id()?;
        self.app()?.read(|session| Ok(session.component(id)?.occurrences.len()))
    }

    fn item(&self, index: usize) -> Result<Occurrence> {
        let id = self.component_id()?;
        let occurrence = self.app()?.read(|session| pick(&session.component(id)?.occurrences, index))?;
        self.other(Item::Occurrence(occurrence))
    }
}

impl Occurrences {
    /// A component of this design once more, placed by the matrix.
    pub fn add_existing_component(&self, component: &Component, transform: &Matrix3D) -> Result<Occurrence> {
        let (parent, id) = (self.component_id()?, component.component_id()?);
        let place = transform.matrix_mm()?;
        let occurrence = self.app()?.change(|session| session.add_occurrence(parent, id, place))?;
        self.other(Item::Occurrence(occurrence))
    }

    /// An empty component, placed by the matrix.
    pub fn add_new_component(&self, transform: &Matrix3D) -> Result<Occurrence> {
        let (parent, place) = (self.component_id()?, transform.matrix_mm()?);
        let occurrence = self.app()?.change(|session| session.add_new_component(parent, place))?;
        self.other(Item::Occurrence(occurrence))
    }
}

class!(
    /// One place where a component stands. What is reached through it is seen from the root.
    Occurrence: Base, OCCURRENCE
);

pub static OCCURRENCE: Class = table!(
    fusion,
    "Occurrence",
    Some(&BASE),
    &[
        get_set(
            "appearance",
            |o| Occurrence::of(o).appearance().give(),
            |o, a| Occurrence::of(o).set_appearance(a.option(0)?.as_ref()),
        ),
        get("asBuiltJoints", |o| Occurrence::of(o).as_built_joints().give()),
        get("attributes", |o| Occurrence::of(o).attributes().give()),
        get("boundingBox", |o| Occurrence::of(o).bounding_box().give()),
        get("bRepBodies", |o| Occurrence::of(o).b_rep_bodies().give()),
        get("childOccurrences", |o| Occurrence::of(o).child_occurrences().give()),
        get("component", |o| Occurrence::of(o).component().give()),
        call("createForAssemblyContext", &["occurrence"], |o, a| {
            Occurrence::of(o).create_for_assembly_context(&a.at(0)?).give()
        }),
        call("deleteMe", &[], |o, _| Occurrence::of(o).delete_me().give()),
        get("entityToken", |o| Occurrence::of(o).entity_token().give()),
        get("fullPathName", |o| Occurrence::of(o).full_path_name().give()),
        get_set(
            "isLightBulbOn",
            |o| Occurrence::of(o).is_light_bulb_on().give(),
            |o, a| Occurrence::of(o).set_is_light_bulb_on(a.at(0)?),
        ),
        get("name", |o| Occurrence::of(o).name().give()),
        get_set(
            "transform",
            |o| Occurrence::of(o).transform().give(),
            |o, a| Occurrence::of(o).set_transform(&a.at(0)?),
        ),
        get_set(
            "transform2",
            |o| Occurrence::of(o).transform2().give(),
            |o, a| Occurrence::of(o).set_transform2(&a.at(0)?),
        )
    ],
);

impl Occurrence {
    /// The one at the end of a path.
    pub(crate) fn at_end(design: &Base, path: &[OccurrenceId]) -> Result<Occurrence> {
        let (last, around) = path.split_last().ok_or_else(|| Error::broken("an occurrence without a path"))?;
        let native = Base::new::<Occurrence>(design.app()?, Item::Occurrence(*last));
        Ok(Occurrence::of(&native.seen_through(around)))
    }

    /// The occurrences on the way to it and itself.
    pub(crate) fn path(&self) -> Result<Vec<OccurrenceId>> {
        match self.0.item() {
            Item::Occurrence(id) => Ok([self.through(), &[*id]].concat()),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn node(&self) -> Result<OccurrenceNode> {
        let Item::Occurrence(id) = *self.0.item() else {
            return Err(self.strange());
        };
        self.app()?.read(|session| session.occurrence(id).cloned())
    }

    /// The bodies of its component, each where this occurrence puts it.
    pub fn b_rep_bodies(&self) -> Result<BRepBodies> {
        let bodies = Base::new::<BRepBodies>(self.app()?, Item::Component(self.node()?.component));
        Ok(BRepBodies::of(&bodies.seen_through(&self.path()?)))
    }

    /// The texts that a program has written on it.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// The component itself, not seen through anything.
    pub fn component(&self) -> Result<Component> {
        let component = self.node()?.component;
        Ok(Component::of(&Base::new::<Component>(self.app()?, Item::Component(component))))
    }

    /// `Lid:1`
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// Whether its light bulb in the browser is on. It can still be hidden by what it is in.
    pub fn is_light_bulb_on(&self) -> Result<bool> {
        Ok(self.node()?.visible)
    }

    /// Sets whether its light bulb in the browser is on.
    pub fn set_is_light_bulb_on(&self, is_light_bulb_on: bool) -> Result<()> {
        let Item::Occurrence(id) = *self.0.item() else {
            return Err(self.strange());
        };
        self.app()?.change(|session| {
            session.occurrence_mut(id)?.visible = is_light_bulb_on;
            Ok(())
        })
    }

    /// Its component goes as well, if it stands nowhere else.
    pub fn delete_me(&self) -> Result<bool> {
        self.delete()
    }

    /// The components that are placed in its component.
    pub fn child_occurrences(&self) -> Result<OccurrenceList> {
        let (path, component) = (self.path()?, self.node()?.component);
        let inside = self.app()?.read(|session| Ok(session.component(component)?.occurrences.clone()))?;
        let paths: Vec<_> = inside.into_iter().map(|id| [&path[..], &[id]].concat()).collect();
        OccurrenceList::along(self, &paths)
    }

    /// The joints that keep two parts where they are.
    pub fn as_built_joints(&self) -> Result<AsBuiltJointList> {
        let Item::Occurrence(id) = *self.0.item() else {
            return Err(self.strange());
        };
        let joints = self.app()?.read(|session| {
            let mut joints = session.joints_on(id)?;
            joints.retain(|joint| session.joint(*joint).is_ok_and(|node| node.as_built));
            Ok(joints)
        })?;
        let joints = joints.into_iter().map(|joint| Ok(Value::Object(self.object_of(Thing::Joint(joint))?)));
        Ok(AsBuiltJointList::of(&Base::new::<AsBuiltJointList>(
            self.app()?,
            Item::list(joints.collect::<Result<_>>()?),
        )))
    }

    /// The same occurrence, seen through one that stands higher up. None when it does not stand in that one.
    pub fn create_for_assembly_context(&self, occurrence: &Occurrence) -> Result<Option<Occurrence>> {
        let path = self.path()?;
        let parent = self.app()?.read(|session| Ok(session.occurrence(path[0])?.parent))?;
        if parent != occurrence.node()?.component {
            return Ok(None);
        }
        Occurrence::at_end(self, &[occurrence.path()?, path].concat()).map(Some)
    }

    /// Where it stands in the component from which it was reached, mostly the root.
    pub fn transform2(&self) -> Result<Matrix3D> {
        let path = self.path()?;
        Ok(Matrix3D::from_mm(self.app()?.read(|session| session.path_matrix(&path))?))
    }

    /// Where it stands in the component around it. No longer in Fusion's definition files.
    pub fn transform(&self) -> Result<Matrix3D> {
        Ok(Matrix3D::from_mm(self.node()?.place))
    }

    /// Sets where it stands and how it is turned.
    pub fn set_transform(&self, transform: &Matrix3D) -> Result<()> {
        let (path, matrix) = (self.path()?, transform.matrix_mm()?);
        self.app()?.change(|session| session.set_path_matrix(&path[path.len() - 1..], matrix))
    }

    /// Only for an occurrence that was reached from the root: through `childOccurrences`, not through the component.
    pub fn set_transform2(&self, transform2: &Matrix3D) -> Result<()> {
        let (path, matrix) = (self.path()?, transform2.matrix_mm()?);
        self.app()?.change(|session| {
            if session.occurrence(path[0])?.parent != session.root() {
                let text = "transform overrides can only be set on Occurrence proxy from root component";
                return Err(Error::refused(text));
            }
            session.set_path_matrix(&path, matrix)
        })
    }
}

class!(OccurrenceList: Base, OCCURRENCE_LIST);

pub static OCCURRENCE_LIST: Class = table!(
    fusion,
    "OccurrenceList",
    Some(&BASE),
    &[
        get("count", |o| OccurrenceList::of(o).count().give()),
        call("item", &["index"], |o, a| OccurrenceList::of(o).at(a.at(0)?).give()),
    ],
);

impl OccurrenceList {
    /// The occurrences at the ends of these paths.
    pub(crate) fn along(design: &Base, paths: &[Vec<OccurrenceId>]) -> Result<OccurrenceList> {
        let occurrences = paths.iter().map(|path| Occurrence::at_end(design, path)?.give());
        let occurrences = Item::list(occurrences.collect::<Result<_>>()?);
        Ok(OccurrenceList::of(&Base::new::<OccurrenceList>(design.app()?, occurrences)))
    }
}

impl Collection for OccurrenceList {
    type Part = Occurrence;

    fn count(&self) -> Result<usize> {
        Ok(self.list()?.borrow().len())
    }

    fn item(&self, index: usize) -> Result<Occurrence> {
        Occurrence::take(&pick(&self.list()?.borrow(), index)?)
    }
}
