// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Fixed random mixtures of ordinary and wrong values given to the writers: what comes back is a file that our reader
//! reads again, or an error.

use crate::writers::{cube, look};
use body::Shapes;
use io::{Item, Part, Scene, glb, json::Json, png, stl, store, threemf};
use num::{Matrix, Vec3};

/// Marsaglia's xorshift: the same numbers each time.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, count: usize) -> usize {
        (self.next() >> 11) as usize % count
    }

    /// Ordinary numbers mostly, now and then a wrong one.
    fn number(&mut self) -> f64 {
        const ODD: [f64; 10] =
            [0.0, -1.0, f64::NAN, f64::INFINITY, 1e300, -1e300, 1e-300, 1e12, -0.0, f64::MIN_POSITIVE];
        if self.below(12) == 0 { ODD[self.below(ODD.len())] } else { (self.below(2000) as f64 - 1000.0) / 100.0 }
    }

    fn vector(&mut self) -> Vec3 {
        Vec3::new(self.number(), self.number(), self.number())
    }

    fn name(&mut self) -> &'static str {
        const NAMES: [&str; 7] = ["", "a", "<&\"'>", "a\nb", "\0\u{1}", "Gehäuse Ω 😀", "]]>"];
        NAMES[self.below(NAMES.len())]
    }
}

#[test]
fn scenes_of_random_values() {
    let mut shapes = Shapes::default();
    let good = cube(&mut shapes);
    let mut random = Random(0x1234_5678_9abc_def1);
    let mut made = [0usize; 5];
    for _ in 0..400 {
        let mut body = good.clone();
        if random.below(5) == 0 {
            let at = random.below(body.mesh.points.len());
            body.mesh.points[at] = random.vector();
        }
        if random.below(12) == 0 {
            let at = random.below(body.mesh.triangles.len());
            body.mesh.triangles[at][random.below(3)] = random.below(20) as u32;
        }
        let place = (random.below(2) == 0).then(|| {
            let mut place = Matrix::IDENTITY;
            match random.below(4) {
                0 => place.origin = random.vector(),
                1 => place.x = random.vector(),
                2 => (place.x, place.y, place.z) = (Vec3::X * random.number(), Vec3::Y * random.number(), Vec3::Z),
                _ => place = Matrix { origin: random.vector(), x: -Vec3::X, ..place },
            }
            place
        });
        let mut shade = look(random.name(), random.number() / 10.0);
        shade.color.opacity = if random.below(4) == 0 { random.number() } else { 1.0 };
        let scene = Scene {
            name: random.name(),
            program: random.name(),
            shapes: &shapes,
            looks: vec![shade],
            parts: vec![Part {
                name: random.name(),
                body: &body,
                look: (random.below(4) != 0).then(|| random.below(2)),
                faces: (0..random.below(3)).map(|_| (random.below(8) as u32, random.below(2))).collect(),
            }],
            items: vec![Item { name: random.name(), part: random.below(10) / 9, place }],
        };
        if let Ok(file) = threemf::write(&scene, &[]) {
            made[0] += 1;
            let archive = io::zip::Archive::open(&file).unwrap();
            let model = String::from_utf8(archive.read("3D/3dmodel.model", 1 << 24).unwrap()).unwrap();
            assert!(!model.contains("NaN") && !model.contains("inf"), "{model}");
        }
        if let Ok(file) = stl::write(&scene) {
            made[1] += 1;
            let count = u32::from_le_bytes(file[80..84].try_into().unwrap()) as usize;
            assert_eq!(file.len(), 84 + 50 * count);
            let numbers = file[84..].chunks(50).flat_map(|t| t[..48].chunks(4));
            assert!(numbers.map(|b| f32::from_le_bytes(b.try_into().unwrap())).all(f32::is_finite));
        }
        if let Ok(file) = glb::write(&scene) {
            made[2] += 1;
            let length = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
            Json::read(&file[20..20 + length]).unwrap();
        }
        if let Ok(made_model) = io::step::model(&scene)
            && let Ok(file) = io::step::write(&made_model.model, &io::step::Header::default())
        {
            made[3] += 1;
            let read = io::step::read(&file);
            assert!(
                read.is_ok(),
                "{read:?} {:?} {:?} notes {:?}",
                body.mesh.points,
                body.mesh.triangles,
                made_model.notes
            );
        }
        if let Ok(file) = store::write(&scene, &[None], None) {
            made[4] += 1;
            store::read(&file).unwrap();
        }
    }
    // The mixture tries both sides: files and errors
    assert!(made.iter().all(|&count| count > 20 && count < 390), "{made:?}");
    println!("files made of 400 scenes: {made:?}");
}

#[test]
fn pictures_and_archives_of_random_values() {
    let mut random = Random(0x0bad_5eed_0bad_5eed);
    for _ in 0..300 {
        let (width, height) = (random.below(9), random.below(9));
        let dots = (0..random.below(70)).map(|_| [random.next() as u8; 4]).collect();
        let picture = png::Picture { width, height, dots };
        if let Ok(file) = png::write(&picture) {
            assert_eq!(png::read(&file).unwrap(), picture);
        }
        let names = ["a", "b/c", "", "..", "a/../b", "c:\\d", "\0", "é"];
        let name = names[random.below(names.len())];
        let data: Vec<u8> = (0..random.below(500)).map(|_| (random.next() % 7) as u8).collect();
        let file = io::zip::File { name, data: &data, compressed: random.below(2) == 0 };
        if let Ok(made) = io::zip::write(&[file]) {
            assert_eq!(io::zip::Archive::open(&made).unwrap().read(name, 1 << 20).unwrap(), data);
        }
    }
}
