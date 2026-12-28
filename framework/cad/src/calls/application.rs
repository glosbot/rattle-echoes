// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The program, its open document, and lists that a model makes.

use crate::calls::*;
use crate::{Place, Result};

/// `adsk.doEvents()`: lets Fusion draw and answer clicks during a long build. The object only says who answers.
#[track_caller]
pub fn do_events(near: &Thing) -> Result<()> {
    near.ask(How::Make, "adsk", "doEvents", Vec::new(), Place::here())
}

classes! {
    Application: Thing {
        read active_product "activeProduct" -> Product;
        read active_viewport "activeViewport" -> Viewport;
        /// The one running Fusion.
        make get "get"() -> Application;
        read import_manager "importManager" -> ImportManager;
        /// A line for the log of the build.
        call log "log"(message: &str);
        read material_libraries "materialLibraries" -> MaterialLibraries;
        read measure_manager "measureManager" -> MeasureManager;
        read user_interface "userInterface" -> UserInterface;
    }

    Documents: Thing {
        call add "add"(
            document_type: DocumentTypes,
            visible: Option<bool>,
            options: Option<&NamedValues>,
        ) -> Document;
        read count "count" -> usize;
        call item "item"(index: usize) -> Document;
    }

    NamedValues: Thing {}

    Document: Thing {
        read name "name" -> String;
        set set_name "name"(name: &str);
    }

    Product: Thing {
        read named_views "namedViews" -> NamedViews;
        read parent_document "parentDocument" -> Document;
        read units_manager "unitsManager" -> UnitsManager;
    }

    FusionUnitsManager: UnitsManager {
        read distance_display_units "distanceDisplayUnits" -> DistanceUnits;
        set set_distance_display_units "distanceDisplayUnits"(distance_display_units: DistanceUnits);
    }

    NamedViews: Thing {
        call add "add"(camera: &Camera, name: Option<&str>) -> NamedView;
        read count "count" -> usize;
        call item "item"(index: usize) -> NamedView;
    }

    NamedView: Thing {
        call delete_me "deleteMe"() -> bool;
        read name "name" -> String;
    }

    /// The window that shows the model.
    Viewport: Thing {
        /// A copy. The view only changes when the changed copy is set again.
        read camera "camera" -> Camera;
        set set_camera "camera"(camera: &Camera);
        /// Moves the camera so that everything is seen.
        call fit "fit"() -> bool;
        read height "height" -> i64;
        /// True when it was drawn.
        call refresh "refresh"() -> bool;
        /// A picture of the design, this many dots wide and high.
        call save_as_image_file "saveAsImageFile"(filename: &str, width: i64, height: i64) -> bool;
        read width "width" -> i64;
    }

    Camera: Thing {
        read camera_type "cameraType" -> CameraTypes;
        set set_camera_type "cameraType"(camera_type: CameraTypes);
        read eye "eye" -> Point3D;
        set set_eye "eye"(eye: &Point3D);
        read is_fit_view "isFitView" -> bool;
        set set_is_fit_view "isFitView"(is_fit_view: bool);
        read is_smooth_transition "isSmoothTransition" -> bool;
        set set_is_smooth_transition "isSmoothTransition"(is_smooth_transition: bool);
        /// In radians.
        read perspective_angle "perspectiveAngle" -> f64;
        set set_perspective_angle "perspectiveAngle"(perspective_angle: f64);
        read target "target" -> Point3D;
        set set_target "target"(target: &Point3D);
        read up_vector "upVector" -> Vector3D;
        set set_up_vector "upVector"(up_vector: &Vector3D);
        /// The height that the picture shows, in centimetres. Fusion has it, its definition files do not.
        read view_extents "viewExtents" -> f64;
        set set_view_extents "viewExtents"(view_extents: f64);
    }

    UserInterface: Thing {
        /// Fusion waits for a click here. Nobody clicks in a build, so the text goes into the report.
        call message_box "messageBox"(
            text: &str,
            title: Option<&str>,
            buttons: Option<MessageBoxButtonTypes>,
            icon: Option<MessageBoxIconTypes>,
        ) -> DialogResults;
    }

    /// A list that is made by the model. It is no plain Python list: see `Take` for lists.
    ObjectCollection: Thing {
        /// True when it was added.
        call add "add"(item: &dyn Pass) -> bool;
        each bodies "items" -> Vec<BRepBody>;
        /// `item` of a collection that holds bodies.
        call body "item"(index: usize) -> BRepBody;
        read count "count" -> usize;
        make create "create"() -> ObjectCollection;
        each edges "items" -> Vec<BRepEdge>;
        call item "item"(index: usize) -> Thing;
    }
}
