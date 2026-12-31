// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Planes and axes as the settings of many steps name them.

use crate::{Setting, Work};
use feature::Axis;
use geom::Frame;
use num::{Error, Result, Vec3};

/// The plane x-y, x-z or y-z. The normals are z, -y and x, so that the first axis goes to the right and the second one up
/// when one looks against the normal.
pub(super) fn plane(word: &str) -> Frame {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    match word {
        "xz" => Frame { origin: Vec3::ZERO, x, y: z, z: -y },
        "yz" => Frame { origin: Vec3::ZERO, x: y, y: z, z: x },
        _ => Frame::WORLD,
    }
}

/// The settings of a step that lies on a plane: a main one, or a flat face of a body, and a height above it.
pub(super) fn plane_settings() -> [Setting; 3] {
    [
        Setting::choice("plane", "Plane", &["xy", "xz", "yz"]),
        Setting::new("face", "Face instead of the plane", crate::Kind::Faces).or(""),
        Setting::length("height", "Height above it", 0.0),
    ]
}

/// The plane that these settings mean. On a face the origin is the nearest point to the origin of the design, and x the
/// direction of x of the design as far as it lies in the face, or that of y where it stands across it.
pub(super) fn plane_of(work: &Work) -> Result<Frame> {
    let faces = work.faces("face")?;
    let frame = match &faces[..] {
        [] => plane(work.text("plane")?),
        [(body, face)] => on_face(work, body, *face)?,
        _ => return Err(Error::refused("the face for the plane is in several pieces, or several were chosen")),
    };
    Ok(Frame { origin: frame.origin + frame.z * work.number("height")?, ..frame })
}

/// The plane of a flat face, its z out of the body.
pub(super) fn on_face(work: &Work, body: &crate::Named, face: u32) -> Result<Frame> {
    let face = &body.topology.faces[face as usize];
    let geom::Surface::Plane { frame } = &work.shapes.surfaces[face.surface as usize] else {
        return Err(Error::refused("the face for the plane is not flat"));
    };
    let z = if face.reversed { -frame.z } else { frame.z };
    let across = |v: Vec3| v - z * v.dot(z);
    let x = if across(Vec3::X).length() > 1e-6 { across(Vec3::X) } else { across(Vec3::Y) };
    let origin = z * frame.origin.dot(z);
    Frame::new(origin, z, x).ok_or_else(|| Error::broken("a plane without a direction"))
}

/// The settings for an axis: one of the three directions through a point.
pub(super) fn axis_settings() -> [Setting; 4] {
    [
        Setting::choice("axis", "Direction of the axis", &["z", "x", "y"]),
        Setting::length("around x", "Axis through x", 0.0),
        Setting::length("around y", "Axis through y", 0.0),
        Setting::length("around z", "Axis through z", 0.0),
    ]
}

/// The axis that these settings mean.
pub(super) fn axis_of(work: &Work) -> Result<Axis> {
    let origin = Vec3::new(work.number("around x")?, work.number("around y")?, work.number("around z")?);
    Ok(Axis { origin, direction: direction(work.text("axis")?) })
}

pub(super) fn direction(word: &str) -> Vec3 {
    match word {
        "x" => Vec3::X,
        "y" => Vec3::Y,
        _ => Vec3::Z,
    }
}

/// The settings for a point.
pub(super) fn point_settings() -> [Setting; 3] {
    [Setting::length("x", "x", 0.0), Setting::length("y", "y", 0.0), Setting::length("z", "z", 0.0)]
}

/// The point that these settings mean.
pub(super) fn point_of(work: &Work) -> Result<Vec3> {
    Ok(Vec3::new(work.number("x")?, work.number("y")?, work.number("z")?))
}

/// An operation with more settings.
pub(super) fn with_all(
    mut operation: crate::Operation,
    settings: impl IntoIterator<Item = Setting>,
) -> crate::Operation {
    operation.settings.extend(settings);
    operation
}
