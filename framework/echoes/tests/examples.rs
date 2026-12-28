// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The small program in `examples/`, compared with numbers worked out by hand, and what `make` refuses.

#[path = "../examples/test_box.rs"]
#[allow(dead_code)] // its `main`
mod test_box;

use echoes::*;

#[test]
fn a_box_has_the_size_of_its_settings() -> Result<()> {
    for (settings, volume) in [(vec![], 24.0), (vec![("width", 60.0.json()), ("height", 10.0.json())], 18.0)] {
        let made = make(&test_box::BOX, &settings)?;
        let body = made.root.b_rep_bodies()?.item(0)?;
        assert!((body.volume()? - volume).abs() < 1e-9, "{} instead of {volume} cm³", body.volume()?);
        assert_eq!((body.name()?.as_str(), body.faces()?.count()?), ("Box", 6));
        let kinds: Vec<_> = made.files()?.files.iter().map(|(kind, content)| (*kind, !content.is_empty())).collect();
        assert_eq!(kinds, [("step", true), ("stl", true), ("3mf", true), ("glb", true)]);
    }
    Ok(())
}

#[test]
fn a_setting_that_the_design_does_not_have_ends_it() {
    let Err(stop) = make(&test_box::BOX, &[("radius", 1.0.json())]) else { panic!("it was built") };
    assert_eq!(stop.last_line(), "ValueError: Test box has no parameter \"radius\"");
}
