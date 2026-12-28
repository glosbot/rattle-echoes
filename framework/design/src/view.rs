// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How a design is looked at, and the views that got a name. A session opens no window: it keeps what was asked for, and
//! what only a window could work out is not known.

use crate::Session;
use num::{Error, Result, Vec3};

/// The number of a view. It is never given to another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ViewId(pub u32);

/// How depth is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lens {
    /// What is far away is as large as what is near.
    Flat,
    /// What is far away is smaller.
    Perspective,
    /// As `Perspective`, but `Flat` when one of the six sides is seen straight on.
    PerspectiveWithFlatSides,
}

/// A look at the design, in millimetres and in the coordinates of the root. None stands for what is not known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    /// How depth is shown.
    pub lens: Option<Lens>,
    /// Where the eye is. Not known when all of the design is to be seen, however large it is.
    pub eye: Option<Vec3>,
    /// The point it looks at.
    pub target: Option<Vec3>,
    /// From the design towards the eye, when only this is known and not where the eye is.
    pub side: Option<Vec3>,
    /// What is up in the picture.
    pub up: Option<Vec3>,
    /// The angle of the view in radians, for a lens with perspective.
    pub angle: Option<f64>,
    /// The height that is seen, for a flat lens. The shape of the window says how much that is in width.
    pub height: Option<f64>,
    /// The width and the height that are seen at least, for a flat lens. A window of another shape shows more. It says the
    /// same as `height` in another way, so only one of them is known at a time.
    pub frame: Option<[f64; 2]>,
    /// The corners of the box that is to be seen whole, after a fit. How near that brings the eye is for the window to say.
    pub around: Option<[Vec3; 2]>,
}

/// How bodies are drawn: with shaded faces or as wires, and which edges are drawn with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Faces without edges.
    Shaded,
    /// Faces with all edges, those behind them too.
    ShadedWithHiddenEdges,
    /// Faces with the edges in front.
    ShadedWithEdges,
    /// All edges, and no faces.
    Wire,
    /// Edges, those behind faces drawn in another way.
    WireWithHiddenEdges,
    /// Edges, but not those behind faces.
    WireWithEdges,
}

/// What is known of the window in which a design is seen, if there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    /// From where the design is seen.
    pub camera: Camera,
    /// None until somebody sets it.
    pub style: Option<Style>,
    /// The width and the height in dots. Whoever shows the design has to say it; a build alone has none.
    pub size: Option<[u32; 2]>,
}

impl Camera {
    /// This camera with all that is known of another one in place of its own.
    pub fn changed_by(&self, new: &Camera) -> Camera {
        let moved = new.eye.is_some() || new.target.is_some();
        let sized = new.side.is_some() || new.height.is_some() || new.frame.is_some();
        Camera {
            lens: new.lens.or(self.lens),
            eye: new.eye.or(self.eye.filter(|_| new.side.is_none())),
            target: new.target.or(self.target.filter(|_| new.side.is_none())),
            side: new.side.or(self.side.filter(|_| !moved)),
            up: new.up.or(self.up),
            angle: new.angle.or(self.angle),
            height: new.height.or(self.height.filter(|_| !sized)),
            frame: new.frame.or(self.frame.filter(|_| !sized)),
            around: new.around.or(self.around.filter(|_| new.height.is_none() && new.frame.is_none())),
        }
    }

    /// This camera moved until all of the design is seen, which is the box `around` if somebody knows it. Where the eye is
    /// then, is not known.
    pub fn fitted(&self, around: Option<[Vec3; 2]>) -> Camera {
        let between = self.eye.zip(self.target).and_then(|(eye, target)| (eye - target).unit());
        Camera { eye: None, target: None, height: None, frame: None, side: between.or(self.side), around, ..*self }
    }
}

/// A view that got a name.
#[derive(Clone, Debug)]
pub struct ViewNode {
    /// No two views have the same.
    pub name: String,
    /// What it shows.
    pub camera: Camera,
    /// False once it was deleted.
    pub alive: bool,
}

impl Session {
    /// Keeps a view under a name. Refused when another one has it. Views are in no history.
    pub fn add_view(&mut self, name: &str, camera: Camera) -> Result<ViewId> {
        if name.is_empty() || self.views.iter().any(|view| view.alive && view.name == name) {
            return Err(Error::refused(format!("a view needs a name of its own, not '{name}'")));
        }
        self.views.push(ViewNode { name: name.to_string(), camera, alive: true });
        Ok(ViewId((self.views.len() - 1) as u32))
    }

    /// The views that were not deleted, in the order in which they were made.
    pub fn all_views(&self) -> Vec<ViewId> {
        (0..self.views.len() as u32).map(ViewId).filter(|id| self.view(*id).is_ok()).collect()
    }

    /// A view that got a name.
    pub fn view(&self, id: ViewId) -> Result<&ViewNode> {
        let node = self.views.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| crate::node::gone(node.is_some(), "view"))
    }

    /// Takes a view away. Its name can be given again.
    pub fn delete_view(&mut self, id: ViewId) -> Result<()> {
        self.view(id)?;
        self.views[id.0 as usize].alive = false;
        Ok(())
    }
}
