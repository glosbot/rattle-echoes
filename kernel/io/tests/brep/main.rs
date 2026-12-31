// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies there and back in the text format of OpenCascade, and what is refused.

#[path = "../write/bodies.rs"]
#[allow(dead_code)]
mod bodies;
mod trip;

use io::exact::Model;

#[test]
fn bodies_come_back_as_they_were() {
    trip::all(
        &|model: &Model| {
            let file = io::brep::Brep { model: model.clone(), ..Default::default() };
            let bytes = io::brep::write(&file)?;
            let back = io::brep::read(&bytes)?;
            assert!(back.left_out.is_empty() && back.repairs.is_empty(), "{:?} {:?}", back.left_out, back.repairs);
            Ok((bytes, back.model))
        },
        "brep",
    );
}

#[test]
fn a_machine_keeps_its_parts_and_curves() {
    let (model, loose) = trip::machine();
    let first = io::brep::Brep { model, loose, ..Default::default() };
    let bytes = io::brep::write(&first).unwrap();
    if let Ok(folder) = std::env::var("FILES") {
        std::fs::write(format!("{folder}/machine.brep"), &bytes).unwrap();
    }
    let back = io::brep::read(&bytes).unwrap();
    assert!(back.left_out.is_empty() && back.repairs.is_empty(), "{:?} {:?}", back.left_out, back.repairs);
    let (mut before, mut after) = (trip::placed(&first.model), trip::placed(&back.model));
    let key = |one: &(String, bool, Option<io::exact::Color>, [f64; 5])| format!("{:.3?}", one.3);
    before.sort_by_key(key);
    after.sort_by_key(key);
    assert_eq!(after.len(), before.len());
    for (a, b) in after.iter().zip(&before) {
        // The format has no names and no colors
        assert_eq!((a.1, &a.0[..], &a.2), (b.1, "", &None));
        assert!(trip::near(&a.3, &b.3), "{}: {:?} became {:?}", b.0, b.3, a.3);
    }
    assert_eq!((back.loose.wires.len(), back.loose.spots.len()), (5, 1));
    for (a, b) in back.loose.wires.iter().zip(&first.loose.wires) {
        assert!(trip::near(&trip::along(a), &trip::along(b)), "{}: {:?} became {:?}", b.name, b.curves, a.curves);
    }
    assert!((back.loose.spots[0].at - first.loose.spots[0].at).length() < 1e-9);
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/brep/data/{name}.brep", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A file cut off anywhere, or with one byte changed, is an error or another file, and never a crash or an endless wait.
#[test]
fn survives_damage() {
    let bytes = b"0123456789+-*. CEe\n\xff";
    let mut random = 1u64;
    let mut next = |most: usize| {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 33) as usize % most
    };
    for name in ["occt/tip", "occt/places", "occt/vase", "occt/hollow", "occt/crossed"] {
        let data = file(name);
        // The last line only says which shape is the root
        for end in (0..data.len() - 12).step_by(97) {
            assert!(io::brep::read(&data[..end]).is_err(), "{name} cut at {end}");
        }
        let mut copy = data.clone();
        for _ in 0..600 {
            let at = next(data.len());
            copy[at] = bytes[next(bytes.len())];
            if let Ok(back) = io::brep::read(&copy) {
                back.model.placed(1000);
            }
            copy[at] = data[at];
        }
    }
}

#[test]
fn lines_may_end_in_every_way() {
    let text = String::from_utf8(file("occt/places")).unwrap();
    let first = io::brep::read(text.as_bytes()).unwrap();
    assert_eq!(io::brep::read(text.replace('\n', "\r\n").as_bytes()).unwrap(), first);
}
