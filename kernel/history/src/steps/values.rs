// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Values that later steps use in their formulas: `'Weigh'.volume`.

use crate::{Kind, Operation, Quantity, Setting, Use, Work};
use body::measure;
use num::Result;

pub(super) fn all() -> Vec<Operation> {
    vec![
        Operation::new("measure", "Gives the volume, the area and the box of a body as values.", measured)
            .with(Setting::new("body", "Body", Kind::Body(Use::Read))),
        Operation::new("value", "Gives a value that is worked out at this place of the list.", |work: &mut Work| {
            let value = work.number("value")?;
            work.value("result", Quantity::length(value))
        })
        .with(Setting::new("value", "Length", Kind::Length)),
    ]
}

fn measured(work: &mut Work) -> Result<()> {
    let (_, body) = work.body("body")?;
    let size = measure(&work.shapes, &body.body)?;
    let square = |value, length| Quantity { value, length, angle: 0 };
    work.value("volume", square(size.volume, 3))?;
    work.value("area", square(size.area, 2))?;
    for (name, value) in [
        ("width", size.high.x - size.low.x),
        ("depth", size.high.y - size.low.y),
        ("height", size.high.z - size.low.z),
        ("x", size.centre.x),
        ("y", size.centre.y),
        ("z", size.centre.z),
    ] {
        work.value(name, Quantity::length(value))?;
    }
    Ok(())
}
