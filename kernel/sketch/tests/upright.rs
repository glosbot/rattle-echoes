// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which way the axes of a sketch run on a plane that was made. First the planes that a file of Fusion shows, then
//! those for which the rule is only assumed.

use geom::Frame;
use num::Vec3;
use sketch::upright;

const LEVEL: Frame = Frame::WORLD;
/// The plane x = 0 as Fusion has it: x runs along -z and y along y.
const ACROSS: Frame = Frame { origin: Vec3::ZERO, x: Vec3 { x: 0.0, y: 0.0, z: -1.0 }, y: Vec3::Y, z: Vec3::X };
/// The plane y = 0 as Fusion has it: x runs along x and y along -z.
const FRONT: Frame = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3 { x: 0.0, y: 0.0, z: -1.0 }, z: Vec3::Y };

/// A frame turned right-handed around an axis through the origin.
fn turned(frame: Frame, axis: Vec3, degrees: f64) -> Frame {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turn = |v: Vec3| v * cos + axis.cross(v) * sin + axis * (axis.dot(v) * (1.0 - cos));
    Frame { origin: turn(frame.origin), x: turn(frame.x), y: turn(frame.y), z: turn(frame.z) }
}

#[track_caller]
fn runs(frame: Frame, x: Vec3, y: Vec3) {
    let found = upright(frame);
    assert!((found.x - x).length() < 1e-12 && (found.y - y).length() < 1e-12, "{found:?} and not {x:?}, {y:?}");
    assert_eq!((found.origin, found.z), (frame.origin, frame.z));
    assert_eq!(upright(found), found);
}

/// The plane z = 0 turned over around x and around y, as files show it with texts, and the plane x = 0 turned by 75 and
/// by 85 degrees around z, as others show it with windows.
#[test]
fn the_axes_are_those_of_files_that_fusion_wrote() {
    for axis in [Vec3::X, Vec3::Y] {
        runs(turned(LEVEL, axis, 180.0), -Vec3::X, Vec3::Y);
    }
    for degrees in [75.0f64, 85.0] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        runs(turned(ACROSS, Vec3::Z, degrees), Vec3::Z, Vec3::new(sin, -cos, 0.0));
    }
}

/// No file shows these. The planes z = 0 and x = 0 keep their own axes, so a turn by nothing changes nothing there. The
/// plane y = 0 does not.
#[test]
fn on_other_planes_the_axes_are_assumed() {
    runs(LEVEL, Vec3::X, Vec3::Y);
    runs(ACROSS, -Vec3::Z, Vec3::Y);
    let (sin, cos) = 30f64.to_radians().sin_cos();
    runs(turned(ACROSS, Vec3::Z, 30.0), -Vec3::Z, Vec3::new(-sin, cos, 0.0));
    runs(FRONT, -Vec3::X, Vec3::Z);
    // Halfway y has two components of the same size, and rounding must not choose between them.
    let half = 0.5f64.sqrt();
    runs(turned(ACROSS, Vec3::Z, 45.0), -Vec3::Z, Vec3::new(-half, half, 0.0));
    runs(turned(LEVEL, Vec3::X, -45.0), -Vec3::X, Vec3::new(0.0, -half, half));
}
