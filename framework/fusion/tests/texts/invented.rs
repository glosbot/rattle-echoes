// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Texts in the invented font of `io`, with the shapes of the real kernel. `kernel/io/tests/font/told.txt` tells its
//! measures. At the height of 1.433 cm one unit of the font is 0.01 mm.

use fusion::HorizontalAlignments::*;
use fusion::VerticalAlignments::*;
use fusion::*;
use std::path::PathBuf;
use std::rc::Rc;

const HEIGHT: f64 = 1.433;

fn app() -> App {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../kernel/io/tests/font");
    App::new(Rc::new(design::Rattle)).with_fonts(vec![folder])
}

fn at(x: f64, y: f64) -> Result<Point3D> {
    Point3D::create(x, y, 0.0)
}

fn sketch(app: &App) -> Result<Sketch> {
    let root = app.root()?;
    root.sketches()?.add(&root.x_y_construction_plane()?, None)
}

fn input(sketch: &Sketch, text: &str, height: f64) -> Result<SketchTextInput> {
    let input = sketch.sketch_texts()?.create_input2(text, height)?;
    input.set_font_name("Invented")?;
    Ok(input)
}

/// On the left, half way up a square of 10 cm.
fn written(sketch: &Sketch, text: &str, height: f64) -> Result<SketchText> {
    let input = input(sketch, text, height)?;
    input.set_as_multi_line(&at(10.0, 10.0)?, &at(0.0, 0.0)?, LeftHorizontalAlignment, MiddleVerticalAlignment, 0.0)?;
    sketch.sketch_texts()?.add(&input)
}

fn is_box(text: &SketchText, wanted: [f64; 4]) -> Result<()> {
    let bounds = text.bounding_box()?;
    let (low, high) = (bounds.min_point()?, bounds.max_point()?);
    let got = [low.x()?, low.y()?, high.x()?, high.y()?];
    assert!(got.iter().zip(wanted).all(|(got, wanted)| (got - wanted).abs() < 1e-12), "{got:?} is not {wanted:?}");
    Ok(())
}

fn extrude(app: &App, text: &SketchText, height: f64, operation: FeatureOperations) -> Result<ExtrudeFeature> {
    let extrudes = app.root()?.features()?.extrude_features()?;
    extrudes.add_simple(text, &ValueInput::create_by_real(height)?, operation)
}

/// In cubic centimetres, to a millionth.
fn volumes(app: &App) -> Result<Vec<(String, f64)>> {
    let bodies = app.root()?.b_rep_bodies()?.all()?;
    bodies.iter().map(|body| Ok((body.name()?, (body.volume()? * 1e6).round() / 1e6))).collect()
}

fn refusal<T: std::fmt::Debug>(done: Result<T>, fault: Fault) -> String {
    let error = done.expect_err("this is an error");
    assert_eq!(error.fault, fault, "{error:?}");
    error.text
}

/// H begins 150 units after its origin and is 1400 wide, the pair HO adds 4, and O goes from 90 to 1410 and from -25 to
/// 1460. The A is 1433 high, and its middle is the middle of the frame: the baseline is at 5000 - 716.5.
#[test]
fn a_text_knows_its_box_its_font_and_its_sketch() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let text = written(&sketch, "HO", HEIGHT)?;
    is_box(&text, [0.15, 4.2585, 2.814, 5.7435])?;
    assert_eq!((text.font_name()?, text.text_style()?), ("Invented".to_string(), 0));
    assert_eq!(text.parent_sketch()?.name()?, sketch.name()?);
    assert_eq!(sketch.profiles()?.count()?, 0, "a text is no profile");
    Ok(())
}

/// The areas of H and V are 666220 and 503570 square units.
#[test]
fn a_text_becomes_a_body_for_every_letter() -> Result<()> {
    let app = app();
    extrude(&app, &written(&sketch(&app)?, "HV", HEIGHT)?, 0.2, FeatureOperations::NewBodyFeatureOperation)?;
    assert_eq!(volumes(&app)?, [("Body1".to_string(), 0.133244), ("Body2".to_string(), 0.100714)]);
    Ok(())
}

/// Cut through a plate, an O leaves its middle behind as a piece of its own. The area of the O is 911100 square units.
#[test]
fn a_text_cuts_a_stencil() -> Result<()> {
    let app = app();
    let plate = sketch(&app)?;
    plate.sketch_curves()?.sketch_lines()?.add_two_point_rectangle(&at(0.0, 4.0)?, &at(4.0, 6.0)?)?;
    let thick = ValueInput::create_by_real(0.2)?;
    let extrudes = app.root()?.features()?.extrude_features()?;
    extrudes.add_simple(&plate.profiles()?.item(0)?, &thick, FeatureOperations::NewBodyFeatureOperation)?;
    let feature = extrude(&app, &written(&sketch(&app)?, "HO", HEIGHT)?, 0.2, FeatureOperations::CutFeatureOperation)?;
    assert_eq!(feature.health_state()?, FeatureHealthStates::HealthyFeatureHealthState);
    let volumes = volumes(&app)?;
    let names: Vec<&str> = volumes.iter().map(|(name, _)| &**name).collect();
    assert_eq!(names, ["Body1", "Body1 (1)"]);
    let left: f64 = volumes.iter().map(|(_, volume)| volume).sum();
    assert!((left - (1.6 - 0.133244 - 0.18222)).abs() < 2e-6, "{volumes:?}");
    Ok(())
}

/// An H is 1400 wide with 150 of air on both sides, and stands with its middle on the middle of the line.
#[test]
fn a_text_follows_a_line() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let line = sketch.sketch_curves()?.sketch_lines()?.add_by_two_points(&at(0.0, 1.0)?, &at(10.0, 1.0)?)?;
    let input = input(&sketch, "H", HEIGHT)?;
    input.set_as_along_path(&line, true, CenterHorizontalAlignment, 0.0)?;
    is_box(&sketch.sketch_texts()?.add(&input)?, [4.45, 1.0, 5.55, 2.433])
}

/// 3 mm are 0.118 in, and an H is as high as an A in this font.
#[test]
fn the_height_is_rounded_in_the_unit_of_the_design() -> Result<()> {
    let app = app();
    let height = |text: SketchText| -> Result<f64> {
        let bounds = text.bounding_box()?;
        Ok(bounds.max_point()?.y()? - bounds.min_point()?.y()?)
    };
    let sketch = sketch(&app)?;
    assert!((height(written(&sketch, "H", 0.30004)?)? - 0.3).abs() < 1e-12);
    let assumed = || app.read(|session| Ok(session.report.assumed.clone()));
    assert!(assumed()?.is_empty());
    app.change(|session| {
        session.unit_from = design::UnitFrom::Nobody;
        Ok(())
    })?;
    written(&sketch, "H", 0.3)?;
    assert_eq!(
        assumed()?,
        ["the unit of the document, which rounds the height of a text: mm, but nobody has looked it up"]
    );
    let units = app.root()?.parent_design()?.units_manager()?;
    FusionUnitsManager::of(units.base()).set_distance_display_units(DistanceUnits::InchDistanceUnits)?;
    assert!((height(written(&sketch, "H", 0.3)?)? - 0.29972).abs() < 1e-12);
    assert_eq!((assumed()?.len(), app.read(|session| Ok(session.unit_from))?), (1, design::UnitFrom::Design));
    Ok(())
}

#[test]
fn a_text_can_be_deleted() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let (first, second) = (written(&sketch, "H", HEIGHT)?, written(&sketch, "O", HEIGHT)?);
    assert!(first.is_valid()? && first.delete_me()?);
    assert!(!first.is_valid()? && second.is_valid()?);
    assert_eq!(refusal(first.bounding_box(), Fault::Refused), "the text was deleted");
    let cut = extrude(&app, &first, 0.2, FeatureOperations::NewBodyFeatureOperation);
    assert_eq!(refusal(cut, Fault::Refused), "the text was deleted");
    is_box(&second, [0.09, 4.2585, 1.41, 5.7435])
}

/// A text by a formula is in quotes. Fusion works out anything else with the parameters of the design.
#[test]
fn a_text_by_a_formula() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let add = |formula: &str| {
        let input = sketch.sketch_texts()?.create_input3(formula, &ValueInput::create_by_string("14.33 mm")?)?;
        input.set_font_name("Invented")?;
        let (corner, other) = (at(0.0, 0.0)?, at(10.0, 10.0)?);
        input.set_as_multi_line(&corner, &other, LeftHorizontalAlignment, MiddleVerticalAlignment, 0.0)?;
        sketch.sketch_texts()?.add(&input)
    };
    is_box(&add("'HO'")?, [0.15, 4.2585, 2.814, 5.7435])?;
    refusal(add("width"), Fault::Missing);
    refusal(add("'H' + 'O'"), Fault::Missing);
    Ok(())
}

/// A frame of 3 cm has room for HO, 2.904 wide, and not for a space and an H more. The next line begins at the left.
/// Lines are 1850 + 430 apart: three of them take 1.433 + 2 x 2.28 = 5.993 from the top of an H to the last baseline
/// and run out of the frame, which is 5 high.
#[test]
fn a_text_wider_than_its_frame_goes_on_in_the_next_line() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let input = input(&sketch, "HO H\nH", HEIGHT)?;
    input.set_as_multi_line(&at(0.0, 5.0)?, &at(3.0, 0.0)?, LeftHorizontalAlignment, TopVerticalAlignment, 0.0)?;
    let text = sketch.sketch_texts()?.add(&input)?;
    is_box(&text, [0.15, 5.0 - 5.993, 2.814, 5.027])?;
    extrude(&app, &text, 0.2, FeatureOperations::NewBodyFeatureOperation)?;
    assert_eq!(volumes(&app)?.len(), 4);
    assert!(app.report()?.assumed.is_empty(), "seen in Fusion's pictures");
    input.set_as_multi_line(&at(0.0, 5.0)?, &at(3.0, 0.0)?, LeftHorizontalAlignment, BottomVerticalAlignment, 0.0)?;
    is_box(&sketch.sketch_texts()?.add(&input)?, [0.15, 0.0, 2.814, 6.02])?;
    assert_eq!(app.report()?.assumed.len(), 1, "nobody has seen a text at the lower edge");
    let input = self::input(&sketch, "HO", HEIGHT)?;
    input.set_as_multi_line(&at(0.0, 5.0)?, &at(2.0, 0.0)?, LeftHorizontalAlignment, TopVerticalAlignment, 0.0)?;
    refusal(sketch.sketch_texts()?.add(&input), Fault::Missing);
    Ok(())
}

/// The letters stand where the component of their sketch does.
#[test]
fn a_text_of_another_component() -> Result<()> {
    let app = app();
    let root = app.root()?;
    let place = Matrix3D::create()?;
    place.set_translation(&Vector3D::create(0.0, 20.0, 1.0)?)?;
    let sign = root.occurrences()?.add_new_component(&place)?.component()?;
    let sketch = sign.sketches()?.add(&sign.x_y_construction_plane()?, None)?;
    let text = written(&sketch, "H", HEIGHT)?;
    let drawn = text.bounding_box()?;
    let block = extrude(&app, &text, 0.5, FeatureOperations::NewBodyFeatureOperation)?.bodies()?.item(0)?;
    let found = block.bounding_box()?;
    let corner = |point: Point3D| Ok::<_, Error>([point.x()?, point.y()?, point.z()?]);
    let (low, high) = (corner(drawn.min_point()?)?, corner(drawn.max_point()?)?);
    let wanted = [low[0], low[1] + 20.0, 1.0, high[0], high[1] + 20.0, 1.5];
    let found = [corner(found.min_point()?)?, corner(found.max_point()?)?].concat();
    assert!(
        found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-9),
        "{found:?} is not {wanted:?}"
    );
    Ok(())
}

#[test]
fn what_cannot_be_drawn_is_an_error() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let texts = sketch.sketch_texts()?;
    let framed = |change: &dyn Fn(&SketchTextInput) -> Result<()>| {
        let input = input(&sketch, "H", HEIGHT)?;
        let (corner, other) = (at(0.0, 0.0)?, at(10.0, 10.0)?);
        input.set_as_multi_line(&corner, &other, LeftHorizontalAlignment, MiddleVerticalAlignment, 0.0)?;
        change(&input)?;
        texts.add(&input)
    };
    let text = refusal(framed(&|input| input.set_font_name("Arial")), Fault::Limit);
    assert_eq!(text, "the font 'Arial' is not installed on this computer (a limit of this program)");
    refusal(framed(&|input| input.set_text_style(3)), Fault::Limit);
    refusal(framed(&|input| input.set_text_style(4)), Fault::Missing);
    refusal(texts.add(&input(&sketch, "H", HEIGHT)?), Fault::Refused);
    let bold = framed(&|input| input.set_text_style(1))?;
    assert_eq!(bold.text_style()?, 1);

    let extrudes = app.root()?.features()?.extrude_features()?;
    let leaning = extrudes.create_input(&bold, FeatureOperations::NewBodyFeatureOperation)?;
    leaning.set_distance_extent(false, &ValueInput::create_by_real(0.2)?)?;
    leaning.set_taper_angle(&ValueInput::create_by_string("5 deg")?)?;
    refusal(extrudes.add(&leaning), Fault::Refused);

    let bare = App::new(Rc::new(design::Rattle));
    let text = refusal(written(&self::sketch(&bare)?, "H", HEIGHT), Fault::Broken);
    assert_eq!(text, "this design was opened without a folder of fonts");
    Ok(())
}

fn lines(text: &SketchText) -> Result<Vec<SketchLine>> {
    let definition = MultiLineTextDefinition::cast(&text.definition()?).expect("the text stands in a frame");
    definition.rectangle_lines()
}

fn all_of(lines: &[SketchLine]) -> Result<ObjectCollection> {
    let all = ObjectCollection::create()?;
    lines.iter().try_for_each(|line| all.add(line).map(drop))?;
    Ok(all)
}

/// As designs turn a label: the lines of the frame move, and the text goes with them. A quarter
/// turn around the middle of the frame, (5, 5), takes (x, y) to (10 - y, x).
#[test]
fn a_text_moves_with_the_lines_of_its_frame() -> Result<()> {
    let app = app();
    let sketch = sketch(&app)?;
    let text = written(&sketch, "HV", HEIGHT)?;
    let before = text.bounding_box()?;
    let (low, high) = (before.min_point()?, before.max_point()?);
    let [left, bottom, right, top] = [low.x()?, low.y()?, high.x()?, high.y()?];
    let frame = lines(&text)?;
    let starts = frame.iter().map(|line| line.start_sketch_point()?.geometry()).collect::<Result<Vec<_>>>()?;
    let starts = starts.iter().map(|p| Ok([p.x()?, p.y()?])).collect::<Result<Vec<_>>>()?;
    assert_eq!(starts, [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    assert_eq!((lines(&text)? == frame, sketch.profiles()?.count()?), (true, 0));
    assert_eq!(app.report()?.assumed.len(), 1, "{:?}", app.report()?.assumed);
    is_box(&text, [left, bottom, right, top])?;

    let quarter = Matrix3D::create()?;
    quarter.set_to_rotation(std::f64::consts::FRAC_PI_2, &Vector3D::create(0.0, 0.0, 1.0)?, &at(5.0, 5.0)?)?;
    assert!(sketch.move_(&all_of(&frame)?, &quarter)?);
    is_box(&text, [10.0 - top, left, 10.0 - bottom, right])?;
    let away = Matrix3D::create()?;
    away.set_translation(&Vector3D::create(1.0, -2.0, 0.0)?)?;
    assert!(sketch.move_(&all_of(&frame)?, &away)?);
    is_box(&text, [11.0 - top, left - 2.0, 11.0 - bottom, right - 2.0])?;
    extrude(&app, &text, 0.2, FeatureOperations::NewBodyFeatureOperation)?;
    assert_eq!(volumes(&app)?, [("Body1".to_string(), 0.133244), ("Body2".to_string(), 0.100714)]);

    assert!(sketch.move_(&all_of(&frame[..1])?, &away)?);
    refusal(text.bounding_box(), Fault::Missing);
    frame[2].delete_me()?;
    refusal(text.bounding_box(), Fault::Refused);
    Ok(())
}
