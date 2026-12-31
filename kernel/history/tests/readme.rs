// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The example in README.md.

use history::{Design, Document, Library, NewStep, Workshop};

#[test]
fn the_example() {
    let mut design = Design::new("Plate");
    design.parameter("holes", "4", "Number of holes").unwrap();
    design
        .add(
            NewStep::new("block", "Plate")
                .with("name", "Plate")
                .with("width", 80.0)
                .with("depth", 40.0)
                .with("height", "5 mm"),
        )
        .unwrap();
    let drill = NewStep::new("cylinder", "Drill").with("name", "Drill").with("diameter", 6.0).with("height", 7.0);
    design.add(drill.with("x", 10.0).with("y", 20.0).with("z", -1.0)).unwrap();
    design
        .add(
            NewStep::new("row", "Drills").with("body", "Drill").with("count", "holes").with("x", "60 mm / (holes - 1)"),
        )
        .unwrap();
    let cut = design.add(NewStep::new("cut", "Holes").with("body", "Plate").with("tools", "Drill")).unwrap();

    let mut document = Document::new(design, Workshop::new(Library::standard()));
    document.edit("More holes", |design| design.set_parameter("holes", "6")).unwrap();
    document.built().check().unwrap();
    // The six bars left their walls in the plate and lost both ends
    assert_eq!(document.built().changes(cut).unwrap().faces.lost.len(), 12);
}
