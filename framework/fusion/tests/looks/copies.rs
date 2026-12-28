// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The looks that a design makes: what it reads of them, what is shown, and what is only assumed about the looks that it
//! starts from.

use crate::boxes::Boxes;
use crate::{app, library_look, own_looks, property, refusal, rgba};
use body::{Body, Mesh};
use design::{BodyId, By, Wearer};
use fusion::*;
use io::json::Json;
use material::{Colour, Library, SceneLook};
use std::path::Path;
use std::rc::Rc;

const WHITE: &str = "Plastic, matte white";

/// Our library has an entry for this name, plywood that shows its plies.
const KNOWN: &str = "Plywood_34";

fn made(app: &App, name: &str) -> Result<SceneLook> {
    let made = app.scene_looks()?.into_iter().find(|made| made.look().head.name == name);
    Ok(made.expect("the design has made it"))
}

fn copy(app: &App, base: &str, name: &str) -> Result<Properties> {
    own_looks(app)?.add_by_copy(&library_look(app, base)?, name)?.appearance_properties()
}

fn part(app: &App) -> Result<(BodyId, BRepBody)> {
    let empty = Body { mesh: Mesh { points: Vec::new(), triangles: Vec::new(), surfaces: Vec::new() }, solid: true };
    let id = app.change(|session| session.add_body(session.root(), empty))?;
    Ok((id, BRepBody::of(&Base::new::<BRepBody>(app, Item::Body(id)))))
}

/// The recorded builds answer with the colour of the look that was copied, whatever the name of the copy is.
#[test]
fn a_design_reads_what_it_copied_and_the_entry_of_the_name_is_shown() -> Result<()> {
    let app = app();
    let plywood = app.library(|library| Ok(library.looks.by_fusion_name(KNOWN).expect("an entry").clone()))?;
    let properties = copy(&app, WHITE, KNOWN)?;
    let white = property::<ColorProperty>(&library_look(&app, WHITE)?.appearance_properties()?, "opaque_albedo")?;
    let colour = property::<ColorProperty>(&properties, "opaque_albedo")?;
    assert_eq!(rgba(&colour.value()?.unwrap())?, rgba(&white.value()?.unwrap())?);
    let shown = made(&app, KNOWN)?;
    assert_eq!(shown.based_on(), Some(plywood.head.id.as_str()));
    assert_eq!((shown.look().colour, &shown.look().pattern), (plywood.colour, &plywood.pattern));

    // What the design sets is read and shown, and the plies stay.
    colour.set_value(&Color::create(1, 2, 3, 255)?)?;
    property::<FloatProperty>(&properties, "surface_roughness")?.set_value(0.2)?;
    assert_eq!(rgba(&colour.value()?.unwrap())?, [1, 2, 3, 255]);
    let shown = made(&app, KNOWN)?;
    assert_eq!((shown.look().colour, shown.look().roughness), (Colour([1, 2, 3]), 0.2));
    assert_eq!(shown.look().pattern, plywood.pattern);
    Ok(())
}

#[test]
fn a_copy_of_a_copy_starts_from_its_state_and_goes_its_own_way() -> Result<()> {
    let app = app();
    let first = copy(&app, WHITE, "First")?;
    let set = |properties: &Properties, red: i64, opacity: i64| {
        property::<ColorProperty>(properties, "opaque_albedo")?.set_value(&Color::create(red, 0, 0, opacity)?)
    };
    set(&first, 10, 200)?;
    let own = own_looks(&app)?;
    let second = own.add_by_copy(&own.item(0)?, "Second")?.appearance_properties()?;
    set(&first, 20, 100)?;
    // The light in 255 parts, as a design gives it.
    let near = |name: &str, colour: [u8; 3], light: f64| {
        let made = made(&app, name)?;
        let through = 255.0 * made.look().transmission;
        assert!(made.look().colour.0 == colour && (through - light).abs() < 1e-9, "{name}: {:?}", made.look());
        Ok::<_, Error>(())
    };
    near("First", [20, 0, 0], 155.0)?;
    near("Second", [10, 0, 0], 55.0)?;
    assert_eq!(made(&app, "Second")?.based_on(), Some("plastic-matte-white"));
    // The light comes from what the design has set, so a full opacity takes it away.
    set(&second, 10, 255)?;
    near("Second", [10, 0, 0], 0.0)
}

/// Whoever shows the parts finds the look of a part by this id.
#[test]
fn a_part_wears_the_id_of_the_look_that_the_design_has_made() -> Result<()> {
    let app = app();
    copy(&app, WHITE, "Not worn")?;
    copy(&app, WHITE, KNOWN)?;
    let (id, body) = part(&app)?;
    body.set_appearance(own_looks(&app)?.item_by_name(KNOWN)?.as_ref())?;
    let worn =
        app.read(|session| Ok(session.dress(By::Model, Wearer::Body(id))?.and_then(|dress| dress.look.clone())))?;
    assert_eq!(worn.as_ref(), Some(&made(&app, KNOWN)?.look().head.id));
    assert!(worn.is_some_and(|id| id.ends_with("_model")));
    assert_eq!(body.appearance()?.name()?, KNOWN);
    Ok(())
}

/// Brushed steel has lines for the anisotropy, and the plywood that is shown under this name has none.
#[test]
fn a_value_that_cannot_be_shown_is_refused_and_changes_nothing() -> Result<()> {
    let app = app();
    let brushed = "Metal, brushed";
    let same = property::<FloatProperty>(&copy(&app, brushed, "Mine")?, "surface_anisotropy")?;
    same.set_value(0.25)?;
    let other = property::<FloatProperty>(&copy(&app, brushed, KNOWN)?, "surface_anisotropy")?;
    let before = (other.value()?, made(&app, KNOWN)?);
    assert!(refusal(other.set_value(0.25)).ends_with("that say where its lines run"));
    assert_eq!((other.value()?, made(&app, KNOWN)?), before);
    Ok(())
}

#[test]
fn without_a_library_there_are_no_looks_of_the_design() -> Result<()> {
    assert!(App::new(Rc::new(Boxes)).scene_looks()?.is_empty());
    Ok(())
}

/// A design that finds no look by its name takes the first one. Fusion's order is not written down anywhere, so ours is
/// chosen and does not come from the order of our entries.
#[test]
fn the_first_look_is_chosen_whatever_the_order_of_our_entries_is() -> Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../material/library");
    let files: Vec<Json> = std::fs::read_dir(&folder)
        .expect("the library of the crate `material`")
        .map(|file| std::fs::read(file.expect("a file").path()).expect("a text"))
        .map(|text| Json::read(&text).expect("it is JSON"))
        .collect();
    let backwards = files.iter().cloned().map(|mut file| {
        if let Json::Object(fields) = &mut file {
            for (_, value) in fields {
                if let Json::List(entries) = value {
                    entries.reverse();
                }
            }
        }
        file
    });
    let names = |files: &[Json]| {
        let files: Vec<_> = files.iter().map(|file| (String::new(), file.write().expect("a text"))).collect();
        let library = Library::read(&files, None, None).expect("the library is in order");
        let app = App::new(Rc::new(Boxes)).with_library(library);
        let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
        looks.all()?.iter().map(Appearance::name).collect::<Result<Vec<_>>>()
    };
    let (one, other) = (names(&files)?, names(&backwards.collect::<Vec<_>>())?);
    assert_eq!((one[0].as_str(), other[0].as_str()), (WHITE, WHITE));
    assert_ne!(one[1], other[1]);
    Ok(())
}

/// Designs look for a name with "Generic" or "Opaque" in it and take the first look when there is none.
#[test]
fn a_search_for_a_generic_look_finds_the_plain_one() -> Result<()> {
    let app = app();
    let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
    let mut found = Vec::new();
    for look in looks.all()? {
        let name = look.name()?;
        if name.contains("Generic") || name.contains("Opaque") {
            found.push(look);
        }
    }
    own_looks(&app)?.add_by_copy(&found[0], "Painted")?;
    let made = made(&app, "Painted")?;
    assert_eq!((made.based_on(), made.look().metalness), (Some("plain-opaque"), 0.0));
    Ok(())
}

/// What a design does without knowing is in the report, once for each look.
#[test]
fn a_look_that_a_design_takes_by_its_place_or_by_a_word_is_assumed() -> Result<()> {
    let report = |take: &dyn Fn(&Appearances) -> Result<Appearance>| {
        let app = app();
        let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
        let look = take(&looks)?;
        assert!(app.report()?.assumed.is_empty(), "to look at one is no use of it");
        own_looks(&app)?.add_by_copy(&look, "One")?;
        own_looks(&app)?.add_by_copy(&look, "Two")?;
        Ok::<_, Error>(app.report()?.assumed)
    };
    let first = "that 'Plastic, matte white' is the first look of Fusion's libraries";
    assert_eq!(report(&|looks| looks.item(0))?, [first]);
    assert_eq!(report(&|looks| Ok(looks.item_by_name(WHITE)?.unwrap()))?, [""; 0]);
    assert_eq!(report(&|looks| looks.item(1))?, [""; 0]);
    let word = "which look of Fusion's libraries has 'Generic' in its name";
    assert_eq!(report(&|looks| Ok(looks.item_by_name("Generic")?.unwrap()))?, [word]);
    // The same for a look that goes on a part as it is.
    let app = app();
    let looks = Application::get(&app)?.material_libraries()?.item(0)?.appearances()?;
    part(&app)?.1.set_appearance(Some(&looks.item(0)?))?;
    assert_eq!(app.report()?.assumed, [first]);
    Ok(())
}
