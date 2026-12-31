// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Chamfers and fillets: which edges they take, what they leave behind, and what happens when one cannot be made.

use super::*;
use design::Report;
use num::Vec3;
use std::f64::consts::PI;

/// A block, 1 cm wide, 4 cm deep and 2 cm high.
fn block_of_8(root: &Component) -> Result<BRepBody> {
    body(root, [0.0, 0.0, 1.0, 4.0], 2.0)
}

/// The upright edge of the block at this corner.
pub(super) fn upright(body: &BRepBody, x: f64, y: f64) -> Result<BRepEdge> {
    let [x, y] = [x, y].map(|value| (value * 1e6).round());
    for edge in body.edges()?.all()? {
        let ends = [xyz(&edge.start_vertex()?.geometry()?)?, xyz(&edge.end_vertex()?.geometry()?)?];
        if ends.iter().all(|end| [end[0], end[1]].map(|value| (value * 1e6).round()) == [x, y]) {
            return Ok(edge);
        }
    }
    Err(Error::argument(format!("there is no upright edge at {x}, {y}")))
}

fn real(value: f64) -> Result<ValueInput> {
    ValueInput::create_by_real(value)
}

pub(super) fn chamfer(root: &Component, edges: &[BRepEdge], first: f64, second: f64) -> Result<ChamferFeature> {
    let chamfers = root.features()?.chamfer_features()?;
    let input = chamfers.create_input(&all_of(edges)?, true)?;
    input.set_to_two_distances(&real(first)?, &real(second)?)?;
    chamfers.add(&input)
}

pub(super) fn fillet(root: &Component, edges: &[BRepEdge], radius: f64, chain: bool) -> Result<FilletFeature> {
    let fillets = root.features()?.fillet_features()?;
    let input = fillets.create_input()?;
    input.add_constant_radius_edge_set(&all_of(edges)?, &real(radius)?, chain)?;
    fillets.add(&input)
}

/// What a round corner of this radius takes away for every centimetre of its edge.
pub(super) fn corner(radius: f64) -> f64 {
    (1.0 - PI / 4.0) * radius * radius
}

pub(super) fn rounded(value: f64) -> f64 {
    (value * 1e6).round() / 1e6
}

/// The way back from a face to its edges and corners, in the part itself and seen from the root, where it stands 10 cm
/// to the right.
#[test]
fn the_faces_at_an_edge() -> Result<()> {
    let (_, root) = empty()?;
    let matrix = Matrix3D::create()?;
    matrix.set_translation(&Vector3D::create(10.0, 0.0, 0.0)?)?;
    let part = root.occurrences()?.add_new_component(&matrix)?;
    let block = block_of_8(&part.component()?)?;
    for (block, shift) in [(block, 0.0), (part.b_rep_bodies()?.item(0)?, 10.0)] {
        assert_eq!(block.edges()?.count()?, 12);
        for edge in block.edges()?.all()? {
            let faces = edge.faces()?.all()?;
            assert_eq!(faces.len(), 2);
            assert!(faces[0].temp_id()? < faces[1].temp_id()?);
            for face in &faces {
                assert!(face.edges()?.all()?.contains(&edge) && block.faces()?.all()?.contains(face));
                assert_eq!((face.edges()?.count()?, face.vertices()?.count()?), (4, 4));
            }
        }
        let long = block.edges()?.all()?.into_iter().find(|edge| edge.length().is_ok_and(|length| length == 4.0));
        let bounds = long.expect("the block is 4 cm deep").bounding_box()?;
        let (low, high) = (xyz(&bounds.min_point()?)?, xyz(&bounds.max_point()?)?);
        assert_eq!((low[1], high[1], low[0], low[2]), (0.0, 4.0, high[0], high[2]));
        assert!(low[0] == shift || low[0] == shift + 1.0, "{low:?}");
    }
    Ok(())
}

/// A square of 4 cm with a hole of 1 cm, 2 cm high, in the part itself and seen from the root, where the part stands
/// turned. The way around each border closes, and what it goes around is the area of the face.
#[test]
fn the_way_around_a_border() -> Result<()> {
    let (app, root) = empty()?;
    let part = super::places::turned_part(&root)?;
    let home = part.component()?;
    let profiles = sketch(&home, &[[0.0, 0.0, 4.0, 4.0], [1.0, 1.0, 2.0, 2.0]])?.profiles()?.all()?;
    let frame = profiles.iter().find(|profile| profile.profile_loops().is_ok_and(|loops| loops.count() == Ok(2)));
    let frame = extrude(&home, frame.expect("the area around the hole"), 2.0, NewBodyFeatureOperation, None)?;
    let assumed = app.report()?.assumed.len();
    for body in [frame.bodies()?.item(0)?, part.b_rep_bodies()?.item(0)?] {
        let mut ways = Vec::new();
        for face in body.faces()?.all()? {
            let (_, normal) = face.evaluator()?.get_normal_at_point(&face.point_on_face()?)?;
            let normal = Vec3::new(normal.x()?, normal.y()?, normal.z()?);
            let mut size = 0.0;
            for border in face.loops()?.all()? {
                let sides = border.co_edges()?;
                assert_eq!((sides.count()?, sides.item(4).is_err()), (4, true));
                let ends = |side: BRepCoEdge| -> Result<[Vec3; 2]> {
                    let edge = side.edge()?;
                    ways.push((edge.temp_id()?, side.is_opposed_to_edge()?));
                    let mut ends = [edge.start_vertex()?, edge.end_vertex()?];
                    if side.is_opposed_to_edge()? {
                        ends.reverse();
                    }
                    let [a, b] = [xyz(&ends[0].geometry()?)?, xyz(&ends[1].geometry()?)?];
                    Ok([a, b].map(|[x, y, z]| Vec3::new(x, y, z)))
                };
                let ends = sides.all()?.into_iter().map(ends).collect::<Result<Vec<_>>>()?;
                let around: f64 = ends.iter().map(|[a, b]| a.cross(*b).dot(normal) / 2.0).sum();
                assert!(ends.iter().zip(ends.iter().cycle().skip(1)).all(|(a, b)| (a[1] - b[0]).length() < 1e-9));
                assert_eq!(around > 0.0, border.is_outer()?, "the hole is on the right");
                size += around;
            }
            assert!((size - face.area()?).abs() < 1e-9, "{size} instead of {}", face.area()?);
        }
        // Each edge has two faces, and they lie on different sides of it.
        ways.sort_unstable();
        assert_eq!(ways.len(), 48);
        assert!(ways.chunks(2).all(|two| two[0].0 == two[1].0 && !two[0].1 && two[1].1), "{ways:?}");
    }
    assert_eq!(app.report()?.assumed.len(), assumed + 1, "nobody knows with which edge Fusion begins");
    Ok(())
}

/// A round bar: its two edges are whole circles, each with one corner and with a flat face and the round one.
#[test]
fn the_faces_at_a_round_edge() -> Result<()> {
    let (_, root) = empty()?;
    let sketch = root.sketches()?.add(&root.x_y_construction_plane()?, None)?;
    sketch.sketch_curves()?.sketch_circles()?.add_by_center_radius(&Point3D::create(2.0, 0.0, 0.0)?, 0.5)?;
    let bar = extrude(&root, &sketch.profiles()?.item(0)?, 1.0, NewBodyFeatureOperation, None)?.bodies()?.item(0)?;
    for edge in bar.edges()?.all()? {
        let kinds = edge.faces()?.all()?.iter().map(|f| f.geometry()?.surface_type()).collect::<Result<Vec<_>>>()?;
        assert!(kinds.contains(&SurfaceTypes::PlaneSurfaceType), "{kinds:?}");
        assert!(kinds.contains(&SurfaceTypes::CylinderSurfaceType), "{kinds:?}");
        let bounds = edge.bounding_box()?;
        let (low, high) = (xyz(&bounds.min_point()?)?, xyz(&bounds.max_point()?)?);
        assert_eq!([low[0], low[1], high[0], high[1]].map(rounded), [1.5, -0.5, 2.5, 0.5]);
    }
    let corners = bar.faces()?.all()?.iter().map(|f| f.vertices()?.count()).collect::<Result<Vec<_>>>()?;
    assert_eq!(corners.iter().sum::<usize>(), 4, "{corners:?}");
    Ok(())
}

/// Some models try a size that does not fit, catch the error and go on with another one.
#[test]
fn a_chamfer_that_cannot_be_made_changes_nothing() -> Result<()> {
    let (app, root) = empty()?;
    let block = block_of_8(&root)?;
    let (edge, faces) = (upright(&block, 0.0, 0.0)?, block.faces()?.all()?);
    let steps = root.parent_design()?.timeline()?.count()?;
    // Neither face is as wide as that.
    let error = chamfer(&root, &[edge.clone()], 5.0, 0.4).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "a chamfer could not be created on Body1"));

    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 8.0)]));
    assert_eq!(root.features()?.chamfer_features()?.count()?, 0);
    assert_eq!(root.parent_design()?.timeline()?.count()?, steps);
    // Edges and faces that the model holds still belong to the body: it is the same version.
    assert!(edge.is_valid()? && block.faces()?.all()? == faces);
    // The report also has the reason.
    let refused = app.report()?.refused;
    assert!(refused.len() == 2 && refused[1] == error.text, "{refused:?}");
    assert!(app.report()?.missing.is_empty() && app.report()?.broken.is_empty());

    // The same edge takes a size that fits, and the feature is the first of its kind.
    let made = chamfer(&root, &[edge.clone()], 0.4, 0.5)?;
    assert_eq!(made.name()?, "Chamfer1");
    assert_eq!(bodies(&made.bodies()?)?, named(&[("Body1", 8.0 - 0.4 * 0.5 / 2.0 * 2.0)]));
    assert_eq!((made.faces()?.count()?, block.faces()?.count()?), (1, 7));
    assert!(block.is_valid()? && !edge.is_valid()?);
    Ok(())
}

/// Fusion refuses these; seen in files and pictures of it, not measured. Our kernel could make them.
#[test]
fn bevels_wider_than_the_face_between_them_are_refused() -> Result<()> {
    // A hole 1 cm wide, 0.5 cm away from the outer edge.
    let bevelled = |around_the_plate: bool, size: f64| -> Result<(App, BRepBody, Result<()>)> {
        let (app, root) = empty()?;
        let plate = body(&root, [0.0, 0.0, 4.0, 4.0], 1.0)?;
        block(&root, [0.5, 0.5, 1.5, 1.5], 1.0, CutFeatureOperation, None)?;
        let mut edges = Vec::new();
        for edge in plate.edges()?.all()? {
            let ends = [edge.start_vertex()?.geometry()?, edge.end_vertex()?.geometry()?];
            let on_top = ends[0].z()? == 1.0 && ends[1].z()? == 1.0;
            let of_the_hole = (0.4..1.6).contains(&ends[0].x()?) && (0.4..1.6).contains(&ends[0].y()?);
            if on_top && (around_the_plate || of_the_hole) {
                edges.push(edge);
            }
        }
        assert_eq!(edges.len(), if around_the_plate { 8 } else { 4 });
        let chamfers = root.features()?.chamfer_features()?;
        let input = chamfers.create_input(&all_of(&edges)?, true)?;
        input.set_to_equal_distance(&real(size)?)?;
        let made = chamfers.add(&input).map(|_| ());
        Ok((app, plate, made))
    };

    // Just too wide: two bevels together, and one alone.
    for (around_the_plate, size) in [(true, 0.251), (false, 0.501)] {
        let (app, plate, made) = bevelled(around_the_plate, size)?;
        let error = made.unwrap_err();
        assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "a chamfer could not be created on Body1"));
        assert_eq!((rounded(plate.volume()?), plate.faces()?.count()?), (15.0, 10));
        let reason = "the bevels on a flat face are wider than the face between two of its borders";
        assert!(app.report()?.refused.iter().any(|text| text == reason));
    }

    // Just narrow enough. Around the plate a bevel takes 2 x 4 x d^2 - 4/3 d^3, around the hole 2 x 1 x d^2 + 4/3 d^3.
    let (_, plate, made) = bevelled(true, 0.249)?;
    made?;
    assert_eq!((rounded(plate.volume()?), plate.faces()?.count()?), (rounded(15.0 - 10.0 * 0.249 * 0.249), 18));
    let (_, plate, made) = bevelled(false, 0.499)?;
    made?;
    let taken = 2.0 * 0.499 * 0.499 + 4.0 / 3.0 * 0.499 * 0.499 * 0.499;
    assert_eq!((rounded(plate.volume()?), plate.faces()?.count()?), (rounded(15.0 - taken), 14));
    Ok(())
}

/// Fusion very probably makes these, so ours does too and says that it is assumed.
#[test]
fn bevels_of_two_round_holes_may_cross() -> Result<()> {
    const RADIUS: f64 = 0.1;
    const BETWEEN: f64 = 0.45;
    // A plate with two round holes 0.25 cm apart, 0.2 cm away from the outer edge.
    let bevelled = |around_the_plate: bool, size: f64| -> Result<(App, BRepBody, Result<()>)> {
        let (app, root) = empty()?;
        let plate = body(&root, [0.0, 0.0, 2.0, 2.0], 0.5)?;
        for x in [0.6, 0.6 + BETWEEN] {
            let round = sketch(&root, &[])?;
            let centre = Point3D::create(x, 0.3, 0.0)?;
            round.sketch_curves()?.sketch_circles()?.add_by_center_radius(&centre, RADIUS)?;
            extrude(&root, &round.profiles()?.item(0)?, 0.5, CutFeatureOperation, None)?;
        }
        let mut edges = Vec::new();
        for edge in plate.edges()?.all()? {
            let start = edge.start_vertex()?.geometry()?;
            let is_round = Circle3D::cast(&edge.geometry()?).is_some();
            if start.z()? == 0.5 && edge.end_vertex()?.geometry()?.z()? == 0.5 && (around_the_plate || is_round) {
                edges.push(edge);
            }
        }
        assert_eq!(edges.len(), if around_the_plate { 6 } else { 2 });
        let chamfers = root.features()?.chamfer_features()?;
        let input = chamfers.create_input(&all_of(&edges)?, true)?;
        input.set_to_equal_distance(&real(size)?)?;
        let made = chamfers.add(&input).map(|_| ());
        Ok((app, plate, made))
    };

    // Each bevel takes a cone without the hole in it. Where two cones cross, both take the same: at each height the two circles
    // share an area that is known, summed up here over the radius.
    let size = 0.15;
    let widest = RADIUS + size;
    let cone = PI * ((widest.powi(3) - RADIUS.powi(3)) / 3.0 - RADIUS * RADIUS * size);
    let half = BETWEEN / 2.0;
    let step = (widest - half) / 20_000.0;
    let shared =
        |radius: f64| 2.0 * (radius * radius * (half / radius).acos() - half * (radius * radius - half * half).sqrt());
    let twice: f64 = (0..20_000).map(|i| shared(half + (f64::from(i) + 0.5) * step) * step).sum();
    let before = 2.0 - 2.0 * PI * RADIUS * RADIUS * 0.5;

    let (app, plate, made) = bevelled(false, size)?;
    made?;
    let volume = plate.volume()?;
    assert!((volume - (before - 2.0 * cone + twice)).abs() < 1e-7, "{volume} and {}", before - 2.0 * cone + twice);
    assert_eq!(plate.faces()?.count()?, 6 + 2 + 2);
    let rule = "two bevels that are together wider than the face between two round holes are made";
    assert_eq!(app.report()?, Report { assumed: vec![rule.into()], ..Report::default() });

    // Nothing is assumed where they do not cross.
    let (app, _, made) = bevelled(false, 0.12)?;
    made?;
    assert_eq!(app.report()?, Report::default());

    // One bevel that alone reaches the other hole, and one that crosses that of the outer edge.
    for (around_the_plate, size) in [(false, 0.251), (true, 0.101)] {
        let (_, plate, made) = bevelled(around_the_plate, size)?;
        assert_eq!(made.unwrap_err().text, "a chamfer could not be created on Body1");
        assert_eq!((rounded(plate.volume()?), plate.faces()?.count()?), (rounded(before), 8));
    }
    Ok(())
}

/// Very probably refused by Fusion, so ours refuses it too and says that it is assumed.
#[test]
fn a_rounding_that_reaches_a_rounded_inner_edge_is_refused() -> Result<()> {
    const RADIUS: f64 = 0.04;
    const POST: f64 = 0.25;
    // A block with a round post on top that stands `gap` away from the front of the block. Rounded are the edge in front, and
    // the foot of the post or its upper edge.
    let rounded_post = |gap: f64, height: f64| -> Result<(App, BRepBody, Result<()>)> {
        let (app, root) = empty()?;
        let block = body(&root, [0.0, 0.0, 2.0, 2.0], 0.8)?;
        let round = sketch(&root, &[])?;
        round.sketch_curves()?.sketch_circles()?.add_by_center_radius(&Point3D::create(1.0, gap + POST, 0.0)?, POST)?;
        extrude(&root, &round.profiles()?.item(0)?, 1.2, JoinFeatureOperation, None)?;
        let mut edges = Vec::new();
        for edge in block.edges()?.all()? {
            let [start, end] = [xyz(&edge.start_vertex()?.geometry()?)?, xyz(&edge.end_vertex()?.geometry()?)?];
            let is_in_front = [start, end].iter().all(|at| at[1].abs() < 1e-9 && (at[2] - 0.8).abs() < 1e-9);
            let is_round = Circle3D::cast(&edge.geometry()?).is_some() && (start[2] - height).abs() < 1e-9;
            if is_in_front || is_round {
                edges.push(edge);
            }
        }
        assert_eq!(edges.len(), 2);
        let made = fillet(&root, &edges, RADIUS, false).map(|_| ());
        Ok((app, block, made))
    };
    let before = 2.0 * 2.0 * 0.8 + PI * POST * POST * 0.4;
    let reason = "the rounding of an outer edge of a flat face reaches an inner edge that is rounded in the same step";
    let is_named = |app: &App| -> Result<bool> { Ok(app.report()?.refused.iter().any(|text| text == reason)) };

    for gap in [0.01, 0.039] {
        let (app, block, made) = rounded_post(gap, 0.8)?;
        let error = made.unwrap_err();
        assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "a fillet could not be created on Body1"));
        assert_eq!((rounded(block.volume()?), block.faces()?.count()?), (rounded(before), 8));
        assert!(is_named(&app)?);
        assert!(app.report()?.assumed.iter().any(|rule| rule.ends_with("from one log of Fusion")));
    }

    // Just far enough for this rule, whatever the kernel says to it.
    let (app, _, _) = rounded_post(0.041, 0.8)?;
    assert!(!is_named(&app)?);

    // Far enough. The centre of the corner's cross-section lies this far outside of the post.
    let (app, block, made) = rounded_post(0.2, 0.8)?;
    made?;
    let middle = RADIUS * (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));
    let foot = corner(RADIUS) * 2.0 * PI * (POST + middle);
    assert_eq!(
        (rounded(block.volume()?), block.faces()?.count()?),
        (rounded(before - 2.0 * corner(RADIUS) + foot), 10)
    );
    assert_eq!(app.report()?.assumed, [""; 0]);

    // The upper edge of the post is no edge of the face that the rounding in front takes from.
    let (app, _, made) = rounded_post(0.2, 1.2)?;
    made?;
    assert!(!is_named(&app)?);
    Ok(())
}

/// How a program looks at the shape from before the last fillet.
#[test]
fn a_fillet_is_suppressed_and_comes_back() -> Result<()> {
    use FeatureHealthStates::*;
    let (_, root) = empty()?;
    let block = body(&root, [0.0, 0.0, 2.0, 2.0], 2.0)?;
    fillet(&root, &block.edges()?.all()?[..1], 0.5, false)?;
    let round = block.volume()?;
    assert!(round < 8.0);
    let step = root.features()?.fillet_features()?.item(0)?;
    assert!(!step.is_suppressed()?);

    step.set_is_suppressed(true)?;
    assert!(root.parent_design()?.compute_all()?);
    assert_eq!((block.volume()?, block.faces()?.count()?), (8.0, 6));
    assert_eq!((step.is_suppressed()?, step.health_state()?), (true, SuppressedFeatureHealthState));
    assert_eq!((step.bodies()?.count()?, step.faces()?.count()?), (0, 0));
    assert_eq!(root.features()?.fillet_features()?.count()?, 1, "it is still in the list");

    step.set_is_suppressed(false)?;
    assert_eq!((block.volume()?, step.health_state()?), (round, HealthyFeatureHealthState));
    Ok(())
}

#[test]
fn a_fillet_that_cannot_be_made_changes_no_body() -> Result<()> {
    let (_, root) = empty()?;
    let (small, large) = (block_of_8(&root)?, body(&root, [5.0, 0.0, 9.0, 4.0], 2.0)?);
    let edges = [upright(&large, 5.0, 0.0)?, upright(&small, 0.0, 0.0)?];
    // The large body can take it and comes first, the small one cannot.
    let error = fillet(&root, &edges, 1.5, true).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Refused, "a fillet could not be created on Body1"));
    assert_eq!(bodies(&root.b_rep_bodies()?)?, named(&[("Body1", 8.0), ("Body2", 32.0)]));
    assert_eq!(root.features()?.fillet_features()?.count()?, 0);
    assert!(edges[0].is_valid()? && edges[1].is_valid()?);

    let made = fillet(&root, &edges, 0.5, true)?;
    let less = 2.0 * corner(0.5);
    let expected = named(&[("Body2", rounded(32.0 - less)), ("Body1", rounded(8.0 - less))]);
    assert_eq!(bodies(&made.bodies()?)?, expected);
    assert_eq!((made.name()?.as_str(), made.faces()?.count()?), ("Fillet1", 2));
    Ok(())
}

/// An edge tells what runs on from it. In a ring it is the second of its list, and so between the two round corners
/// that a design wants to leave out together with it.
#[test]
fn an_edge_knows_what_runs_on_from_it() -> Result<()> {
    let (app, root) = empty()?;
    let block = block_of_8(&root)?;
    let alone = upright(&block, 0.0, 0.0)?;
    assert_eq!(alone.tangentially_connected_edges()?.all()?, [alone.base().clone()]);
    assert_eq!(app.report()?, Default::default());
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 4.0], [0.0, 4.0]];
    let uprights: Vec<BRepEdge> = corners.iter().map(|[x, y]| upright(&block, *x, *y)).collect::<Result<_>>()?;
    fillet(&root, &uprights, 0.25, false)?;
    let face = block.faces()?.all()?.into_iter().find(|face| face.edges().is_ok_and(|edges| edges.count() == Ok(8)));
    let edges = face.expect("the top has four sides and four corners").edges()?.all()?;
    let is_side = |edge: &BRepEdge| Ok::<_, Error>(rounded(edge.length()?) != rounded(PI / 8.0));
    for edge in &edges {
        let run: Vec<BRepEdge> = edge.tangentially_connected_edges()?.all()?.iter().map(BRepEdge::of).collect();
        assert_eq!((run.len(), &run[1]), (8, edge));
        assert!(edges.iter().all(|edge| run.contains(edge)));
        for (i, edge) in run.iter().enumerate() {
            assert_eq!(is_side(edge)?, is_side(&run[1])? == (i % 2 == 1), "sides and corners take turns");
        }
    }
    let assumed = "with which edge BRepEdge.tangentiallyConnectedEdges begins, and in which direction it goes on";
    assert_eq!(app.report()?.assumed, [assumed]);
    Ok(())
}

/// Rounded uprights make the edges around the top run on into each other, and a chain takes them all from one.
#[test]
fn a_chain_takes_the_edges_that_run_on() -> Result<()> {
    let (app, root) = empty()?;
    let block = block_of_8(&root)?;
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 4.0], [0.0, 4.0]];
    let uprights: Vec<BRepEdge> = corners.iter().map(|[x, y]| upright(&block, *x, *y)).collect::<Result<_>>()?;
    fillet(&root, &uprights, 0.25, false)?;
    let face = block.faces()?.all()?.into_iter().find(|face| face.edges().is_ok_and(|edges| edges.count() == Ok(8)));
    let top = face.expect("the top has four sides and four corners");
    let chamfers = root.features()?.chamfer_features()?;
    let input = chamfers.create_input2()?;
    let one = all_of(&[top.edges()?.item(0)?])?;
    input.chamfer_edge_sets()?.add_equal_distance_chamfer_edge_set(&one, &real(0.1)?, true)?;
    // An edge that is in two groups counts once.
    input.chamfer_edge_sets()?.add_equal_distance_chamfer_edge_set(&one, &real(0.2)?, true)?;
    let made = chamfers.add(&input)?;
    assert_eq!((made.faces()?.count()?, block.faces()?.count()?), (8, 18));
    assert_eq!(app.report()?, Default::default());
    Ok(())
}

/// All edges of a body with rounded uprights: the sides of the round corners have nothing to round.
#[test]
fn smooth_edges_are_left_out_and_the_report_says_so() -> Result<()> {
    let (app, root) = empty()?;
    let block = block_of_8(&root)?;
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 4.0], [0.0, 4.0]];
    let uprights: Vec<BRepEdge> = corners.iter().map(|[x, y]| upright(&block, *x, *y)).collect::<Result<_>>()?;
    fillet(&root, &uprights, 0.25, false)?;
    assert_eq!(app.report()?, Default::default());
    let edges = block.edges()?.all()?;
    let made = fillet(&root, &edges, 0.1, false)?;
    assert_eq!((edges.len(), made.faces()?.count()?), (24, 16));
    let rule = "edges that are smooth already are left out of a rounding, and the others are rounded";
    assert_eq!(app.report()?, Report { assumed: vec![rule.to_string()], ..Default::default() });
    Ok(())
}

#[test]
fn the_newer_and_the_older_way_give_the_same() -> Result<()> {
    let (_, root) = empty()?;
    let mut volumes = Vec::new();
    for newer in [false, true] {
        let block = block_of_8(&root)?;
        let edges = all_of(&[upright(&block, 0.0, 0.0)?])?;
        let fillets = root.features()?.fillet_features()?;
        let input = fillets.create_input()?;
        if newer {
            let set = input.edge_set_inputs()?.add_constant_radius_edge_set(&edges, &real(0.1)?, false)?;
            set.set_radius(&ValueInput::create_by_string("3 mm")?)?;
            set.set_continuity(SurfaceContinuityTypes::TangentSurfaceContinuityType)?;
        } else {
            input.add_constant_radius_edge_set(&edges, &real(0.3)?, false)?;
        }
        fillets.add(&input)?;
        volumes.push(rounded(block.volume()?));
    }
    assert_eq!(volumes, [rounded(8.0 - 2.0 * corner(0.3)); 2]);

    let block = block_of_8(&root)?;
    let chamfers = root.features()?.chamfer_features()?;
    let input = chamfers.create_input2()?;
    let edges = all_of(&[upright(&block, 0.0, 0.0)?])?;
    let half = ValueInput::create_by_string("45 deg")?;
    input.chamfer_edge_sets()?.add_distance_and_angle_chamfer_edge_set(&edges, &real(0.5)?, &half, false, true)?;
    chamfers.add(&input)?;
    assert_eq!(rounded(block.volume()?), 8.0 - 0.25);
    Ok(())
}

/// As in the Python runtime. The report asks whether Fusion does the same.
#[test]
fn a_fillet_reaches_a_body_of_another_component() -> Result<()> {
    let (app, root) = empty()?;
    let case = root.occurrences()?.add_new_component(&Matrix3D::create()?)?.component()?;
    let block = block_of_8(&case)?;
    let made = fillet(&root, &[upright(&block, 0.0, 0.0)?], 0.25, false)?;
    assert_eq!(rounded(block.volume()?), rounded(8.0 - 2.0 * corner(0.25)));
    let counts = [&root, &case].map(|part| part.features().and_then(|f| f.fillet_features()).and_then(|f| f.count()));
    assert_eq!(counts, [Ok(1), Ok(0)]);
    let rule = "a fillet changes Body1 in another component as in its own";
    assert_eq!(app.report()?, Report { assumed: vec![rule.into()], ..Default::default() });

    assert!(made.delete_me()?);
    assert_eq!(block.volume()?, 8.0);
    Ok(())
}

#[test]
fn what_an_edge_feature_does_not_take() -> Result<()> {
    let (app, root) = empty()?;
    let block = block_of_8(&root)?;
    let edge = upright(&block, 0.0, 0.0)?;
    let text = |error: Result<ChamferFeature>| error.unwrap_err().text;
    assert_eq!(text(chamfer(&root, &[], 0.1, 0.1)), "the chamfer has no edges");
    let chamfers = root.features()?.chamfer_features()?;
    let no_size = chamfers.create_input(&all_of(&[edge.clone()])?, true)?;
    assert_eq!(text(chamfers.add(&no_size)), "the chamfer has no size");
    assert_eq!(fillet(&root, &[], 0.1, true).unwrap_err().text, "the fillet has no edges");

    let no_edge = chamfers.create_input(&all_of(&[block.clone()])?, true)?;
    no_edge.set_to_equal_distance(&real(0.1)?)?;
    let error = chamfers.add(&no_edge).unwrap_err();
    assert_eq!((error.fault, error.text.as_str()), (Fault::Argument, "a chamfer takes edges, not a BRepBody"));

    // An edge of a body that was changed since is an edge no more.
    fillet(&root, &[edge.clone()], 0.1, true)?;
    let error = fillet(&root, &[edge], 0.1, true).unwrap_err();
    assert_eq!(error.text, "the BRepEdge is no longer valid: its body was changed");
    assert_eq!(app.report()?.missing, [""; 0]);

    // What is not written yet says so, and is no refusal that a model could take for Fusion's.
    let fillets = root.features()?.fillet_features()?;
    let input = fillets.create_input()?;
    let edges = all_of(&[upright(&block, 1.0, 0.0)?])?;
    let set = input.edge_set_inputs()?.add_constant_radius_edge_set(&edges, &real(0.1)?, false)?;
    set.set_continuity(SurfaceContinuityTypes::ConnectedSurfaceContinuityType)?;
    assert_eq!(fillets.add(&input).unwrap_err().fault, Fault::Missing);
    assert_eq!((fillets.count()?, app.report()?.missing.len()), (1, 1));
    Ok(())
}

/// A rounding that bends as much as its neighbours takes less from an edge than a round one: 0.160406 of the square of the
/// radius instead of 1 - pi / 4. The kernel's tests work this share out from the curve across the rounding.
#[test]
fn a_fillet_that_bends_as_much_as_its_neighbours() -> Result<()> {
    let (app, root) = empty()?;
    let block = block_of_8(&root)?;
    let fillets = root.features()?.fillet_features()?;
    let input = fillets.create_input()?;
    let edges = all_of(&[upright(&block, 1.0, 0.0)?])?;
    let set = input.edge_set_inputs()?.add_constant_radius_edge_set(&edges, &real(0.1)?, false)?;
    set.set_continuity(SurfaceContinuityTypes::CurvatureSurfaceContinuityType)?;
    fillets.add(&input)?;
    assert_eq!(rounded(block.volume()?), rounded(8.0 - 2.0 * 0.160406 * 0.01));
    assert_eq!(app.report()?.missing, [""; 0]);
    Ok(())
}

/// A log of Fusion answers one call: this radius in this component. Every other call goes to the kernel, also the same one
/// for a second time.
#[test]
fn what_a_log_of_fusion_refuses_is_refused_once() -> Result<()> {
    let (app, root) = empty()?;
    let part = root.occurrences()?.add_new_component(&Matrix3D::create()?)?.component()?;
    part.set_name("logged")?;
    let block = block_of_8(&part)?;
    let log = "Fusion refused it, log of a day";
    app.know_logged(vec![LoggedRounding { component: "logged", radius: 2.5, did: Did::Refused { log } }]);

    fillet(&part, &[upright(&block, 1.0, 4.0)?], 0.2, false)?;
    assert_eq!(app.report()?, Report::default(), "another radius");
    let before = block.volume()?;
    let error = fillet(&part, &[upright(&block, 0.0, 0.0)?], 0.25, false).expect_err("the log says so");
    let words = "a fillet could not be created on Body1";
    assert_eq!((error.fault, &error.text[..]), (Fault::Refused, words));
    assert_eq!(block.volume()?, before);
    let told = Report { refused: vec![log.into(), words.into()], logged: vec![log.into()], ..Default::default() };
    assert_eq!(app.report()?, told);

    fillet(&part, &[upright(&block, 0.0, 0.0)?], 0.25, false)?;
    assert_eq!(rounded(block.volume()?), rounded(before - 2.0 * corner(0.25)));
    Ok(())
}

/// Where a log of Fusion has one edge and our body two, only the one that is meant is rounded. Other edges than those two
/// are an error of ours, and no refusal that a model could take for Fusion's.
#[test]
fn where_a_log_of_fusion_has_one_edge_only_that_one_is_rounded() -> Result<()> {
    let (app, root) = empty()?;
    let part = root.occurrences()?.add_new_component(&Matrix3D::create()?)?.component()?;
    part.set_name("logged")?;
    let block = block_of_8(&part)?;
    let mut long = None;
    for edge in block.edges()?.all()? {
        if rounded(edge.length()?) == 4.0 {
            long = Some(edge);
        }
    }
    let (long, high) = (long.expect("the block is 4 cm deep"), upright(&block, 0.0, 0.0)?);
    let one_of = |log| LoggedRounding {
        component: "logged",
        radius: 2.5,
        did: Did::RoundedOne { edges: [20.0, 40.0], log, assumed: "it was the upright one" },
    };
    let before = block.volume()?;

    app.know_logged(vec![one_of(None)]);
    let error = fillet(&part, std::slice::from_ref(&high), 0.25, false).expect_err("one edge, and the log is for two");
    assert_eq!(error.fault, Fault::Limit);
    assert_eq!((block.volume()?, app.report()?.missing.len()), (before, 1));
    assert_eq!((app.report()?.assumed, app.report()?.logged), (Vec::new(), Vec::new()));

    app.know_logged(vec![one_of(Some("log of a day"))]);
    fillet(&part, &[long, high], 0.25, false)?;
    assert_eq!(rounded(block.volume()?), rounded(before - 2.0 * corner(0.25)));
    assert_eq!(app.report()?.logged, ["log of a day"]);
    assert!(app.report()?.assumed.iter().any(|rule| rule == "it was the upright one"));
    Ok(())
}
