// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! One design: components, occurrences, bodies, sketches, parameters, history, joints. Lengths are in millimetres.

mod canvas;
mod construction;
mod doubt;
mod formula;
mod history;
mod joint;
mod joint_list;
mod kernel;
mod look;
mod marker;
mod node;
mod occurrence;
mod parameter;
mod report;
mod rule;
mod session;
mod snapshot;
mod thing;
mod view;

pub use canvas::{CanvasNode, Spread};
pub use construction::{axis_across, axis_of_planes, offset_plane, plane_at_angle, plane_on_path, plane_through};
pub use formula::{Kind, Unit, convert};
pub use history::{Entry, Group, GroupId};
pub use joint::{Joint, Motion, MotionKind, poses};
pub use joint_list::JointNode;
pub use kernel::{Kernel, Rattle};
pub use look::{Dress, Seen, Wearer};
pub use material::By;
pub use node::{
    AreaId, AxisNode, BodyNode, ComponentNode, FeatureNode, Folders, Health, Intent, PlaneNode, PointNode, SketchNode,
};
pub use occurrence::{OccurrenceNode, inverse};
pub use parameter::{Input, ParameterId, ParameterNode};
pub use report::Report;
pub use rule::{Rules, SketchDimension};
pub use session::{Session, UnitFrom};
pub use snapshot::SnapshotNode;
pub use thing::{
    Attribute, AxisId, Bearer, BodyId, CanvasId, ComponentId, FeatureId, JointId, OccurrenceId, PlaneId, PointId,
    SketchId, SnapshotId, Thing,
};
pub use view::{Camera, Lens, Style, ViewId, ViewNode, Window};
