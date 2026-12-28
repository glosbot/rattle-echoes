// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::{apply, united};
use crate::base::class;
use crate::body_order::numbered;
use crate::feature::FEATURE;
use crate::first_edge::keep_first_edges;
use crate::outline::{joined, outlines, parts, together};
use crate::reach::{Named, named, others, takes_others};
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    Args, BASE, BRepBody, BRepFaces, Base, Collection, Error, ExtentDefinition, ExtentDirections, Feature,
    FeatureOperations, Give, Item, Object, Result, Value, ValueInput,
};
use design::{BodyId, ComponentId, Session};
use feature::Extrude;
use geom::{Frame, Surface};
use num::{Matrix, Vec3};

class!(ExtrudeFeatures: Base, EXTRUDE_FEATURES);

pub static EXTRUDE_FEATURES: Class = table!(
    fusion,
    "ExtrudeFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| ExtrudeFeatures::of(o).add(&a.at(0)?).give()),
        call("addSimple", &["profile", "distance", "operation"], |o, a| ExtrudeFeatures::of(o)
            .add_simple(&a.at::<Base>(0)?, &a.at(1)?, a.at(2)?)
            .give()),
        get("count", |o| ExtrudeFeatures::of(o).count().give()),
        call("createInput", &["profile", "operation"], |o, a| {
            ExtrudeFeatures::of(o).create_input(&a.at::<Base>(0)?, a.at(1)?).give()
        }),
        call("item", &["index"], |o, a| ExtrudeFeatures::of(o).at(a.at(0)?).give()),
        call("itemByName", &["name"], |o, a| ExtrudeFeatures::of(o).item_by_name(&a.at::<String>(0)?).give())
    ],
);

impl ExtrudeFeatures {
    /// Pushes the outline through space.
    pub fn add(&self, input: &ExtrudeFeatureInput) -> Result<ExtrudeFeature> {
        let component = self.component_id()?;
        let parts = parts(&input.profile()?)?;
        let extent = input.extent()?;
        let (operation, solid) = (input.operation()?, input.is_solid()?);
        let has_text = parts.iter().any(|part| matches!(part.item(), Item::SketchText(..)));
        if extent.taper != [0.0, 0.0] && has_text {
            return Err(Error::refused("a text cannot be extruded with a taper"));
        }
        let participants = named(input.participant_bodies()?)?;

        let app = self.app()?;
        let (feature, tools, ends, all) = app.change(|session| {
            let mut all = Vec::new();
            if solid {
                all = together(session, component, &parts)?;
            } else {
                for part in &parts {
                    all.extend(outlines(session, component, part)?);
                }
            }
            if extent.taper != [0.0, 0.0] {
                // Only the outside of areas that share a border leans.
                all = joined(session, all)?;
            }
            let mut tools = Vec::new();
            let mut ends = Ends { to_two_sides: extent.starts == Starts::Unknown, ..Ends::default() };
            for outline in &all {
                let origin = outline.place.point(Vec3::Z * extent.shift);
                let place = Frame { origin, ..outline.place };
                let far = if extent.is_endless() {
                    beyond(session, component, &place, operation, participants.as_deref())?
                } else {
                    0.0
                };
                let end = |height: f64| if height.is_infinite() { far.copysign(height) } else { height };
                let (start, end) = (end(extent.start), end(extent.end));
                let step = Extrude { place, borders: &outline.borders, start, end, taper: extent.taper, solid };
                tools.push(session.kernel.clone().extrude(&mut session.shapes, &step)?);
                if solid {
                    let mut level = |height: f64| {
                        let origin = place.point(Vec3::Z * height);
                        session.shapes.number(Surface::Plane { frame: Frame { origin, ..place } })
                    };
                    let (low, high) = (level(start), level(end));
                    let (first, last) = if extent.starts == Starts::High { (high, low) } else { (low, high) };
                    ends.start.push(first);
                    ends.end.push(last);
                }
            }
            if solid && !has_text {
                // Areas of several sketches or faces that share a border give one solid too. Letters stay apart.
                tools = united(session, tools)?;
                if operation == FeatureOperations::NewBodyFeatureOperation {
                    tools = numbered(session, tools);
                }
            }
            let feature = apply(session, component, "Extrude", &tools, operation, participants.as_deref())?;
            Ok((feature, tools, ends, all))
        })?;
        let is_upright = solid && extent.taper == [0.0, 0.0] && extent.starts == Starts::Low && !extent.is_endless();
        if is_upright && operation == FeatureOperations::NewBodyFeatureOperation && !has_text {
            keep_first_edges(app, (component, tools.len()), &parts, &all, &ends.end, extent.shift + extent.end)?;
        }
        app.keep_tools(feature, tools);
        app.keep_ends(feature, ends);
        app.keep_way(feature, operation, participants);
        self.other(Item::Feature(feature))
    }

    /// The outline, and what happens with bodies that are there already.
    pub fn create_input(&self, profile: &impl Object, operation: FeatureOperations) -> Result<ExtrudeFeatureInput> {
        let input: ExtrudeFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isSolid", true)?;
        input.set_field("profile", profile.base().clone())?;
        input.set_field("operation", operation)?;
        Ok(input)
    }
}

impl Collection for ExtrudeFeatures {
    type Part = ExtrudeFeature;

    fn count(&self) -> Result<usize> {
        Ok(self.steps("Extrude")?.len())
    }

    fn item(&self, index: usize) -> Result<ExtrudeFeature> {
        self.step("Extrude", index)
    }
}

/// How far an extrusion goes, in millimetres along the normal of its sketch.
struct Extent {
    /// From the sketch to the plane that it starts from. `start` and `end` are counted from there.
    shift: f64,
    /// Infinite when it goes through everything.
    start: f64,
    end: f64,
    /// How far the sides lean outwards on the way to the start and to the end, as angles.
    taper: [f64; 2],
    starts: Starts,
}

/// Which of the two heights is the start in Fusion's words, that of `startFaces`.
#[derive(Clone, Copy, PartialEq)]
enum Starts {
    Low,
    High,
    /// To two sides: Fusion's definitions do not say it.
    Unknown,
}

impl Extent {
    fn is_endless(&self) -> bool {
        self.start.is_infinite() || self.end.is_infinite()
    }
}

/// A height that lies outside of all bodies that the feature may reach, on both sides of a place: those of the
/// component, those that it names, and all others when a cut names none.
fn beyond(
    session: &Session,
    component: ComponentId,
    place: &Frame,
    operation: FeatureOperations,
    participants: Option<&[Named]>,
) -> Result<f64> {
    const CLEAR: f64 = 10.0;
    let mut bodies: Vec<(BodyId, Matrix)> =
        session.component(component)?.bodies.iter().map(|id| (*id, Matrix::IDENTITY)).collect();
    for named in participants.unwrap_or(&[]) {
        // One that is gone is refused later, with Fusion's words.
        if session.body(named.body).is_ok() {
            bodies.push((named.body, named.place(session, component)?));
        }
    }
    if participants.is_none() && takes_others(operation) {
        bodies.extend(others(session, component)?);
    }
    let mut far = 0.0f64;
    for (id, matrix) in bodies {
        for corner in &session.body(id)?.shape.mesh.points {
            far = far.max(place.local(matrix.point(*corner)).z.abs());
        }
    }
    Ok(far + CLEAR)
}

/// The start and the end of what goes to one side, or as far to both.
fn towards(direction: ExtentDirections, distance: f64) -> [f64; 2] {
    match direction {
        ExtentDirections::PositiveExtentDirection => [0.0, distance],
        ExtentDirections::NegativeExtentDirection => [0.0, -distance],
        ExtentDirections::SymmetricExtentDirection => [-distance, distance],
    }
}

class!(ExtrudeFeature: Feature, EXTRUDE_FEATURE);

pub static EXTRUDE_FEATURE: Class = table!(
    fusion,
    "ExtrudeFeature",
    Some(&FEATURE),
    &[
        get("endFaces", |o| ExtrudeFeature::of(o).end_faces().give()),
        get("sideFaces", |o| ExtrudeFeature::of(o).side_faces().give()),
        get("startFaces", |o| ExtrudeFeature::of(o).start_faces().give())
    ],
);

impl ExtrudeFeature {
    /// The faces at the sketch. A symmetric extrusion starts on the side to which the normal of the sketch points. None
    /// when nothing is left of them. Missing for an extrusion to two sides, where Fusion's definitions do not say which
    /// end is meant.
    pub fn start_faces(&self) -> Result<Option<BRepFaces>> {
        self.faces_at("startFaces", |ends| &ends.start)
    }

    /// The faces at the other end, as they are now. None and missing as with `start_faces`.
    pub fn end_faces(&self) -> Result<Option<BRepFaces>> {
        self.faces_at("endFaces", |ends| &ends.end)
    }

    /// All the others.
    pub fn side_faces(&self) -> Result<BRepFaces> {
        let ends = self.ends()?;
        self.faces_with(|surface| !ends.start.contains(&surface) && !ends.end.contains(&surface))
    }

    fn faces_at(&self, name: &str, end: fn(&Ends) -> &Vec<u32>) -> Result<Option<BRepFaces>> {
        let ends = self.ends()?;
        if ends.to_two_sides {
            return Err(self.missing(&format!("ExtrudeFeature.{name} of an extrusion to two sides"), "fusion"));
        }
        let faces = self.faces_with(|surface| end(&ends).contains(&surface))?;
        Ok(if faces.count()? == 0 { None } else { Some(faces) })
    }

    fn ends(&self) -> Result<Ends> {
        Ok(self.app()?.ends(self.feature_id()?))
    }
}

/// The surfaces at the two ends of an extrusion, in the coordinates of its component. A surface body has none.
#[derive(Clone, Default)]
pub(crate) struct Ends {
    start: Vec<u32>,
    end: Vec<u32>,
    /// Then nobody knows which of them is the start.
    to_two_sides: bool,
}

class!(
    /// The settings of an extrusion before it is made.
    ExtrudeFeatureInput: Base, EXTRUDE_FEATURE_INPUT
);

pub static EXTRUDE_FEATURE_INPUT: Class = table!(
    fusion,
    "ExtrudeFeatureInput",
    Some(&BASE),
    &[
        get_set(
            "isSolid",
            |o| ExtrudeFeatureInput::of(o).is_solid().give(),
            |o, a| ExtrudeFeatureInput::of(o).set_is_solid(a.at(0)?),
        ),
        get_set(
            "operation",
            |o| ExtrudeFeatureInput::of(o).operation().give(),
            |o, a| ExtrudeFeatureInput::of(o).set_operation(a.at(0)?),
        ),
        get_set(
            "participantBodies",
            |o| ExtrudeFeatureInput::of(o).participant_bodies().give(),
            |o, a| ExtrudeFeatureInput::of(o).set_participant_bodies(&a.at::<Vec<BRepBody>>(0)?),
        ),
        get_set(
            "profile",
            |o| ExtrudeFeatureInput::of(o).profile().give(),
            |o, a| ExtrudeFeatureInput::of(o).set_profile(&a.at::<Base>(0)?),
        ),
        call("setAllExtent", &["direction"], |o, a| ExtrudeFeatureInput::of(o).set_all_extent(a.at(0)?).give()),
        call("setDistanceExtent", &["isSymmetric", "distance"], |o, a| {
            ExtrudeFeatureInput::of(o).set_distance_extent(a.at(0)?, &a.at(1)?).give()
        }),
        call("setOneSideExtent", &["extent", "direction", "taperAngle?"], |o, a| ExtrudeFeatureInput::of(o)
            .set_one_side_extent(&a.at(0)?, a.at(1)?, a.option::<ValueInput>(2)?.as_ref())
            .give()),
        call("setSymmetricExtent", &["distance", "isFullLength", "taperAngle?"], |o, a| {
            ExtrudeFeatureInput::of(o)
                .set_symmetric_extent(&a.at(0)?, a.at(1)?, a.option::<ValueInput>(2)?.as_ref())
                .give()
        }),
        call(
            "setTwoSidesExtent",
            &["sideOneExtent", "sideTwoExtent", "sideOneTaperAngle?", "sideTwoTaperAngle?"],
            |o, a| ExtrudeFeatureInput::of(o)
                .set_two_sides_extent(
                    &a.at(0)?,
                    &a.at(1)?,
                    a.option::<ValueInput>(2)?.as_ref(),
                    a.option::<ValueInput>(3)?.as_ref()
                )
                .give()
        ),
        get_set(
            "startExtent",
            |o| ExtrudeFeatureInput::of(o).start_extent().give(),
            |o, a| ExtrudeFeatureInput::of(o).set_start_extent(&a.at(0)?)
        ),
        get_set(
            "taperAngle",
            |o| ExtrudeFeatureInput::of(o).taper_angle().give(),
            |o, a| ExtrudeFeatureInput::of(o).set_taper_angle(&a.at(0)?)
        )
    ],
);

impl ExtrudeFeatureInput {
    /// The bodies that can be changed. Without a list, all that it meets.
    pub fn participant_bodies(&self) -> Result<Option<Vec<BRepBody>>> {
        self.field("participantBodies")
    }

    /// The bodies that the feature may change. Without them it may change every visible body of the component.
    pub fn set_participant_bodies(&self, bodies: &[BRepBody]) -> Result<()> {
        self.set_field("participantBodies", bodies.to_vec())
    }

    /// How far it goes. `is_symmetric` goes that far to both sides.
    pub fn set_distance_extent(&self, is_symmetric: bool, distance: &ValueInput) -> Result<bool> {
        self.choose("setDistanceExtent", vec![Value::Bool(is_symmetric), distance.as_value()])
    }

    fn extent(&self) -> Result<Extent> {
        let Some((function, values)) = self.chosen()? else {
            return Err(Error::refused("the extrude has no extent"));
        };
        let app = self.app()?;
        let values = Args(values.iter().map(Some).collect());
        let length = |i: usize| values.at::<ValueInput>(i)?.length(app);
        let angle = |angle: Option<ValueInput>| angle.map_or(Ok(0.0), |angle| angle.angle(app));
        let lean = angle(self.taper_angle()?)?;
        let mut taper = [lean, lean];
        let [start, end] = match function.as_str() {
            "setDistanceExtent" => {
                let distance = length(1)?;
                if values.at(0)? { [-distance, distance] } else { [0.0, distance] }
            }
            "setSymmetricExtent" => {
                let half = if values.at(1)? { length(0)? / 2.0 } else { length(0)? };
                [-half, half]
            }
            "setOneSideExtent" => towards(values.at(1)?, values.at::<ExtentDefinition>(0)?.reach(app)?),
            "setAllExtent" => towards(values.at(0)?, f64::INFINITY),
            "setTwoSidesExtent" => {
                taper = [angle(values.option(3)?)?, angle(values.option(2)?)?];
                [-values.at::<ExtentDefinition>(1)?.reach(app)?, values.at::<ExtentDefinition>(0)?.reach(app)?]
            }
            _ => return Err(self.strange()),
        };
        if (end - start).abs() < 1e-8 {
            return Err(Error::refused("the extrude has no length"));
        }
        let shift = match self.start_extent()? {
            Some(start) => start.shift(app)?,
            None => 0.0,
        };
        let starts = match function.as_str() {
            "setTwoSidesExtent" => Starts::Unknown,
            _ if start == 0.0 && end > 0.0 => Starts::Low,
            // Downwards, or to both sides alike.
            _ => Starts::High,
        };
        if start > end {
            return Ok(Extent { shift, start: end, end: start, taper: [taper[1], taper[0]], starts });
        }
        Ok(Extent { shift, start, end, taper, starts })
    }

    /// Whether the result is a solid, not a thin surface.
    pub fn is_solid(&self) -> Result<bool> {
        self.field("isSolid")
    }

    /// Sets whether the result is a solid, not a thin surface.
    pub fn set_is_solid(&self, is_solid: bool) -> Result<()> {
        self.set_field("isSolid", is_solid)
    }

    /// To both sides of the sketch. `isFullLength` says whether the distance is the whole length or half of it.
    pub fn set_symmetric_extent(
        &self,
        distance: &ValueInput,
        is_full_length: bool,
        taper_angle: Option<&ValueInput>,
    ) -> Result<bool> {
        if let Some(angle) = taper_angle {
            self.set_taper_angle(angle)?;
        }
        self.choose("setSymmetricExtent", vec![distance.as_value(), Value::Bool(is_full_length)])
    }

    /// The outline that is moved.
    pub fn profile(&self) -> Result<Base> {
        self.field("profile")
    }

    /// Sets the outline that is moved.
    pub fn set_profile(&self, profile: &impl Object) -> Result<()> {
        self.set_field("profile", profile.base().clone())
    }

    /// What happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn operation(&self) -> Result<FeatureOperations> {
        self.field("operation")
    }

    /// Sets what happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn set_operation(&self, operation: FeatureOperations) -> Result<()> {
        self.set_field("operation", operation)
    }
}
