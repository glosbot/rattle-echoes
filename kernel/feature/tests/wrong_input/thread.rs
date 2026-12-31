// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `thread`: sizes, cut threads, rods and what a drawing shows.

use crate::fix::{BAD, Fix, NAN, Table, either};
use body::Body;
use feature::thread::{Family, Finish, Fit, Side, Thread, cut, find, gauge, rod, shown, sizes};
use geom::Frame;
use num::{Error, Result, Vec3};

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

fn m10(side: Side) -> Thread {
    Thread::new(Frame::WORLD, find("M10").expect("a size"), side, 12.0).expect("a thread")
}

fn pin(f: &mut Fix, thread: &Thread) -> Result<()> {
    let body = rod(&mut f.shapes, thread, [0.5, 0.0]);
    either(f, body, one)
}

#[test]
fn sizes_and_threads() {
    let mut table = Table(Vec::new());
    for name in ["", " ", "M", "M00", "M-6", "M1e300", "NaN", "Tr", "Tr0x0", "R", "bolt", "M10x0", "M10xNaN"] {
        table.add(format!("find {name:?}"), "?", move |_| find(name).map(drop));
    }
    table.add("every family lists its sizes", "", |_| {
        for family in [Family::Metric, Family::Unified, Family::Pipe, Family::Trapezoid, Family::Round] {
            for size in sizes(family)? {
                for side in [Side::Outside, Side::Inside] {
                    for class in size.classes(side) {
                        size.limits(side, class)?;
                    }
                }
                gauge(&size);
            }
        }
        Ok(())
    });
    table.add("limits of no class", "class", |_| find("M10")?.limits(Side::Inside, "9z").map(drop));
    table.add("made with no class", "class", |_| find("M10")?.made(Side::Inside, "", Fit::Middle).map(drop));
    table.add("rod, ordinary", "", |f| pin(f, &m10(Side::Outside)));
    table.each("thread length", "?", &BAD, |f, length| {
        let thread = Thread::new(Frame::WORLD, find("M10")?, Side::Outside, length)?;
        pin(f, &thread)
    });
    for (name, axis) in [
        ("NaN", Frame { origin: Vec3::X * NAN, ..Frame::WORLD }),
        ("1e300", Frame { origin: Vec3::X * 1e300, ..Frame::WORLD }),
        ("none", Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..Frame::WORLD }),
        ("left-handed", Frame { z: -Vec3::Z, ..Frame::WORLD }),
    ] {
        table.add(format!("thread on an axis {name}"), "?", move |f| pin(f, &Thread { axis, ..m10(Side::Outside) }));
    }
    table.each("thread air", "?", &BAD, |f, air| pin(f, &Thread { air, ..m10(Side::Outside) }));
    table.each("thread ends", "?", &BAD, |f, start| pin(f, &Thread { ends: [start, 12.0], ..m10(Side::Outside) }));
    table.each("run out", "?", &BAD, |f, length| {
        pin(f, &Thread { finish: [Finish::Through, Finish::RunOut(length)], ..m10(Side::Outside) })
    });
    table.each("chamfer of a rod", "?", &BAD, |f, chamfer| {
        let body = rod(&mut f.shapes, &m10(Side::Outside), [chamfer, 0.0]);
        either(f, body, one)
    });
    table.each("major diameter", "?", &BAD, |f, major| {
        let mut thread = m10(Side::Outside);
        thread.shape.major = major;
        pin(f, &thread)
    });
    table.each("minor diameter", "?", &BAD, |f, minor| {
        let mut thread = m10(Side::Outside);
        thread.shape.minor = minor;
        pin(f, &thread)
    });
    table.each("pitch", "?", &BAD, |f, pitch| {
        let mut thread = m10(Side::Outside);
        (thread.shape.pitch, thread.size.pitch) = (pitch, pitch);
        pin(f, &thread)
    });
    table.add("no starts", "?", |f| {
        let mut thread = m10(Side::Outside);
        thread.size.starts = 0;
        pin(f, &thread)
    });
    table.add("very many starts", "?", |f| {
        let mut thread = m10(Side::Outside);
        thread.size.starts = u32::MAX;
        pin(f, &thread)
    });
    table.add("cut into a block without a pin", "?", |f| {
        let body = cut(&mut f.shapes, &f.block, &m10(Side::Outside));
        either(f, body, one)
    });
    table.add("cut into an empty body", "?", |f| {
        let body = cut(&mut f.shapes, &f.empty, &m10(Side::Inside));
        either(f, body, one)
    });
    table.add("cut into another table", "?", |f| {
        let body = cut(&mut f.shapes, &f.other, &m10(Side::Inside));
        either(f, body, one)
    });
    table.add("shown of no class", "class", |f| shown(&f.shapes, &f.bar, &m10(Side::Outside), "9z").map(drop));
    table.add("shown on a block", "?", |f| shown(&f.shapes, &f.block, &m10(Side::Inside), "").map(drop));
    table.add("shown on another table", "?", |f| shown(&f.shapes, &f.other, &m10(Side::Inside), "").map(drop));
    table.each("crest of air", "?", &BAD, |_, air| {
        let diameter = Thread { air, ..m10(Side::Inside) }.crest_diameter()?;
        if diameter.is_finite() { Ok(()) } else { Err(Error::broken("a diameter that is no number")) }
    });
    table.run();
}
