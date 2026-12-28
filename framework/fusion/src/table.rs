// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Fusion's functions by Fusion's names. Each class has a table with one row per name, beside its functions.

use crate::{App, Args, Base, Value};
use num::{Error, Result};

/// A class or an enumeration.
pub struct Class {
    /// `core` or `fusion`
    pub module: &'static str,
    /// As Fusion spells it.
    pub name: &'static str,
    /// The class that it is a kind of.
    pub parent: Option<&'static Class>,
    /// Its own functions. Those of its parent stand there.
    pub rows: &'static [Row],
}

/// One function, property or value.
pub struct Row {
    /// As Fusion spells it.
    pub name: &'static str,
    /// What happens when it is used.
    pub does: Does,
}

type Get = fn(&Base) -> Result<Value>;
type Set = fn(&Base, &Args) -> Result<()>;
type Call = fn(&Base, &Args) -> Result<Value>;
type CallClass = fn(&'static Class, &App, &Args) -> Result<Value>;

/// Parameters have Fusion's names. A `?` at the end marks one that may be left out.
pub enum Does {
    /// A property that can only be read.
    Get(Get),
    /// A property that can be read and set.
    GetSet(Get, Set),
    /// A function, with the names of its parameters.
    Call(&'static [&'static str], Call),
    /// Called on the class itself, like `Point3D.create`.
    CallClass(&'static [&'static str], CallClass),
    /// One value of an enumeration.
    Number(i64),
}

/// A property that can only be read.
pub const fn get(name: &'static str, get: Get) -> Row {
    Row { name, does: Does::Get(get) }
}

/// A property that can be set. The new value is argument 0.
pub const fn get_set(name: &'static str, get: Get, set: Set) -> Row {
    Row { name, does: Does::GetSet(get, set) }
}

/// A function of an object.
pub const fn call(name: &'static str, parameters: &'static [&'static str], call: Call) -> Row {
    Row { name, does: Does::Call(parameters, call) }
}

/// A function of the class itself.
pub const fn call_class(name: &'static str, parameters: &'static [&'static str], call: CallClass) -> Row {
    Row { name, does: Does::CallClass(parameters, call) }
}

/// One value of an enumeration.
pub const fn number(name: &'static str, number: i64) -> Row {
    Row { name, does: Does::Number(number) }
}

/// A table is written as a value and not made by a function: only then do its rows live as long as the program, for
/// Rattle as well as for Rust.
macro_rules! table {
    ($module:ident, $name:expr, $parent:expr, $rows:expr $(,)?) => {
        $crate::table::Class { module: stringify!($module), name: $name, parent: $parent, rows: $rows }
    };
}
pub(crate) use table;

impl PartialEq for Class {
    fn eq(&self, other: &Class) -> bool {
        self.name == other.name && self.module == other.module
    }
}

impl Class {
    /// Whether it is this class or a kind of it.
    pub fn is_a(&self, class: &Class) -> bool {
        self == class || self.parent.is_some_and(|parent| parent.is_a(class))
    }

    /// For example `adsk::fusion::Sketch`.
    pub fn type_name(&self) -> String {
        format!("adsk::{}::{}", self.module, self.name)
    }

    /// The row of a name, also of one that a class above brings.
    pub fn row(&self, name: &str) -> Option<&'static Row> {
        self.rows.iter().find(|row| row.name == name).or_else(|| self.parent?.row(name))
    }
}

/// `object.name`
pub fn get_property(object: &Base, name: &str) -> Result<Value> {
    note(
        object,
        match object.class().row(name).map(|row| &row.does) {
            Some(Does::Get(get) | Does::GetSet(get, _)) => get(object),
            Some(_) => Err(Error::name(format!("{}.{name} is a function: it must be called", object.class().name))),
            None => Err(unknown(object.class(), name)),
        },
    )
}

/// `object.name = value`
pub fn set_property(object: &Base, name: &str, value: &Value) -> Result<()> {
    note(
        object,
        match object.class().row(name).map(|row| &row.does) {
            Some(Does::GetSet(_, set)) => object.check_home(value).and_then(|()| set(object, &Args(vec![Some(value)]))),
            Some(_) => Err(Error::name(format!("{}.{name} has no setter here", object.class().name))),
            None => Err(unknown(object.class(), name)),
        },
    )
}

/// `object.name(values, named=...)`
pub fn call_method(object: &Base, name: &str, values: &[Value], named: &[(&str, Value)]) -> Result<Value> {
    let class = object.class();
    note(
        object,
        match class.row(name).map(|row| &row.does) {
            Some(Does::Call(parameters, call)) => {
                let args = arguments(class, name, parameters, values, named);
                args.and_then(|args| {
                    args.0.iter().flatten().try_for_each(|value| object.check_home(value))?;
                    call(object, &args)
                })
            }
            Some(Does::CallClass(parameters, call)) => arguments(class, name, parameters, values, named)
                .and_then(|args| call(class, &object.app()?.active(), &args)),
            Some(_) => Err(Error::argument(format!("{}.{name} is no function", class.name))),
            None => Err(unknown(class, name)),
        },
    )
}

/// `Class.name(values, named=...)`. What it gives belongs to the document in front.
pub fn call_static(
    app: &App,
    class: &'static Class,
    name: &str,
    values: &[Value],
    named: &[(&str, Value)],
) -> Result<Value> {
    let done = match class.row(name).map(|row| &row.does) {
        Some(Does::CallClass(parameters, call)) => {
            arguments(class, name, parameters, values, named).and_then(|args| call(class, &app.active(), &args))
        }
        Some(_) => Err(Error::argument(format!("{}.{name} needs an object", class.name))),
        None => Err(unknown(class, name)),
    };
    done.map_err(|error| app.note(error))
}

/// `Enumeration.name`
pub fn constant(class: &Class, name: &str) -> Result<Value> {
    match class.row(name).map(|row| &row.does) {
        Some(Does::Number(number)) => Ok(Value::Int(*number)),
        _ => Err(unknown(class, name)),
    }
}

/// `adsk.core.Name` or `adsk.fusion.Name`
pub fn class(module: &str, name: &str) -> Option<&'static Class> {
    CLASSES.iter().find(|class| class.module == module && class.name == name).copied()
}

fn unknown(class: &Class, name: &str) -> Error {
    Error::name(format!("'{}' object has no attribute '{name}'", class.name))
}

fn note<T>(object: &Base, done: Result<T>) -> Result<T> {
    done.map_err(|error| match object.app() {
        Ok(app) => app.note(error),
        Err(_) => error,
    })
}

/// Puts the arguments into the order of the parameters.
fn arguments<'a>(
    class: &Class,
    name: &str,
    parameters: &[&str],
    values: &'a [Value],
    named: &'a [(&str, Value)],
) -> Result<Args<'a>> {
    let wrong = |text: String| Err(Error::argument(format!("{}.{name}(): {text}", class.name)));
    if values.len() > parameters.len() {
        return wrong(format!("{} arguments were given, it takes {}", values.len(), parameters.len()));
    }
    let mut found: Vec<Option<&Value>> = values.iter().map(Some).collect();
    found.resize(parameters.len(), None);
    for (word, value) in named {
        match parameters.iter().position(|p| p.trim_end_matches('?') == *word) {
            None => return wrong(format!("there is no argument '{word}'")),
            Some(i) if found[i].is_some() => {
                return wrong(format!("the argument '{word}' was given twice"));
            }
            Some(i) => found[i] = Some(value),
        }
    }
    for (parameter, value) in parameters.iter().zip(&found) {
        if value.is_none() && !parameter.ends_with('?') {
            return wrong(format!("the argument '{parameter}' is missing"));
        }
    }
    Ok(Args(found))
}

/// All classes and enumerations.
pub static CLASSES: &[&Class] = &[
    &crate::BASE,
    &crate::application::ADSK,
    &crate::application::APPLICATION,
    &crate::application::DIALOG_RESULTS,
    &crate::application::FUSION_UNITS_MANAGER,
    &crate::application::LOG_LEVELS,
    &crate::application::LOG_TYPES,
    &crate::application::MESSAGE_BOX_BUTTON_TYPES,
    &crate::application::MESSAGE_BOX_ICON_TYPES,
    &crate::application::PRODUCT,
    &crate::application::USER_INTERFACE,
    &crate::bodies::BREP_BODIES,
    &crate::bodies::BREP_BODY,
    &crate::bodies::BREP_LUMP,
    &crate::bodies::BREP_LUMPS,
    &crate::bodies::PHYSICAL_PROPERTIES,
    &crate::bodies::POINT_CONTAINMENT,
    &crate::collection::OBJECT_COLLECTION,
    &crate::co_edge::BREP_CO_EDGE,
    &crate::co_edge::BREP_CO_EDGES,
    &crate::combine::BASE_FEATURE,
    &crate::combine::BASE_FEATURES,
    &crate::combine::BOSS_FEATURE,
    &crate::combine::COMBINE_FEATURE,
    &crate::combine::COMBINE_FEATURES,
    &crate::combine::COMBINE_FEATURE_INPUT,
    &crate::copies::COPY_PASTE_BODIES,
    &crate::copies::COPY_PASTE_BODY,
    &crate::combine::MIRROR_FEATURE,
    &crate::combine::MIRROR_FEATURES,
    &crate::combine::MIRROR_FEATURE_INPUT,
    &crate::moves::MOVE_FEATURE,
    &crate::moves::MOVE_FEATURES,
    &crate::moves::MOVE_FEATURE_INPUT,
    &crate::moves::REMOVE_FEATURE,
    &crate::moves::REMOVE_FEATURES,
    &crate::moves::SCALE_FEATURE,
    &crate::moves::SCALE_FEATURES,
    &crate::moves::SCALE_FEATURE_INPUT,
    &crate::split::SPLIT_BODY_FEATURE,
    &crate::split::SPLIT_BODY_FEATURES,
    &crate::split::SPLIT_BODY_FEATURE_INPUT,
    &crate::component::BASE_COMPONENT,
    &crate::component::COMPONENT,
    &crate::component::COMPONENTS,
    &crate::component::OCCURRENCE,
    &crate::component::OCCURRENCES,
    &crate::component::OCCURRENCE_LIST,
    &crate::construction::CONSTRUCTION_AXIS,
    &crate::construction::CONSTRUCTION_PLANE,
    &crate::construction::CONSTRUCTION_PLANES,
    &crate::construction::CONSTRUCTION_PLANE_INPUT,
    &crate::construction::CONSTRUCTION_POINT,
    &crate::curve::ARC_3D,
    &crate::curve::CIRCLE_3D,
    &crate::curve::CURVE_3D,
    &crate::curve::CURVE_3D_TYPES,
    &crate::curve::ELLIPSE_3D,
    &crate::curve::ELLIPTICAL_ARC_3D,
    &crate::curve::LINE_3D,
    &crate::curve::NURBS_CURVE_3D,
    &crate::edge_feature::CHAMFER_FEATURE,
    &crate::edge_feature::CHAMFER_FEATURES,
    &crate::edge_feature::CHAMFER_FEATURE_INPUT,
    &crate::edge_feature::CONSTANT_RADIUS_FILLET_EDGE_SET_INPUT,
    &crate::edge_feature::FILLET_EDGE_SET_INPUT,
    &crate::edge_feature::FILLET_EDGE_SET_INPUTS,
    &crate::edge_feature::FILLET_FEATURE,
    &crate::edge_feature::FILLET_FEATURES,
    &crate::edge_feature::FILLET_FEATURE_INPUT,
    &crate::exchange::C3MF_EXPORT_OPTIONS,
    &crate::exchange::EXPORT_MANAGER,
    &crate::exchange::EXPORT_OPTIONS,
    &crate::exchange::FUSION_ARCHIVE_EXPORT_OPTIONS,
    &crate::exchange::IMPORT_MANAGER,
    &crate::exchange::IMPORT_OPTIONS,
    &crate::exchange::MESH_REFINEMENT_SETTINGS,
    &crate::exchange::STEP_EXPORT_OPTIONS,
    &crate::exchange::STEP_IMPORT_OPTIONS,
    &crate::exchange::STL_EXPORT_OPTIONS,
    &crate::extrude::EXTRUDE_FEATURE,
    &crate::extrude::EXTRUDE_FEATURES,
    &crate::extrude::EXTRUDE_FEATURE_INPUT,
    &crate::face::BREP_EDGE,
    &crate::face::BREP_EDGES,
    &crate::face::BREP_FACE,
    &crate::face::BREP_FACES,
    &crate::face::BREP_LOOP,
    &crate::face::BREP_LOOPS,
    &crate::face::BREP_VERTEX,
    &crate::feature::CHAINED_CURVE_OPTIONS,
    &crate::feature::EXTENT_DIRECTIONS,
    &crate::feature::FEATURE,
    &crate::feature::FEATURES,
    &crate::feature::FEATURE_HEALTH_STATES,
    &crate::feature::FEATURE_OPERATIONS,
    &crate::geometry::BOUNDING_BOX_3D,
    &crate::geometry::MATRIX_3D,
    &crate::geometry::ORIENTED_BOUNDING_BOX_3D,
    &crate::geometry::POINT_2D,
    &crate::geometry::POINT_3D,
    &crate::geometry::VECTOR_3D,
    &crate::interference::INTERFERENCE_INPUT,
    &crate::interference::INTERFERENCE_RESULT,
    &crate::interference::INTERFERENCE_RESULTS,
    &crate::joint::AS_BUILT_JOINT,
    &crate::joint::AS_BUILT_JOINTS,
    &crate::joint::AS_BUILT_JOINT_INPUT,
    &crate::joint::AS_BUILT_JOINT_LIST,
    &crate::joint::JOINT_GEOMETRY,
    &crate::look::APPEARANCE,
    &crate::look::APPEARANCES,
    &crate::look::COLOR,
    &crate::look::MATERIAL_LIBRARIES,
    &crate::look::MATERIAL_LIBRARY,
    &crate::pattern::CIRCULAR_PATTERN_FEATURE,
    &crate::pattern::CIRCULAR_PATTERN_FEATURES,
    &crate::pattern::CIRCULAR_PATTERN_FEATURE_INPUT,
    &crate::pattern::PATTERN_DISTANCE_TYPE,
    &crate::pattern::RECTANGULAR_PATTERN_FEATURE,
    &crate::pattern::RECTANGULAR_PATTERN_FEATURES,
    &crate::pattern::RECTANGULAR_PATTERN_FEATURE_INPUT,
    &crate::product::ATTRIBUTE,
    &crate::product::ATTRIBUTES,
    &crate::product::DESIGN,
    &crate::product::DESIGN_INTENT_TYPES,
    &crate::product::DESIGN_TYPES,
    &crate::product::TIMELINE,
    &crate::product::TIMELINE_GROUP,
    &crate::product::TIMELINE_GROUPS,
    &crate::product::TIMELINE_OBJECT,
    &crate::property::APPEARANCE_TEXTURE,
    &crate::property::APPEARANCE_TEXTURE_PROPERTY,
    &crate::property::BOOLEAN_PROPERTY,
    &crate::property::CHOICE_PROPERTY,
    &crate::property::COLOR_PROPERTY,
    &crate::property::FILENAME_PROPERTY,
    &crate::property::FLOAT_PROPERTY,
    &crate::property::INTEGER_PROPERTY,
    &crate::property::PROPERTIES,
    &crate::property::PROPERTY,
    &crate::property::STRING_PROPERTY,
    &crate::sketch::AREA_PROPERTIES,
    &crate::sketch::CALCULATION_ACCURACY,
    &crate::sketch::PROFILE,
    &crate::sketch::PROFILES,
    &crate::sketch::PROFILE_LOOP,
    &crate::sketch::PROFILE_LOOPS,
    &crate::sketch::SKETCH,
    &crate::sketch::SKETCHES,
    &crate::sketch_curve::SKETCH_ARC,
    &crate::sketch_curve::SKETCH_ARCS,
    &crate::sketch_curve::SKETCH_CIRCLE,
    &crate::sketch_curve::SKETCH_CIRCLES,
    &crate::sketch_curve::SKETCH_CURVE,
    &crate::sketch_curve::SKETCH_CURVES,
    &crate::sketch_curve::SKETCH_ENTITY,
    &crate::sketch_curve::SKETCH_FITTED_SPLINE,
    &crate::sketch_curve::SKETCH_FITTED_SPLINES,
    &crate::sketch_curve::SKETCH_LINE,
    &crate::sketch_curve::SKETCH_LINES,
    &crate::sketch_curve::SKETCH_LINE_LIST,
    &crate::sketch_curve::SKETCH_POINT,
    &crate::sketch_curve::SKETCH_POINTS,
    &crate::sketch_rule::COINCIDENT_CONSTRAINT,
    &crate::sketch_rule::CONCENTRIC_CONSTRAINT,
    &crate::sketch_rule::DIMENSION_ORIENTATIONS,
    &crate::sketch_rule::EQUAL_CONSTRAINT,
    &crate::sketch_rule::GEOMETRIC_CONSTRAINT,
    &crate::sketch_rule::GEOMETRIC_CONSTRAINTS,
    &crate::sketch_rule::HORIZONTAL_CONSTRAINT,
    &crate::sketch_rule::HORIZONTAL_POINTS_CONSTRAINT,
    &crate::sketch_rule::MID_POINT_CONSTRAINT,
    &crate::sketch_rule::PARALLEL_CONSTRAINT,
    &crate::sketch_rule::SKETCH_ANGULAR_DIMENSION,
    &crate::sketch_rule::SKETCH_DIAMETER_DIMENSION,
    &crate::sketch_rule::SKETCH_DIMENSION,
    &crate::sketch_rule::SKETCH_DIMENSIONS,
    &crate::sketch_rule::SKETCH_LINEAR_DIMENSION,
    &crate::sketch_rule::SKETCH_RADIAL_DIMENSION,
    &crate::sketch_rule::SYMMETRY_CONSTRAINT,
    &crate::sketch_rule::TANGENT_CONSTRAINT,
    &crate::sketch_rule::VERTICAL_CONSTRAINT,
    &crate::sketch_rule::VERTICAL_POINTS_CONSTRAINT,
    &crate::sketch_text::HORIZONTAL_ALIGNMENTS,
    &crate::sketch_text::SKETCH_TEXT,
    &crate::sketch_text::SKETCH_TEXTS,
    &crate::sketch_text::SKETCH_TEXT_INPUT,
    &crate::sketch_text::TEXT_STYLES,
    &crate::sketch_text::VERTICAL_ALIGNMENTS,
    &crate::surface::CONE,
    &crate::surface::CYLINDER,
    &crate::surface::ELLIPTICAL_CONE,
    &crate::surface::ELLIPTICAL_CYLINDER,
    &crate::surface::NURBS_SURFACE,
    &crate::surface::NURBS_SURFACE_PROPERTIES,
    &crate::surface::PLANE,
    &crate::surface::SPHERE,
    &crate::surface::SURFACE,
    &crate::surface::SURFACE_TYPES,
    &crate::surface::TORUS,
    &crate::loft::LOFT_FEATURE,
    &crate::loft::LOFT_FEATURES,
    &crate::loft::LOFT_FEATURE_INPUT,
    &crate::loft::LOFT_SECTION,
    &crate::loft::LOFT_SECTIONS,
    &crate::revolve::REVOLVE_FEATURE,
    &crate::revolve::REVOLVE_FEATURES,
    &crate::revolve::REVOLVE_FEATURE_INPUT,
    &crate::sweep::SWEEP_FEATURE,
    &crate::sweep::SWEEP_FEATURES,
    &crate::sweep::SWEEP_FEATURE_INPUT,
    &crate::sweep::SWEEP_ORIENTATION_TYPES,
    &crate::path::PATH,
    &crate::temporary::BOOLEAN_TYPES,
    &crate::temporary::TEMPORARY_BREP_MANAGER,
    &crate::units::MODEL_PARAMETER,
    &crate::units::PARAMETER,
    &crate::units::UNITS_MANAGER,
    &crate::units::USER_PARAMETER,
    &crate::units::USER_PARAMETERS,
    &crate::units::VALUE_INPUT,
    &crate::units::VALUE_TYPES,
    &crate::assembly::JOINT,
    &crate::assembly::JOINTS,
    &crate::axis::CONSTRUCTION_AXES,
    &crate::axis::CONSTRUCTION_AXIS_INPUT,
    &crate::body_definition::BREP_BODY_DEFINITION,
    &crate::body_definition::BREP_CO_EDGE_DEFINITION,
    &crate::body_definition::BREP_CO_EDGE_DEFINITIONS,
    &crate::body_definition::BREP_EDGE_DEFINITION,
    &crate::body_definition::BREP_FACE_DEFINITION,
    &crate::body_definition::BREP_FACE_DEFINITIONS,
    &crate::body_definition::BREP_LOOP_DEFINITION,
    &crate::body_definition::BREP_LOOP_DEFINITIONS,
    &crate::body_definition::BREP_LUMP_DEFINITION,
    &crate::body_definition::BREP_LUMP_DEFINITIONS,
    &crate::body_definition::BREP_SHELL_DEFINITION,
    &crate::body_definition::BREP_SHELL_DEFINITIONS,
    &crate::body_definition::BREP_VERTEX_DEFINITION,
    &crate::canvas::CANVAS,
    &crate::canvas::CANVASES,
    &crate::canvas::CANVAS_INPUT,
    &crate::drawing::GEOMETRIC_CONSTRAINT_LIST,
    &crate::drawing::OFFSET_CONSTRAINT,
    &crate::drawing::PERPENDICULAR_CONSTRAINT,
    &crate::drawing::PROFILE_CURVE,
    &crate::drawing::SKETCH_CONIC_CURVE,
    &crate::drawing::SKETCH_CONTROL_POINT_SPLINE,
    &crate::drawing::SKETCH_ELLIPSE,
    &crate::drawing::SKETCH_ELLIPSES,
    &crate::drawing::SKETCH_ELLIPTICAL_ARC,
    &crate::drawing::SKETCH_FIXED_SPLINE,
    &crate::edge_set::CHAMFER_EDGE_SETS,
    &crate::edge_set::SURFACE_CONTINUITY_TYPES,
    &crate::edge_set::VARIABLE_RADIUS_FILLET_EDGE_SET_INPUT,
    &crate::evaluator::CURVE_EVALUATOR_3D,
    &crate::evaluator::SURFACE_EVALUATOR,
    &crate::extent::DISTANCE_EXTENT_DEFINITION,
    &crate::extent::EXTENT_DEFINITION,
    &crate::extent::LOFT_CENTER_LINE_OR_RAIL,
    &crate::extent::LOFT_CENTER_LINE_OR_RAILS,
    &crate::extent::OFFSET_START_DEFINITION,
    &crate::files::DXF_2D_IMPORT_OPTIONS,
    &crate::documents::DOCUMENT,
    &crate::documents::DOCUMENTS,
    &crate::documents::DOCUMENT_TYPES,
    &crate::documents::NAMED_VALUES,
    &crate::documents::PRODUCTS,
    &crate::history::DISTANCE_UNITS,
    &crate::history::SNAPSHOT,
    &crate::history::SNAPSHOTS,
    &crate::letters::MULTI_LINE_TEXT_DEFINITION,
    &crate::letters::SKETCH_TEXT_DEFINITION,
    &crate::matrix::MATRIX_2D,
    &crate::measure::BREP_SHELL,
    &crate::measure::BREP_SHELLS,
    &crate::measure::BREP_VERTICES,
    &crate::measure::MEASURE_MANAGER,
    &crate::measure::MEASURE_RESULTS,
    &crate::mesh::MESH_BODIES,
    &crate::mesh::MESH_BODY,
    &crate::mesh::MESH_MANAGER,
    &crate::mesh::TRIANGLE_MESH,
    &crate::mesh::TRIANGLE_MESH_CALCULATOR,
    &crate::stock::MATERIAL,
    &crate::stock::MATERIALS,
    &crate::surface_feature::EXTEND_FEATURE,
    &crate::surface_feature::EXTEND_FEATURES,
    &crate::surface_feature::EXTEND_FEATURE_INPUT,
    &crate::surface_feature::OFFSET_FEATURE,
    &crate::surface_feature::OFFSET_FEATURES,
    &crate::surface_feature::OFFSET_FEATURE_INPUT,
    &crate::surface_feature::SHELL_FEATURE,
    &crate::surface_feature::SHELL_FEATURES,
    &crate::surface_feature::SHELL_FEATURE_INPUT,
    &crate::surface_feature::SURFACE_EXTEND_TYPES,
    &crate::surface_feature::THICKEN_FEATURE,
    &crate::surface_feature::THICKEN_FEATURES,
    &crate::surface_feature::THICKEN_FEATURE_INPUT,
    &crate::vector::BOUNDING_BOX_2D,
    &crate::window::CAMERA,
    &crate::window::CAMERA_TYPES,
    &crate::window::NAMED_VIEW,
    &crate::window::NAMED_VIEWS,
    &crate::window::VIEWPORT,
    &crate::window::VIEW_ORIENTATIONS,
    &crate::window::VISUAL_STYLES,
];
