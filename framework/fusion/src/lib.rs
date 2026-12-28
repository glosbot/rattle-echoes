// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The names and the habits of a CAD program's interface, Autodesk Fusion's, for designs that are written in Rust.
//! Lengths are in centimetres, angles in radians, as there. How to add a function: README.md.
//!
//! This is independent work that follows the order and the names of that interface. It does not belong to Autodesk.

mod aim;
mod app;
mod application;
mod apply;
mod assembly;
mod axis;
mod base;
mod bevel_rule;
mod bodies;
mod body_definition;
mod body_order;
mod canvas;
mod co_edge;
mod collection;
mod combine;
mod component;
mod construction;
mod copies;
mod curve;
mod documents;
mod drawing;
mod edge_feature;
mod edge_set;
mod edge_step;
mod entity;
mod evaluator;
mod exchange;
mod export;
mod extent;
mod extrude;
mod face;
mod feature;
mod files;
mod first_edge;
mod font;
mod geometry;
mod history;
mod interference;
mod joint;
mod letters;
mod loft;
mod logged;
mod look;
mod made_by_hand;
mod matrix;
mod measure;
mod mesh;
mod moves;
mod outline;
mod palette;
mod path;
mod pattern;
mod picture;
mod product;
mod property;
mod reach;
mod revolve;
mod sketch;
mod sketch_curve;
mod sketch_rule;
mod sketch_text;
mod split;
mod stock;
mod surface;
mod surface_feature;
mod sweep;
pub mod table;
mod temporary;
mod token;
mod units;
mod value;
mod vector;
mod wear;
mod window;

pub use app::App;
pub use application::{
    Application, DialogResults, FusionUnitsManager, LogLevels, LogTypes, MessageBoxButtonTypes, MessageBoxIconTypes,
    Product, UserInterface,
};
pub use assembly::{Joint, Joints};
pub use axis::{ConstructionAxes, ConstructionAxisInput};
pub use base::{BASE, Base, Item, Object};
pub use bodies::{BRepBodies, BRepBody, BRepLump, BRepLumps, PhysicalProperties, PointContainment};
pub use body_definition::{
    BRepBodyDefinition, BRepCoEdgeDefinition, BRepCoEdgeDefinitions, BRepEdgeDefinition, BRepFaceDefinition,
    BRepFaceDefinitions, BRepLoopDefinition, BRepLoopDefinitions, BRepLumpDefinition, BRepLumpDefinitions,
    BRepShellDefinition, BRepShellDefinitions, BRepVertexDefinition,
};
pub use canvas::{Canvas, CanvasInput, Canvases};
pub use co_edge::{BRepCoEdge, BRepCoEdges};
pub use collection::{Collection, ObjectCollection};
pub use combine::{
    BaseFeature, BaseFeatures, BossFeature, CombineFeature, CombineFeatureInput, CombineFeatures, MirrorFeature,
    MirrorFeatureInput, MirrorFeatures,
};
pub use component::{BaseComponent, Component, Components, Occurrence, OccurrenceList, Occurrences};
pub use construction::{
    ConstructionAxis, ConstructionPlane, ConstructionPlaneInput, ConstructionPlanes, ConstructionPoint,
};
pub use copies::{CopyPasteBodies, CopyPasteBody};
pub use curve::{Arc3D, Circle3D, Curve3D, Curve3DTypes, Ellipse3D, EllipticalArc3D, Line3D, NurbsCurve3D};
pub use design::OccurrenceId;
pub use documents::{Document, DocumentTypes, Documents, NamedValues, Products};
pub use drawing::{
    GeometricConstraintList, OffsetConstraint, PerpendicularConstraint, ProfileCurve, SketchConicCurve,
    SketchControlPointSpline, SketchEllipse, SketchEllipses, SketchEllipticalArc, SketchFixedSpline,
};
pub use edge_feature::{
    ChamferFeature, ChamferFeatureInput, ChamferFeatures, ConstantRadiusFilletEdgeSetInput, FilletEdgeSetInput,
    FilletEdgeSetInputs, FilletFeature, FilletFeatureInput, FilletFeatures,
};
pub use edge_set::{ChamferEdgeSets, SurfaceContinuityTypes, VariableRadiusFilletEdgeSetInput};
pub use evaluator::{CurveEvaluator3D, SurfaceEvaluator};
pub use exchange::{
    C3MFExportOptions, ExportManager, ExportOptions, FusionArchiveExportOptions, ImportManager, ImportOptions,
    MeshRefinementSettings, STEPExportOptions, STEPImportOptions, STLExportOptions,
};
pub use export::{Written, assembly_of};
pub use extent::{
    DistanceExtentDefinition, ExtentDefinition, LoftCenterLineOrRail, LoftCenterLineOrRails, OffsetStartDefinition,
};
pub use extrude::{ExtrudeFeature, ExtrudeFeatureInput, ExtrudeFeatures};
pub use face::{BRepEdge, BRepEdges, BRepFace, BRepFaces, BRepLoop, BRepLoops, BRepVertex};
pub use feature::{ChainedCurveOptions, ExtentDirections, Feature, FeatureHealthStates, FeatureOperations, Features};
pub use files::{DXF2DImportOptions, Files};
pub use geometry::{BoundingBox3D, Matrix3D, OrientedBoundingBox3D, Point2D, Point3D, Vector3D};
pub use history::{DistanceUnits, Snapshot, Snapshots};
pub use interference::{InterferenceInput, InterferenceResult, InterferenceResults};
pub use joint::{AsBuiltJoint, AsBuiltJointInput, AsBuiltJointList, AsBuiltJoints, JointGeometry};
pub use letters::{LettersOf, MultiLineTextDefinition, SketchTextDefinition};
pub use loft::{LoftFeature, LoftFeatureInput, LoftFeatures, LoftSection, LoftSections};
pub use logged::{Did, LoggedRounding};
pub use look::{Appearance, Appearances, Color, MaterialLibraries, MaterialLibrary};
pub use matrix::Matrix2D;
pub use measure::{BRepShell, BRepShells, BRepVertices, MeasureManager, MeasureResults};
pub use mesh::{MeshBodies, MeshBody, MeshManager, TriangleMesh, TriangleMeshCalculator};
pub use moves::{
    MoveFeature, MoveFeatureInput, MoveFeatures, RemoveFeature, RemoveFeatures, ScaleFeature, ScaleFeatureInput,
    ScaleFeatures,
};
pub use num::{Error, Fault, Result};
pub use palette::Named;
pub use path::Path;
pub use pattern::{
    CircularPatternFeature, CircularPatternFeatureInput, CircularPatternFeatures, PatternDistanceType,
    RectangularPatternFeature, RectangularPatternFeatureInput, RectangularPatternFeatures,
};
pub use product::{
    Attribute, Attributes, Design, DesignIntentTypes, DesignTypes, Timeline, TimelineGroup, TimelineGroups,
    TimelineObject,
};
pub use property::{
    AppearanceTexture, AppearanceTextureProperty, BooleanProperty, ChoiceProperty, ColorProperty, FilenameProperty,
    FloatProperty, IntegerProperty, Kind, Properties, Property, Setting, StringProperty,
};
pub use revolve::{RevolveFeature, RevolveFeatureInput, RevolveFeatures};
pub use sketch::{AreaProperties, CalculationAccuracy, Profile, ProfileLoop, ProfileLoops, Profiles, Sketch, Sketches};
pub use sketch_curve::{
    SketchArc, SketchArcs, SketchCircle, SketchCircles, SketchCurve, SketchCurves, SketchEntity, SketchFittedSpline,
    SketchFittedSplines, SketchLine, SketchLineList, SketchLines, SketchPoint, SketchPoints,
};
pub use sketch_rule::{
    CoincidentConstraint, ConcentricConstraint, DimensionOrientations, EqualConstraint, GeometricConstraint,
    GeometricConstraints, HorizontalConstraint, HorizontalPointsConstraint, MidPointConstraint, ParallelConstraint,
    SketchAngularDimension, SketchDiameterDimension, SketchDimension, SketchDimensions, SketchLinearDimension,
    SketchRadialDimension, SymmetryConstraint, TangentConstraint, VerticalConstraint, VerticalPointsConstraint,
};
pub use sketch_text::{HorizontalAlignments, SketchText, SketchTextInput, SketchTexts, TextStyles, VerticalAlignments};
pub use split::{SplitBodyFeature, SplitBodyFeatureInput, SplitBodyFeatures};
pub use stock::{Material, Materials};
pub use surface::{
    Cone, Cylinder, EllipticalCone, EllipticalCylinder, NurbsSurface, NurbsSurfaceProperties, Plane, Sphere, Surface,
    SurfaceTypes, Torus,
};
pub use surface_feature::{
    ExtendFeature, ExtendFeatureInput, ExtendFeatures, OffsetFeature, OffsetFeatureInput, OffsetFeatures, ShellFeature,
    ShellFeatureInput, ShellFeatures, SurfaceExtendTypes, ThickenFeature, ThickenFeatureInput, ThickenFeatures,
};
pub use sweep::{SweepFeature, SweepFeatureInput, SweepFeatures, SweepOrientationTypes};
pub use temporary::{BooleanTypes, TemporaryBRepManager};
pub use units::{ModelParameter, Parameter, UnitsManager, UserParameter, UserParameters, ValueInput, ValueTypes};
pub use value::{Args, Give, Take, Value};
pub use vector::BoundingBox2D;
pub use window::{Camera, CameraTypes, NamedView, NamedViews, ViewOrientations, Viewport, VisualStyles};
