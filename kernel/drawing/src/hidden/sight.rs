// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines of sight: how points of space come to the drawing, and which of two lies nearer to the viewer.

use crate::View;
use num::Vec3;

/// A view, ready for many questions. The z of a point on the drawing is its height above the plane of the view.
#[derive(Clone, Copy)]
pub(super) struct Sight {
    pub view: View,
}

impl Sight {
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.view.point(p)
    }

    /// How the point on the drawing moves when p moves this way.
    pub fn way(&self, p: Vec3, way: Vec3) -> Vec3 {
        let place = &self.view.place;
        let way = Vec3::new(way.dot(place.x), way.dot(place.y), way.dot(place.z));
        match self.view.eye {
            None => way,
            Some(far) => {
                let at = place.local(p);
                let share = far / (far - at.z);
                let more = share * way.z / (far - at.z);
                Vec3::new(way.x * share + at.x * more, way.y * share + at.y * more, way.z)
            }
        }
    }

    /// From a point to the viewer, of length 1.
    pub fn towards(&self, p: Vec3) -> Vec3 {
        let place = &self.view.place;
        match self.view.eye {
            None => place.z,
            Some(far) => (place.origin + place.z * far - p).unit().unwrap_or(place.z),
        }
    }

    /// A number that grows towards the viewer and that changes evenly over a flat face on the drawing.
    pub fn nearness(&self, height: f64) -> f64 {
        match self.view.eye {
            None => height,
            Some(far) => 1.0 / (far - height),
        }
    }

    /// The height with this nearness.
    pub fn height(&self, nearness: f64) -> f64 {
        match self.view.eye {
            None => nearness,
            Some(far) => far - 1.0 / nearness,
        }
    }

    /// The point of space that lies at this place of the drawing, at this height.
    pub fn back(&self, x: f64, y: f64, height: f64) -> Vec3 {
        let share = self.view.eye.map_or(1.0, |far| (far - height) / far);
        self.view.place.point(Vec3::new(x * share, y * share, height))
    }
}
