// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From where one looks at a body to draw it.

use body::Look;
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};

/// The place of a view: one looks against the z axis of its frame, x points to the right and y up on the paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The plane of the drawing. Its origin comes to the point (0, 0) of the drawing.
    pub place: Frame,
    /// `None`: from far away, as technical drawings do. Otherwise in perspective, by an eye this many millimetres above
    /// the origin along z; what lies in the plane keeps its size.
    pub eye: Option<f64>,
}

impl View {
    /// A view from far away onto the plane of a frame.
    pub fn onto(place: Frame) -> View {
        View { place, eye: None }
    }

    /// Looks along y: x to the right, z up.
    pub fn front() -> View {
        View::axes(Vec3::X, Vec3::Z)
    }

    /// Looks against y, from behind the front view.
    pub fn back() -> View {
        View::axes(-Vec3::X, Vec3::Z)
    }

    /// Looks down: x to the right, y up.
    pub fn top() -> View {
        View::axes(Vec3::X, Vec3::Y)
    }

    /// Looks up from below: x to the right, y down.
    pub fn bottom() -> View {
        View::axes(Vec3::X, -Vec3::Y)
    }

    /// Looks along x, from the left of the front view.
    pub fn left() -> View {
        View::axes(-Vec3::Y, Vec3::Z)
    }

    /// Looks against x, from the right of the front view.
    pub fn right() -> View {
        View::axes(Vec3::Y, Vec3::Z)
    }

    /// The isometric view from the front, the right and above: all three axes of space have the same length, and z goes up.
    pub fn isometric() -> View {
        let half = 0.5f64.sqrt();
        let x = Vec3::new(half, half, 0.0);
        let z = Vec3::new(1.0, -1.0, 1.0) / 3f64.sqrt();
        View::onto(Frame { origin: Vec3::ZERO, x, y: z.cross(x), z })
    }

    /// Looks in a direction, with `up` going up on the paper as far as the right angle allows. An argument when one of
    /// them has no length or both run along each other.
    pub fn along(direction: Vec3, up: Vec3) -> Result<View> {
        let frame = Frame::new(Vec3::ZERO, -direction, up.cross(-direction));
        let frame = frame.ok_or_else(|| Error::argument("a view needs a direction, and another one that goes up"))?;
        Ok(View::onto(frame))
    }

    /// In perspective, from an eye to the point at which it looks. That point comes to (0, 0).
    pub fn from_eye(eye: Vec3, at: Vec3, up: Vec3) -> Result<View> {
        let View { place, .. } = View::along(at - eye, up)?;
        Ok(View { place: Frame { origin: at, ..place }, eye: Some((eye - at).length()) })
    }

    /// The same view with another point at (0, 0).
    pub fn at(self, origin: Vec3) -> View {
        View { place: Frame { origin, ..self.place }, ..self }
    }

    /// How one looks at the bodies, for [`body::silhouette`].
    pub fn look(&self) -> Look {
        match self.eye {
            None => Look::Along(-self.place.z),
            Some(far) => Look::From(self.place.origin + self.place.z * far),
        }
    }

    /// Where a point of space comes to on the drawing. Its z is the height above the plane of the view.
    pub fn point(&self, p: Vec3) -> Vec3 {
        let local = self.place.local(p);
        match self.eye {
            None => local,
            Some(far) => {
                let share = far / (far - local.z);
                Vec3::new(local.x * share, local.y * share, local.z)
            }
        }
    }

    /// Where a curve of space comes to on the drawing, in the plane z = 0: one piece, several lines when it is seen from
    /// its side and turns back, none when it is seen from its end. Exact, as [`Look::throw`] says.
    pub fn flat(&self, curve: &Segment) -> Result<Vec<Segment>> {
        self.look().throw(&self.place, curve)
    }

    /// Refuses a frame that is none and an eye that is not above the plane.
    pub fn check(&self) -> Result<()> {
        self.place.check().map_err(Error::argument)?;
        match self.eye {
            Some(far) if !(far > 0.0 && far.is_finite()) => {
                Err(Error::argument("the eye of a view stands above its plane"))
            }
            _ => Ok(()),
        }
    }

    fn axes(x: Vec3, y: Vec3) -> View {
        View::onto(Frame { origin: Vec3::ZERO, x, y, z: x.cross(y) })
    }
}
