// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rounded and broken edges (`design_ops.py`).

use crate::Result;
use crate::calls::*;

/// Edges as a design has them at hand.
#[derive(Clone, Copy, Debug)]
pub enum Edges<'a> {
    /// They are put into a collection first. `fillet` of the original does so only for a single edge and `chamfer` for
    /// every list; no design gives `fillet` a list.
    List(&'a [BRepEdge]),
    /// Fusion's own list, which goes on as it is.
    Collected(&'a ObjectCollection),
}

impl Edges<'_> {
    #[track_caller]
    fn collected(self, near: &Thing) -> Result<ObjectCollection> {
        match self {
            Edges::List(edges) => {
                let all = ObjectCollection::create(near)?;
                for edge in edges {
                    all.add(edge)?;
                }
                Ok(all)
            }
            Edges::Collected(all) => Ok(all.clone()),
        }
    }
}

impl Component {
    /// `fillet(edges, radius, name)`, along everything that runs on smoothly. The radius is in centimetres.
    #[track_caller]
    pub fn fillet(&self, edges: Edges, radius: f64, name: &str) -> Result<FilletFeature> {
        let features = self.features()?.fillet_features()?;
        let edges = edges.collected(self)?;
        let input = features.create_input()?;
        input.add_constant_radius_edge_set(&edges, &real(radius)?, true)?;
        let feature = features.add(&input)?;
        if !name.is_empty() {
            feature.set_name(name)?;
        }
        Ok(feature)
    }

    /// `chamfer(edges, distance, distance2, name)`: the same distance on both faces, or one for each. In centimetres.
    #[track_caller]
    pub fn chamfer(&self, edges: Edges, distance: f64, other: Option<f64>, name: &str) -> Result<ChamferFeature> {
        let features = self.features()?.chamfer_features()?;
        let edges = edges.collected(self)?;
        let input = features.create_input(&edges, true)?;
        match other {
            Some(other) => input.set_to_two_distances(&real(distance)?, &real(other)?)?,
            None => input.set_to_equal_distance(&real(distance)?)?,
        };
        let feature = features.add(&input)?;
        if !name.is_empty() {
            feature.set_name(name)?;
        }
        Ok(feature)
    }
}
