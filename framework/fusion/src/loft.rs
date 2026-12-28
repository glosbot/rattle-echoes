// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::apply;
use crate::base::class;
use crate::feature::FEATURE;
use crate::path::{outlines, way};
use crate::reach::named;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{BASE, BRepBody, Base, Feature, FeatureOperations, Give, Item, Object, Result, Take};
use design::Session;
use feature::{Loft, Section};

class!(LoftFeatures: Base, LOFT_FEATURES);

pub static LOFT_FEATURES: Class = table!(
    fusion,
    "LoftFeatures",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| LoftFeatures::of(o).add(&a.at(0)?).give()),
        call("createInput", &["operation"], |o, a| LoftFeatures::of(o).create_input(a.at(0)?).give()),
    ],
);

impl LoftFeatures {
    /// What happens with bodies that are there already. The sections come later.
    pub fn create_input(&self, operation: FeatureOperations) -> Result<LoftFeatureInput> {
        let input: LoftFeatureInput = self.other(Item::no_fields())?;
        input.set_field("isSolid", true)?;
        input.set_field("isClosed", false)?;
        input.set_field("loftSections", self.other::<LoftSections>(Item::list(Vec::new()))?)?;
        input.set_field("operation", operation)?;
        Ok(input)
    }

    /// Leads from section to section.
    pub fn add(&self, input: &LoftFeatureInput) -> Result<LoftFeature> {
        let component = self.component_id()?;
        let mut places = Vec::new();
        for entity in input.loft_sections()?.entities()? {
            let mut parts = outlines(&entity, component)?;
            places.extend(parts.pop());
            if !parts.is_empty() {
                return Err(self.missing("a loft section out of several areas", "feature"));
            }
        }
        let sections: Vec<Section> = places.iter().map(|(place, borders)| Section { place: *place, borders }).collect();
        let [centre_lines, rails] = input.center_line_or_rails()?.sorted()?;
        let ways = |guides: Vec<Base>| guides.iter().map(|guide| way(guide, component)).collect::<Result<Vec<_>>>();
        let (centre_lines, rails) = (ways(centre_lines)?, ways(rails)?);
        let step = Loft {
            sections: &sections,
            rails: &rails,
            centre_line: centre_lines.first().map(Vec::as_slice),
            closed: input.is_closed()?,
            solid: input.is_solid()?,
        };
        let (operation, participants) = (input.operation()?, named(input.participant_bodies()?)?);

        let app = self.app()?;
        let (feature, tools) = app.change(|session| {
            let tools = vec![session.kernel.clone().loft(&mut session.shapes, &step)?];
            let feature = apply(session, component, "Loft", &tools, operation, participants.as_deref())?;
            assumed(&step).into_iter().for_each(|shape| assume(session, shape));
            Ok((feature, tools))
        })?;
        app.keep_tools(feature, tools);
        self.other(Item::Feature(feature))
    }
}

/// Writes down that a shape follows a rule of ours which was not measured on files of Fusion.
pub(crate) fn assume(session: &mut Session, shape: &str) {
    session.report.assume(shape);
}

/// What of a loft is assumed. The module `skin` of `feature` has the rules.
fn assumed(step: &Loft) -> Vec<&'static str> {
    let points = step.sections.iter().any(|section| section.borders.is_empty());
    let mut pieces = step.sections.iter().flat_map(|section| section.borders.iter().flatten());
    let bent = pieces.any(|(_, piece)| !matches!(piece.curve, geom::Curve::Line { .. }));
    let mut counts = step.sections.iter().flat_map(|section| section.borders.first()).map(Vec::len);
    let first = counts.next();
    let rules = [
        (!step.rails.is_empty(), "a loft along rails, where Fusion is known to do more"),
        (step.centre_line.is_some(), "a loft along a centre line"),
        (step.closed, "a closed loft"),
        (step.sections.len() == 2 && bent, "a loft between two outlines of bent curves"),
        (points, "a loft that ends in a point"),
        (counts.any(|count| Some(count) != first), "a loft between outlines with different numbers of curves"),
    ];
    rules.into_iter().filter(|(used, _)| *used).map(|(_, shape)| shape).collect()
}

class!(LoftFeatureInput: Base, LOFT_FEATURE_INPUT);

pub static LOFT_FEATURE_INPUT: Class = table!(
    fusion,
    "LoftFeatureInput",
    Some(&BASE),
    &[
        get("centerLineOrRails", |o| LoftFeatureInput::of(o).center_line_or_rails().give()),
        get_set(
            "isClosed",
            |o| LoftFeatureInput::of(o).is_closed().give(),
            |o, a| LoftFeatureInput::of(o).set_is_closed(a.at(0)?),
        ),
        get_set(
            "isSolid",
            |o| LoftFeatureInput::of(o).is_solid().give(),
            |o, a| LoftFeatureInput::of(o).set_is_solid(a.at(0)?),
        ),
        get("loftSections", |o| LoftFeatureInput::of(o).loft_sections().give()),
        get_set(
            "operation",
            |o| LoftFeatureInput::of(o).operation().give(),
            |o, a| LoftFeatureInput::of(o).set_operation(a.at(0)?),
        ),
        get_set(
            "participantBodies",
            |o| LoftFeatureInput::of(o).participant_bodies().give(),
            |o, a| LoftFeatureInput::of(o).set_participant_bodies(&a.at::<Vec<BRepBody>>(0)?)
        )
    ],
);

impl LoftFeatureInput {
    /// Whether the result is a solid, not a thin surface.
    pub fn is_solid(&self) -> Result<bool> {
        self.field("isSolid")
    }

    /// Sets whether the result is a solid, not a thin surface.
    pub fn set_is_solid(&self, is_solid: bool) -> Result<()> {
        self.set_field("isSolid", is_solid)
    }

    /// What happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn operation(&self) -> Result<FeatureOperations> {
        self.field("operation")
    }

    /// Sets what happens with bodies that are there already: join, cut, common part, or a new body.
    pub fn set_operation(&self, operation: FeatureOperations) -> Result<()> {
        self.set_field("operation", operation)
    }

    /// The outlines that it leads through, in their order.
    pub fn loft_sections(&self) -> Result<LoftSections> {
        self.field("loftSections")
    }

    /// Whether the last section leads back to the first one.
    pub fn is_closed(&self) -> Result<bool> {
        self.field("isClosed")
    }

    /// Goes on from the last section to the first.
    pub fn set_is_closed(&self, is_closed: bool) -> Result<()> {
        self.set_field("isClosed", is_closed)
    }

    /// The bodies that can be changed. Without a list, all that it meets.
    pub fn participant_bodies(&self) -> Result<Option<Vec<BRepBody>>> {
        self.field("participantBodies")
    }

    /// Sets the bodies that can be changed.
    pub fn set_participant_bodies(&self, participant_bodies: &[BRepBody]) -> Result<()> {
        self.set_field("participantBodies", participant_bodies.to_vec())
    }
}

class!(LoftSections: Base, LOFT_SECTIONS);

pub static LOFT_SECTIONS: Class = table!(
    fusion,
    "LoftSections",
    Some(&BASE),
    &[call("add", &["entity"], |o, a| LoftSections::of(o).add(&a.at::<Base>(0)?).give())],
);

impl LoftSections {
    /// The next shape on the way: an area, a flat face, a path or a point.
    pub fn add(&self, entity: &impl Object) -> Result<LoftSection> {
        let section: LoftSection = self.other(Item::no_fields())?;
        section.set_entity(entity)?;
        self.list()?.borrow_mut().push(section.as_value());
        Ok(section)
    }

    fn entities(&self) -> Result<Vec<Base>> {
        self.list()?.borrow().iter().map(|value| LoftSection::take(value)?.entity()).collect()
    }
}

class!(LoftSection: Base, LOFT_SECTION);

pub static LOFT_SECTION: Class = table!(
    fusion,
    "LoftSection",
    Some(&BASE),
    &[get_set(
        "entity",
        |o| LoftSection::of(o).entity().give(),
        |o, a| LoftSection::of(o).set_entity(&a.at::<Base>(0)?),
    )],
);

impl LoftSection {
    /// The outline of this section, or the point where it ends.
    pub fn entity(&self) -> Result<Base> {
        self.field("entity")
    }

    /// Sets the outline of this section, or the point where it ends.
    pub fn set_entity(&self, entity: &impl Object) -> Result<()> {
        self.set_field("entity", entity.base().clone())
    }
}

class!(LoftFeature: Feature, LOFT_FEATURE);

pub static LOFT_FEATURE: Class = table!(fusion, "LoftFeature", Some(&FEATURE), &[]);
