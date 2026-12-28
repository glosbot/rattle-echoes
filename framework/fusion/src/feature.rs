// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use crate::apply::seen_from;
use crate::base::{class, numbers};
use crate::collection::pick;
use crate::table::table;
use crate::table::{Class, call, get, get_set, number};
use crate::{
    Attributes, BASE, BRepBodies, BRepFace, BRepFaces, Base, BaseFeatures, ChamferFeatures, CircularPatternFeatures,
    Collection, CombineFeatures, CopyPasteBodies, Error, ExtrudeFeatures, FilletFeatures, Give, Item, LoftFeatures,
    MirrorFeatures, MoveFeatures, Object, RectangularPatternFeatures, RemoveFeatures, Result, RevolveFeatures,
    ScaleFeatures, SplitBodyFeatures, SweepFeatures, Take, Value,
};
use ::body::measure::Tree;
use ::body::{Body, Face, Mesh};
use design::{BodyId, FeatureId, Health, Session};
use num::{Matrix, Vec3};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

class!(Features: Base, FEATURES);

pub static FEATURES: Class = table!(
    fusion,
    "Features",
    Some(&BASE),
    &[
        get("baseFeatures", |o| Features::of(o).base_features().give()),
        get("chamferFeatures", |o| Features::of(o).chamfer_features().give()),
        get("circularPatternFeatures", |o| Features::of(o).circular_pattern_features().give()),
        get("combineFeatures", |o| Features::of(o).combine_features().give()),
        get("copyPasteBodies", |o| Features::of(o).copy_paste_bodies().give()),
        get("count", |o| Features::of(o).count().give()),
        call("createPath", &["curve", "isChain?"], |o, a| Features::of(o)
            .create_path(&a.at::<Base>(0)?, a.or(1, true)?)
            .give()),
        get("extendFeatures", |o| Features::of(o).extend_features().give()),
        get("extrudeFeatures", |o| Features::of(o).extrude_features().give()),
        get("filletFeatures", |o| Features::of(o).fillet_features().give()),
        call("item", &["index"], |o, a| Features::of(o).at(a.at(0)?).give()),
        get("loftFeatures", |o| Features::of(o).loft_features().give()),
        get("mirrorFeatures", |o| Features::of(o).mirror_features().give()),
        get("moveFeatures", |o| Features::of(o).move_features().give()),
        get("offsetFeatures", |o| Features::of(o).offset_features().give()),
        get("rectangularPatternFeatures", |o| Features::of(o).rectangular_pattern_features().give()),
        get("removeFeatures", |o| Features::of(o).remove_features().give()),
        get("revolveFeatures", |o| Features::of(o).revolve_features().give()),
        get("scaleFeatures", |o| Features::of(o).scale_features().give()),
        get("shellFeatures", |o| Features::of(o).shell_features().give()),
        get("splitBodyFeatures", |o| Features::of(o).split_body_features().give()),
        get("sweepFeatures", |o| Features::of(o).sweep_features().give()),
        get("thickenFeatures", |o| Features::of(o).thicken_features().give())
    ],
);

impl Features {
    /// What pushes an outline straight through space.
    pub fn extrude_features(&self) -> Result<ExtrudeFeatures> {
        self.other(Item::Component(self.component_id()?))
    }

    /// What holds bodies that came in without steps.
    pub fn base_features(&self) -> Result<BaseFeatures> {
        self.same()
    }

    /// What cuts edges off flat.
    pub fn chamfer_features(&self) -> Result<ChamferFeatures> {
        self.same()
    }

    /// What repeats something around an axis.
    pub fn circular_pattern_features(&self) -> Result<CircularPatternFeatures> {
        self.same()
    }

    /// What joins bodies, cuts them or keeps their common part.
    pub fn combine_features(&self) -> Result<CombineFeatures> {
        self.same()
    }

    /// What copies bodies.
    pub fn copy_paste_bodies(&self) -> Result<CopyPasteBodies> {
        self.same()
    }

    /// What rounds edges.
    pub fn fillet_features(&self) -> Result<FilletFeatures> {
        self.same()
    }

    /// What leads from one outline to the next.
    pub fn loft_features(&self) -> Result<LoftFeatures> {
        self.same()
    }

    /// What mirrors.
    pub fn mirror_features(&self) -> Result<MirrorFeatures> {
        self.same()
    }

    /// What moves and turns bodies.
    pub fn move_features(&self) -> Result<MoveFeatures> {
        self.same()
    }

    /// What repeats something in rows.
    pub fn rectangular_pattern_features(&self) -> Result<RectangularPatternFeatures> {
        self.same()
    }

    /// What takes bodies away.
    pub fn remove_features(&self) -> Result<RemoveFeatures> {
        self.same()
    }

    /// What turns an outline around an axis.
    pub fn revolve_features(&self) -> Result<RevolveFeatures> {
        self.same()
    }

    /// What makes bodies larger or smaller.
    pub fn scale_features(&self) -> Result<ScaleFeatures> {
        self.same()
    }

    /// What cuts a body in pieces and keeps them all.
    pub fn split_body_features(&self) -> Result<SplitBodyFeatures> {
        self.same()
    }

    /// What pulls an outline along a path.
    pub fn sweep_features(&self) -> Result<SweepFeatures> {
        self.same()
    }
}

class!(
    /// One step of the history.
    Feature: Base, FEATURE
);

pub static FEATURE: Class = table!(
    fusion,
    "Feature",
    Some(&BASE),
    &[
        get("attributes", |o| Feature::of(o).attributes().give()),
        get("bodies", |o| Feature::of(o).bodies().give()),
        call("deleteMe", &[], |o, _| Feature::of(o).delete_me().give()),
        get("errorOrWarningMessage", |o| Feature::of(o).error_or_warning_message().give()),
        get("faces", |o| Feature::of(o).faces().give()),
        get("healthState", |o| Feature::of(o).health_state().give()),
        get_set(
            "isSuppressed",
            |o| Feature::of(o).is_suppressed().give(),
            |o, a| Feature::of(o).set_is_suppressed(a.at(0)?)
        ),
        get_set("name", |o| Feature::of(o).name().give(), |o, a| Feature::of(o).set_name(&a.at::<String>(0)?))
    ],
);

impl Base {
    /// The features of one kind in a component, in order.
    pub(crate) fn steps(&self, word: &str) -> Result<Vec<FeatureId>> {
        let id = self.component_id()?;
        self.app()?.read(|session| session.features_of(id, word))
    }

    pub(crate) fn step<T: Object>(&self, word: &str, index: usize) -> Result<T> {
        self.other(Item::Feature(pick(&self.steps(word)?, index)?))
    }
}

impl Feature {
    /// The texts that a program has written on it.
    pub fn attributes(&self) -> Result<Attributes> {
        self.same()
    }

    /// Those that it made or changed and that are still there. None while it is suppressed.
    pub fn bodies(&self) -> Result<BRepBodies> {
        self.same()
    }

    /// The faces of its bodies that it made. A cut into empty space has none and is healthy all the same.
    pub fn faces(&self) -> Result<BRepFaces> {
        self.faces_with(|_| true)
    }

    /// Those that lie on some of the surfaces of its tools. `counts` gets their numbers in the tools as they were made.
    pub(crate) fn faces_with(&self, counts: impl Fn(u32) -> bool) -> Result<BRepFaces> {
        let made = self.app()?.made_faces(self.feature_id()?)?;
        let chosen = made.iter().filter(|made| made.walls.iter().any(|wall| counts(*wall)));
        let faces = chosen.map(|made| {
            let face: BRepFace = self.other(Item::Face(made.body, made.version, made.face))?;
            Ok(face.as_value())
        });
        self.other(Item::list(faces.collect::<Result<_>>()?))
    }

    /// Whether the step was done, with a warning, or not at all.
    pub fn health_state(&self) -> Result<FeatureHealthStates> {
        let id = self.feature_id()?;
        let feature = |session: &Session| session.feature(id).map(|feature| (feature.health, feature.suppressed));
        let (health, suppressed) = self.app()?.read(feature)?;
        Ok(match health {
            _ if suppressed => FeatureHealthStates::SuppressedFeatureHealthState,
            Health::Healthy => FeatureHealthStates::HealthyFeatureHealthState,
            Health::Warning => FeatureHealthStates::WarningFeatureHealthState,
            Health::Error => FeatureHealthStates::ErrorFeatureHealthState,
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

    /// What is wrong with it, or nothing when it is fine.
    pub fn error_or_warning_message(&self) -> Result<String> {
        let id = self.feature_id()?;
        self.app()?.read(|session| Ok(session.feature(id)?.message.clone()))
    }

    /// Undoes what it did. Refused when something changed the same bodies later.
    pub fn delete_me(&self) -> Result<bool> {
        self.delete()
    }
}

/// A body of a feature as it is now: one shape for each version.
#[derive(PartialEq)]
pub(crate) struct Seen {
    pub body: BodyId,
    pub version: u32,
    /// Takes its coordinates to those of the tools of the feature.
    pub place: Matrix,
}

/// A face that a feature made.
pub(crate) struct MadeFace {
    body: BodyId,
    version: u32,
    face: u32,
    /// The surfaces on which it lies, by their numbers in the tools as they were made.
    walls: Vec<u32>,
}

/// The faces of some bodies that lie on these tools.
pub(crate) fn faces_on(session: &mut Session, bodies: &[Seen], tools: &[Body]) -> Result<Vec<MadeFace>> {
    let mut found = Vec::new();
    // Most bodies stand in the same place as the one before.
    let mut last: Option<(Matrix, Walls)> = None;
    for Seen { body, version, place } in bodies {
        let walls = match last.take() {
            Some((old, walls)) if old == *place => walls,
            _ => Walls::of(seen_from(session, place, tools)?)?,
        };
        let shape = session.body(*body)?.shape.clone();
        let mut tree = None;
        for (number, face) in session.topology(*body)?.faces.iter().enumerate() {
            let walls = walls.under(face, &shape, tools, &mut tree)?;
            if !walls.is_empty() {
                found.push(MadeFace { body: *body, version: *version, face: number as u32, walls });
            }
        }
        last = Some((*place, walls));
    }
    Ok(found)
}

/// The tools of a feature in the coordinates of a body.
struct Walls<'a> {
    tools: Cow<'a, [Body]>,
    trees: Vec<Tree>,
    /// By surface: the tools that have it, each with the triangles on it.
    triangles: BTreeMap<u32, BTreeMap<usize, Vec<u32>>>,
}

impl<'a> Walls<'a> {
    fn of(tools: Cow<'a, [Body]>) -> Result<Walls<'a>> {
        let trees = tools.iter().map(|tool| Tree::new(&tool.mesh)).collect::<Result<Vec<_>>>()?;
        let mut triangles: BTreeMap<u32, BTreeMap<usize, Vec<u32>>> = BTreeMap::new();
        for (number, tool) in tools.iter().enumerate() {
            for (triangle, surface) in tool.mesh.surfaces.iter().enumerate() {
                triangles.entry(*surface).or_default().entry(number).or_default().push(triangle as u32);
            }
        }
        Ok(Walls { tools, trees, triangles })
    }

    /// The faces of the tools on which a face of `body` lies, with all of its area or with a part of it: on the same
    /// surface, and in the same place. A wall that a cut leaves flush with an older one is one face with it. They are
    /// given by the numbers of their surfaces in `made`, the same tools as they were made: a tool keeps the order of its
    /// triangles when it is seen from elsewhere, but its surfaces get other numbers, and two of them can get the same one.
    /// `tree` is that of the body, made when it is needed.
    fn under(&self, face: &Face, body: &Body, made: &[Body], tree: &mut Option<Tree>) -> Result<Vec<u32>> {
        let Some(walls) = self.triangles.get(&face.surface) else { return Ok(Vec::new()) };
        let number = |tool: usize, triangle: u32| made[tool].mesh.surfaces[triangle as usize];
        let numbers = walls.iter().flat_map(|(tool, wall)| wall.iter().map(|triangle| number(*tool, *triangle)));
        let mut open: BTreeSet<u32> = numbers.collect();
        let mut found = Vec::new();
        let on = |tree: &Tree, mesh: &Mesh, point: Vec3| {
            let triangle = tree.nearest_within(point, NEAR)?.triangle;
            (mesh.surfaces[triangle as usize] == face.surface).then_some(triangle)
        };
        for point in inner_points(&body.mesh, &face.triangles) {
            for tool in walls.keys() {
                if let Some(triangle) = on(&self.trees[*tool], &self.tools[*tool].mesh, point) {
                    found.extend(open.take(&number(*tool, triangle)));
                }
            }
            if open.is_empty() {
                return Ok(found);
            }
        }
        // The tool can be small beside the face, so that it lies between those points.
        let tree = match tree {
            Some(tree) => tree,
            None => tree.insert(Tree::new(&body.mesh)?),
        };
        // `Face` keeps its triangles in rising order.
        let is_on_the_face = |point: Vec3| {
            on(tree, &body.mesh, point).is_some_and(|triangle| face.triangles.binary_search(&triangle).is_ok())
        };
        for one in open {
            let touches = |(tool, wall): (&usize, &Vec<u32>)| {
                let own: Vec<u32> = wall.iter().copied().filter(|triangle| number(*tool, *triangle) == one).collect();
                inner_points(&self.tools[*tool].mesh, &own).into_iter().any(is_on_the_face)
            };
            if walls.iter().any(touches) {
                found.push(one);
            }
        }
        Ok(found)
    }
}

/// The facets of two bodies on one curved surface can lie apart by twice their own distance from it. In millimetres.
const NEAR: f64 = 0.004;

/// The middles of some triangles, the largest first. Those nearer to a side of their triangle than twice `NEAR` are left
/// out, as they could seem to lie on a neighbour; the largest triangle always counts.
fn inner_points(mesh: &Mesh, triangles: &[u32]) -> Vec<Vec3> {
    let mut middles = Vec::new();
    for triangle in triangles {
        let [a, b, c] = mesh.triangles[*triangle as usize].map(|i| mesh.points[i as usize]);
        let size = (b - a).cross(c - a).length();
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        // The middle lies at a third of the height over each side.
        middles.push((size, size / longest / 3.0 > 2.0 * NEAR, (a + b + c) / 3.0));
    }
    middles.sort_by(|a, b| b.0.total_cmp(&a.0));
    let inner = middles.iter().enumerate().filter(|(place, (_, inner, _))| *place == 0 || *inner);
    inner.map(|(_, (.., middle))| *middle).collect()
}

numbers!(
    FeatureHealthStates, FEATURE_HEALTH_STATES, fusion {
        HealthyFeatureHealthState = 0,
        WarningFeatureHealthState = 1,
        ErrorFeatureHealthState = 2,
        SuppressedFeatureHealthState = 3,
        RolledBackFeatureHealthState = 4,
        UnknownFeatureHealthState = 5,
    }
);

numbers!(
    /// What a feature does with the bodies that are already there.
    FeatureOperations, FEATURE_OPERATIONS, fusion {
        JoinFeatureOperation = 0,
        CutFeatureOperation = 1,
        IntersectFeatureOperation = 2,
        NewBodyFeatureOperation = 3,
        NewComponentFeatureOperation = 4,
    }
);

numbers!(
    ExtentDirections, EXTENT_DIRECTIONS, fusion {
        PositiveExtentDirection = 0,
        NegativeExtentDirection = 1,
        SymmetricExtentDirection = 2,
    }
);

numbers!(
    ChainedCurveOptions, CHAINED_CURVE_OPTIONS, fusion {
        noChainedCurves = 0,
        connectedChainedCurves = 1,
        tangentChainedCurves = 2,
        openEdgesChainedCurves = 3,
        tangentAndOpenEdgesChainedCurves = 4,
    }
);
