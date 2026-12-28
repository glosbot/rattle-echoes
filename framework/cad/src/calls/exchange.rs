// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Files that go in and out, and pictures on a plane.

use crate::calls::*;

classes! {
    /// Pictures that lie on a plane of the model, to draw over.
    Canvases: Thing {
        call add "add"(input: &CanvasInput) -> Canvas;
        call create_input "createInput"(image_filename: &str, planar_entity: &dyn Pass) -> CanvasInput;
    }

    CanvasInput: Thing {
        read is_displayed_through "isDisplayedThrough" -> bool;
        set set_is_displayed_through "isDisplayedThrough"(is_displayed_through: bool);
        read is_selectable "isSelectable" -> bool;
        set set_is_selectable "isSelectable"(is_selectable: bool);
        read opacity "opacity" -> i64;
        set set_opacity "opacity"(opacity: i64);
    }

    Canvas: Thing {
        read is_displayed_through "isDisplayedThrough" -> bool;
        read is_selectable "isSelectable" -> bool;
        set set_is_selectable "isSelectable"(is_selectable: bool);
        read name "name" -> String;
        set set_name "name"(name: &str);
        read opacity "opacity" -> i64;
        read plane "plane" -> Plane;
        read transform "transform" -> Matrix2D;
        set set_transform "transform"(transform: &Matrix2D);
    }

    ImportManager: Thing {
        call create_step_import_options "createSTEPImportOptions"(filename: &str) -> STEPImportOptions;
        call import_to_target "importToTarget"(import_options: &ImportOptions, target: &dyn Pass) -> bool;
        call import_to_target2 "importToTarget2"(
            import_options: &ImportOptions,
            target: &dyn Pass,
        ) -> ObjectCollection;
    }

    ImportOptions: Thing {}

    STEPImportOptions: ImportOptions {}

    ExportManager: Thing {
        call create_step_export_options "createSTEPExportOptions"(
            filename: &str,
            geometry: Option<&dyn Pass>,
        ) -> STEPExportOptions;
        call create_stl_export_options "createSTLExportOptions"(
            geometry: &dyn Pass,
            filename: Option<&str>,
        ) -> STLExportOptions;
        /// True when the file was written.
        call execute "execute"(export_options: &ExportOptions) -> bool;
    }

    ExportOptions: Thing {
        /// The body, occurrence or component to write. None stands for the whole design.
        read geometry "geometry" -> Option<Thing>;
        set set_geometry "geometry"(geometry: &dyn Pass);
    }

    STEPExportOptions: ExportOptions {}

    STLExportOptions: ExportOptions {
        read mesh_refinement "meshRefinement" -> MeshRefinementSettings;
        set set_mesh_refinement "meshRefinement"(mesh_refinement: MeshRefinementSettings);
        /// Nothing is ever sent from here.
        read send_to_print_utility "sendToPrintUtility" -> bool;
        set set_send_to_print_utility "sendToPrintUtility"(send_to_print_utility: bool);
    }

    DXF2DImportOptions: ImportOptions {
        read layers "layers" -> Vec<String>;
    }
}
