// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures on planes, and a few more functions of a component.

use crate::base::class;
use crate::collection::pick;
use crate::entity::flat;
use crate::geometry::CM;
use crate::table::table;
use crate::table::{Class, call, get, get_set};
use crate::{
    BASE, Base, BaseComponent, Collection, Component, ConstructionAxes, Error, Give, Item, Matrix2D, Matrix3D, Object,
    OccurrenceList, Plane, Result,
};
use design::{CanvasId, CanvasNode, Session, Spread};
use num::{Matrix, Vec2, Vec3};

impl BaseComponent {
    /// The pictures that lie in it for drawing over.
    pub fn canvases(&self) -> Result<Canvases> {
        self.same()
    }

    /// Its axes for help.
    pub fn construction_axes(&self) -> Result<ConstructionAxes> {
        self.same()
    }

    /// The places of a component that stand directly in this one.
    pub fn occurrences_by_component(&self, component: &Component) -> Result<OccurrenceList> {
        let (id, wanted) = (self.component_id()?, component.component_id()?);
        let paths = self.app()?.read(|session| {
            let mut paths = Vec::new();
            for occurrence in &session.component(id)?.occurrences {
                if session.occurrence(*occurrence)?.component == wanted {
                    paths.push(vec![*occurrence]);
                }
            }
            Ok(paths)
        })?;
        OccurrenceList::along(self, &paths)
    }
}

class!(
    /// Pictures that lie on a plane of the model, to draw over.
    Canvases: Base, CANVASES
);

pub static CANVASES: Class = table!(
    fusion,
    "Canvases",
    Some(&BASE),
    &[
        call("add", &["input"], |o, a| Canvases::of(o).add(&a.at(0)?).give()),
        get("count", |o| Canvases::of(o).count().give()),
        call("createInput", &["imageFilename", "planarEntity"], |o, a| Canvases::of(o)
            .create_input(&a.at::<String>(0)?, &a.at::<Base>(1)?)
            .give()),
        call("item", &["index"], |o, a| Canvases::of(o).at(a.at(0)?).give()),
    ]
);

impl Collection for Canvases {
    type Part = Canvas;

    fn count(&self) -> Result<usize> {
        let component = self.component_id()?;
        self.app()?.read(|session| Ok(session.component(component)?.canvases.len()))
    }

    fn item(&self, index: usize) -> Result<Canvas> {
        let component = self.component_id()?;
        let id = self.app()?.read(|session| pick(&session.component(component)?.canvases, index))?;
        self.other(Item::Canvas(id))
    }
}

impl Canvases {
    /// What a picture needs before `add` puts it on the plane.
    pub fn create_input(&self, image_filename: &str, planar_entity: &impl Object) -> Result<CanvasInput> {
        let input: CanvasInput = self.other(Item::no_fields())?;
        input.set_image_filename(image_filename)?;
        input.set_planar_entity(planar_entity)?;
        input.set_opacity(50)?;
        input.set_is_displayed_through(true)?;
        input.set_is_selectable(false)?;
        Ok(input)
    }

    /// The file must be there. Where the picture lies on the plane has to be said with `Canvas.transform`: how large
    /// Fusion makes a new one is not known.
    pub fn add(&self, input: &CanvasInput) -> Result<Canvas> {
        let component = self.component_id()?;
        let place = flat(&input.planar_entity()?, component);
        let (app, file) = (self.app()?, input.image_filename()?);
        let picture = app.files()?.read(&file);
        let picture =
            picture.map_err(|error| app.note(Error::refused(format!("{file} could not be read: {error}"))))?;
        if !STARTS.iter().any(|start| picture.starts_with(start)) {
            return Err(app.note(Error::refused(format!("{file} is no PNG, JPEG or TIFF picture"))));
        }
        let (opacity, through) = (input.opacity()?, input.is_displayed_through()?);
        let selectable = input.is_selectable()?;
        let id = app.change(|session| {
            let id = session.add_canvas(component, place?, &file)?;
            let node = session.canvas_mut(id)?;
            node.opacity = percent(opacity);
            (node.shown_through, node.selectable) = (through, selectable);
            Ok(id)
        })?;
        self.other(Item::Canvas(id))
    }
}

/// How the files begin that Fusion takes: PNG, JPEG, and TIFF of both kinds.
const STARTS: [&[u8]; 4] = [b"\x89PNG", b"\xff\xd8\xff", b"II*\0", b"MM\0*"];

/// The nearest number from 0 to 100, as in Fusion.
fn percent(opacity: i64) -> u8 {
    opacity.clamp(0, 100) as u8
}

class!(CanvasInput: Base, CANVAS_INPUT);

pub static CANVAS_INPUT: Class = table!(
    fusion,
    "CanvasInput",
    Some(&BASE),
    &[
        get_set(
            "imageFilename",
            |o| CanvasInput::of(o).image_filename().give(),
            |o, a| CanvasInput::of(o).set_image_filename(&a.at::<String>(0)?)
        ),
        get_set(
            "isDisplayedThrough",
            |o| CanvasInput::of(o).is_displayed_through().give(),
            |o, a| CanvasInput::of(o).set_is_displayed_through(a.at(0)?)
        ),
        get_set(
            "isSelectable",
            |o| CanvasInput::of(o).is_selectable().give(),
            |o, a| CanvasInput::of(o).set_is_selectable(a.at(0)?)
        ),
        get_set("opacity", |o| CanvasInput::of(o).opacity().give(), |o, a| CanvasInput::of(o).set_opacity(a.at(0)?)),
        get_set(
            "planarEntity",
            |o| CanvasInput::of(o).planar_entity().give(),
            |o, a| CanvasInput::of(o).set_planar_entity(&a.at::<Base>(0)?)
        )
    ]
);

impl CanvasInput {
    /// Whether the picture shines through what lies in front of it.
    pub fn is_displayed_through(&self) -> Result<bool> {
        self.field("isDisplayedThrough")
    }

    /// Sets whether the picture shines through what lies in front of it.
    pub fn set_is_displayed_through(&self, is_displayed_through: bool) -> Result<()> {
        self.set_field("isDisplayedThrough", is_displayed_through)
    }

    /// Whether it can be chosen with the mouse.
    pub fn is_selectable(&self) -> Result<bool> {
        self.field("isSelectable")
    }

    /// Sets whether it can be chosen with the mouse.
    pub fn set_is_selectable(&self, is_selectable: bool) -> Result<()> {
        self.set_field("isSelectable", is_selectable)
    }

    /// How much of the picture covers what lies behind, from 0 to 100.
    pub fn opacity(&self) -> Result<i64> {
        self.field("opacity")
    }

    /// Sets how much of the picture covers what lies behind, from 0 to 100.
    pub fn set_opacity(&self, opacity: i64) -> Result<()> {
        self.set_field("opacity", opacity)
    }

    /// The file of the picture.
    pub fn image_filename(&self) -> Result<String> {
        self.field("imageFilename")
    }

    /// Sets the file of the picture.
    pub fn set_image_filename(&self, image_filename: &str) -> Result<()> {
        self.set_field("imageFilename", image_filename)
    }

    /// The plane or the flat face that the picture lies on.
    pub fn planar_entity(&self) -> Result<Base> {
        self.field("planarEntity")
    }

    /// Sets the plane or the flat face that the picture lies on.
    pub fn set_planar_entity(&self, planar_entity: &impl Object) -> Result<()> {
        self.set_field("planarEntity", planar_entity.base().clone())
    }
}

class!(Canvas: Base, CANVAS);

pub static CANVAS: Class = table!(
    fusion,
    "Canvas",
    Some(&BASE),
    &[
        call("deleteMe", &[], |o, _| Canvas::of(o).delete_me().give()),
        get("isDisplayedThrough", |o| Canvas::of(o).is_displayed_through().give()),
        get_set(
            "isSelectable",
            |o| Canvas::of(o).is_selectable().give(),
            |o, a| Canvas::of(o).set_is_selectable(a.at(0)?)
        ),
        get_set("name", |o| Canvas::of(o).name().give(), |o, a| Canvas::of(o).set_name(&a.at::<String>(0)?)),
        get("opacity", |o| Canvas::of(o).opacity().give()),
        get("plane", |o| Canvas::of(o).plane().give()),
        get_set("transform", |o| Canvas::of(o).transform().give(), |o, a| Canvas::of(o).set_transform(&a.at(0)?))
    ]
);

impl Canvas {
    fn node<T>(&self, look: impl FnOnce(&CanvasNode) -> T) -> Result<T> {
        let id = self.canvas_id()?;
        self.app()?.read(|session| session.canvas(id).map(look))
    }

    fn change(&self, change: impl FnOnce(&mut Session, CanvasId) -> Result<()>) -> Result<()> {
        let id = self.canvas_id()?;
        self.app()?.change(|session| change(session, id))
    }

    fn canvas_id(&self) -> Result<CanvasId> {
        match self.item() {
            Item::Canvas(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    /// Whether the picture shines through what lies in front of it.
    pub fn is_displayed_through(&self) -> Result<bool> {
        self.node(|node| node.shown_through)
    }

    /// Whether it can be chosen with the mouse.
    pub fn is_selectable(&self) -> Result<bool> {
        self.node(|node| node.selectable)
    }

    /// Sets whether it can be chosen with the mouse.
    pub fn set_is_selectable(&self, is_selectable: bool) -> Result<()> {
        self.change(|session, id| {
            session.canvas_mut(id)?.selectable = is_selectable;
            Ok(())
        })
    }

    /// Its name, as the browser shows it.
    pub fn name(&self) -> Result<String> {
        self.thing_name()
    }

    /// Sets its name, as the browser shows it.
    pub fn set_name(&self, name: &str) -> Result<()> {
        self.rename(name)
    }

    /// How much of the picture covers what lies behind, from 0 to 100.
    pub fn opacity(&self) -> Result<i64> {
        self.node(|node| i64::from(node.opacity))
    }

    /// The plane that the picture was put on. Where it lies there, `transform` says.
    pub fn plane(&self) -> Result<Plane> {
        self.not_through("Canvas.plane")?;
        self.node(|node| Plane::on(node.place))
    }

    /// Where the square from (0, 0) to (1, 1) goes that Fusion takes the picture for, in centimetres on the plane.
    pub fn transform(&self) -> Result<Matrix2D> {
        let Some(Spread { corner, right, up }) = self.node(|node| node.spread())? else {
            return Err(self.missing("Canvas.transform before it was set", "fusion"));
        };
        let [x, y, origin] = [right, up, corner].map(|v| Vec3::new(v.x / CM, v.y / CM, 0.0));
        Ok(Matrix2D::of(&Base::free::<Matrix2D>(Matrix3D::from_cm(Matrix { x, y, z: Vec3::Z, origin }).item().clone())))
    }

    /// Sets where the picture lies in its plane and how large it is.
    pub fn set_transform(&self, transform: &Matrix2D) -> Result<()> {
        let Matrix { x, y, origin, .. } = Matrix3D::of(transform.base()).matrix()?;
        let [right, up, corner] = [x, y, origin].map(|v| Vec2::new(v.x * CM, v.y * CM));
        self.change(|session, id| session.spread_canvas(id, Spread { corner, right, up }))
    }

    /// Takes it out of the design.
    pub fn delete_me(&self) -> Result<bool> {
        self.delete()
    }
}
