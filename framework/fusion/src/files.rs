// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::base::class;
use crate::exchange::IMPORT_OPTIONS;
use crate::table::table;
use crate::table::{Class, get};
use crate::{
    Component, DistanceUnits, Document, Error, FusionUnitsManager, Give, ImportManager, ImportOptions, Item, Object,
    ObjectCollection, Occurrence, Result, STEPImportOptions, STLExportOptions,
};
use ::body::{Body, faces};
use design::Thing;
use num::Matrix;

/// The files that a model may name. The paths are those of Windows, such as `C:\\Users\\...`.
pub trait Files {
    /// The content of a file that is imported.
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>>;

    /// Keeps a file that is exported. Where, the program decides, and the model finds it there under this path. Its
    /// folders are made if they are missing, and a file with the same path is replaced.
    fn write(&self, path: &str, bytes: &[u8]) -> std::io::Result<()>;

    /// The model asked for a file with this path and did not get it. One that lies there already is older and never
    /// counts as the result: until `write` puts one there, the model finds none, and reading it is refused with the
    /// reason. Only a program whose models read the files again has something to do here.
    fn not_made(&self, _path: &str, _reason: &str) {}
}

/// More bodies than this in one file are refused. A few parts in each other can make up millions.
const MOST: usize = 100_000;

impl ImportManager {
    /// What was made: the occurrence of the new component.
    pub fn import_to_target2(&self, import_options: &ImportOptions, target: &impl Object) -> Result<ObjectCollection> {
        let made = ObjectCollection::create()?;
        made.add(&self.import(import_options, target)?)?;
        Ok(made)
    }

    /// Puts a new component into the target. It is called as the file is, and has all bodies of the file.
    pub(crate) fn import(&self, options: &ImportOptions, target: &impl Object) -> Result<Occurrence> {
        if STEPImportOptions::cast(options).is_none() {
            return Err(self.missing("importing another file than STEP", "io"));
        }
        let parent = match Occurrence::cast(target) {
            Some(occurrence) => occurrence.component()?,
            None => Component::cast(target)
                .ok_or_else(|| Error::argument("the target of an import is a component or an occurrence"))?,
        };
        let path = options.filename()?;
        let (app, parent) = (self.app()?, parent.component_id()?);
        let bytes = app.files()?.read(&path);
        let bytes = bytes.map_err(|error| Error::refused(format!("{path} could not be read: {error}")))?;
        let occurrence = app.change(|session| {
            let in_file = |error: Error| Error { text: format!("{path}: {}", error.text), ..error };
            let bodies = bodies(&mut session.shapes, &bytes).map_err(in_file)?;
            let occurrence = session.add_new_component(parent, Matrix::IDENTITY)?;
            let component = session.occurrence(occurrence)?.component;
            session.rename(Thing::Component(component), stem(&path))?;
            for body in bodies {
                session.add_body(component, body)?;
            }
            Ok(occurrence)
        })?;
        target.base().other(Item::Occurrence(occurrence))
    }

    /// Reads a file into a document of its own. Missing here: it ends the build.
    pub fn import_to_new_document(&self, _import_options: &ImportOptions) -> Result<Document> {
        Err(self.missing("ImportManager.importToNewDocument", "io"))
    }

    /// A drawing in DXF that is to be read onto a plane. Missing here: it ends the build.
    pub fn create_dxf2_d_import_options(
        &self,
        _filename: &str,
        _planar_entity: &impl Object,
    ) -> Result<DXF2DImportOptions> {
        Err(self.missing("ImportManager.createDXF2DImportOptions", "io"))
    }
}

/// The bodies of a STEP file, each where it stands.
fn bodies(shapes: &mut ::body::Shapes, file: &[u8]) -> Result<Vec<Body>> {
    let step = io::step::read(file)?;
    if let Some((kind, count)) = step.left_out.first_key_value() {
        return Err(Error::missing(&format!("importing {count} {kind}"), "io"));
    }
    let placed = step.model.placed(MOST).ok_or_else(|| Error::limit(format!("it holds more than {MOST} bodies")))?;
    let mut bodies = Vec::new();
    for part in placed {
        let body = faces::body(shapes, part.body)?;
        bodies.push(if part.place == Matrix::IDENTITY { body } else { feature::moved(shapes, &body, &part.place)? });
    }
    Ok(bodies)
}

/// The name of a file without its folder and its ending.
fn stem(path: &str) -> &str {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(end) if end > 0 => &name[..end],
        _ => name,
    }
}

class!(DXF2DImportOptions: ImportOptions, DXF_2D_IMPORT_OPTIONS);

pub static DXF_2D_IMPORT_OPTIONS: Class = table!(
    core,
    "DXF2DImportOptions",
    Some(&IMPORT_OPTIONS),
    &[get("layers", |o| DXF2DImportOptions::of(o).layers().give())]
);

impl DXF2DImportOptions {
    /// The names of the layers that are read. Missing here: it ends the build.
    pub fn layers(&self) -> Result<Vec<String>> {
        Err(self.missing("DXF2DImportOptions.layers", "io"))
    }
}

impl STLExportOptions {
    /// Whether the file is written in the short form, not as text.
    pub fn is_binary_format(&self) -> Result<bool> {
        self.field("isBinaryFormat")
    }

    /// Sets whether the file is written in the short form, not as text.
    pub fn set_is_binary_format(&self, is_binary_format: bool) -> Result<()> {
        self.set_field("isBinaryFormat", is_binary_format)
    }

    /// How long an edge of a triangle can be, in centimetres.
    pub fn maximum_edge_length(&self) -> Result<f64> {
        self.field("maximumEdgeLength")
    }

    /// Sets how long an edge of a triangle can be, in centimetres.
    pub fn set_maximum_edge_length(&self, maximum_edge_length: f64) -> Result<()> {
        self.set_field("maximumEdgeLength", maximum_edge_length)
    }

    /// How far a triangle can lie from the surface, in centimetres.
    pub fn surface_deviation(&self) -> Result<f64> {
        self.field("surfaceDeviation")
    }

    /// Sets how far a triangle can lie from the surface, in centimetres.
    pub fn set_surface_deviation(&self, surface_deviation: f64) -> Result<()> {
        self.set_field("surfaceDeviation", surface_deviation)
    }

    /// The unit that the model has set, and before that the one of the document, as Fusion's definitions say. Fusion's
    /// files do not follow them: without a unit from the model they are in millimetres, see `export`. Where a program had
    /// set the document to inches, asking for it failed in Fusion ("unexpected document units").
    pub fn unit_type(&self) -> Result<DistanceUnits> {
        match self.field("unitType")? {
            Some(unit) => Ok(unit),
            None => self.whole::<FusionUnitsManager>()?.distance_display_units(),
        }
    }

    /// Sets the unit of the numbers in the file.
    pub fn set_unit_type(&self, unit_type: DistanceUnits) -> Result<()> {
        self.set_field("unitType", unit_type)
    }
}
