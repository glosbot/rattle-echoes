// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Extrusions (`design_ops.py`).

use crate::Result;
use crate::calls::*;

/// What an extrusion does with the bodies that are there, and what it is called.
#[derive(Clone, Copy, Debug)]
pub struct Extrude<'a> {
    name: &'a str,
    operation: FeatureOperations,
    bodies: Bodies<'a>,
}

/// The bodies that an extrusion may change.
#[derive(Clone, Copy, Debug)]
enum Bodies<'a> {
    /// Without any, Fusion changes all that are visible.
    List(&'a [BRepBody]),
    Collected(&'a ObjectCollection),
}

impl<'a> Extrude<'a> {
    /// Any operation. An empty name leaves Fusion's.
    pub fn new(name: &'a str, operation: FeatureOperations) -> Extrude<'a> {
        Extrude { name, operation, bodies: Bodies::List(&[]) }
    }

    /// Makes a body of its own.
    pub fn body(name: &'a str) -> Extrude<'a> {
        Extrude::new(name, FeatureOperations::NewBodyFeatureOperation)
    }

    /// Grows together with what it touches.
    pub fn join(name: &'a str) -> Extrude<'a> {
        Extrude::new(name, FeatureOperations::JoinFeatureOperation)
    }

    /// Takes away.
    pub fn cut(name: &'a str) -> Extrude<'a> {
        Extrude::new(name, FeatureOperations::CutFeatureOperation)
    }

    /// Only these bodies are changed. Without any, Fusion changes all that are visible.
    pub fn within(self, bodies: &'a [BRepBody]) -> Extrude<'a> {
        Extrude { bodies: Bodies::List(bodies), ..self }
    }

    /// The same for bodies that the original has in one of Fusion's lists. It reads the list again for each extrusion.
    pub fn within_collected(self, bodies: &'a ObjectCollection) -> Extrude<'a> {
        Extrude { bodies: Bodies::Collected(bodies), ..self }
    }

    #[track_caller]
    fn make(&self, features: &ExtrudeFeatures, input: &ExtrudeFeatureInput) -> Result<ExtrudeFeature> {
        match self.bodies {
            Bodies::List([]) => {}
            Bodies::List(bodies) => input.set_participant_bodies(bodies)?,
            Bodies::Collected(list) => {
                if list.count()? > 0 {
                    let mut bodies = Vec::new();
                    for i in 0..list.count()? {
                        bodies.push(BRepBody::wrap(list.item(i)?));
                    }
                    input.set_participant_bodies(&bodies)?;
                }
            }
        }
        let feature = features.add(input)?;
        if !self.name.is_empty() {
            feature.set_name(self.name)?;
        }
        Ok(feature)
    }
}

impl Component {
    /// `extrude(profile, distance, name, operation, participant_bodies)`, also `extrude_cut` and `extrude_join`. The
    /// distance is in centimetres; below zero it goes against the direction of the sketch.
    #[track_caller]
    pub fn extrude(&self, profile: &dyn Pass, distance: f64, how: Extrude) -> Result<ExtrudeFeature> {
        let features = self.features()?.extrude_features()?;
        let input = features.create_input(profile, how.operation)?;
        input.set_distance_extent(false, &real(distance)?)?;
        how.make(&features, &input)
    }

    /// `extrude_mm(profile, distance, name, operation, participant_bodies)`
    #[track_caller]
    pub fn extrude_mm(&self, profile: &dyn Pass, distance: f64, how: Extrude) -> Result<ExtrudeFeature> {
        self.extrude(profile, mm(distance), how)
    }

    /// `extrude_cut_two_sides(profile, distance, name, participant_bodies, taper_angle_deg)`: takes away on both sides of
    /// the sketch, on each as far as the distance.
    #[track_caller]
    pub fn cut_two_sides(
        &self,
        profile: &dyn Pass,
        distance: f64,
        taper_degrees: f64,
        name: &str,
        bodies: &[BRepBody],
    ) -> Result<ExtrudeFeature> {
        let how = Extrude::cut(name).within(bodies);
        let features = self.features()?.extrude_features()?;
        let input = features.create_input(profile, how.operation)?;
        input.set_symmetric_extent(&real(distance)?, false, None)?;
        if taper_degrees != 0.0 {
            // The original's own pi, so that the angle is the same to the last digit.
            #[allow(clippy::approx_constant)]
            let radians = taper_degrees * (3.14159265359 / 180.0);
            input.set_taper_angle(&real(radians)?)?;
        }
        how.make(&features, &input)
    }
}
