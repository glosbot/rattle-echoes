// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures that lie on a plane of a component, to draw over.

use crate::node::gone;
use crate::{CanvasId, ComponentId, Session, Thing};
use geom::Frame;
use num::{Error, Result, Vec2};

/// The edges of a picture may miss a right angle by this much, in radians.
const SQUARE: f64 = 1e-6;

/// Where a picture lies on its plane, in millimetres. It can be turned, stretched and mirrored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    /// The lower left corner of the picture.
    pub corner: Vec2,
    /// From there to the lower right corner.
    pub right: Vec2,
    /// From the lower left corner to the upper left one.
    pub up: Vec2,
}

/// A picture in a component.
#[derive(Clone, Debug)]
pub struct CanvasNode {
    /// The component that it belongs to.
    pub component: ComponentId,
    /// `Canvas1`, `Canvas2`, ... until it is renamed.
    pub name: String,
    /// The file with the picture. A session does not read it, and it may be gone.
    pub file: String,
    /// The plane it lies in, with the axes of its coordinates.
    pub place: Frame,
    /// None until `Session::spread_canvas` was called.
    pub(crate) spread: Option<Spread>,
    /// In percent, from 0 for a picture that cannot be seen to 100 for one that hides what is behind it.
    pub opacity: u8,
    /// Bodies in front of it do not hide it.
    pub shown_through: bool,
    /// It can be picked with the mouse.
    pub selectable: bool,
    /// Its own switch, beside the one of its folder.
    pub visible: bool,
    /// False once it was deleted.
    pub alive: bool,
}

impl CanvasNode {
    /// Where the picture lies on its plane, or none when nobody has said it yet: how large a new picture is, is not
    /// worked out.
    pub fn spread(&self) -> Option<Spread> {
        self.spread
    }
}

impl Session {
    /// A picture from a file on this plane. At first bodies do not hide it, half of it shines through, and it cannot be
    /// picked.
    pub fn add_canvas(&mut self, component: ComponentId, place: Frame, file: &str) -> Result<CanvasId> {
        let id = CanvasId(self.canvases.len() as u32);
        let name = self.next_name(component, "Canvas")?;
        self.component_mut(component)?.canvases.push(id);
        self.canvases.push(CanvasNode {
            component,
            name,
            file: file.to_string(),
            place,
            spread: None,
            opacity: 50,
            shown_through: true,
            selectable: false,
            visible: true,
            alive: true,
        });
        self.enter_history(Thing::Canvas(id));
        Ok(id)
    }

    /// A picture.
    pub fn canvas(&self, id: CanvasId) -> Result<&CanvasNode> {
        let node = self.canvases.get(id.0 as usize);
        node.filter(|node| node.alive).ok_or_else(|| gone(node.is_some(), "canvas"))
    }

    /// The same to change it: `Session::spread_canvas` says where it lies.
    pub fn canvas_mut(&mut self, id: CanvasId) -> Result<&mut CanvasNode> {
        self.canvas(id)?;
        Ok(&mut self.canvases[id.0 as usize])
    }

    /// Lays a picture down on its plane. Refused when it would have no width or height, or lose its right angles.
    pub fn spread_canvas(&mut self, id: CanvasId, spread: Spread) -> Result<()> {
        let Spread { corner, right, up } = spread;
        let size = right.length() * up.length();
        if !(size > 0.0 && size.is_finite() && corner.length().is_finite()) {
            return Err(Error::refused("a picture needs a width and a height"));
        }
        if right.dot(up).abs() > SQUARE * size {
            return Err(Error::refused("the X and Y axes of a picture must be perpendicular"));
        }
        self.canvas_mut(id)?.spread = Some(spread);
        Ok(())
    }
}
