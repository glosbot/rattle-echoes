// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::palette::Named;
use crate::property::Setting;
use crate::table::table;
use crate::table::{Class, call_class, get};
use crate::{App, Give, Take, Value};
use ::sketch::solver::Entity;
use design::{
    AreaId, AxisId, Bearer, BodyId, CanvasId, ComponentId, FeatureId, GroupId, JointId, OccurrenceId, ParameterId,
    PlaneId, PointId, SketchId, SnapshotId, Thing, ViewId,
};
use num::{Error, Matrix, Result, Vec3};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

/// Any object of Fusion: which class it has and what it stands for. Copies are cheap and stand for the same thing.
/// Every class of Fusion is a type of its own around this one, see `class!`.
#[derive(Clone)]
pub struct Base {
    class: &'static Class,
    item: Item,
    app: Option<App>,
    /// The occurrences through which it is seen, from the root downwards. None for the thing itself.
    through: Option<Rc<[OccurrenceId]>>,
    /// Only for the answer of `BRepBodies.add`: the base feature that took the body in, and how often that one had been
    /// finished before.
    taken_in: Option<(FeatureId, u32)>,
}

/// What an object stands for. A collection stands for its owner: `SketchLines` for a sketch, `BRepFaces` for a body.
#[derive(Clone, Debug)]
pub enum Item {
    /// The open design. `Application`, `Design`, `Timeline` and their like stand for it.
    Design,
    /// A component at a place.
    Occurrence(OccurrenceId),
    /// A component.
    Component(ComponentId),
    /// A joint of either kind.
    Joint(JointId),
    /// A plane for help.
    Plane(PlaneId),
    /// An axis for help.
    Axis(AxisId),
    /// A point for help.
    ConstructionPoint(PointId),
    /// A picture that lies in the design.
    Canvas(CanvasId),
    /// The kept places of the components.
    Snapshot(SnapshotId),
    /// A view of the design with a name.
    View(ViewId),
    /// A sketch.
    Sketch(SketchId),
    /// A curve of a sketch, by its number.
    SketchCurve(SketchId, u32),
    /// A point of a sketch, by its number. Curves that end in one place share it.
    SketchPoint(SketchId, u32),
    /// A text of a sketch, by its number.
    SketchText(SketchId, u32),
    /// A constraint or a dimension of a sketch, by its number.
    Constraint(SketchId, u32),
    /// As with a constraint.
    Dimension(SketchId, u32),
    /// A closed area of a sketch.
    Area(AreaId),
    /// One border of an area.
    Border(AreaId, u32),
    /// An open profile: the sketch, its version, and the curves in the order they were given.
    Run(SketchId, u32, Rc<[u32]>),
    /// A step that changed bodies.
    Feature(FeatureId),
    /// A place in the history, by what was made there.
    Step(Thing),
    /// A group of steps.
    Group(GroupId),
    /// A number with a name.
    Parameter(ParameterId),
    /// What it is written on, its group and its name.
    Attribute(Bearer, Rc<str>, Rc<str>),
    /// A body.
    Body(BodyId),
    /// A face of a body as the body was in that version.
    Face(BodyId, u32, u32),
    /// As with a face: the body, its version, the number.
    Edge(BodyId, u32, u32),
    /// As with a face: the body, its version, the number.
    Corner(BodyId, u32, u32),
    /// The body, its version, the face, and which border of the face.
    Loop(BodyId, u32, u32, u32),
    /// The body, its version, and the numbers of the face, of the border and of the edge in the border.
    CoEdge(BodyId, u32, [u32; 3]),
    /// A piece of a body that touches no other piece: the body, its version, the number.
    Lump(BodyId, u32, u32),
    /// A point or a direction, in centimetres. It can be changed, and all copies change with it, as in Python.
    Point(Rc<Cell<Vec3>>),
    /// In centimetres too. It is changed as points are.
    Matrix(Rc<Cell<Matrix>>),
    /// In millimetres, as below.
    Surface(Rc<geom::Surface>),
    /// In millimetres.
    Curve(Rc<geom::Segment>),
    /// One of Fusion's libraries of looks and materials, by its number.
    Library(usize),
    /// A look, of a library or of the design.
    Look(Named),
    /// A material, of a library or of the design.
    Material(Named),
    /// One property of a look or of a material.
    Setting(Named, Setting),
    /// Objects that only hold properties, like the inputs of features.
    Fields(Rc<RefCell<Vec<(&'static str, Value)>>>),
    /// A list that all copies share.
    List(Rc<RefCell<Vec<Value>>>),
}

/// What all classes have in common. `class!` writes it.
pub trait Object: Sized {
    /// Its table.
    fn class() -> &'static Class;
    /// Takes the object for one of this class without looking. `cast` looks.
    fn wrap(base: Base) -> Self;
    /// The object without its type.
    fn base(&self) -> &Base;

    /// Like `wrap`, with a copy.
    fn of(base: &Base) -> Self {
        Self::wrap(base.clone())
    }

    /// The object as one of this class, or none if it is another.
    fn cast(object: &impl Object) -> Option<Self> {
        object.base().is_a(Self::class()).then(|| Self::of(object.base()))
    }

    /// The object as a value for a function that is called by name.
    fn as_value(&self) -> Value {
        Value::Object(self.base().clone())
    }
}

/// `class!(SketchLine: SketchCurve, SKETCH_LINE)` makes the type `SketchLine`. It has all functions of `SketchCurve`,
/// and `&SketchLine` can be passed where `&SketchCurve` or `&Base` is asked for. `SKETCH_LINE` is its table.
macro_rules! class {
    ($(#[$meaning:meta])* $name:ident: $parent:ident, $table:ident) => {
        #[doc = concat!("The class `", stringify!($name), "`, a kind of [`", stringify!($parent), "`].")]
        #[doc = ""]
        $(#[$meaning])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name($parent);

        impl std::ops::Deref for $name {
            type Target = $parent;
            fn deref(&self) -> &$parent {
                &self.0
            }
        }

        impl $crate::Object for $name {
            fn class() -> &'static $crate::table::Class {
                &$table
            }
            fn wrap(base: $crate::Base) -> $name {
                $name(<$parent as $crate::Object>::wrap(base))
            }
            fn base(&self) -> &$crate::Base {
                $crate::Object::base(&self.0)
            }
        }
    };
}
pub(crate) use class;

/// The values of an enumeration of Fusion, with its table. By name they are whole numbers.
macro_rules! numbers {
    ($(#[$meaning:meta])* $name:ident, $table:ident, $module:ident { $($value:ident = $number:literal),* $(,)? }) => {
        #[doc = concat!("The values of `", stringify!($name), "`.")]
        #[doc = ""]
        $(#[$meaning])*
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $(#[doc = concat!("As a number ", stringify!($number), ".")] $value = $number),*
        }

        pub static $table: Class = table!($module, stringify!($name), None, &[$(number(stringify!($value), $number)),*]);

        impl Take for $name {
            fn take(value: &Value) -> Result<$name> {
                match i64::take(value)? {
                    $($number => Ok($name::$value),)*
                    other => Err(Error::argument(format!("{} has no value {other}", stringify!($name)))),
                }
            }
        }

        impl Give for $name {
            fn give(self) -> Result<Value> {
                Ok(Value::Int(match self {
                    $($name::$value => $number),*
                }))
            }
        }
    };
}
pub(crate) use numbers;

/// What every object of Fusion can do.
pub static BASE: Class = table!(
    core,
    "Base",
    None,
    &[
        get("objectType", |o| o.object_type().give()),
        get("isValid", |o| o.is_valid().give()),
        call_class("classType", &[], |class, _, _| Ok(Value::Text(class.type_name()))),
        call_class("cast", &["arg"], |class, _, a| a.option::<Base>(0)?.filter(|o| o.is_a(class)).give()),
    ],
);

impl Object for Base {
    fn class() -> &'static Class {
        &BASE
    }
    fn wrap(base: Base) -> Base {
        base
    }
    fn base(&self) -> &Base {
        self
    }
}

impl Base {
    /// An object of the design that stands for a thing in it.
    pub fn new<T: Object>(app: &App, item: Item) -> Base {
        Base { class: T::class(), item, app: Some(app.clone()), through: None, taken_in: None }
    }

    /// An object that belongs to no design, like a point.
    pub fn free<T: Object>(item: Item) -> Base {
        Base { class: T::class(), item, app: None, through: None, taken_in: None }
    }

    /// An object of a class that is only known at run time, with no field yet. It belongs to no design and stands for
    /// nothing in one, so a function that needs its thing fails.
    pub fn stand_in(class: &'static Class) -> Base {
        Base { class, item: Item::Fields(Rc::default()), app: None, through: None, taken_in: None }
    }

    /// Its class.
    pub fn class(&self) -> &'static Class {
        self.class
    }

    /// What it stands for.
    pub fn item(&self) -> &Item {
        &self.item
    }

    /// Whether it is of this class or of a kind of it.
    pub fn is_a(&self, class: &Class) -> bool {
        self.class.is_a(class)
    }

    /// Another object of the same design. What is reached from a thing that is seen through occurrences is seen through
    /// them as well.
    pub fn other<T: Object>(&self, item: Item) -> Result<T> {
        Ok(T::wrap(Base { through: self.through.clone(), ..Base::new::<T>(self.app()?, item) }))
    }

    /// An object that stands for the same thing: the sketches of a component, the faces of a body.
    pub fn same<T: Object>(&self) -> Result<T> {
        self.other(self.item.clone())
    }

    /// An object that stands for the whole design.
    pub fn whole<T: Object>(&self) -> Result<T> {
        Ok(T::wrap(Base::new::<T>(self.app()?, Item::Design)))
    }

    /// The occurrences through which it is seen, from the root downwards.
    pub fn through(&self) -> &[OccurrenceId] {
        self.through.as_deref().unwrap_or(&[])
    }

    /// The same thing seen through these occurrences, or itself when there are none.
    pub fn seen_through(&self, occurrences: &[OccurrenceId]) -> Base {
        Base { through: (!occurrences.is_empty()).then(|| occurrences.into()), ..self.clone() }
    }

    /// The body as `BRepBodies.add` answers it, right after the base feature took it in.
    pub(crate) fn taken_in_by(&self, base: FeatureId) -> Result<Base> {
        Ok(Base { taken_in: Some((base, self.app()?.finishes(base))), ..self.clone() })
    }

    /// Features do not find a body by the answer of `BRepBodies.add` once its base feature is finished. The body itself
    /// is well: it can be read again from its component or from the base feature.
    pub(crate) fn is_lost(&self) -> Result<bool> {
        Ok(match self.taken_in {
            Some((base, before)) => self.app()?.finishes(base) > before,
            None => false,
        })
    }

    /// The program that it belongs to. A point, for example, belongs to none.
    pub fn app(&self) -> Result<&App> {
        self.app.as_ref().ok_or_else(|| Error::broken(format!("{} belongs to no design", self.class.name)))
    }

    /// The class with its full name, for example `adsk::fusion::Sketch`.
    pub fn object_type(&self) -> Result<String> {
        Ok(self.class.type_name())
    }

    /// Fails when a value is a thing of another document, or a list or an input that holds one. Such a thing can have the
    /// id of one of this document's own.
    pub(crate) fn check_home(&self, value: &Value) -> Result<()> {
        let Some(app) = self.home().filter(|app| app.has_several_documents()) else {
            return Ok(());
        };
        match stranger(app, value) {
            Some(class) => {
                Err(self.missing(&format!("a {class} of another document in a function of this one"), "fusion"))
            }
            None => Ok(()),
        }
    }

    /// The document without which this means nothing, or none: points, lists and what the libraries hold are the same
    /// everywhere, and so is Fusion itself.
    pub(crate) fn home(&self) -> Option<&App> {
        let app = self.app.as_ref()?;
        let is_everywhere = match &self.item {
            Item::Point(_) | Item::Matrix(_) | Item::Surface(_) | Item::Curve(_) => true,
            Item::Fields(_) | Item::List(_) | Item::Library(_) => true,
            Item::Look(named) | Item::Material(named) | Item::Setting(named, _) => app.is_in_library(&named.id),
            Item::Design => {
                [&crate::application::APPLICATION, &crate::application::USER_INTERFACE, &crate::documents::DOCUMENTS]
                    .iter()
                    .any(|class| self.is_a(class))
            }
            _ => false,
        };
        (!is_everywhere).then_some(app)
    }

    /// False once the thing was deleted or, for a face, an edge or a profile, once its body or sketch changed, and for
    /// everything in a document that was closed.
    pub fn is_valid(&self) -> Result<bool> {
        let Some(app) = self.home() else {
            return Ok(true);
        };
        if !app.is_open() {
            return Ok(false);
        }
        app.read(|session| {
            Ok(match &self.item {
                Item::SketchCurve(id, number) => {
                    session.sketch(*id).is_ok_and(|sketch| sketch.drawing.has(Entity::Curve(*number as usize)))
                }
                Item::SketchPoint(id, number) => {
                    session.sketch(*id).is_ok_and(|sketch| sketch.drawing.has(Entity::Point(*number as usize)))
                }
                Item::Dimension(id, number) => {
                    session.sketch(*id).is_ok_and(|sketch| sketch.rules.dimension(*number).is_ok())
                }
                Item::Constraint(id, number) => session
                    .sketch(*id)
                    .is_ok_and(|sketch| matches!(sketch.rules.constraints.get(*number as usize), Some(Some(_)))),
                Item::SketchText(id, number) => {
                    let is_there = |texts: &mut Vec<_>| matches!(texts.get(*number as usize), Some(Some(_)));
                    session.sketch(*id).is_ok() && app.texts(*id, is_there)
                }
                Item::Area(area) | Item::Border(area, _) => {
                    session.sketch(area.sketch).is_ok_and(|s| s.version == area.version)
                }
                Item::Run(id, version, _) => session.sketch(*id).is_ok_and(|s| s.version == *version),
                Item::Step(thing) => session.entry(*thing).is_some(),
                Item::Group(id) => session.groups().contains(id),
                Item::Parameter(id) => session.parameter(*id).is_ok(),
                Item::View(id) => session.view(*id).is_ok(),
                Item::Attribute(on, group, name) => {
                    let is_there = match on {
                        Bearer::Face(id, version, _) => session.body(*id).is_ok_and(|b| b.version == *version),
                        Bearer::Thing(_) => true,
                    };
                    is_there && session.attribute(*on, group, name).is_some()
                }
                Item::Face(id, version, _)
                | Item::Edge(id, version, _)
                | Item::Corner(id, version, _)
                | Item::Lump(id, version, _)
                | Item::CoEdge(id, version, _)
                | Item::Loop(id, version, _, _) => session.body(*id).is_ok_and(|b| b.version == *version),
                _ => self.thing().map_or(true, |thing| session.is_alive(thing)),
            })
        })
    }

    /// Stops a function that answers in the coordinates of the component, because the asker expects those of the root.
    pub(crate) fn not_through(&self, function: &str) -> Result<()> {
        if self.through().is_empty() {
            return Ok(());
        }
        Err(self.missing(&format!("{function} of something that is seen through an occurrence"), "fusion"))
    }

    /// The error of a function that nobody has written yet: `return Err(self.missing("Sketch.project", "sketch"))`.
    pub fn missing(&self, function: &str, package: &str) -> Error {
        let error = Error::missing(function, package);
        match &self.app {
            Some(app) => app.note(error),
            None => error,
        }
    }

    /// The error when an object does not stand for what its class promises. It is a fault of our own.
    pub fn strange(&self) -> Error {
        Error::broken(format!("a {} stands for {:?}", self.class.name, self.item))
    }

    /// The parts of an object of the kind `List`.
    pub fn list(&self) -> Result<&RefCell<Vec<Value>>> {
        match &self.item {
            Item::List(items) => Ok(items),
            _ => Err(self.strange()),
        }
    }

    /// A stored property of an object of the kind `Fields`.
    pub fn field<T: Take>(&self, name: &str) -> Result<T> {
        let Item::Fields(fields) = &self.item else {
            return Err(self.strange());
        };
        match fields.borrow().iter().find(|(n, _)| *n == name) {
            Some((_, value)) => T::take(value),
            None => T::take(&Value::None).map_err(|_| {
                self.missing(&format!("what {}.{name} is before anybody sets it", self.class.name), "fusion")
            }),
        }
    }

    /// Keeps a value under a name, for objects that only hold values.
    pub fn set_field(&self, name: &'static str, value: impl Give) -> Result<()> {
        let value = value.give()?;
        let Item::Fields(fields) = &self.item else {
            return Err(self.strange());
        };
        let mut fields = fields.borrow_mut();
        match fields.iter_mut().find(|(n, _)| *n == name) {
            Some((_, old)) => *old = value,
            None => fields.push((name, value)),
        }
        Ok(())
    }

    /// For inputs that can be filled in several ways: which function was called, with its values. The last call counts.
    pub(crate) fn choose(&self, function: &'static str, values: Vec<Value>) -> Result<bool> {
        self.set_field("_chosen", (function, Value::List(values)))?;
        Ok(true)
    }

    /// What `choose` kept.
    pub(crate) fn chosen(&self) -> Result<Option<(String, Vec<Value>)>> {
        self.field("_chosen")
    }
}

impl Item {
    /// A list with these values.
    pub fn list(items: Vec<Value>) -> Item {
        Item::List(Rc::new(RefCell::new(items)))
    }

    /// In centimetres.
    pub fn point(place: Vec3) -> Item {
        Item::Point(Rc::new(Cell::new(place)))
    }

    /// An object that only holds values, still without any.
    pub fn no_fields() -> Item {
        Item::Fields(Rc::new(RefCell::new(Vec::new())))
    }
}

/// What has a name, a token and attributes of its own.
impl Base {
    pub(crate) fn thing(&self) -> Result<Thing> {
        Ok(match *self.item() {
            Item::Design => Thing::Design,
            Item::Occurrence(id) => Thing::Occurrence(id),
            Item::Component(id) => Thing::Component(id),
            Item::Joint(id) => Thing::Joint(id),
            Item::Plane(id) => Thing::Plane(id),
            Item::Axis(id) => Thing::Axis(id),
            Item::ConstructionPoint(id) => Thing::Point(id),
            Item::Canvas(id) => Thing::Canvas(id),
            Item::Snapshot(id) => Thing::Snapshot(id),
            Item::Sketch(id) => Thing::Sketch(id),
            Item::Feature(id) => Thing::Feature(id),
            Item::Body(id) => Thing::Body(id),
            _ => return Err(self.strange()),
        })
    }

    /// The object that stands for a thing of the same design. An occurrence, or something inside one, is seen from the
    /// component around it.
    pub(crate) fn object_of(&self, thing: Thing) -> Result<Base> {
        let (class, item) = match thing {
            Thing::Design => (&crate::product::DESIGN, Item::Design),
            Thing::Occurrence(id) => (&crate::component::OCCURRENCE, Item::Occurrence(id)),
            Thing::Component(id) => (&crate::component::COMPONENT, Item::Component(id)),
            Thing::Plane(id) => (&crate::construction::CONSTRUCTION_PLANE, Item::Plane(id)),
            Thing::Axis(id) => (&crate::construction::CONSTRUCTION_AXIS, Item::Axis(id)),
            Thing::Point(id) => (&crate::construction::CONSTRUCTION_POINT, Item::ConstructionPoint(id)),
            Thing::Canvas(id) => (&crate::canvas::CANVAS, Item::Canvas(id)),
            Thing::Snapshot(id) => (&crate::history::SNAPSHOT, Item::Snapshot(id)),
            Thing::Sketch(id) => (&crate::sketch::SKETCH, Item::Sketch(id)),
            Thing::Body(id) => (&crate::bodies::BREP_BODY, Item::Body(id)),
            Thing::Joint(id) => {
                let as_built = self.app()?.read(|session| Ok(session.joint(id)?.as_built))?;
                (if as_built { &crate::joint::AS_BUILT_JOINT } else { &crate::assembly::JOINT }, Item::Joint(id))
            }
            Thing::Feature(id) => {
                let word = self.app()?.read(|session| Ok(session.feature(id)?.word.clone()))?;
                let class = match &*word {
                    "BaseFeature" => "BaseFeature".to_string(),
                    "CopyPasteBodies" => "CopyPasteBody".to_string(),
                    word => format!("{word}Feature"),
                };
                (crate::table::class("fusion", &class).unwrap_or(&crate::feature::FEATURE), Item::Feature(id))
            }
        };
        Ok(Base { class, item, app: Some(self.app()?.clone()), through: None, taken_in: None })
    }

    pub(crate) fn thing_name(&self) -> Result<String> {
        let thing = self.thing()?;
        self.app()?.read(|session| session.name(thing))
    }

    pub(crate) fn rename(&self, name: &str) -> Result<()> {
        let thing = self.thing()?;
        self.app()?.change(|session| session.rename(thing, name))
    }

    pub(crate) fn delete(&self) -> Result<bool> {
        let thing = self.thing()?;
        self.app()?.change(|session| session.delete(thing))?;
        Ok(true)
    }

    pub(crate) fn token(&self) -> Result<String> {
        let thing = self.thing()?;
        self.app()?.read(|session| session.name(thing))?;
        Ok(self.app()?.token_here(thing.token()))
    }
}

/// The number of the thing that an object or a collection stands for.
impl Base {
    pub(crate) fn component_id(&self) -> Result<ComponentId> {
        match self.item() {
            Item::Component(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn plane_id(&self) -> Result<PlaneId> {
        match self.item() {
            Item::Plane(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn axis_id(&self) -> Result<AxisId> {
        match self.item() {
            Item::Axis(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn body_id(&self) -> Result<BodyId> {
        match self.item() {
            Item::Body(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn sketch_id(&self) -> Result<SketchId> {
        match self.item() {
            Item::Sketch(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    pub(crate) fn feature_id(&self) -> Result<FeatureId> {
        match self.item() {
            Item::Feature(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }
}

/// The class of the first thing in this value that belongs to another document than this one.
fn stranger(app: &App, value: &Value) -> Option<&'static str> {
    let first = |values: &[Value]| values.iter().find_map(|value| stranger(app, value));
    match value {
        Value::List(values) | Value::Tuple(values) => first(values),
        Value::Object(object) => match &object.item {
            // A list that holds itself is in use when it is reached again.
            Item::List(values) => values.try_borrow_mut().ok().and_then(|values| first(&values)),
            Item::Fields(fields) => {
                let fields = fields.try_borrow_mut().ok()?;
                fields.iter().find_map(|(_, value)| stranger(app, value))
            }
            _ => object.home().is_some_and(|home| !home.is_same_document(app)).then_some(object.class.name),
        },
        _ => None,
    }
}

/// Two objects are equal when they stand for the same thing. Two points in the same place are two points, and the designs of
/// two documents are two designs.
impl PartialEq for Base {
    fn eq(&self, other: &Base) -> bool {
        self.class == other.class
            && self.through() == other.through()
            && match (&self.item, &other.item) {
                (Item::Design, Item::Design) => true,
                (Item::Occurrence(a), Item::Occurrence(b)) => a == b,
                (Item::Component(a), Item::Component(b)) => a == b,
                (Item::Joint(a), Item::Joint(b)) => a == b,
                (Item::Plane(a), Item::Plane(b)) => a == b,
                (Item::Axis(a), Item::Axis(b)) => a == b,
                (Item::ConstructionPoint(a), Item::ConstructionPoint(b)) => a == b,
                (Item::Canvas(a), Item::Canvas(b)) => a == b,
                (Item::Snapshot(a), Item::Snapshot(b)) => a == b,
                (Item::View(a), Item::View(b)) => a == b,
                (Item::Sketch(a), Item::Sketch(b)) => a == b,
                (Item::SketchCurve(a, i), Item::SketchCurve(b, j)) => (a, i) == (b, j),
                (Item::SketchPoint(a, i), Item::SketchPoint(b, j)) => (a, i) == (b, j),
                (Item::SketchText(a, i), Item::SketchText(b, j)) => (a, i) == (b, j),
                (Item::Constraint(a, i), Item::Constraint(b, j)) => (a, i) == (b, j),
                (Item::Dimension(a, i), Item::Dimension(b, j)) => (a, i) == (b, j),
                (Item::Area(a), Item::Area(b)) => a == b,
                (Item::Border(a, i), Item::Border(b, j)) => (a, i) == (b, j),
                (Item::Run(a, v, i), Item::Run(b, w, j)) => (a, v, i) == (b, w, j),
                (Item::Feature(a), Item::Feature(b)) => a == b,
                (Item::Step(a), Item::Step(b)) => a == b,
                (Item::Group(a), Item::Group(b)) => a == b,
                (Item::Parameter(a), Item::Parameter(b)) => a == b,
                (Item::Attribute(a, g, n), Item::Attribute(b, h, m)) => (a, g, n) == (b, h, m),
                (Item::Body(a), Item::Body(b)) => a == b,
                (Item::Face(a, v, i), Item::Face(b, w, j)) => (a, v, i) == (b, w, j),
                (Item::Edge(a, v, i), Item::Edge(b, w, j)) => (a, v, i) == (b, w, j),
                (Item::Corner(a, v, i), Item::Corner(b, w, j)) => (a, v, i) == (b, w, j),
                (Item::Lump(a, v, i), Item::Lump(b, w, j)) => (a, v, i) == (b, w, j),
                (Item::Loop(a, v, f, i), Item::Loop(b, w, g, j)) => (a, v, f, i) == (b, w, g, j),
                (Item::CoEdge(a, v, i), Item::CoEdge(b, w, j)) => (a, v, i) == (b, w, j),
                (Item::Library(a), Item::Library(b)) => a == b,
                (Item::Look(a), Item::Look(b)) | (Item::Material(a), Item::Material(b)) => a == b,
                (Item::Setting(a, i), Item::Setting(b, j)) => (a, i) == (b, j),
                (Item::Matrix(a), Item::Matrix(b)) => Rc::ptr_eq(a, b),
                (Item::Curve(a), Item::Curve(b)) => Rc::ptr_eq(a, b),
                (Item::Point(a), Item::Point(b)) => Rc::ptr_eq(a, b),
                (Item::Surface(a), Item::Surface(b)) => Rc::ptr_eq(a, b),
                (Item::Fields(a), Item::Fields(b)) => Rc::ptr_eq(a, b),
                (Item::List(a), Item::List(b)) => Rc::ptr_eq(a, b),
                _ => false,
            }
            && match (self.home(), other.home()) {
                (Some(home), Some(others)) => home.is_same_document(others),
                _ => true,
            }
    }
}

impl fmt::Debug for Base {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.class.name, self.item)
    }
}
