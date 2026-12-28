// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a window of Fusion shows: the camera, the views with a name, the style. A build has no window. It keeps what a
//! program sets, and says that something is missing when a program asks for what only a window could tell.

use crate::base::{class, numbers};
use crate::collection::pick;
use crate::geometry::CM;
use crate::picture::box_of_all;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{BASE, Base, Collection, Error, Give, Item, Object, Point3D, Result, Take, Value, Vector3D};
use design::{Lens, Style, ViewId, Window};
use num::Vec3;

class!(NamedViews: Base, NAMED_VIEWS);

pub static NAMED_VIEWS: Class = table!(
    core,
    "NamedViews",
    Some(&BASE),
    &[
        call("add", &["camera", "name?"], |o, a| NamedViews::of(o).add(&a.at(0)?, &a.or(1, String::new())?).give()),
        get("count", |o| NamedViews::of(o).count().give()),
        call("item", &["index"], |o, a| NamedViews::of(o).at(a.at(0)?).give()),
    ],
);

impl Collection for NamedViews {
    type Part = NamedView;

    fn count(&self) -> Result<usize> {
        self.app()?.read(|session| Ok(session.all_views().len()))
    }

    fn item(&self, index: usize) -> Result<NamedView> {
        let id = self.app()?.read(|session| pick(&session.all_views(), index))?;
        self.other(Item::View(id))
    }
}

impl NamedViews {
    /// Keeps a view under a name.
    pub fn add(&self, camera: &Camera, name: &str) -> Result<NamedView> {
        if name.is_empty() {
            return Err(self.missing("NamedViews.add without a name", "fusion"));
        }
        let camera = camera.known()?;
        let id = self.app()?.change(|session| session.add_view(name, session.window.camera.changed_by(&camera)))?;
        self.other(Item::View(id))
    }
}

class!(NamedView: Base, NAMED_VIEW);

pub static NAMED_VIEW: Class = table!(
    core,
    "NamedView",
    Some(&BASE),
    &[
        call("deleteMe", &[], |o, _| NamedView::of(o).delete_me().give()),
        get("name", |o| NamedView::of(o).name().give()),
    ],
);

impl NamedView {
    fn view_id(&self) -> Result<ViewId> {
        match self.item() {
            Item::View(id) => Ok(*id),
            _ => Err(self.strange()),
        }
    }

    /// The name of the view.
    pub fn name(&self) -> Result<String> {
        let id = self.view_id()?;
        self.app()?.read(|session| Ok(session.view(id)?.name.clone()))
    }

    /// Takes the view out of the design.
    pub fn delete_me(&self) -> Result<bool> {
        let id = self.view_id()?;
        self.app()?.change(|session| session.delete_view(id)).map(|()| true)
    }
}

class!(
    /// The window that shows the model.
    Viewport: Base, VIEWPORT
);

pub static VIEWPORT: Class = table!(
    core,
    "Viewport",
    Some(&BASE),
    &[
        get_set("camera", |o| Viewport::of(o).camera().give(), |o, a| Viewport::of(o).set_camera(&a.at(0)?)),
        call("fit", &[], |o, _| Viewport::of(o).fit().give()),
        get("height", |o| Viewport::of(o).height().give()),
        call("refresh", &[], |o, _| Viewport::of(o).refresh().give()),
        call("saveAsImageFile", &["filename", "width", "height"], |o, a| {
            Viewport::of(o).save_as_image_file(&a.at::<String>(0)?, a.at(1)?, a.at(2)?).give()
        }),
        get_set(
            "visualStyle",
            |o| Viewport::of(o).visual_style().give(),
            |o, a| Viewport::of(o).set_visual_style(a.at(0)?)
        ),
        get("width", |o| Viewport::of(o).width().give())
    ],
);

impl Viewport {
    pub(crate) fn window(&self) -> Result<Window> {
        self.app()?.read(|session| Ok(session.window))
    }

    /// A copy. The view only changes when the changed copy is set again.
    pub fn camera(&self) -> Result<Camera> {
        let seen = self.window()?.camera;
        let camera: Camera = self.other(Item::no_fields())?;
        camera.set_is_fit_view(false)?;
        camera.set_is_smooth_transition(false)?;
        camera.set_field(
            "cameraType",
            seen.lens.map(|lens| match lens {
                Lens::Flat => CameraTypes::OrthographicCameraType,
                Lens::Perspective => CameraTypes::PerspectiveCameraType,
                Lens::PerspectiveWithFlatSides => CameraTypes::PerspectiveWithOrthoFacesCameraType,
            }),
        )?;
        camera.set_field("eye", seen.eye.map(Point3D::from_mm))?;
        camera.set_field("target", seen.target.map(Point3D::from_mm))?;
        camera.set_field("upVector", seen.up.map(Vector3D::from_cm))?;
        camera.set_field("perspectiveAngle", seen.angle)?;
        camera.set_field("viewExtents", seen.height.map(|height| height / CM))?;
        camera.set_field("_width", seen.frame.map(|[width, _]| width / CM))?;
        camera.set_field("_height", seen.frame.map(|[_, height]| height / CM))?;
        Ok(camera)
    }

    /// What the camera does not know stays as it was.
    pub fn set_camera(&self, camera: &Camera) -> Result<()> {
        let (new, fit) = (camera.known()?, camera.is_fit_view()?);
        self.app()?.change(|session| {
            let camera = session.window.camera.changed_by(&new);
            session.window.camera = if fit { camera.fitted(box_of_all(session)?) } else { camera };
            Ok(())
        })
    }

    /// There is no window here that could be behind the design.
    pub fn refresh(&self) -> Result<bool> {
        Ok(true)
    }

    /// Moves the camera so that everything is seen. Where it stands then, only a window could say.
    pub fn fit(&self) -> Result<bool> {
        self.app()?.change(|session| {
            session.window.camera = session.window.camera.fitted(box_of_all(session)?);
            Ok(true)
        })
    }
}

numbers!(
    CameraTypes, CAMERA_TYPES, core {
        OrthographicCameraType = 0,
        PerspectiveCameraType = 1,
        PerspectiveWithOrthoFacesCameraType = 2,
    }
);

class!(Camera: Base, CAMERA);

pub static CAMERA: Class = table!(
    core,
    "Camera",
    Some(&BASE),
    &[
        get_set("cameraType", |o| Camera::of(o).camera_type().give(), |o, a| Camera::of(o).set_camera_type(a.at(0)?)),
        get_set("eye", |o| Camera::of(o).eye().give(), |o, a| Camera::of(o).set_eye(&a.at(0)?)),
        get_set("isFitView", |o| Camera::of(o).is_fit_view().give(), |o, a| Camera::of(o).set_is_fit_view(a.at(0)?)),
        get_set(
            "isPerspective",
            |o| Camera::of(o).is_perspective().give(),
            |o, a| Camera::of(o).set_is_perspective(a.at(0)?),
        ),
        get_set(
            "isSmoothTransition",
            |o| Camera::of(o).is_smooth_transition().give(),
            |o, a| Camera::of(o).set_is_smooth_transition(a.at(0)?),
        ),
        get_set(
            "perspectiveAngle",
            |o| Camera::of(o).perspective_angle().give(),
            |o, a| Camera::of(o).set_perspective_angle(a.at(0)?),
        ),
        call("setExtents", &["width", "height"], |o, a| Camera::of(o).set_extents(a.at(0)?, a.at(1)?).give()),
        get_set("target", |o| Camera::of(o).target().give(), |o, a| Camera::of(o).set_target(&a.at(0)?)),
        get_set("upVector", |o| Camera::of(o).up_vector().give(), |o, a| Camera::of(o).set_up_vector(&a.at(0)?)),
        get_set(
            "viewExtents",
            |o| Camera::of(o).view_extents().give(),
            |o, a| Camera::of(o).set_view_extents(a.at(0)?),
        ),
        get_set(
            "viewOrientation",
            |o| Camera::of(o).view_orientation().give(),
            |o, a| Camera::of(o).set_view_orientation(a.at(0)?)
        )
    ],
);

impl Camera {
    /// What was set, or came with the view. A build has no window, so it does not know the rest.
    fn told<T: Take>(&self, name: &str) -> Result<T> {
        let told: Option<T> = self.field(name)?;
        told.ok_or_else(|| self.missing(&format!("what Camera.{name} is before anybody sets it"), "fusion"))
    }

    /// The same for the design.
    fn known(&self) -> Result<design::Camera> {
        let lens = self.field::<Option<CameraTypes>>("cameraType")?.map(|kind| match kind {
            CameraTypes::OrthographicCameraType => Lens::Flat,
            CameraTypes::PerspectiveCameraType => Lens::Perspective,
            CameraTypes::PerspectiveWithOrthoFacesCameraType => Lens::PerspectiveWithFlatSides,
        });
        let point = |name| self.field::<Option<Point3D>>(name)?.map(|point| point.mm()).transpose();
        let (eye, target) = (point("eye")?, point("target")?);
        let length = |name| self.field::<Option<f64>>(name).map(|length| length.map(|length| length * CM));
        let up = self.field::<Option<Vector3D>>("upVector")?.map(|up| up.cm()).transpose()?;
        let orientation = self.field::<Option<ViewOrientations>>("viewOrientation")?.and_then(side_and_up);
        let side = orientation.map(|(side, _)| side).filter(|_| eye.is_none() && target.is_none());
        Ok(design::Camera {
            lens,
            eye,
            target,
            side,
            up: up.or(orientation.and_then(|(_, up)| up)),
            angle: self.field("perspectiveAngle")?,
            height: length("viewExtents")?,
            frame: length("_width")?.zip(length("_height")?).map(|(width, height)| [width, height]),
            around: None,
        })
    }

    /// Whether far things look smaller.
    pub fn camera_type(&self) -> Result<CameraTypes> {
        self.told("cameraType")
    }

    /// Sets whether far things look smaller.
    pub fn set_camera_type(&self, camera_type: CameraTypes) -> Result<()> {
        self.set_field("cameraType", camera_type)
    }

    /// From where one looks.
    pub fn eye(&self) -> Result<Point3D> {
        self.told("eye")
    }

    /// Sets from where one looks.
    pub fn set_eye(&self, eye: &Point3D) -> Result<()> {
        self.set_field("eye", eye.clone())
    }

    /// Where one looks at.
    pub fn target(&self) -> Result<Point3D> {
        self.told("target")
    }

    /// Sets where one looks at.
    pub fn set_target(&self, target: &Point3D) -> Result<()> {
        self.set_field("target", target.clone())
    }

    /// Which direction is up in the picture.
    pub fn up_vector(&self) -> Result<Vector3D> {
        self.told("upVector")
    }

    /// Sets which direction is up in the picture.
    pub fn set_up_vector(&self, up_vector: &Vector3D) -> Result<()> {
        self.set_field("upVector", up_vector.clone())
    }

    /// Whether the picture is as large as everything that is shown.
    pub fn is_fit_view(&self) -> Result<bool> {
        self.field("isFitView")
    }

    /// Sets whether the picture is as large as everything that is shown.
    pub fn set_is_fit_view(&self, is_fit_view: bool) -> Result<()> {
        self.set_field("isFitView", is_fit_view)
    }

    /// Whether the view moves there slowly.
    pub fn is_smooth_transition(&self) -> Result<bool> {
        self.field("isSmoothTransition")
    }

    /// Sets whether the view moves there slowly.
    pub fn set_is_smooth_transition(&self, is_smooth_transition: bool) -> Result<()> {
        self.set_field("isSmoothTransition", is_smooth_transition)
    }

    /// In radians.
    pub fn perspective_angle(&self) -> Result<f64> {
        self.told("perspectiveAngle")
    }

    /// Sets how wide the view is, as an angle.
    pub fn set_perspective_angle(&self, perspective_angle: f64) -> Result<()> {
        self.set_field("perspectiveAngle", perspective_angle)
    }

    /// The height that a picture without perspective shows, in centimetres. Fusion has it, its definition files do not.
    ///
    /// Measured on pictures of Fusion: two of 2560 x 1052 dots for which 26 and 23 inches were set show 26.0 and 23.0 from
    /// top to bottom (a part 41.5 inches wide takes 1678 and 1898 dots), and one for which 10 cm were set shows 100 mm. All
    /// three are wider than high; how it is in a window that is higher than wide, nobody has looked at.
    pub fn view_extents(&self) -> Result<f64> {
        self.told("viewExtents")
    }

    /// Sets how much one sees across, in centimetres.
    pub fn set_view_extents(&self, view_extents: f64) -> Result<()> {
        self.forget(&["_width", "_height"])?;
        self.set_field("viewExtents", view_extents)
    }

    /// Not a name of Fusion, but designs set it. Python keeps it on the object, where it does nothing:
    /// `cameraType` decides.
    pub fn is_perspective(&self) -> Result<bool> {
        self.field("isPerspective")
    }

    /// Sets whether far things look smaller.
    pub fn set_is_perspective(&self, is_perspective: bool) -> Result<()> {
        self.set_field("isPerspective", is_perspective)
    }

    /// The width and the height that are seen at least, in centimetres. Only a camera without perspective has them.
    pub fn set_extents(&self, width: f64, height: f64) -> Result<bool> {
        if self.camera_type()? != CameraTypes::OrthographicCameraType {
            return Err(Error::refused("Camera type must be orthographic for extents"));
        }
        self.forget(&["viewExtents"])?;
        self.set_field("_width", width)?;
        self.set_field("_height", height)?;
        Ok(true)
    }

    fn forget(&self, names: &[&'static str]) -> Result<()> {
        names.iter().try_for_each(|name| self.set_field(name, None::<f64>))
    }

    /// From which side one looks.
    pub fn view_orientation(&self) -> Result<ViewOrientations> {
        self.told("viewOrientation")
    }

    /// All but the type of the camera is forgotten.
    pub fn set_view_orientation(&self, view_orientation: ViewOrientations) -> Result<()> {
        self.forget(&["eye", "target", "upVector", "perspectiveAngle", "viewExtents", "_width", "_height"])?;
        self.set_field("viewOrientation", view_orientation)
    }
}

/// From which side a view looks, and what is up in it where that is clear. Z points up, as in a new document whose cube
/// nobody has turned.
fn side_and_up(orientation: ViewOrientations) -> Option<(Vec3, Option<Vec3>)> {
    let (side, up) = match orientation {
        ViewOrientations::ArbitraryViewOrientation => return None,
        ViewOrientations::TopViewOrientation => ([0.0, 0.0, 1.0], Some(Vec3::Y)),
        ViewOrientations::BottomViewOrientation => ([0.0, 0.0, -1.0], None),
        ViewOrientations::FrontViewOrientation => ([0.0, -1.0, 0.0], Some(Vec3::Z)),
        ViewOrientations::BackViewOrientation => ([0.0, 1.0, 0.0], Some(Vec3::Z)),
        ViewOrientations::LeftViewOrientation => ([-1.0, 0.0, 0.0], Some(Vec3::Z)),
        ViewOrientations::RightViewOrientation => ([1.0, 0.0, 0.0], Some(Vec3::Z)),
        ViewOrientations::IsoTopLeftViewOrientation => ([-1.0, -1.0, 1.0], Some(Vec3::Z)),
        ViewOrientations::IsoTopRightViewOrientation => ([1.0, -1.0, 1.0], Some(Vec3::Z)),
        ViewOrientations::IsoBottomLeftViewOrientation => ([-1.0, -1.0, -1.0], Some(Vec3::Z)),
        ViewOrientations::IsoBottomRightViewOrientation => ([1.0, -1.0, -1.0], Some(Vec3::Z)),
    };
    let [x, y, z] = side;
    Vec3::new(x, y, z).unit().map(|side| (side, up))
}

numbers!(
    ViewOrientations, VIEW_ORIENTATIONS, core {
        ArbitraryViewOrientation = 0,
        BackViewOrientation = 1,
        BottomViewOrientation = 2,
        FrontViewOrientation = 3,
        IsoBottomLeftViewOrientation = 4,
        IsoBottomRightViewOrientation = 5,
        IsoTopLeftViewOrientation = 6,
        IsoTopRightViewOrientation = 7,
        LeftViewOrientation = 8,
        RightViewOrientation = 9,
        TopViewOrientation = 10,
    }
);

impl Viewport {
    /// In dots. Known when somebody shows the design and says so.
    pub fn height(&self) -> Result<i64> {
        self.size("height").map(|[_, height]| i64::from(height))
    }

    /// In dots, as `height`.
    pub fn width(&self) -> Result<i64> {
        self.size("width").map(|[width, _]| i64::from(width))
    }

    fn size(&self, name: &str) -> Result<[u32; 2]> {
        let size = self.window()?.size;
        size.ok_or_else(|| self.missing(&format!("the {name} of a window that nobody has opened"), "fusion"))
    }

    /// How bodies are drawn: with edges, with hidden ones, or as wires.
    pub fn visual_style(&self) -> Result<VisualStyles> {
        match self.window()?.style {
            Some(Style::Shaded) => Ok(VisualStyles::ShadedVisualStyle),
            Some(Style::ShadedWithHiddenEdges) => Ok(VisualStyles::ShadedWithHiddenEdgesVisualStyle),
            Some(Style::ShadedWithEdges) => Ok(VisualStyles::ShadedWithVisibleEdgesOnlyVisualStyle),
            Some(Style::Wire) => Ok(VisualStyles::WireframeVisualStyle),
            Some(Style::WireWithHiddenEdges) => Ok(VisualStyles::WireframeWithHiddenEdgesVisualStyle),
            Some(Style::WireWithEdges) => Ok(VisualStyles::WireframeWithVisibleEdgesOnlyVisualStyle),
            None => Err(self.missing("what Viewport.visualStyle is before anybody sets it", "fusion")),
        }
    }

    /// Sets how bodies are drawn: with edges, with hidden ones, or as wires.
    pub fn set_visual_style(&self, visual_style: VisualStyles) -> Result<()> {
        let style = match visual_style {
            VisualStyles::ShadedVisualStyle => Style::Shaded,
            VisualStyles::ShadedWithHiddenEdgesVisualStyle => Style::ShadedWithHiddenEdges,
            VisualStyles::ShadedWithVisibleEdgesOnlyVisualStyle => Style::ShadedWithEdges,
            VisualStyles::WireframeVisualStyle => Style::Wire,
            VisualStyles::WireframeWithHiddenEdgesVisualStyle => Style::WireWithHiddenEdges,
            VisualStyles::WireframeWithVisibleEdgesOnlyVisualStyle => Style::WireWithEdges,
        };
        self.app()?.change(|session| {
            session.window.style = Some(style);
            Ok(())
        })
    }
}

numbers!(
    VisualStyles, VISUAL_STYLES, core {
        ShadedVisualStyle = 0,
        ShadedWithHiddenEdgesVisualStyle = 1,
        ShadedWithVisibleEdgesOnlyVisualStyle = 2,
        WireframeVisualStyle = 3,
        WireframeWithHiddenEdgesVisualStyle = 4,
        WireframeWithVisibleEdgesOnlyVisualStyle = 5,
    }
);
