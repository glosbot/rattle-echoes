// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::outlines::*;
use crate::sound::sound;
use body::Shapes;
use feature::{cuboid, moved, sew};
use geom::Frame;
use num::{Matrix, Vec3};

type Face = Vec<Vec<Vec3>>;

/// A block between two corners; `inwards` turns its faces around.
fn block(low: Vec3, high: Vec3, inwards: bool) -> Vec<Face> {
    let p = |i: usize| {
        let pick = |bit: usize, a: f64, b: f64| if i >> bit & 1 == 1 { b } else { a };
        Vec3::new(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z))
    };
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
        .map(|mut face| {
            if inwards {
                face.reverse();
            }
            vec![face.map(p).to_vec()]
        })
        .to_vec()
}

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

#[test]
fn a_box_and_a_pyramid() {
    let mut random = Random(51);
    for _ in 0..20 {
        let (place, mut shapes) = (random.frame(), Shapes::default());
        let faces: Vec<Face> = block(at(1.0, 2.0, 3.0), at(4.0, 6.0, 8.0), false)
            .into_iter()
            .map(|face| face.into_iter().map(|own| own.into_iter().map(|p| place.point(p)).collect()).collect())
            .collect();
        let body = sew(&mut shapes, &faces).unwrap();
        assert!(body.solid);
        assert_eq!((body.mesh.points.len(), body.mesh.triangles.len()), (8, 12));
        let measure = sound(&shapes, &body);
        near(measure.volume, 60.0, 1e-9);
        assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 6);
        // It goes on like every other body.
        let frame = Frame { origin: place.point(at(1.0, 2.0, 3.0)), ..place };
        let corner = cuboid(&mut shapes, &frame, Vec3::new(2.0, 2.0, 2.0)).unwrap();
        let rest = body::cut(&shapes, &body, &[&corner]).unwrap();
        near(body::measure(&shapes, &rest).unwrap().volume, 59.0, 1e-9);
    }
    let (a, b, c, d) = (at(0.0, 0.0, 0.0), at(3.0, 0.0, 0.0), at(0.0, 4.0, 0.0), at(0.0, 0.0, 5.0));
    let faces = [[a, c, b], [a, b, d], [b, c, d], [c, a, d]].map(|face| vec![face.to_vec()]);
    let mut shapes = Shapes::default();
    let body = sew(&mut shapes, &faces).unwrap();
    near(sound(&shapes, &body).volume, 10.0, 1e-12);
}

/// Rough ground: a net of triangles, walls down to the floor, and a floor of triangles around its middle.
#[test]
fn rough_ground() {
    let mut random = Random(52);
    let count = 12;
    let ground: Vec<Vec<Vec3>> = (0..=count)
        .map(|i| {
            (0..=count)
                .map(|j| {
                    let edge = i == 0 || j == 0 || i == count || j == count;
                    let mut inside = |by: f64| if edge { 0.0 } else { random.between(-by, by) };
                    at(5.0 * i as f64 + inside(2.0), 5.0 * j as f64 + inside(2.0), 20.0 + inside(15.0))
                })
                .collect()
        })
        .collect();
    let mut faces: Vec<Face> = Vec::new();
    let mut volume = 0.0;
    let mut add = |own: [Vec3; 3]| {
        volume += own[0].dot(own[1].cross(own[2])) / 6.0;
        faces.push(vec![own.to_vec()]);
    };
    for i in 0..count {
        for j in 0..count {
            let [a, b, c, d] = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| ground[i][j]);
            add([a, b, c]);
            add([a, c, d]);
        }
    }
    let mut rim: Vec<Vec3> = (0..count).map(|i| ground[i][0]).collect();
    rim.extend((0..count).map(|i| ground[count][i]));
    rim.extend((0..count).map(|i| ground[count - i][count]));
    rim.extend((0..count).map(|i| ground[0][count - i]));
    let down = |p: Vec3| at(p.x, p.y, -3.0);
    for i in 0..rim.len() {
        let (a, b) = (rim[i], rim[(i + 1) % rim.len()]);
        add([b, a, down(a)]);
        add([b, down(a), down(b)]);
        add([down(b), down(a), at(30.0, 30.0, -3.0)]);
    }
    let mut shapes = Shapes::default();
    let body = sew(&mut shapes, &faces).unwrap();
    assert!(body.solid);
    near(sound(&shapes, &body).volume, volume, 1e-8);
    assert_eq!(body.mesh.points.len(), (count + 1) * (count + 1) + 4 * count + 1);
    assert_eq!(sew(&mut Shapes::default(), &faces).unwrap(), body);
}

/// A floor or a wall made of triangles is one face.
#[test]
fn faces_in_one_plane_become_one() {
    let mut faces = block(at(0.0, 0.0, 0.0), at(4.0, 4.0, 4.0), false);
    let top = faces.remove(1);
    let [a, b, c, d] = top[0][..] else { panic!() };
    let middle = at(1.0, 2.0, 4.0);
    faces.extend([[a, b, middle], [b, c, middle], [c, d, middle], [d, a, middle]].map(|own| vec![own.to_vec()]));
    let mut shapes = Shapes::default();
    let body = sew(&mut shapes, &faces).unwrap();
    assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 6);
}

#[test]
fn holes_cavities_and_open_shells() {
    let mut shapes = Shapes::default();
    // A square tube: the ends have a hole, given in either direction.
    let (outer, inner) =
        (block(at(0.0, 0.0, 0.0), at(9.0, 9.0, 5.0), false), block(at(3.0, 3.0, 0.0), at(5.0, 6.0, 5.0), true));
    for turned in [false, true] {
        let mut faces: Vec<Face> = outer[2..].iter().chain(&inner[2..]).cloned().collect();
        for end in 0..2 {
            let mut hole = inner[end][0].clone();
            if turned {
                hole.reverse();
            }
            faces.push(vec![outer[end][0].clone(), hole]);
        }
        let tube = sew(&mut shapes, &faces).unwrap();
        assert!(tube.solid);
        near(sound(&shapes, &tube).volume, 5.0 * (81.0 - 6.0), 1e-9);
        // Without one end it is a surface body.
        faces.pop();
        let open = sew(&mut shapes, &faces).unwrap();
        assert!(!open.solid);
        assert_eq!(open.mesh.points.len(), 16);
        assert!(moved(&mut shapes, &open, &Matrix { origin: Vec3::X, ..Matrix::IDENTITY }).is_ok());
    }
    // A hollow inside.
    let hollow =
        [block(at(0.0, 0.0, 0.0), at(9.0, 9.0, 9.0), false), block(at(1.0, 1.0, 1.0), at(2.0, 2.0, 2.0), true)];
    let body = sew(&mut shapes, &hollow.concat()).unwrap();
    near(sound(&shapes, &body).volume, 728.0, 1e-9);
}

#[test]
fn faces_that_do_not_fit_are_refused() {
    let good = block(at(0.0, 0.0, 0.0), at(1.0, 1.0, 1.0), false);
    let refused = |change: &dyn Fn(&mut Vec<Face>), words: &str| {
        let mut faces = good.clone();
        change(&mut faces);
        let error = sew(&mut Shapes::default(), &faces).unwrap_err();
        assert!(error.to_string().contains(words), "{error}");
    };
    refused(&|faces| faces.clear(), "no faces");
    refused(&|faces| faces[2][0].truncate(2), "face 2: a border has fewer than three corners");
    refused(&|faces| faces[0][0][1].z += 0.001, "face 0: a corner lies");
    refused(&|faces| faces[0][0][1].x = f64::NAN, "not a number");
    refused(&|faces| faces[3][0].reverse(), "same side");
    refused(&|faces| faces.iter_mut().for_each(|face| face[0].reverse()), "look inwards");
    let crossed = [at(0.0, 0.0, 0.0), at(4.0, 0.0, 0.0), at(4.0, 4.0, 0.0), at(2.0, -1.0, 0.0)];
    refused(&|faces| faces.push(vec![crossed.to_vec()]), "cross");
    refused(&|faces| faces.push(vec![vec![at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(3.0, 0.0, 0.0)]]), "no area");
    // Two boxes that share an edge.
    refused(&|faces| faces.extend(block(at(1.0, 1.0, 0.0), at(2.0, 2.0, 1.0), false)), "third face");
}
