// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The box against its intent in README.md and against numbers that are worked out by hand.

use echoes::*;
use hello_box::HELLO_BOX;

/// Builds it with these settings and the defaults for all others.
fn built(values: &[(&str, Json)]) -> Result<Component> {
    Ok(make(&HELLO_BOX, values)?.root.clone())
}

/// The bodies in the component that the build makes.
fn bodies(root: &Component) -> Result<Vec<BRepBody>> {
    root.occurrences()?.item(0)?.component()?.b_rep_bodies()?.items()
}

/// Name, volume in mm³, number of faces, and the two corners of the box around it in millimetres.
fn measured(body: &BRepBody) -> Result<(String, f64, usize, [f64; 6])> {
    let around = body.bounding_box()?;
    let (low, high) = (around.min_point()?, around.max_point()?);
    let corners = [low.x()?, low.y()?, low.z()?, high.x()?, high.y()?, high.z()?].map(|length| length * 10.0);
    Ok((body.name()?, body.volume()? * 1000.0, body.faces()?.count()?, corners))
}

fn expect(body: &BRepBody, name: &str, volume: f64, corners: [f64; 6]) -> Result<()> {
    let (found_name, found_volume, faces, found) = measured(body)?;
    assert_eq!((found_name.as_str(), faces, body.is_solid()?), (name, 11, true));
    assert!((found_volume - volume).abs() < 1e-6, "{name}: {found_volume} instead of {volume} mm³");
    let away = found.iter().zip(corners).map(|(found, wanted)| (found - wanted).abs()).fold(0.0, f64::max);
    assert!(away < 1e-6, "{name}: {found:?} instead of {corners:?}");
    Ok(())
}

#[test]
fn has_the_size_of_its_settings() -> Result<()> {
    // 60·40·30 - 56·36·28, and 60·40·2 + 55.6·35.6·2
    let both = bodies(&built(&[])?)?;
    assert_eq!(both.len(), 2);
    expect(&both[0], "hello_box_base", 15552.0, [-30.0, -20.0, 0.0, 30.0, 20.0, 30.0])?;
    expect(&both[1], "hello_box_lid", 8758.72, [40.0, -20.0, 0.0, 100.0, 20.0, 4.0])?;

    // 100·50·20 - 94·44·17, and 100·50·3 + 93·43·3
    let values = [("width", 100.0), ("depth", 50.0), ("height", 20.0), ("wall", 3.0), ("lid_clearance", 0.5)];
    let both = bodies(&built(&values.map(|(key, value)| (key, value.json())))?)?;
    expect(&both[0], "hello_box_base", 29688.0, [-50.0, -25.0, 0.0, 50.0, 25.0, 20.0])?;
    expect(&both[1], "hello_box_lid", 26997.0, [60.0, -25.0, 0.0, 160.0, 25.0, 6.0])
}

#[test]
fn has_material_where_it_should() -> Result<()> {
    let both = bodies(&built(&[])?)?;
    let inside = |body: usize, [x, y, z]: [f64; 3]| -> Result<bool> {
        let point = Point3D::create(x / 10.0, y / 10.0, z / 10.0)?;
        Ok(both[body].point_containment(&point)? == PointContainment::PointInsidePointContainment)
    };
    for (body, what, at, wanted) in [
        (0, "wall", [29.0, 0.0, 15.0], true),
        (0, "corner of two walls", [29.0, 19.0, 15.0], true),
        (0, "floor", [0.0, 0.0, 1.0], true),
        (0, "cavity", [0.0, 0.0, 16.0], false),
        (0, "open top", [0.0, 0.0, 29.5], false),
        (1, "plate", [70.0, 0.0, 1.0], true),
        (1, "lip, just inside", [97.6, 0.0, 3.0], true),
        (1, "lip, just outside", [98.0, 0.0, 3.0], false),
        (1, "above the lip", [70.0, 0.0, 5.0], false),
    ] {
        assert_eq!(inside(body, at)?, wanted, "{what}");
    }
    Ok(())
}

#[test]
fn has_only_what_is_switched_on() -> Result<()> {
    let alone = bodies(&built(&[("lid_enabled", false.json())])?)?;
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0].name()?, "hello_box_base");
    assert_eq!(built(&[("enable_hello_box", false.json())])?.occurrences()?.count()?, 0);
    Ok(())
}

#[test]
fn refuses_what_does_not_fit() {
    for (key, value, reason) in [
        ("wall", 20.0, "ValueError: wall (20.00) leaves no cavity in a 60.0 x 40.0 footprint"),
        ("height", 2.0, "ValueError: wall (2.00) must be smaller than height (2.00)"),
        ("lid_clearance", 18.0, "ValueError: lid_clearance 18.00 does not fit the cavity"),
        ("lid_clearance", -0.1, "ValueError: lid_clearance -0.10 does not fit the cavity"),
    ] {
        let stop = built(&[(key, value.json())]).expect_err(reason);
        assert_eq!(stop.last_line(), reason);
    }
}

/// The table of the settings in README.md has the same keys, defaults, ranges and steps.
#[test]
fn has_the_settings_of_its_intent() {
    let schema = HELLO_BOX.schema.expect("the box has settings")();
    let shown = |number: Option<f64>| number.map(|number| number.to_string()).unwrap_or_default();
    let rows = schema.parameters().map(|parameter| {
        let (low, high) = parameter.range.unzip();
        let default = parameter.default.write().expect("a default can be written");
        [format!("`{}`", parameter.key), default, shown(low), shown(high), shown(parameter.step)]
    });
    let table = include_str!("../README.md").lines().filter(|line| line.starts_with("| `"));
    let table =
        table.map(|line| line.split('|').map(|cell| cell.trim().to_string()).skip(1).take(5).collect::<Vec<_>>());
    assert_eq!(rows.map(Vec::from).collect::<Vec<_>>(), table.collect::<Vec<_>>());
}
