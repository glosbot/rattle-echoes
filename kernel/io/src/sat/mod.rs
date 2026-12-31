// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! SAT, the text form of the ACIS modeller. It is not written yet: its published description could not be read, and a
//! file made without it could be a wrong body in another program.

use crate::Scene;
use num::{Error, Fault, Result};

/// The bodies of a scene as a SAT file. It always ends in `Fault::Missing`: nobody has written it yet.
/// `step::write` carries the same exact bodies.
pub fn write(scene: &Scene) -> Result<Vec<u8>> {
    let text = format!(
        "sat::write for {}: SAT files are not written yet, because the description of the format is missing; export the design as STEP",
        scene.name
    );
    Err(Error { fault: Fault::Missing, text, case: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use body::Shapes;

    #[test]
    fn it_says_what_is_missing() {
        let shapes = Shapes::default();
        let (looks, parts, items) = (Vec::new(), Vec::new(), Vec::new());
        let error = write(&Scene { name: "lid", program: "test", shapes: &shapes, looks, parts, items }).unwrap_err();
        assert_eq!(error.fault, Fault::Missing);
        assert!(error.text.contains("lid") && error.text.contains("as STEP"), "{}", error.text);
    }
}
