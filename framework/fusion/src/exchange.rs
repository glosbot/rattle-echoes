// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::{class, numbers};
use crate::export::with_ending;
use crate::table::table;
use crate::table::{Class, call, get_set, number};
use crate::{BASE, Base, Error, Give, Item, Object, Result, Take, Value};
use num::Fault;

class!(ImportManager: Base, IMPORT_MANAGER);

pub static IMPORT_MANAGER: Class = table!(
    core,
    "ImportManager",
    Some(&BASE),
    &[
        call("createDXF2DImportOptions", &["filename", "planarEntity"], |o, a| ImportManager::of(o)
            .create_dxf2_d_import_options(&a.at::<String>(0)?, &a.at::<Base>(1)?)
            .give()),
        call("createSTEPImportOptions", &["filename"], |o, a| {
            ImportManager::of(o).create_step_import_options(&a.at::<String>(0)?).give()
        }),
        call("importToNewDocument", &["importOptions"], |o, a| ImportManager::of(o)
            .import_to_new_document(&a.at(0)?)
            .give()),
        call("importToTarget", &["importOptions", "target"], |o, a| {
            ImportManager::of(o).import_to_target(&a.at(0)?, &a.at::<Base>(1)?).give()
        }),
        call("importToTarget2", &["importOptions", "target"], |o, a| ImportManager::of(o)
            .import_to_target2(&a.at(0)?, &a.at::<Base>(1)?)
            .give())
    ],
);

impl ImportManager {
    /// A STEP file that is to be read.
    pub fn create_step_import_options(&self, filename: &str) -> Result<STEPImportOptions> {
        let input: STEPImportOptions = self.other(Item::no_fields())?;
        input.set_field("filename", filename)?;
        Ok(input)
    }

    /// True when the file was read; an error says why it was not.
    pub fn import_to_target(&self, import_options: &ImportOptions, target: &impl Object) -> Result<bool> {
        self.import(import_options, target).map(|_| true)
    }
}

class!(ImportOptions: Base, IMPORT_OPTIONS);

pub static IMPORT_OPTIONS: Class = table!(
    core,
    "ImportOptions",
    Some(&BASE),
    &[get_set(
        "filename",
        |o| ImportOptions::of(o).filename().give(),
        |o, a| ImportOptions::of(o).set_filename(&a.at::<String>(0)?),
    )],
);

impl ImportOptions {
    /// The file, with its folder.
    pub fn filename(&self) -> Result<String> {
        self.field("filename")
    }

    /// Sets the file, with its folder.
    pub fn set_filename(&self, filename: &str) -> Result<()> {
        self.set_field("filename", filename)
    }
}

class!(STEPImportOptions: ImportOptions, STEP_IMPORT_OPTIONS);

pub static STEP_IMPORT_OPTIONS: Class = table!(core, "STEPImportOptions", Some(&IMPORT_OPTIONS), &[]);

class!(ExportManager: Base, EXPORT_MANAGER);

pub static EXPORT_MANAGER: Class = table!(
    fusion,
    "ExportManager",
    Some(&BASE),
    &[
        call("createFusionArchiveExportOptions", &["filename", "geometry?"], |o, a| {
            ExportManager::of(o)
                .create_fusion_archive_export_options(&a.at::<String>(0)?, a.option::<Base>(1)?.as_ref())
                .give()
        }),
        call("createSTEPExportOptions", &["filename", "geometry?"], |o, a| {
            ExportManager::of(o).create_step_export_options(&a.at::<String>(0)?, a.option::<Base>(1)?.as_ref()).give()
        }),
        call("createSTLExportOptions", &["geometry", "filename?"], |o, a| {
            ExportManager::of(o).create_stl_export_options(&a.at::<Base>(0)?, &a.or(1, String::new())?).give()
        }),
        call("createC3MFExportOptions", &["geometry", "filename?"], |o, a| {
            ExportManager::of(o).create_c3_mf_export_options(&a.at::<Base>(0)?, &a.or(1, String::new())?).give()
        }),
        call("execute", &["exportOptions"], |o, a| ExportManager::of(o).execute(&a.at(0)?).give()),
    ],
);

impl ExportManager {
    /// A STEP file that is to be written. Without `geometry`, of the whole design.
    pub fn create_step_export_options(&self, filename: &str, geometry: Option<&Base>) -> Result<STEPExportOptions> {
        let input: STEPExportOptions = self.other(Item::no_fields())?;
        input.set_field("filename", filename)?;
        input.set_field("geometry", geometry.cloned())?;
        Ok(input)
    }

    /// An STL file that is to be written.
    pub fn create_stl_export_options(&self, geometry: &impl Object, filename: &str) -> Result<STLExportOptions> {
        let input: STLExportOptions = self.other(Item::no_fields())?;
        input.set_geometry(geometry)?;
        input.set_filename(filename)?;
        input.set_is_binary_format(true)?;
        input.set_mesh_refinement(MeshRefinementSettings::MeshRefinementMedium)?;
        Ok(input)
    }

    /// A 3MF file that is to be written.
    pub fn create_c3_mf_export_options(&self, geometry: &impl Object, filename: &str) -> Result<C3MFExportOptions> {
        let input: C3MFExportOptions = self.other(Item::no_fields())?;
        input.set_geometry(geometry)?;
        input.set_filename(filename)?;
        input.set_mesh_refinement(MeshRefinementSettings::MeshRefinementMedium)?;
        Ok(input)
    }

    /// A file in Fusion's own form that is to be written.
    pub fn create_fusion_archive_export_options(
        &self,
        filename: &str,
        _geometry: Option<&Base>,
    ) -> Result<FusionArchiveExportOptions> {
        let app = self.app()?;
        let path = with_ending(filename.to_string(), &[".f3d", ".f3z"]);
        let text = format!(
            "{path} cannot be written: Fusion's archive is Autodesk's closed format, which only Fusion writes. A STEP file \
             has the same bodies"
        );
        let error = app.note(Error { fault: Fault::Missing, text, case: None });
        app.not_made(&path, &error);
        Err(error)
    }
}

class!(ExportOptions: Base, EXPORT_OPTIONS);

pub static EXPORT_OPTIONS: Class = table!(
    fusion,
    "ExportOptions",
    Some(&BASE),
    &[
        get_set(
            "filename",
            |o| ExportOptions::of(o).filename().give(),
            |o, a| ExportOptions::of(o).set_filename(&a.at::<String>(0)?),
        ),
        get_set(
            "geometry",
            |o| ExportOptions::of(o).geometry().give(),
            |o, a| ExportOptions::of(o).set_geometry(&a.at::<Base>(0)?),
        ),
    ],
);

impl ExportOptions {
    /// The file, with its folder.
    pub fn filename(&self) -> Result<String> {
        self.field("filename")
    }

    /// Sets the file, with its folder.
    pub fn set_filename(&self, filename: &str) -> Result<()> {
        self.set_field("filename", filename)
    }

    /// The body, occurrence or component to write. None stands for the whole design.
    pub fn geometry(&self) -> Result<Option<Base>> {
        self.field("geometry")
    }

    /// Sets what is written: a body, an occurrence or a component.
    pub fn set_geometry(&self, geometry: &impl Object) -> Result<()> {
        self.set_field("geometry", geometry.base().clone())
    }
}

class!(STEPExportOptions: ExportOptions, STEP_EXPORT_OPTIONS);

pub static STEP_EXPORT_OPTIONS: Class = table!(fusion, "STEPExportOptions", Some(&EXPORT_OPTIONS), &[]);

class!(STLExportOptions: ExportOptions, STL_EXPORT_OPTIONS);

pub static STL_EXPORT_OPTIONS: Class = table!(
    fusion,
    "STLExportOptions",
    Some(&EXPORT_OPTIONS),
    &[
        get_set(
            "isBinaryFormat",
            |o| STLExportOptions::of(o).is_binary_format().give(),
            |o, a| STLExportOptions::of(o).set_is_binary_format(a.at(0)?)
        ),
        get_set(
            "maximumEdgeLength",
            |o| STLExportOptions::of(o).maximum_edge_length().give(),
            |o, a| STLExportOptions::of(o).set_maximum_edge_length(a.at(0)?)
        ),
        get_set(
            "meshRefinement",
            |o| STLExportOptions::of(o).mesh_refinement().give(),
            |o, a| STLExportOptions::of(o).set_mesh_refinement(a.at(0)?),
        ),
        get_set(
            "sendToPrintUtility",
            |o| STLExportOptions::of(o).send_to_print_utility().give(),
            |o, a| STLExportOptions::of(o).set_send_to_print_utility(a.at(0)?),
        ),
        get_set(
            "surfaceDeviation",
            |o| STLExportOptions::of(o).surface_deviation().give(),
            |o, a| STLExportOptions::of(o).set_surface_deviation(a.at(0)?)
        ),
        get_set(
            "unitType",
            |o| STLExportOptions::of(o).unit_type().give(),
            |o, a| STLExportOptions::of(o).set_unit_type(a.at(0)?)
        )
    ],
);

impl STLExportOptions {
    /// All of Fusion's settings are coarser than the triangles that are written, so none of them changes a file.
    pub fn mesh_refinement(&self) -> Result<MeshRefinementSettings> {
        self.field("meshRefinement")
    }

    /// Sets how fine the triangles are.
    pub fn set_mesh_refinement(&self, mesh_refinement: MeshRefinementSettings) -> Result<()> {
        self.set_field("meshRefinement", mesh_refinement)
    }

    /// Nothing is ever sent from here.
    pub fn send_to_print_utility(&self) -> Result<bool> {
        self.field("sendToPrintUtility")
    }

    /// Sets whether another program is started with the file.
    pub fn set_send_to_print_utility(&self, send_to_print_utility: bool) -> Result<()> {
        self.set_field("sendToPrintUtility", send_to_print_utility)
    }
}

class!(C3MFExportOptions: ExportOptions, C3MF_EXPORT_OPTIONS);

pub static C3MF_EXPORT_OPTIONS: Class = table!(
    fusion,
    "C3MFExportOptions",
    Some(&EXPORT_OPTIONS),
    &[
        get_set(
            "meshRefinement",
            |o| C3MFExportOptions::of(o).mesh_refinement().give(),
            |o, a| C3MFExportOptions::of(o).set_mesh_refinement(a.at(0)?),
        ),
        get_set(
            "sendToPrintUtility",
            |o| C3MFExportOptions::of(o).send_to_print_utility().give(),
            |o, a| C3MFExportOptions::of(o).set_send_to_print_utility(a.at(0)?),
        ),
    ],
);

impl C3MFExportOptions {
    /// As with STL, none of Fusion's settings changes a file.
    pub fn mesh_refinement(&self) -> Result<MeshRefinementSettings> {
        self.field("meshRefinement")
    }

    /// Sets how fine the triangles are.
    pub fn set_mesh_refinement(&self, mesh_refinement: MeshRefinementSettings) -> Result<()> {
        self.set_field("meshRefinement", mesh_refinement)
    }

    /// Nothing is ever sent from here.
    pub fn send_to_print_utility(&self) -> Result<bool> {
        self.field("sendToPrintUtility")
    }

    /// Sets whether another program is started with the file.
    pub fn set_send_to_print_utility(&self, send_to_print_utility: bool) -> Result<()> {
        self.set_field("sendToPrintUtility", send_to_print_utility)
    }
}

numbers!(
    MeshRefinementSettings, MESH_REFINEMENT_SETTINGS, fusion {
        MeshRefinementHigh = 0,
        MeshRefinementMedium = 1,
        MeshRefinementLow = 2,
        MeshRefinementCustom = 3,
    }
);

class!(FusionArchiveExportOptions: ExportOptions, FUSION_ARCHIVE_EXPORT_OPTIONS);

pub static FUSION_ARCHIVE_EXPORT_OPTIONS: Class =
    table!(fusion, "FusionArchiveExportOptions", Some(&EXPORT_OPTIONS), &[]);
