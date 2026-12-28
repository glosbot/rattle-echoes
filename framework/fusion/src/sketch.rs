// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::collection::{inside, pick};
use crate::entity::flat_with_borders;
use crate::geometry::{CM, to_cm};
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{
    Attributes, BASE, Base, Collection, Error, GeometricConstraints, Give, Item, Matrix3D, Object, Occurrence, Point3D,
    Result, SketchCurves, SketchDimensions, SketchPoint, SketchPoints, SketchTexts, Take, Value,
};
use design::{AreaId, SketchNode};
use geom::Frame;
use num::Matrix;

class!(
    /// The sketches of a component.
    Sketches: Base, SKETCHES
);

pub static SKETCHES: Class = table!(
    fusion,
    "Sketches",
    Some(&BASE),
    &[
        call("add", &["planarEntity", "occurrenceForCreation?"], |o, a| {
            Sketches::of(o).add(&a.at::<Base>(0)?, a.option::<Occurrence>(1)?.as_ref()).give()
        }),
        get("count", |o| Sketches::of(o).count().give()),
        call("item", &["index"], |o, a| Sketches::of(o).at(a.at(0)?).give()),
        call("itemByName", &["name"], |o, a| Sketches::of(o).item_by_name(&a.at::<String>(0)?).give())
    ],
);

impl Collection for Sketches {
    type Part = Sketch;

    fn count(&self) -> Result<usize> {
        let id = self.component_id()?;
        self.app()?.read(|session| Ok(session.component(id)?.sketches.len()))
    }

    fn item(&self, index: usize) -> Result<Sketch> {
        let id = self.component_id()?;
        let sketch = self.app()?.read(|session| pick(&session.component(id)?.sketches, index))?;
        self.other(Item::Sketch(sketch))
    }
}

impl Sketches {
    /// A new sketch on a plane or on a flat face. On a plane it is empty; on a face it begins with the edges of the face,
    /// so what is drawn there divides the face into areas.
    pub fn add(&self, planar_entity: &impl Object, occurrence_for_creation: Option<&Occurrence>) -> Result<Sketch> {
        if occurrence_for_creation.is_some() {
            return Err(self.missing("Sketches.add on something that is seen through an occurrence", "fusion"));
        }
        let component = self.component_id()?;
        let ground = flat_with_borders(planar_entity.base(), component);
        let sketch = self.app()?.change(|session| {
            let (place, borders) = ground?;
            let sketch = session.add_sketch(component, place)?;
            session.draw(sketch, |drawing| drawing.trace(&borders))?;
            session.place_sketch(sketch)?;
            Ok(sketch)
        })?;
        self.other(Item::Sketch(sketch))
    }
}

class!(Sketch: Base, SKETCH);

pub static SKETCH: Class = table!(
    fusion,
    "Sketch",
    Some(&BASE),
    &[
        get("attributes", |o| Sketch::of(o).attributes().give()),
        get("boundingBox", |o| Sketch::of(o).bounding_box().give()),
        call("deleteMe", &[], |o, _| Sketch::of(o).delete_me().give()),
        get("geometricConstraints", |o| Sketch::of(o).geometric_constraints().give()),
        get_set("is3DSketch", |o| Sketch::of(o).is3_d_sketch().give(), |o, a| Sketch::of(o).set_is3_d_sketch(a.at(0)?)),
        get_set(
            "isComputeDeferred",
            |o| Sketch::of(o).is_compute_deferred().give(),
            |o, a| Sketch::of(o).set_is_compute_deferred(a.at(0)?),
        ),
        get("isFullyConstrained", |o| Sketch::of(o).is_fully_constrained().give()),
        get_set("isVisible", |o| Sketch::of(o).is_visible().give(), |o, a| Sketch::of(o).set_is_visible(a.at(0)?)),
        call("modelToSketchSpace", &["modelCoordinate"], |o, a| Sketch::of(o).model_to_sketch_space(&a.at(0)?).give()),
        call("move", &["sketchEntities", "transform"], |o, a| Sketch::of(o).move_(&a.at(0)?, &a.at(1)?).give()),
        get_set("name", |o| Sketch::of(o).name().give(), |o, a| Sketch::of(o).set_name(&a.at::<String>(0)?)),
        call("offset", &["curves", "directionPoint", "offset"], |o, a| Sketch::of(o)
            .offset(&a.at(0)?, &a.at(1)?, a.at(2)?)
            .give()),
        get("origin", |o| Sketch::of(o).origin().give()),
        get("originPoint", |o| Sketch::of(o).origin_point().give()),
        get("profiles", |o| Sketch::of(o).profiles().give()),
        call("project", &["entity"], |o, a| Sketch::of(o).project(&a.at::<Base>(0)?)),
        get("sketchCurves", |o| Sketch::of(o).sketch_curves().give()),
        get("sketchDimensions", |o| Sketch::of(o).sketch_dimensions().give()),
        get("sketchPoints", |o| Sketch::of(o).sketch_points().give()),
        get("sketchTexts", |o| Sketch::of(o).sketch_texts().give()),
        call("sketchToModelSpace", &["sketchCoordinate"], |o, a| Sketch::of(o).sketch_to_model_space(&a.at(0)?).give()),
        get("transform", |o| Sketch::of(o).transform().give()),
        get("xDirection", |o| Sketch::of(o).x_direction().give()),
        get("yDirection", |o| Sketch::of(o).y_direction().give())
    ],
);

impl Sketch {
    /// Its axes and its origin in the component, in millimetres.
    pub(crate) fn place(&self) -> Result<Frame> {
        let id = self.sketch_id()?;
        self.app()?.read(|session| Ok(session.sketch(id)?.place))
    }

    /// The model is told where the axes are.
    fn tell_axes(&self) -> Result<()> {
        let id = self.sketch_id()?;
        self.app()?.change(|session| session.tell_axes(id))
    }

    /// Its name, as the browser shows it.
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.rename(name)
    }

    /// The closed areas between its curves.
    pub fn profiles(&self) -> Result<Profiles> {
        self.other(Item::Sketch(self.sketch_id()?))
    }

    /// Draws the edges of something onto the plane of the sketch. Missing here: it ends the build.
    pub fn project(&self, _entity: &impl Object) -> Result<crate::Value> {
        Err(self.missing("Sketch.project", "sketch"))
    }

    /// Its curves, in lists by their kind.
    pub fn sketch_curves(&self) -> Result<SketchCurves> {
        self.other(Item::Sketch(self.sketch_id()?))
    }

    /// The texts that a program has written on it.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// The rules between its curves, like parallel or tangent.
    pub fn geometric_constraints(&self) -> Result<GeometricConstraints> {
        self.same()
    }

    /// Its dimensions.
    pub fn sketch_dimensions(&self) -> Result<SketchDimensions> {
        self.same()
    }

    /// Its points. The first one is its origin.
    pub fn sketch_points(&self) -> Result<SketchPoints> {
        self.same()
    }

    /// Its texts.
    pub fn sketch_texts(&self) -> Result<SketchTexts> {
        self.same()
    }

    /// Its own light bulb.
    pub fn is_visible(&self) -> Result<bool> {
        let id = self.sketch_id()?;
        self.app()?.read(|session| Ok(session.sketch(id)?.visible))
    }

    /// Sets whether it is shown.
    pub fn set_is_visible(&self, is_visible: bool) -> Result<()> {
        let id = self.sketch_id()?;
        self.app()?.change(|session| {
            session.sketch_mut(id)?.visible = is_visible;
            Ok(())
        })
    }

    /// Takes it out of the design.
    pub fn delete_me(&self) -> Result<bool> {
        self.delete()
    }

    /// While it is on, no areas are worked out. Areas are only worked out here when somebody asks.
    pub fn is_compute_deferred(&self) -> Result<bool> {
        let id = self.sketch_id()?;
        self.app()?.read(|session| Ok(session.sketch(id)?.deferred))
    }

    /// Sets whether its areas wait until everything is drawn.
    pub fn set_is_compute_deferred(&self, is_compute_deferred: bool) -> Result<()> {
        let id = self.sketch_id()?;
        self.app()?.change(|session| {
            session.sketch_mut(id)?.deferred = is_compute_deferred;
            Ok(())
        })
    }

    /// Whether its rules and dimensions leave nothing that can move.
    pub fn is_fully_constrained(&self) -> Result<bool> {
        let id = self.sketch_id()?;
        self.app()?.read(|session| Ok(session.sketch_state(id)?.is_fully_defined()))
    }

    /// From the component into the sketch. On the planes XZ and YZ its axes do not run as one would guess.
    pub fn model_to_sketch_space(&self, model_coordinate: &Point3D) -> Result<Point3D> {
        self.not_through("Sketch.modelToSketchSpace")?;
        self.tell_axes()?;
        Ok(Point3D::from_mm(self.place()?.local(model_coordinate.mm()?)))
    }

    /// Where the sketch's 0,0 lies in the component.
    pub fn origin(&self) -> Result<Point3D> {
        self.not_through("Sketch.origin")?;
        Ok(Point3D::from_mm(self.place()?.origin))
    }

    /// The point at 0,0 that is always there and never moves.
    pub fn origin_point(&self) -> Result<SketchPoint> {
        self.other(Item::SketchPoint(self.sketch_id()?, SketchNode::ORIGIN))
    }

    /// From the sketch into the component.
    pub fn transform(&self) -> Result<Matrix3D> {
        self.not_through("Sketch.transform")?;
        self.tell_axes()?;
        let Frame { origin, x, y, z } = self.place()?;
        Ok(Matrix3D::from_cm(Matrix { x, y, z, origin: to_cm(origin) }))
    }
}

class!(
    /// The areas between the curves of a sketch.
    Profiles: Base, PROFILES
);

pub static PROFILES: Class = table!(
    fusion,
    "Profiles",
    Some(&BASE),
    &[
        get("count", |o| Profiles::of(o).count().give()),
        call("item", &["index"], |o, a| Profiles::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for Profiles {
    type Part = Profile;

    fn count(&self) -> Result<usize> {
        let id = self.sketch_id()?;
        self.app()?.change(|session| Ok(session.areas(id)?.len()))
    }

    fn item(&self, index: usize) -> Result<Profile> {
        let id = self.sketch_id()?;
        let version = self.app()?.change(|session| {
            pick(&session.areas(id)?, index)?;
            Ok(session.sketch(id)?.version)
        })?;
        self.other(Item::Area(AreaId { sketch: id, version, index: index as u32 }))
    }
}

class!(
    /// One area of a sketch, or curves that hang together without closing. It becomes stale when the sketch changes.
    Profile: Base, PROFILE
);

pub static PROFILE: Class = table!(
    fusion,
    "Profile",
    Some(&BASE),
    &[
        call("areaProperties", &["accuracy?"], |o, a| {
            Profile::of(o).area_properties(a.or(0, CalculationAccuracy::LowCalculationAccuracy)?).give()
        }),
        get("boundingBox", |o| Profile::of(o).bounding_box().give()),
        get("parentSketch", |o| Profile::of(o).parent_sketch().give()),
        get("profileLoops", |o| Profile::of(o).profile_loops().give())
    ],
);

impl Profile {
    /// The sketch that it is in.
    pub fn parent_sketch(&self) -> Result<Sketch> {
        match self.item() {
            Item::Run(sketch, ..) => self.other(Item::Sketch(*sketch)),
            _ => self.other(Item::Sketch(self.area_id()?.sketch)),
        }
    }

    pub(crate) fn area_id(&self) -> Result<AreaId> {
        match self.item() {
            Item::Area(area) => Ok(*area),
            Item::Run(..) => Err(Error::refused("an open profile has no area")),
            _ => Err(self.strange()),
        }
    }

    /// What it was when the model looked at it. Refused when the sketch has changed since then.
    pub(crate) fn area(&self) -> Result<::sketch::Area> {
        let id = self.area_id()?;
        self.app()?.change(|session| {
            if session.sketch(id.sketch)?.version != id.version {
                return Err(Error::refused("the profile is out of date: its sketch changed"));
            }
            let area = pick(&session.areas(id.sketch)?, id.index as usize)?;
            session.see_area(id)?;
            Ok(area)
        })
    }

    /// Its area and its middle. Whatever accuracy is asked for, the answer is the same.
    pub fn area_properties(&self, _accuracy: CalculationAccuracy) -> Result<AreaProperties> {
        self.same()
    }

    /// Its borders: the outer one and one for each hole.
    pub fn profile_loops(&self) -> Result<ProfileLoops> {
        self.same()
    }
}

numbers!(
    CalculationAccuracy, CALCULATION_ACCURACY, fusion {
        LowCalculationAccuracy = 0,
        MediumCalculationAccuracy = 1,
        HighCalculationAccuracy = 2,
        VeryHighCalculationAccuracy = 3,
    }
);

class!(AreaProperties: Base, AREA_PROPERTIES);

pub static AREA_PROPERTIES: Class = table!(
    fusion,
    "AreaProperties",
    Some(&BASE),
    &[
        get("area", |o| AreaProperties::of(o).area().give()),
        get("centroid", |o| AreaProperties::of(o).centroid().give())
    ]
);

impl AreaProperties {
    /// The area in cm².
    pub fn area(&self) -> Result<f64> {
        Ok(Profile::of(self).area()?.size / (CM * CM))
    }
}

class!(
    /// The borders of one area: the outer one and one for every hole.
    ProfileLoops: Base, PROFILE_LOOPS
);

pub static PROFILE_LOOPS: Class = table!(
    fusion,
    "ProfileLoops",
    Some(&BASE),
    &[
        get("count", |o| ProfileLoops::of(o).count().give()),
        call("item", &["index"], |o, a| ProfileLoops::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for ProfileLoops {
    type Part = ProfileLoop;

    fn count(&self) -> Result<usize> {
        Ok(Profile::of(self).area()?.borders.len())
    }

    fn item(&self, index: usize) -> Result<ProfileLoop> {
        let (area, count) = (Profile::of(self).area_id()?, self.count()?);
        let number = self.app()?.read(|_| inside(index, count))?;
        self.other(Item::Border(area, number))
    }
}

class!(ProfileLoop: Base, PROFILE_LOOP);

pub static PROFILE_LOOP: Class = table!(fusion, "ProfileLoop", Some(&BASE), &[]);
